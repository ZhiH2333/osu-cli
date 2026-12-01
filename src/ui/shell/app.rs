//! PixelCanvas app shell: menu / select / settings / copy-lazer.

use std::io::{stdout, Write};
use std::path::PathBuf;
use std::time::Duration;

use crossterm::cursor;
use crossterm::execute;
use crossterm::terminal::{size, Clear, ClearType};
use ratatui::DefaultTerminal;

use crate::config::Config;
use crate::library::{
    import_lazer_maps, scan_lazer_mania, scan_playable_library, BeatmapEntry, LazerStore,
};
use crate::render::{kitty_image, PixelCanvas};
use crate::scores::ScoreBook;
use crate::theme::Theme;
use crate::ui::{load_and_play, PlayOptions};

use super::input::{self, ShellEvent};
use super::menu_scene::{CopyLazerScene, MenuAction, MenuScene};
use super::select_scene::{SelectNav, SelectScene};
use super::settings_scene::SettingsScene;
use super::widgets::HitMap;

enum Scene {
    Menu(MenuScene),
    CopyLazer(CopyLazerScene),
    Select(SelectScene),
}

enum Overlay {
    None,
    Settings {
        scene: SettingsScene,
        /// Library roots when overlay opened — rescan only if these change.
        include_lazer: bool,
        lazer_dir: PathBuf,
        songs_dir: Option<PathBuf>,
    },
}

