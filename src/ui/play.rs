//! Interactive play session loop — targets ~120Hz input, ~60Hz draw.

use std::path::Path;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::DefaultTerminal;

use crate::audio::{AudioPlayer, Clock};
use crate::beatmap::{parse_osu_file, Beatmap};
use crate::game::{GameState, ScoreStats};
use crate::theme::Theme;
use crate::ui::hud::render_hud;
use crate::config::Config;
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
) -> anyhow::Result<ScoreStats> {
    let audio = AudioPlayer::open(audio_path)?;
    let mut clock = Clock::new(opts.offset_ms, beatmap.audio_lead_in.max(0));
    let mut state = GameState::new(beatmap);
    let cfg = Config {
        keys_4k: opts.keys_4k,
        ..Config::default()
    };
    let keys = default_keys_for_config(beatmap.key_count, &cfg);

    clock.start();
    let mut audio_started = beatmap.audio_lead_in <= 0;
    if audio_started {
        audio.play();
    }

    let title = beatmap.display_name();
    let mut quit = false;
    let mut last_draw = Instant::now() - Duration::from_millis(50);
    const DRAW_INTERVAL: Duration = Duration::from_millis(16); // ~60fps

    loop {
        let time_ms = clock.time_ms();
        if !audio_started && time_ms >= 0 {
            audio.play();
            audio_started = true;
        }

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
        if audio_started && audio.is_empty() && state.remaining_notes() == 0 {
            break;
        }

        // Cap draw rate; keep input loop hot.
        if last_draw.elapsed() >= DRAW_INTERVAL {
            let time_ms = clock.time_ms();
            terminal.draw(|frame| {
                let chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([
                        Constraint::Length(2),
                        Constraint::Min(10),
                        Constraint::Length(theme.component.hud_height),
                    ])
                    .split(frame.area());

                let header = Paragraph::new(title.as_str())
                    .style(theme.component.select.title)
                    .block(
                        Block::default()
                            .borders(Borders::BOTTOM)
                            .border_style(theme.component.hud.muted),
                    );
                frame.render_widget(header, chunks[0]);
                render_playfield(frame, chunks[1], &state, theme, time_ms);
                render_hud(frame, chunks[2], &state, theme, time_ms);
            })?;
            last_draw = Instant::now();
        } else {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    audio.stop();
    let stats = state.stats.clone();
    if !quit {
        run_result(terminal, &title, &stats, theme)?;
    }
    Ok(stats)
}

pub fn load_and_play(
    terminal: &mut DefaultTerminal,
    osu_path: &Path,
    audio_path: &Path,
    theme: &Theme,
    opts: PlayOptions,
) -> anyhow::Result<ScoreStats> {
    let beatmap = parse_osu_file(osu_path)?;
    run_play(terminal, &beatmap, audio_path, theme, opts)
}
