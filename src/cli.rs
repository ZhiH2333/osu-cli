//! Clap CLI and command handlers.

use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use crossterm::event::PushKeyboardEnhancementFlags;
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::beatmap::parse_osu_file;
use crate::config::Config;
use crate::library::classic::resolve_sibling_audio;
use crate::library::{
    import_lazer_maps, import_osz, scan_lazer_mania, scan_playable_library, BeatmapEntry,
    LazerStore,
};
use crate::scores::ScoreBook;
use crate::theme::Theme;
use crate::ui::{
    draw_copy_lazer_status, load_and_play, run_main_menu, run_select, run_settings,
    wait_copy_lazer_dismiss, MainAction, PlayOptions, SelectAction,
};

#[derive(Debug, Parser)]
#[command(name = "mania-cli", about = "Terminal osu!mania player for local beatmaps")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// List available mania beatmaps
    List {
        /// Optional filter query
        query: Option<String>,
        /// Extra classic Songs directory
        #[arg(long)]
        songs: Option<PathBuf>,
        /// Skip scanning osu!(lazer)
        #[arg(long)]
        no_lazer: bool,
    },
    /// Play a beatmap by path or search query
    Play {
        /// `.osu` path or fuzzy query (opens select when ambiguous/empty)
        target: Option<String>,
        #[arg(long)]
        songs: Option<PathBuf>,
        #[arg(long)]
        no_lazer: bool,
        #[arg(long)]
        offset: Option<i32>,
    },
    /// Import an `.osz` into the local library
    Import {
        osz: PathBuf,
    },
    /// Copy mania sets from osu!(lazer) into `library/Lazer/` (hardlink)
    ImportLazer {
        /// Force file copy instead of hardlink
        #[arg(long)]
        copy: bool,
        /// Lazer data dir (default: config.lazer_dir)
        #[arg(long)]
        lazer: Option<PathBuf>,
    },
    /// Show or update config
    Config {
        #[arg(long)]
        offset: Option<i32>,
        #[arg(long)]
        songs: Option<PathBuf>,
        #[arg(long)]
        lazer: Option<PathBuf>,
        #[arg(long)]
        include_lazer: Option<bool>,
    },
}

pub fn run(cli: Cli) -> anyhow::Result<()> {
    let mut config = Config::load();
    match cli.command {
        Commands::List {
            query,
            songs,
            no_lazer,
        } => {
            if let Some(s) = songs {
                config.songs_dir = Some(s);
            }
            if no_lazer {
                config.include_lazer = false;
            }
            let entries = gather_entries(&config)?;
            let q = query.unwrap_or_default();
            for e in entries.iter().filter(|e| q.is_empty() || e.matches_query(&q)) {
                let audio = if e.audio_available() { "ok" } else { "missing" };
                println!(
                    "[{:?}|{}K|OD{:.1}|n{}|audio:{}] {}",
                    e.source,
                    e.key_count,
                    e.overall_difficulty,
                    e.note_count,
                    audio,
                    e.display_name()
                );
            }
        }
        Commands::Play {
            target,
            songs,
            no_lazer,
            offset,
        } => {
            if let Some(s) = songs {
                config.songs_dir = Some(s);
            }
            if no_lazer {
                config.include_lazer = false;
            }
            if let Some(o) = offset {
                config.offset_ms = o;
            }
            play_command(&mut config, target.as_deref())?;
        }
        Commands::Import { osz } => {
            let dest = import_osz(&osz)?;
            println!("imported to {}", dest.display());
        }
        Commands::ImportLazer { copy, lazer } => {
            if let Some(l) = lazer {
                config.lazer_dir = l;
            }
            let stats = import_lazer_maps(&config.lazer_dir, copy, |msg| {
                eprintln!("{msg}");
            })?;
            println!(
                "imported {} set(s), skipped {}, linked {}, copied {}, missing blobs {}, errors {}",
                stats.imported,
                stats.skipped,
                stats.files_linked,
                stats.files_copied,
                stats.missing,
                stats.errors
            );
            println!(
                "library: {}",
                crate::library::paths::library_lazer_dir()?.display()
            );
        }
        Commands::Config {
            offset,
            songs,
            lazer,
            include_lazer,
        } => {
            let mut changed = false;
            if let Some(o) = offset {
                config.offset_ms = o;
                changed = true;
            }
            if let Some(s) = songs {
                config.songs_dir = Some(s);
                changed = true;
            }
            if let Some(l) = lazer {
                config.lazer_dir = l;
                changed = true;
            }
            if let Some(v) = include_lazer {
                config.include_lazer = v;
                changed = true;
            }
            if changed {
                config.save()?;
                println!("config saved");
            }
            println!("offset_ms: {}", config.offset_ms);
            println!(
                "keys_4k: {} {} {} {}",
                config.keys_4k[0], config.keys_4k[1], config.keys_4k[2], config.keys_4k[3]
            );
            println!(
                "songs_dir: {}",
                config
                    .songs_dir
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "(none)".into())
            );
            println!("lazer_dir: {}", config.lazer_dir.display());
            println!("include_lazer: {}", config.include_lazer);
            println!("config_path: {}", crate::library::paths::config_path()?.display());
        }
    }
    Ok(())
}

fn gather_entries(config: &Config) -> anyhow::Result<Vec<BeatmapEntry>> {
    let mut entries = scan_playable_library(config.songs_dir.as_ref());
    if config.include_lazer && config.lazer_dir.exists() {
        let store = LazerStore::new(config.lazer_dir.clone());
        entries.extend(scan_lazer_mania(&store));
    }
    Ok(entries)
}

