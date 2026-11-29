//! Settings overlay — left category rail + controls.

use crossterm::event::KeyCode;

use crate::config::Config;
use crate::render::PixelCanvas;

use super::input::ShellEvent;
use super::palette;
use super::widgets::{
    draw_button, draw_label, draw_panel, draw_slider_track, draw_toggle, slider_value_at, truncate,
    HitId, HitMap, Rect,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    General = 0,
    Input = 1,
    Gameplay = 2,
    Audio = 3,
}

pub struct SettingsScene {
    category: Category,
    /// Waiting for a new key for this 4K column.
    rebind: Option<usize>,
    drag: Option<HitId>,
}

impl Default for SettingsScene {
    fn default() -> Self {
        Self {
            category: Category::General,
            rebind: None,
            drag: None,
        }
    }
}

impl SettingsScene {
    pub fn draw(&mut self, canvas: &mut PixelCanvas, hits: &mut HitMap, config: &Config) {
        hits.clear();
        let cols = canvas.cols();
        let rows = canvas.rows();

        // Full-screen dim scrim — wipes underlying menu/select text.
        canvas.fill_cells(0, 0, cols - 1, rows - 1, SCRIM);
        hits.push(HitId::SettingsBackdrop, Rect::new(0, 0, cols, rows));

        let panel_w = (cols * 3 / 5).clamp(42, cols - 2);
        let panel = Rect::new(1, 1, panel_w, rows - 2);
        draw_panel(canvas, panel, 1, palette::BG_OVERLAY);
        hits.push(HitId::SettingsPanel, panel);

        let rail_w = 14;
        let rail = Rect::new(panel.x, panel.y, rail_w, panel.h);
        draw_panel(canvas, rail, 0, palette::BG_SIDEBAR);

        let cats = [
            (Category::General, "General", HitId::SettingsCat(0)),
            (Category::Input, "Input", HitId::SettingsCat(1)),
            (Category::Gameplay, "Gameplay", HitId::SettingsCat(2)),
            (Category::Audio, "Audio", HitId::SettingsCat(3)),
        ];
        for (i, (cat, label, id)) in cats.iter().enumerate() {
            let y = rail.y + 3 + i as i32 * 4;
            let r = Rect::new(rail.x + 1, y, rail_w - 2, 3);
            let selected = self.category == *cat;
            draw_button(
                canvas,
                hits,
                *id,
                r,
                label,
                if selected {
                    palette::PURPLE
                } else {
                    palette::BG_CARD
                },
                palette::TEXT,
                selected,
            );
        }

        let content = Rect::new(
            panel.x + rail_w + 2,
            panel.y + 1,
            panel.w - rail_w - 3,
            panel.h - 2,
        );
        // Wipe content area text before drawing this category only.
        canvas.clear_text_cells(content.x, content.y, content.x1(), content.y1());
        draw_panel(canvas, content, 0, palette::BG_OVERLAY);

        draw_label(canvas, content.x, content.y, "Settings", palette::TEXT);
        draw_label(
            canvas,
            content.x,
            content.y + 1,
            "change mania-cli options",
            palette::TEXT_DIM,
        );

        draw_button(
            canvas,
            hits,
            HitId::SettingsClose,
            Rect::new(panel.x1() - 10, panel.y + 1, 9, 2),
            "Close",
            palette::PINK,
            palette::TEXT,
            false,
        );

        // Start controls below header with breathing room.
        let mut y = content.y + 4;
        let slider_w = content.w.min(40).max(16);

        match self.category {
            Category::General => {
                draw_label(canvas, content.x, y, "include lazer scan", palette::TEXT);
                draw_toggle(
                    canvas,
                    hits,
                    HitId::SettingsToggleLazer,
                    Rect::new(content.x + content.w.saturating_sub(10), y, 8, 1),
                    config.include_lazer,
                );
                y += 3;
                draw_label(canvas, content.x, y, "lazer_dir", palette::TEXT_DIM);
                y += 2;
                draw_label(
                    canvas,
                    content.x,
                    y,
                    &truncate(&config.lazer_dir.display().to_string(), content.w as usize),
                    palette::TEXT_DIM,
                );
            }
            Category::Input => {
                draw_label(
                    canvas,
                    content.x,
                    y,
                    &format!("offset_ms  {}", config.offset_ms),
                    palette::TEXT,
                );
                y += 2;
                let t = ((config.offset_ms + 200) as f32 / 400.0).clamp(0.0, 1.0);
                draw_slider_track(
                    canvas,
                    hits,
                    HitId::SettingsOffset,
                    Rect::new(content.x, y, slider_w, 1),
                    t,
                    palette::ACCENT,
                );
                y += 4;
                draw_label(canvas, content.x, y, "4K keys", palette::TEXT);
                y += 2;
                for i in 0..4 {
                    let label = if self.rebind == Some(i) {
                        "?".to_string()
                    } else {
                        config.keys_4k[i].to_string()
                    };
                    draw_button(
                        canvas,
                        hits,
                        HitId::SettingsKey(i as u8),
                        Rect::new(content.x + i as i32 * 7, y, 6, 3),
                        &label,
                        palette::BG_CARD,
                        palette::TEXT,
                        self.rebind == Some(i),
                    );
                }
                y += 4;
                if self.rebind.is_some() {
                    draw_label(canvas, content.x, y, "press new key…", palette::GOLD);
                }
            }
            Category::Gameplay => {
                draw_label(
                    canvas,
                    content.x,
                    y,
                    &format!("scroll_speed  {:.1}", config.scroll_speed),
                    palette::TEXT,
                );
                y += 2;
                let t = ((config.scroll_speed - 0.5) / 3.5).clamp(0.0, 1.0);
                draw_slider_track(
                    canvas,
                    hits,
                    HitId::SettingsScroll,
                    Rect::new(content.x, y, slider_w, 1),
                    t,
                    palette::GREEN,
                );
                y += 4;
                draw_label(
                    canvas,
                    content.x,
                    y,
                    &format!("note_scale  {:.1}", config.note_scale),
                    palette::TEXT,
                );
                y += 2;
                let t = ((config.note_scale - 0.5) / 2.5).clamp(0.0, 1.0);
                draw_slider_track(
                    canvas,
                    hits,
                    HitId::SettingsNoteScale,
                    Rect::new(content.x, y, slider_w, 1),
                    t,
                    palette::BLUE,
                );
                y += 4;
                draw_label(canvas, content.x, y, "note_shape", palette::TEXT);
                y += 2;
                draw_button(
                    canvas,
                    hits,
                    HitId::SettingsNoteShape,
                    Rect::new(content.x, y, 16, 3),
                    config.note_shape.label(),
                    palette::ORANGE,
                    palette::TEXT,
                    false,
                );
            }
            Category::Audio => {
                draw_label(
                    canvas,
                    content.x,
                    y,
                    &format!("effect_volume  {:.2}", config.effect_volume),
                    palette::TEXT,
                );
                y += 2;
                draw_slider_track(
                    canvas,
                    hits,
                    HitId::SettingsEffectVol,
                    Rect::new(content.x, y, slider_w, 1),
                    config.effect_volume,
                    palette::PINK,
                );
                y += 4;
                draw_label(
                    canvas,
                    content.x,
                    y,
                    &format!("music_volume  {:.2}", config.music_volume),
                    palette::TEXT,
                );
                y += 2;
                draw_slider_track(
                    canvas,
                    hits,
                    HitId::SettingsMusicVol,
                    Rect::new(content.x, y, slider_w, 1),
                    config.music_volume,
                    palette::PURPLE,
                );
            }
        }

        draw_label(
            canvas,
            content.x,
            panel.y1() - 1,
            "Esc save & close · click outside",
            palette::TEXT_DIM,
        );
    }

