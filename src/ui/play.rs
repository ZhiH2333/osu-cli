//! Interactive play session loop — targets ~120Hz input, ~60Hz draw.

use std::path::Path;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::text::Span;
use ratatui::widgets::Paragraph;
use ratatui::DefaultTerminal;

use crate::audio::{AudioPlayer, Clock};
use crate::beatmap::{parse_osu_file, Beatmap};
use crate::config::Config;
use crate::game::{GameState, ScoreStats};
use crate::scores::{map_key_for, ScoreBook};
use crate::theme::Theme;
use crate::ui::hud::{render_hud, render_progress};
use crate::ui::keys::{column_for_key, default_keys_for_config};
use crate::ui::playfield::render_playfield;
use crate::ui::result::run_result;

pub struct PlayOptions {
    pub offset_ms: i32,
    pub keys_4k: [char; 4],
}

impl PlayOptions {
    pub fn from_config(config: &Config) -> Self {
        Self {
            offset_ms: config.offset_ms,
            keys_4k: config.keys_4k,
        }
    }
}

pub fn run_play(
    terminal: &mut DefaultTerminal,
    beatmap: &Beatmap,
    audio_path: &Path,
    theme: &Theme,
    opts: PlayOptions,
) -> anyhow::Result<(ScoreStats, bool, String)> {
    // Audio delay = beatmap lead-in; clock also waits for OS buffer latency so
    // chart time 0 lines up with the first *heard* sample, not the queued one.
    let lead_in = beatmap.effective_lead_in_ms();
    let audio = AudioPlayer::open(audio_path, lead_in)?;
    let clock_lead = lead_in + audio.output_latency_ms;
    let mut clock = Clock::new(opts.offset_ms, clock_lead);
    let mut state = GameState::new(beatmap);
    let cfg = Config {
        keys_4k: opts.keys_4k,
        ..Config::default()
    };
    let keys = default_keys_for_config(beatmap.key_count, &cfg);

    clock.start();
    audio.play();

    let title = beatmap.display_name();
    let mut quit = false;
    let mut last_draw = Instant::now() - Duration::from_millis(50);
    const DRAW_INTERVAL: Duration = Duration::from_millis(16); // ~60fps

    loop {
        let time_ms = clock.time_ms();
        let _ = state.update(time_ms);

        // Drain input every loop for low latency.
        while event::poll(Duration::from_millis(0))? {
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.code == KeyCode::Esc && key.kind == KeyEventKind::Press {
                quit = true;
                break;
            }
            if let Some(col) = column_for_key(&keys, key.code) {
                let t = clock.time_ms();
                match key.kind {
                    KeyEventKind::Press => {
                        let _ = state.key_down(col, t);
                    }
                    KeyEventKind::Release => {
                        let _ = state.key_up(col, t);
                    }
                    _ => {}
                }
            }
        }

        if quit {
            break;
        }
        if state.finished {
            break;
        }
        if time_ms >= 0 && audio.is_empty() && state.remaining_notes() == 0 {
            break;
        }

        let since = last_draw.elapsed();
        if since >= DRAW_INTERVAL {
            let time_ms = clock.time_ms();
            let countdown = beatmap.countdown_label(time_ms);
            terminal.draw(|frame| {
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Length(1),
                        Constraint::Min(10),
                        Constraint::Length(theme.component.hud_height),
                        Constraint::Length(1),
                    ])
                    .split(frame.area());

                frame.render_widget(
                    Paragraph::new(Span::styled(title.as_str(), theme.component.select.muted)),
                    chunks[0],
                );
                render_playfield(frame, chunks[1], &state, theme, time_ms, countdown);
                render_hud(frame, chunks[2], &state, theme, time_ms);
                render_progress(frame, chunks[3], &state, theme, time_ms);
            })?;
            last_draw = Instant::now();
        } else {
            // Sleep just until the next frame instead of a fixed 1ms spin.
            let wait = (DRAW_INTERVAL - since).min(Duration::from_millis(2));
            std::thread::sleep(wait);
        }
    }

    audio.stop();
    let stats = state.stats.clone();
    let completed = !quit;
    Ok((stats, completed, title))
}

pub fn load_and_play(
    terminal: &mut DefaultTerminal,
    osu_path: &Path,
    audio_path: &Path,
    theme: &Theme,
    opts: PlayOptions,
    scores: &mut ScoreBook,
) -> anyhow::Result<ScoreStats> {
    let beatmap = parse_osu_file(osu_path)?;
    let (stats, completed, title) = run_play(terminal, &beatmap, audio_path, theme, opts)?;
    if completed {
        scores.record_completion(&map_key_for(osu_path), &stats);
        run_result(terminal, &title, &stats, theme)?;
    }
    Ok(stats)
}