fn play_command(config: &mut Config, target: Option<&str>) -> anyhow::Result<()> {
    let theme = Theme::default();
    let mut scores = ScoreBook::load();

    // Direct .osu path
    if let Some(t) = target {
        let path = PathBuf::from(t);
        if path.extension().and_then(|e| e.to_str()) == Some("osu") && path.is_file() {
            let map = parse_osu_file(&path)?;
            let audio =
                resolve_audio_for_entry_path(config, &path, &map.audio_filename, map.beatmap_set_id)?;
            let opts = PlayOptions::from_config(config);
            return with_terminal(|terminal| {
                load_and_play(terminal, &path, &audio, &theme, opts, &mut scores)?;
                Ok(())
            });
        }
    }

    let filter = target.unwrap_or("").to_string();

    // Unique query match → play directly (skip menu).
    if !filter.is_empty() {
        let entries = gather_entries(config)?;
        let matches: Vec<&BeatmapEntry> = entries
            .iter()
            .filter(|e| e.matches_query(&filter))
            .collect();
        if matches.len() == 1 {
            let e = matches[0];
            if !e.audio_available() {
                anyhow::bail!(
                    "audio missing for {}; import the .osz or check lazer realm resolution",
                    e.display_name()
                );
            }
            let opts = PlayOptions::from_config(config);
            return with_terminal(|terminal| {
                load_and_play(terminal, &e.osu_path, &e.audio_path, &theme, opts, &mut scores)?;
                Ok(())
            });
        }
    }

    with_terminal(|terminal| {
        loop {
            match run_main_menu(terminal, &theme)? {
                MainAction::Quit => return Ok(()),
                MainAction::Settings => {
                    run_settings(terminal, &theme, config)?;
                }
                MainAction::CopyLazer => {
                    run_copy_lazer(terminal, &theme, config)?;
                }
                MainAction::Solo => {
                    let entries = gather_entries(config)?;
                    if entries.is_empty() {
                        anyhow::bail!(
                            "no mania beatmaps found; try `mania-cli import map.osz` or enable lazer scanning"
                        );
                    }
                    loop {
                        match run_select(terminal, &entries, &theme, &filter, &scores)? {
                            SelectAction::Back => break,
                            SelectAction::Play(idx) => {
                                let e = &entries[idx];
                                if !e.audio_available() {
                                    anyhow::bail!(
                                        "audio missing for {}; import the .osz instead",
                                        e.display_name()
                                    );
                                }
                                let opts = PlayOptions::from_config(config);
                                load_and_play(
                                    terminal,
                                    &e.osu_path,
                                    &e.audio_path,
                                    &theme,
                                    opts,
                                    &mut scores,
                                )?;
                            }
                        }
                    }
                }
            }
        }
    })
}

fn run_copy_lazer(
    terminal: &mut ratatui::DefaultTerminal,
    theme: &Theme,
    config: &Config,
) -> anyhow::Result<()> {
    let mut lines: Vec<String> = vec!["starting…".into()];
    draw_copy_lazer_status(terminal, theme, &lines, false)?;

    let result = import_lazer_maps(&config.lazer_dir, false, |msg| {
        lines.push(msg.to_string());
        if lines.len() > 36 {
            let drop = lines.len() - 36;
            lines.drain(0..drop);
        }
        let _ = draw_copy_lazer_status(terminal, theme, &lines, false);
    });

    match result {
        Ok(stats) => lines.push(format!(
            "done: imported {} · skipped {} · linked {} · copied {} · missing {} · errors {}",
            stats.imported,
            stats.skipped,
            stats.files_linked,
            stats.files_copied,
            stats.missing,
            stats.errors
        )),
        Err(e) => lines.push(format!("failed: {e}")),
    }
    draw_copy_lazer_status(terminal, theme, &lines, true)?;
    wait_copy_lazer_dismiss()?;
    Ok(())
}

fn resolve_audio_for_entry_path(
    config: &Config,
    osu_path: &Path,
    audio_filename: &str,
    _beatmap_set_id: Option<i64>,
) -> anyhow::Result<PathBuf> {
    if let Some(p) = resolve_sibling_audio(osu_path, audio_filename) {
        return Ok(p);
    }
    if config.lazer_dir.exists() {
        let store = LazerStore::new(config.lazer_dir.clone());
        // Reuse set-grouped scan paths when this .osu was indexed from lazer.
        let entries = scan_lazer_mania(&store);
        if let Some(e) = entries.iter().find(|e| e.osu_path == osu_path) {
            if e.audio_available() {
                return Ok(e.audio_path.clone());
            }
        }
        if let Some(p) = crate::library::resolve_lazer_audio(&store, osu_path, audio_filename) {
            return Ok(p);
        }
    }
    anyhow::bail!(
        "could not resolve audio '{}' for {}",
        audio_filename,
        osu_path.display()
    )
}

fn with_terminal<F>(f: F) -> anyhow::Result<()>
where
    F: FnOnce(&mut ratatui::DefaultTerminal) -> anyhow::Result<()>,
{
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(
        stdout,
        EnterAlternateScreen,
        PushKeyboardEnhancementFlags(
            crossterm::event::KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                | crossterm::event::KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
        )
    )?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let result = f(&mut terminal);

    // Best-effort teardown
    let _ = execute!(
        terminal.backend_mut(),
        crossterm::event::PopKeyboardEnhancementFlags,
        LeaveAlternateScreen
    );
    let _ = disable_raw_mode();
    let _ = terminal.show_cursor();
    result
}