    /// Returns true when overlay should close (after save by caller).
    pub fn handle(&mut self, ev: &ShellEvent, hits: &HitMap, config: &mut Config) -> bool {
        match ev {
            ShellEvent::Key(k) => {
                if let Some(i) = self.rebind {
                    if let KeyCode::Char(ch) = k.code {
                        config.keys_4k[i] = ch.to_ascii_lowercase();
                        self.rebind = None;
                        return false;
                    }
                    if k.code == KeyCode::Esc {
                        self.rebind = None;
                        return false;
                    }
                }
                if k.code == KeyCode::Esc {
                    return true;
                }
                false
            }
            ShellEvent::Click { col, row } => {
                let cx = *col as i32;
                let cy = *row as i32;
                match hits.hit(cx, cy) {
                    Some(HitId::SettingsClose) | Some(HitId::SettingsBackdrop) => true,
                    Some(HitId::SettingsPanel) => false,
                    Some(HitId::SettingsCat(0)) => {
                        self.category = Category::General;
                        false
                    }
                    Some(HitId::SettingsCat(1)) => {
                        self.category = Category::Input;
                        false
                    }
                    Some(HitId::SettingsCat(2)) => {
                        self.category = Category::Gameplay;
                        false
                    }
                    Some(HitId::SettingsCat(3)) => {
                        self.category = Category::Audio;
                        false
                    }
                    Some(HitId::SettingsToggleLazer) => {
                        config.include_lazer = !config.include_lazer;
                        false
                    }
                    Some(HitId::SettingsNoteShape) => {
                        config.note_shape = config.note_shape.next();
                        false
                    }
                    Some(HitId::SettingsKey(i)) => {
                        self.rebind = Some(i as usize);
                        false
                    }
                    Some(id @ HitId::SettingsOffset)
                    | Some(id @ HitId::SettingsScroll)
                    | Some(id @ HitId::SettingsNoteScale)
                    | Some(id @ HitId::SettingsEffectVol)
                    | Some(id @ HitId::SettingsMusicVol) => {
                        self.drag = Some(id);
                        self.apply_slider(id, cx, hits, config);
                        false
                    }
                    _ => false,
                }
            }
            ShellEvent::Drag { col, row: _ } => {
                if let Some(id) = self.drag {
                    self.apply_slider(id, *col as i32, hits, config);
                }
                false
            }
            ShellEvent::Release { .. } => {
                self.drag = None;
                false
            }
            _ => false,
        }
    }

    fn apply_slider(&self, id: HitId, cx: i32, hits: &HitMap, config: &mut Config) {
        let Some(rect) = hits.rect_of(id) else {
            return;
        };
        let t = slider_value_at(rect, cx);
        match id {
            HitId::SettingsOffset => {
                config.offset_ms = (-200.0 + t * 400.0).round() as i32;
            }
            HitId::SettingsScroll => {
                config.scroll_speed = 0.5 + t * 3.5;
            }
            HitId::SettingsNoteScale => {
                config.note_scale = 0.5 + t * 2.5;
            }
            HitId::SettingsEffectVol => {
                config.effect_volume = t;
            }
            HitId::SettingsMusicVol => {
                config.music_volume = t;
            }
            _ => {}
        }
        config.clamp_play_visuals();
    }
}

const SCRIM: crate::render::Rgb = crate::render::Rgb::new(22, 20, 30);
