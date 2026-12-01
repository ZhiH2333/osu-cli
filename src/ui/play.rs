//! Interactive play session — PixelCanvas play scene.

use std::io::{stdout, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use crossterm::terminal::{size, Clear, ClearType};
use crossterm::{cursor, execute, queue};
use ratatui::DefaultTerminal;

use crate::audio::hitsound::HitSound;
use crate::audio::{AudioPlayer, Clock};
use crate::beatmap::{parse_osu_file, Beatmap};
use crate::config::{Config, NoteShape};
use crate::game::rating::{estimate_from_counts, quaver_difficulty, RatingEstimate};
use crate::game::{GameState, ScoreStats};
use crate::render::kitty_image;
use crate::render::PixelCanvas;
use crate::scores::{map_key_for, ScoreBook};
use crate::theme::Theme;
use crate::ui::keys::{column_for_key, default_keys_for_config};
use crate::ui::play_scene::{
    self, draw_play, draw_result, DrawPlayArgs, FlashBoard, ResultData, BASE_APPROACH_MS,
};

const SKIP_LEAD_MS: f64 = 2000.0;
const MIN_INTRO_MS: f64 = 3000.0;
const LIVE_INTERVAL: Duration = Duration::from_millis(250);

pub struct PlayOptions {
    pub offset_ms: i32,
    pub keys_4k: [char; 4],
    pub scroll_speed: f32,
    pub note_shape: NoteShape,
    pub note_scale: f32,
    pub effect_volume: f32,
    pub music_volume: f32,
    /// When true, notes are hit automatically and scores are not saved.
    pub autoplay: bool,
}

impl PlayOptions {
    pub fn from_config(config: &Config) -> Self {
        Self {
            offset_ms: config.offset_ms,
            keys_4k: config.keys_4k,
            scroll_speed: config.scroll_speed,
            note_shape: config.note_shape,
            note_scale: config.note_scale,
            effect_volume: config.effect_volume,
            music_volume: config.music_volume,
            autoplay: false,
        }
    }
}

fn key_chars(keys: &[KeyCode]) -> Vec<char> {
    keys.iter()
        .map(|k| match k {
            KeyCode::Char(c) => *c,
            KeyCode::Enter => '\n',
            _ => '?',
        })
        .collect()
}

fn flush_canvas(canvas: &mut PixelCanvas, extra: &str) -> std::io::Result<()> {
    let mut out = String::new();
    canvas.flush(&mut out);
    out.push_str(extra);
    let mut stdout = stdout();
    stdout.write_all(out.as_bytes())?;
    stdout.flush()?;
    Ok(())
}

enum PauseAction {
    None,
    Resume,
    Retry,
    Quit,
}

pub fn run_play(
    terminal: &mut DefaultTerminal,
    beatmap: &Beatmap,
    audio_path: &Path,
    _theme: &Theme,
    opts: PlayOptions,
) -> anyhow::Result<(ScoreStats, bool, String)> {
    let map_dir_owned = beatmap
        .path
        .as_ref()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .or_else(|| audio_path.parent().map(|d| d.to_path_buf()));
    let title = beatmap.display_name();

    // Leave ratatui buffer; take over raw stdout for PixelCanvas.
    {
        let mut out = stdout();
        queue!(out, Clear(ClearType::All), cursor::Hide)?;
        out.flush()?;
    }

    let result = play_loop(
        beatmap,
        audio_path,
        map_dir_owned.as_deref(),
        &title,
        opts,
    );

    // Restore a clean screen for ratatui callers.
    {
        let mut out = stdout();
        out.write_all(kitty_image::delete_all().as_bytes())?;
        execute!(out, Clear(ClearType::All), cursor::Show)?;
    }
    let _ = terminal.clear();

    result
}

fn play_loop(
    beatmap: &Beatmap,
    audio_path: &Path,
    map_dir: Option<&Path>,
    title: &str,
    opts: PlayOptions,
) -> anyhow::Result<(ScoreStats, bool, String)> {
    let mut scroll_speed = opts.scroll_speed.clamp(0.5, 4.0);
    let initial_scroll = scroll_speed;

    loop {
        let outcome = play_once(beatmap, audio_path, map_dir, title, &opts, &mut scroll_speed)?;
        match outcome {
            PlayOutcome::Finished(stats) => {
                if (scroll_speed - initial_scroll).abs() > 1e-3 {
                    let mut cfg = Config::load();
                    cfg.scroll_speed = scroll_speed;
                    let _ = cfg.save();
                }
                return Ok((stats, true, title.to_string()));
            }
            PlayOutcome::Quit => {
                if (scroll_speed - initial_scroll).abs() > 1e-3 {
                    let mut cfg = Config::load();
                    cfg.scroll_speed = scroll_speed;
                    let _ = cfg.save();
                }
                return Ok((ScoreStats::default(), false, title.to_string()));
            }
            PlayOutcome::Retry => continue,
        }
    }
}

pub(crate) enum PlayOutcome {
    Finished(ScoreStats),
    Quit,
    Retry,
}

fn play_once(
    beatmap: &Beatmap,
    audio_path: &Path,
    map_dir: Option<&Path>,
    title: &str,
    opts: &PlayOptions,
    scroll_speed: &mut f32,
) -> anyhow::Result<PlayOutcome> {
    if beatmap.is_standard() {
        return crate::ui::standard_play::play_once_standard(
            beatmap, audio_path, map_dir, title, opts,
        );
    }
    let lead_in = beatmap.effective_lead_in_ms().max(2000);
    let audio = AudioPlayer::open(audio_path, lead_in)?;
    audio.set_volume(opts.music_volume);
    let clock_lead = lead_in + audio.output_latency_ms;
    let mut clock = Clock::new(opts.offset_ms, clock_lead);
    let mut state = GameState::new(beatmap);
    let cfg = Config {
        keys_4k: opts.keys_4k,
        ..Config::default()
    };
    let keys = default_keys_for_config(beatmap.key_count, &cfg);
    let key_labels = key_chars(&keys);

    let hitsound = HitSound::open(map_dir, opts.effect_volume);

    let scroll_map = beatmap.scroll_map();

    let note_inputs: Vec<(i32, Option<i32>, u8)> = beatmap
        .notes
        .iter()
        .map(|n| (n.time_ms, n.end_ms, n.column))
        .collect();
    let full_diff = quaver_difficulty(&note_inputs, beatmap.key_count, 1.0);

    let live = Arc::new(Mutex::new(RatingEstimate {
        quaver_diff: full_diff,
        quaver_acc: 0.0,
        quaver_rating: 0.0,
        osu_star: full_diff / 4.4,
        osu_pp: 0.0,
    }));
    let mut last_live = Instant::now() - LIVE_INTERVAL;
    let live_busy = Arc::new(Mutex::new(false));

    // Background image
    let mut bg_place = String::new();
    let mut bg_w = 0u32;
    let mut bg_h = 0u32;
    if let Some(dir) = map_dir {
        if let Some(name) = &beatmap.background_filename {
            let path = dir.join(name);
            if let Some((tx, w, h)) = kitty_image::transmit_background(&path, BG_DIM_CONST) {
                let mut out = stdout();
                out.write_all(tx.as_bytes())?;
                out.flush()?;
                bg_w = w;
                bg_h = h;
            }
        }
    }
    const BG_DIM_CONST: f64 = play_scene::BG_DIM;

    // Round skins: AA filled notes + hollow receptor rings (Kitty PNG).
    if matches!(
        opts.note_shape,
        NoteShape::Round | NoteShape::RoundKitty
    ) {
        let kc = beatmap.key_count;
        let tx = kitty_image::transmit_lane_circles(kc, |c| {
            play_scene::lane_color(c as usize, kc as usize)
        });
        let mut out = stdout();
        out.write_all(tx.as_bytes())?;
        out.write_all(kitty_image::transmit_receptor_ring().as_bytes())?;
        out.flush()?;
    }

    let (cols, rows) = size()?;
    let mut canvas = PixelCanvas::new(cols as i32, rows as i32);
    let mut flashes = FlashBoard::new(beatmap.key_count as usize);

    let mut paused = false;
    let mut pause_sel = 0usize;
    clock.start();
    // Start audio immediately (with lead-in silence in the stream).
    audio.play();

    let frame_period = Duration::from_micros(2000); // ~500fps target
    let mut last_size = (cols, rows);

    loop {
        let frame_start = Instant::now();
        let (c, r) = size()?;
        if (c, r) != last_size {
            canvas.resize(c as i32, r as i32);
            canvas.force_redraw();
            last_size = (c, r);
        }

        let time_ms = clock.time_ms() as f64;
        let chart_time = time_ms - f64::from(opts.offset_ms);
        let t_i = time_ms.round() as i32;

        if !paused {
            if opts.autoplay {
                let auto_evs = state.autoplay_at(t_i);
                for ev in &auto_evs {
                    if ev.is_hit {
                        flashes.trigger_judgment(ev.column as usize, ev.judgment, frame_start);
                    }
                    if let Some(note) = &ev.sample_note {
                        hitsound.play_note(
                            &audio,
                            note,
                            beatmap.sample_control_at(note.time_ms),
                        );
                    }
                }
            }
            let events = state.update(t_i);
            for ev in &events {
                if ev.is_hit {
                    flashes.trigger_judgment(ev.column as usize, ev.judgment, frame_start);
                }
            }
        }

        // Live rating every 250ms
        if !paused && last_live.elapsed() >= LIVE_INTERVAL {
            let busy = live_busy.clone();
            let can = {
                let mut b = busy.lock().unwrap();
                if *b {
                    false
                } else {
                    *b = true;
                    true
                }
            };
            if can {
                last_live = Instant::now();
                let live_out = live.clone();
                let counts = state.stats.counts();
                let key_count = beatmap.key_count;
                let t = time_ms;
                let notes = note_inputs.clone();
                std::thread::spawn(move || {
                    let prefix: Vec<_> = notes
                        .into_iter()
                        .filter(|(start, _, _)| f64::from(*start) <= t)
                        .collect();
                    let diff = quaver_difficulty(&prefix, key_count, 1.0);
                    let est = estimate_from_counts(
                        diff, counts[0], counts[1], counts[2], counts[3], counts[4],
                    );
                    if let Ok(mut g) = live_out.lock() {
                        *g = est;
                    }
                    *busy.lock().unwrap() = false;
                });
            }
        }

        let mut pause_action = PauseAction::None;
        let mut retry = false;
        let mut quit = false;

        while event::poll(Duration::from_millis(0))? {
            let Event::Key(key) = event::read()? else {
                continue;
            };

            // Scroll speed (playing or paused)
            if key.kind == KeyEventKind::Press {
                match key.code {
                    KeyCode::Char('3') | KeyCode::F(3) => {
                        *scroll_speed = (*scroll_speed - 0.1).clamp(0.5, 4.0);
                    }
                    KeyCode::Char('4') | KeyCode::F(4) => {
                        *scroll_speed = (*scroll_speed + 0.1).clamp(0.5, 4.0);
                    }
                    KeyCode::Char('`') | KeyCode::Char('~') => {
                        retry = true;
                    }
                    _ => {}
                }
            }

            if paused {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                match key.code {
                    KeyCode::Esc => pause_action = PauseAction::Resume,
                    KeyCode::Up | KeyCode::Char('k') => {
                        pause_sel = (pause_sel + 2) % 3;
                    }
                    KeyCode::Down | KeyCode::Char('j') => {
                        pause_sel = (pause_sel + 1) % 3;
                    }
                    KeyCode::Enter | KeyCode::Char(' ') => {
                        pause_action = match pause_sel {
                            0 => PauseAction::Resume,
                            1 => PauseAction::Retry,
                            _ => PauseAction::Quit,
                        };
                    }
                    _ => {}
                }
                continue;
            }

            if key.code == KeyCode::Esc && key.kind == KeyEventKind::Press {
                paused = true;
                pause_sel = 0;
                clock.pause();
                audio.pause();
                continue;
            }

            // Skip intro (Space takes priority over lane hit while eligible).
            if key.code == KeyCode::Char(' ') && key.kind == KeyEventKind::Press {
                let fn_ms = state.first_note_ms;
                if fn_ms as f64 > MIN_INTRO_MS && chart_time < f64::from(fn_ms) - SKIP_LEAD_MS {
                    let target = f64::from(fn_ms) - SKIP_LEAD_MS;
                    clock.seek(target as i32);
                    let _ = audio.seek_chart_ms(target as i32, audio.output_latency_ms);
                    continue;
                }
            }

            // Lane keys ignored during autoplay (pause / skip / speed still work).
            if !opts.autoplay {
                if let Some(col) = column_for_key(&keys, key.code) {
                    let t = clock.time_ms();
                    match key.kind {
                        KeyEventKind::Press => {
                            let was_up = !state
                                .keys_down
                                .get(col as usize)
                                .copied()
                                .unwrap_or(true);
                            match state.key_down(col, t) {
                                Some(ev) if ev.is_hit => {
                                    flashes.trigger_judgment(
                                        col as usize,
                                        ev.judgment,
                                        Instant::now(),
                                    );
                                    if let Some(note) = &ev.sample_note {
                                        hitsound.play_note(
                                            &audio,
                                            note,
                                            beatmap.sample_control_at(note.time_ms),
                                        );
                                    } else {
                                        hitsound.play(&audio);
                                    }
                                }
                                None if was_up => {
                                    flashes.trigger_empty(col as usize, Instant::now());
                                }
                                _ => {}
                            }
                        }
                        KeyEventKind::Release => {
                            if let Some(ev) = state.key_up(col, t) {
                                if ev.is_hit {
                                    flashes.trigger_judgment(
                                        col as usize,
                                        ev.judgment,
                                        Instant::now(),
                                    );
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        match pause_action {
            PauseAction::Resume => {
                paused = false;
                clock.resume();
                audio.resume();
            }
            PauseAction::Retry => retry = true,
            PauseAction::Quit => quit = true,
            PauseAction::None => {}
        }

        if retry {
            audio.stop();
            let mut out = stdout();
            let _ = out.write_all(kitty_image::delete_all().as_bytes());
            let _ = out.flush();
            return Ok(PlayOutcome::Retry);
        }
        if quit {
            audio.stop();
            let mut out = stdout();
            let _ = out.write_all(kitty_image::delete_all().as_bytes());
            let _ = out.flush();
            return Ok(PlayOutcome::Quit);
        }

        if state.finished {
            break;
        }
        if time_ms >= 0.0 && audio.is_empty() && state.remaining_notes() == 0 {
            break;
        }

        flashes.tick(frame_start);

        // Draw
        canvas.clear();
        let approach = BASE_APPROACH_MS / f64::from(*scroll_speed);
        let show_skip = {
            let fn_ms = state.first_note_ms;
            fn_ms as f64 > MIN_INTRO_MS && chart_time < f64::from(fn_ms) - SKIP_LEAD_MS
        };
        let live_est = live.lock().unwrap().clone();
        let kitty_notes = draw_play(
            &mut canvas,
            &DrawPlayArgs {
                state: &state,
                time_ms,
                approach_ms: approach,
                scroll_speed: *scroll_speed,
                note_shape: opts.note_shape,
                note_scale: opts.note_scale,
                keys: &key_labels,
                flashes: &flashes,
                frame_now: frame_start,
                live: live_est,
                paused,
                pause_sel,
                show_skip,
                autoplay: opts.autoplay,
                scroll: &scroll_map,
            },
        );

        // Refresh BG placement for current layout
        let layout = play_scene::PlayLayout::compute_shaped(
            canvas.cols(),
            canvas.rows(),
            beatmap.key_count as usize,
            opts.note_shape,
        );
        if bg_w > 0 {
            bg_place = kitty_image::place_background_sides(
                canvas.cols(),
                canvas.rows(),
                layout.origin_col,
                layout.play_cells,
                bg_w,
                bg_h,
            );
        }

        let mut extra = String::new();
        let kitty_play = matches!(
            opts.note_shape,
            NoteShape::Round | NoteShape::RoundKitty
        );
        if kitty_play {
            extra.push_str(kitty_image::clear_placements());
            if bg_w > 0 {
                extra.push_str(&bg_place);
            }
            extra.push_str(&kitty_notes);
        } else if bg_w > 0 {
            extra.push_str(&bg_place);
        }
        flush_canvas(&mut canvas, &extra)?;

        let elapsed = frame_start.elapsed();
        if elapsed < frame_period {
            std::thread::sleep(frame_period - elapsed);
        }
    }

    audio.stop();
    let stats = state.stats.clone();

    // Result screen on same canvas
    let final_rating = estimate_from_counts(
        full_diff,
        stats.perfect,
        stats.great,
        stats.good,
        stats.bad,
        stats.miss,
    );
    loop {
        let (c, r) = size()?;
        if canvas.cols() != c as i32 || canvas.rows() != r as i32 {
            canvas.resize(c as i32, r as i32);
        }
        canvas.clear();
        canvas.force_redraw();
        draw_result(
            &mut canvas,
            &ResultData {
                title,
                stats: &stats,
                rating: final_rating,
                offset_ms: opts.offset_ms,
                footer: if opts.autoplay {
                    Some("autoplay — score not saved")
                } else {
                    None
                },
                footer_highlight: opts.autoplay,
            },
        );
        {
            let mut out = stdout();
            let _ = out.write_all(kitty_image::delete_all().as_bytes());
            let _ = out.flush();
        }
        flush_canvas(&mut canvas, "")?;

        if event::poll(Duration::from_millis(50))? {
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind == KeyEventKind::Press
                && matches!(key.code, KeyCode::Enter | KeyCode::Esc)
            {
                break;
            }
        }
    }

    Ok(PlayOutcome::Finished(stats))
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
    let autoplay = opts.autoplay;
    let (stats, completed, _title) = run_play(terminal, &beatmap, audio_path, theme, opts)?;
    if completed && !autoplay {
        scores.record_completion(&map_key_for(osu_path), &stats);
    }
    Ok(stats)
}
