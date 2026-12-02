//! Interactive osu!standard play session (circles + sliders).

use std::io::{stdout, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, MouseButton,
    MouseEventKind,
};
use crossterm::execute;
use crossterm::terminal::size;

use crate::audio::hitsound::HitSound;
use crate::audio::{AudioPlayer, Clock};
use crate::beatmap::Beatmap;
use crate::game::rating::RatingEstimate;
use crate::game::standard::{HitOutcome, Point, StandardGameState};
use crate::render::kitty_image;
use crate::render::PixelCanvas;
use crate::ui::play::{PlayOptions, PlayOutcome};
use crate::ui::play_scene::{draw_result, ResultData};
use crate::ui::standard_scene::{self, DrawStandardArgs, PlayfieldView};

const SKIP_LEAD_MS: f64 = 2000.0;
const MIN_INTRO_MS: f64 = 3000.0;

enum PauseAction {
    None,
    Resume,
    Retry,
    Quit,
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

fn is_click_key(code: KeyCode) -> bool {
    matches!(code, KeyCode::Char('z' | 'Z' | 'x' | 'X'))
}

pub fn play_once_standard(
    beatmap: &Beatmap,
    audio_path: &Path,
    map_dir: Option<&Path>,
    title: &str,
    opts: &PlayOptions,
) -> anyhow::Result<PlayOutcome> {
    let _ = execute!(stdout(), EnableMouseCapture);

    let lead_in = beatmap.effective_lead_in_ms().max(2000);
    let audio = AudioPlayer::open(audio_path, lead_in)?;
    audio.set_volume(opts.music_volume);
    let clock_lead = lead_in + audio.output_latency_ms;
    let mut clock = Clock::new(opts.offset_ms, clock_lead);
    let mut state = StandardGameState::new(beatmap);
    let hitsound = HitSound::open(map_dir, opts.effect_volume);

    let (cols, rows) = size()?;
    let mut canvas = PixelCanvas::new(cols as i32, rows as i32);
    let mut view = PlayfieldView::fit(cols as i32, rows as i32);
    let mut cursor = Point::new(256.0, 192.0);

    let mut paused = false;
    let mut pause_sel = 0usize;
    let mut key_held = false;
    let mut mouse_held = false;
    clock.start();
    audio.play();

    let frame_period = Duration::from_micros(4000);
    let mut last_size = (cols, rows);

    let cleanup_mouse = || {
        let _ = execute!(stdout(), DisableMouseCapture);
    };

    loop {
        let frame_start = Instant::now();
        let (c, r) = size()?;
        if (c, r) != last_size {
            canvas.resize(c as i32, r as i32);
            canvas.force_redraw();
            view = PlayfieldView::fit(c as i32, r as i32);
            last_size = (c, r);
        }

        let time_ms = clock.time_ms() as f64;
        let chart_time = time_ms - f64::from(opts.offset_ms);
        let t_i = time_ms.round() as i32;

        if !paused {
            if opts.autoplay {
                let (evs, hint) = state.autoplay_at(t_i);
                if let Some(p) = hint {
                    cursor = p;
                }
                for ev in evs {
                    if let Some(circle) = &ev.circle {
                        hitsound.play_circle(
                            &audio,
                            circle,
                            beatmap.sample_control_at(circle.time_ms),
                        );
                    } else if let Some(slider) = &ev.slider {
                        hitsound.play_slider(
                            &audio,
                            slider,
                            beatmap.sample_control_at(slider.time_ms),
                        );
                    }
                }
            } else {
                let held = key_held || mouse_held;
                state.hold_tick(cursor, t_i, held);
            }
            let _ = state.update(t_i);
        }

        let mut pause_action = PauseAction::None;
        let mut retry = false;
        let mut quit = false;
        let mut click = false;

        while event::poll(Duration::from_millis(0))? {
            match event::read()? {
                Event::Key(key) => {
                    if key.kind == KeyEventKind::Press {
                        match key.code {
                            KeyCode::Char('`') | KeyCode::Char('~') => retry = true,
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
                        key_held = false;
                        clock.pause();
                        audio.pause();
                        continue;
                    }

                    if key.code == KeyCode::Char(' ') && key.kind == KeyEventKind::Press {
                        let fn_ms = state.first_note_ms;
                        if fn_ms as f64 > MIN_INTRO_MS
                            && chart_time < f64::from(fn_ms) - SKIP_LEAD_MS
                        {
                            let target = f64::from(fn_ms) - SKIP_LEAD_MS;
                            clock.seek(target as i32);
                            let _ = audio.seek_chart_ms(target as i32, audio.output_latency_ms);
                            continue;
                        }
                    }

                    if !opts.autoplay && is_click_key(key.code) {
                        match key.kind {
                            KeyEventKind::Press => {
                                if !key_held {
                                    click = true;
                                }
                                key_held = true;
                            }
                            KeyEventKind::Release => {
                                key_held = false;
                            }
                            _ => {}
                        }
                    }
                }
                Event::Mouse(m) => {
                    cursor = view.screen_to_playfield(m.column, m.row);
                    if paused || opts.autoplay {
                        continue;
                    }
                    match m.kind {
                        MouseEventKind::Down(MouseButton::Left) => {
                            mouse_held = true;
                            click = true;
                        }
                        MouseEventKind::Up(MouseButton::Left) => {
                            mouse_held = false;
                        }
                        _ => {}
                    }
                }
                Event::Resize(_, _) => {
                    canvas.force_redraw();
                }
                _ => {}
            }
        }

        if click {
            let t = clock.time_ms();
            match state.hit(cursor, t) {
                HitOutcome::Hit(ev) if ev.is_hit => {
                    if let Some(circle) = &ev.circle {
                        hitsound.play_circle(
                            &audio,
                            circle,
                            beatmap.sample_control_at(circle.time_ms),
                        );
                    } else if let Some(slider) = &ev.slider {
                        hitsound.play_slider(
                            &audio,
                            slider,
                            beatmap.sample_control_at(slider.time_ms),
                        );
                    } else {
                        hitsound.play(&audio);
                    }
                }
                _ => {}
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
            cleanup_mouse();
            return Ok(PlayOutcome::Retry);
        }
        if quit {
            audio.stop();
            let mut out = stdout();
            let _ = out.write_all(kitty_image::delete_all().as_bytes());
            let _ = out.flush();
            cleanup_mouse();
            return Ok(PlayOutcome::Quit);
        }

        if state.finished {
            break;
        }
        if time_ms >= 0.0 && audio.is_empty() && state.remaining_objects() == 0 {
            break;
        }

        let show_skip = {
            let fn_ms = state.first_note_ms;
            fn_ms as f64 > MIN_INTRO_MS && chart_time < f64::from(fn_ms) - SKIP_LEAD_MS
        };
        let _ = standard_scene::draw_standard_play(
            &mut canvas,
            &DrawStandardArgs {
                state: &state,
                time_ms: t_i,
                cursor,
                autoplay: opts.autoplay,
                paused,
                pause_sel,
                show_skip,
                title,
            },
        );
        flush_canvas(&mut canvas, "")?;

        let elapsed = frame_start.elapsed();
        if elapsed < frame_period {
            std::thread::sleep(frame_period - elapsed);
        }
    }

    audio.stop();
    let stats = state.stats.clone();

    let final_rating = RatingEstimate {
        quaver_diff: 0.0,
        quaver_acc: 0.0,
        quaver_rating: 0.0,
        osu_star: 0.0,
        osu_pp: 0.0,
    };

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
                    Some("osu!standard (circles + sliders)")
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

    cleanup_mouse();
    Ok(PlayOutcome::Finished(stats))
}