pub fn run_shell(
    terminal: &mut DefaultTerminal,
    config: &mut Config,
    theme: &Theme,
    scores: &mut ScoreBook,
    initial_filter: &str,
    start_in_select: bool,
    initial_autoplay: bool,
) -> anyhow::Result<()> {
    input::enable_mouse()?;
    {
        let mut out = stdout();
        execute!(out, Clear(ClearType::All), cursor::Hide)?;
    }
    // Drop keys buffered while cargo compiled / terminal switched modes
    // (e.g. Esc during build would otherwise quit the menu instantly).
    let _ = input::drain_events();

    let mut entries = gather_entries(config)?;
    let mut autoplay = initial_autoplay;
    let mut scene = if start_in_select && !entries.is_empty() {
        // CLI filter path: show all modes that match the query.
        let mut sel = SelectScene::new(&entries, initial_filter, None);
        sel.autoplay = autoplay;
        Scene::Select(sel)
    } else {
        Scene::Menu(MenuScene::default())
    };
    let mut overlay = Overlay::None;

    let (cols, rows) = size()?;
    let mut canvas = PixelCanvas::new(cols as i32, rows as i32);
    let mut hits = HitMap::default();
    let mut running = true;

    while running {
        let (c, r) = size()?;
        if c as i32 != canvas.cols() || r as i32 != canvas.rows() {
            canvas.resize(c as i32, r as i32);
            canvas.force_redraw();
        }

        // Draw base scene
        let mut kitty_extra = String::new();
        match &mut scene {
            Scene::Menu(m) => m.draw(&mut canvas, &mut hits),
            Scene::CopyLazer(c) => c.draw(&mut canvas, &mut hits),
            Scene::Select(s) => {
                s.draw(
                    &mut canvas,
                    &mut hits,
                    &entries,
                    scores,
                    config.music_volume,
                );
                kitty_extra = s.take_kitty_extra();
            }
        }
        if let Overlay::Settings { scene: settings, .. } = &mut overlay {
            kitty_extra.clear();
            settings.draw(&mut canvas, &mut hits, config);
        }
        input::flush_canvas_extra(&mut canvas, &kitty_extra)?;

        // Drive Copy Lazer import once when entering that scene.
        if let Scene::CopyLazer(copy) = &mut scene {
            if !copy.done {
                let lazer_dir = config.lazer_dir.clone();
                let mut lines = copy.lines.clone();
                let result = {
                    let canvas = &mut canvas;
                    let hits = &mut hits;
                    import_lazer_maps(&lazer_dir, false, |msg| {
                        lines.push(msg.to_string());
                        if lines.len() > 40 {
                            let drop = lines.len() - 40;
                            lines.drain(0..drop);
                        }
                        let tmp = CopyLazerScene {
                            lines: lines.clone(),
                            done: false,
                        };
                        tmp.draw(canvas, hits);
                        let _ = input::flush_canvas(canvas);
                    })
                };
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
                *copy = CopyLazerScene {
                    lines,
                    done: true,
                };
                continue;
            }
        }

        let events = input::poll_events(Duration::from_millis(50))?;
        for ev in events {
            if matches!(ev, ShellEvent::Resize) {
                canvas.force_redraw();
                continue;
            }

            // Settings overlay consumes input
            if let Overlay::Settings {
                scene: settings,
                include_lazer,
                lazer_dir,
                songs_dir,
            } = &mut overlay
            {
                if settings.handle(&ev, &hits, config) {
                    config.clamp_play_visuals();
                    let _ = config.save();
                    let paths_changed = config.include_lazer != *include_lazer
                        || config.lazer_dir != *lazer_dir
                        || config.songs_dir != *songs_dir;
                    if paths_changed {
                        entries = gather_entries(config)?;
                        if let Scene::Select(s) = &mut scene {
                            s.rebuild(&entries);
                        }
                    }
                    overlay = Overlay::None;
                }
                continue;
            }

            match &mut scene {
                Scene::Menu(menu) => match menu.handle(&ev, &hits) {
                    MenuAction::Quit => running = false,
                    MenuAction::SoloMania => {
                        if entries.is_empty() {
                            entries = gather_entries(config)?;
                        }
                        let mut sel = SelectScene::new(&entries, "", Some(3));
                        sel.autoplay = autoplay;
                        if !sel.is_empty() {
                            scene = Scene::Select(sel);
                        }
                    }
                    MenuAction::SoloStandard => {
                        if entries.is_empty() {
                            entries = gather_entries(config)?;
                        }
                        let mut sel = SelectScene::new(&entries, "", Some(0));
                        sel.autoplay = autoplay;
                        if !sel.is_empty() {
                            scene = Scene::Select(sel);
                        }
                    }
                    MenuAction::CopyLazer => {
                        scene = Scene::CopyLazer(CopyLazerScene::new());
                    }
                    MenuAction::Settings => {
                        overlay = Overlay::Settings {
                            scene: SettingsScene::default(),
                            include_lazer: config.include_lazer,
                            lazer_dir: config.lazer_dir.clone(),
                            songs_dir: config.songs_dir.clone(),
                        };
                    }
                    MenuAction::None => {}
                },
                Scene::CopyLazer(copy) => {
                    if copy.handle(&ev, &hits) {
                        entries = gather_entries(config)?;
                        scene = Scene::Menu(MenuScene::default());
                    }
                }
                Scene::Select(sel) => {
                    let nav = sel.handle(&ev, &hits, &entries);
                    match nav {
                        SelectNav::Back => {
                            autoplay = sel.autoplay;
                            sel.stop_preview();
                            let _ = stdout().write_all(kitty_image::delete_all().as_bytes());
                            scene = Scene::Menu(MenuScene::default());
                        }
                        SelectNav::OpenSettings => {
                            autoplay = sel.autoplay;
                            sel.stop_preview();
                            let _ = stdout().write_all(kitty_image::delete_all().as_bytes());
                            overlay = Overlay::Settings {
                                scene: SettingsScene::default(),
                                include_lazer: config.include_lazer,
                                lazer_dir: config.lazer_dir.clone(),
                                songs_dir: config.songs_dir.clone(),
                            };
                        }
                        SelectNav::Play(idx) => {
                            autoplay = sel.autoplay;
                            let entry = entries.get(idx).cloned();
                            if let Some(e) = entry {
                                if !e.audio_available() {
                                    sel.push_toast("audio missing — import .osz or check lazer");
                                } else if e.is_standard() && e.note_count == 0 {
                                    sel.push_toast("no hit circles (sliders/spinners only)");
                                } else {
                                    sel.stop_preview();
                                    let _ = stdout().write_all(kitty_image::delete_all().as_bytes());
                                    // Mania play ignores mouse; standard needs it for aiming.
                                    if !e.is_standard() {
                                        let _ = input::disable_mouse();
                                    }
                                    let mut opts = PlayOptions::from_config(config);
                                    opts.autoplay = autoplay;
                                    let play_err = load_and_play(
                                        terminal,
                                        &e.osu_path,
                                        &e.audio_path,
                                        theme,
                                        opts,
                                        scores,
                                    )
                                    .err();
                                    let _ = input::enable_mouse();
                                    let _ = input::drain_events();
                                    {
                                        let mut out = stdout();
                                        execute!(out, Clear(ClearType::All), cursor::Hide)?;
                                    }
                                    canvas.force_redraw();
                                    if let Some(err) = play_err {
                                        sel.push_toast(format!("play failed: {err}"));
                                    }
                                }
                            }
                        }
                        SelectNav::None => {}
                    }
                }
            }
        }
    }

    let _ = input::disable_mouse();
    {
        let mut out = stdout();
        execute!(out, Clear(ClearType::All), cursor::Show)?;
        out.flush()?;
    }
    let _ = terminal.clear();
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
