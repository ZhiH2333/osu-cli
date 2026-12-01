//! Settings overlay — left category rail + keyboard-focusable controls.

use crossterm::event::KeyCode;

use crate::config::Config;
use crate::render::PixelCanvas;

use super::input::ShellEvent;
use super::palette;
use super::widgets::{
    draw_label, draw_list_row, draw_panel, draw_slider_track, draw_toggle, slider_value_at,
    truncate, HitId, HitMap, Rect,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Category {
    General = 0,
    Input = 1,
    Gameplay = 2,
    Audio = 3,
}

impl Category {
    fn from_u8(n: u8) -> Self {
        match n {
            1 => Category::Input,
            2 => Category::Gameplay,
            3 => Category::Audio,
            _ => Category::General,
        }
    }

    fn next(self) -> Self {
        Self::from_u8((self as u8 + 1) % 4)
    }

    fn prev(self) -> Self {
        Self::from_u8((self as u8 + 3) % 4)
    }

    fn control_count(self) -> usize {
        match self {
            Category::General => 1,
            Category::Input => 5,
            Category::Gameplay => 3,
            Category::Audio => 2,
        }
    }
}

pub struct SettingsScene {
    category: Category,
    /// Index into the current category's controls.
    focus_idx: usize,
    /// Waiting for a new key for this 4K column.
    rebind: Option<usize>,
    drag: Option<HitId>,
}

impl Default for SettingsScene {
    fn default() -> Self {
        Self {
            category: Category::General,
            focus_idx: 0,
            rebind: None,
            drag: None,
        }
    }
}

impl SettingsScene {
    fn set_category(&mut self, cat: Category) {
        self.category = cat;
        self.focus_idx = 0;
        self.rebind = None;
    }

    fn clamp_focus(&mut self) {
        let n = self.category.control_count();
        if n == 0 {
            self.focus_idx = 0;
        } else if self.focus_idx >= n {
            self.focus_idx = n - 1;
        }
    }

    pub fn draw(&mut self, canvas: &mut PixelCanvas, hits: &mut HitMap, config: &Config) {
        hits.clear();
        let cols = canvas.cols();
        let rows = canvas.rows();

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
            let y = rail.y + 2 + i as i32 * 2;
            let r = Rect::new(rail.x + 1, y, rail_w - 2, 1);
            let selected = self.category == *cat;
            draw_list_row(canvas, hits, *id, r, label, selected);
        }

        let content = Rect::new(
            panel.x + rail_w + 2,
            panel.y + 1,
            panel.w - rail_w - 3,
            panel.h - 2,
        );
        canvas.clear_text_cells(content.x, content.y, content.x1(), content.y1());
        draw_panel(canvas, content, 0, palette::BG_OVERLAY);

        draw_label(canvas, content.x, content.y, "Settings", palette::TEXT);
        draw_label(
            canvas,
            panel.x1() - 5,
            panel.y + 1,
            "[Esc]",
            palette::TEXT_DIM,
        );
        hits.push(
            HitId::SettingsClose,
            Rect::new(panel.x1() - 6, panel.y + 1, 5, 1),
        );

        let mut y = content.y + 3;
        let slider_w = content.w.min(40).max(16);
        self.clamp_focus();

        match self.category {
            Category::General => {
                let focused = self.focus_idx == 0;
                if focused {
                    draw_label(canvas, content.x, y, ">", palette::ACCENT);
                }
                draw_label(
                    canvas,
                    content.x + 2,
                    y,
                    "include lazer scan",
                    if focused {
                        palette::TEXT
                    } else {
                        palette::TEXT_DIM
                    },
                );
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
                let focused = self.focus_idx == 0;
                if focused {
                    draw_label(canvas, content.x, y, ">", palette::ACCENT);
                }
                draw_label(
                    canvas,
                    content.x + 2,
                    y,
                    &format!("offset_ms  {}", config.offset_ms),
                    if focused {
                        palette::TEXT
                    } else {
                        palette::TEXT_DIM
                    },
                );
                y += 2;
                let t = ((config.offset_ms + 200) as f32 / 400.0).clamp(0.0, 1.0);
                draw_slider_track(
                    canvas,
                    hits,
                    HitId::SettingsOffset,
                    Rect::new(content.x + 2, y, slider_w, 1),
                    t,
                    palette::ACCENT,
                );
                y += 3;
                draw_label(canvas, content.x, y, "4K keys", palette::TEXT_DIM);
                y += 2;
                for i in 0..4 {
                    let focused = self.focus_idx == 1 + i;
                    let label = if self.rebind == Some(i) {
                        "?".to_string()
                    } else {
                        config.keys_4k[i].to_string()
                    };
                    let prefix = if focused { ">" } else { " " };
                    draw_label(
                        canvas,
                        content.x + i as i32 * 7,
                        y,
                        &format!("{prefix}{label}"),
                        if focused || self.rebind == Some(i) {
                            palette::TEXT
                        } else {
                            palette::TEXT_DIM
                        },
                    );
                    hits.push(
                        HitId::SettingsKey(i as u8),
                        Rect::new(content.x + i as i32 * 7, y, 6, 1),
                    );
                }
                y += 3;
                if self.rebind.is_some() {
                    draw_label(canvas, content.x, y, "press new key…", palette::ACCENT);
                }
            }
            Category::Gameplay => {
                let labels = [
                    (
                        0usize,
                        format!("scroll_speed  {:.1}", config.scroll_speed),
                        HitId::SettingsScroll,
                        ((config.scroll_speed - 0.5) / 3.5).clamp(0.0, 1.0),
                    ),
                    (
                        1,
                        format!("note_scale  {:.1}", config.note_scale),
                        HitId::SettingsNoteScale,
                        ((config.note_scale - 0.5) / 2.5).clamp(0.0, 1.0),
                    ),
                ];
                for (idx, label, id, t) in &labels {
                    let focused = self.focus_idx == *idx;
                    if focused {
                        draw_label(canvas, content.x, y, ">", palette::ACCENT);
                    }
                    draw_label(
                        canvas,
                        content.x + 2,
                        y,
                        label,
                        if focused {
                            palette::TEXT
                        } else {
                            palette::TEXT_DIM
                        },
                    );
                    y += 2;
                    draw_slider_track(
                        canvas,
                        hits,
                        *id,
                        Rect::new(content.x + 2, y, slider_w, 1),
                        *t,
                        palette::ACCENT,
                    );
                    y += 3;
                }
                let focused = self.focus_idx == 2;
                if focused {
                    draw_label(canvas, content.x, y, ">", palette::ACCENT);
                }
                draw_label(
                    canvas,
                    content.x + 2,
                    y,
                    "note_shape",
                    if focused {
                        palette::TEXT
                    } else {
                        palette::TEXT_DIM
                    },
                );
                y += 2;
                draw_label(
                    canvas,
                    content.x + 2,
                    y,
                    config.note_shape.label(),
                    if focused {
                        palette::ACCENT
                    } else {
                        palette::TEXT_DIM
                    },
                );
                hits.push(
                    HitId::SettingsNoteShape,
                    Rect::new(content.x + 2, y, 16, 1),
                );
            }
            Category::Audio => {
                let items = [
                    (
                        0usize,
                        format!("effect_volume  {:.2}", config.effect_volume),
                        HitId::SettingsEffectVol,
                        config.effect_volume,
                    ),
                    (
                        1,
                        format!("music_volume  {:.2}", config.music_volume),
                        HitId::SettingsMusicVol,
                        config.music_volume,
                    ),
                ];
                for (idx, label, id, t) in &items {
                    let focused = self.focus_idx == *idx;
                    if focused {
                        draw_label(canvas, content.x, y, ">", palette::ACCENT);
                    }
                    draw_label(
                        canvas,
                        content.x + 2,
                        y,
                        label,
                        if focused {
                            palette::TEXT
                        } else {
                            palette::TEXT_DIM
                        },
                    );
                    y += 2;
                    draw_slider_track(
                        canvas,
                        hits,
                        *id,
                        Rect::new(content.x + 2, y, slider_w, 1),
                        *t,
                        palette::ACCENT,
                    );
                    y += 3;
                }
            }
        }

        draw_label(
            canvas,
            content.x,
            panel.y1() - 1,
            "↑↓ focus · ←→/[ ] adjust · Space activate · 1-4 category · Esc close",
            palette::TEXT_DIM,
        );
    }

    /// Returns true when overlay should close (after save by caller).
    pub fn handle(&mut self, ev: &ShellEvent, hits: &HitMap, config: &mut Config) -> bool {
        match ev {
            ShellEvent::Key(k) => self.handle_key(k, config),
            ShellEvent::Click { col, row } => {
                let cx = *col as i32;
                let cy = *row as i32;
                match hits.hit(cx, cy) {
                    Some(HitId::SettingsClose) | Some(HitId::SettingsBackdrop) => true,
                    Some(HitId::SettingsPanel) => false,
                    Some(HitId::SettingsCat(0)) => {
                        self.set_category(Category::General);
                        false
                    }
                    Some(HitId::SettingsCat(1)) => {
                        self.set_category(Category::Input);
                        false
                    }
                    Some(HitId::SettingsCat(2)) => {
                        self.set_category(Category::Gameplay);
                        false
                    }
                    Some(HitId::SettingsCat(3)) => {
                        self.set_category(Category::Audio);
                        false
                    }
                    Some(HitId::SettingsToggleLazer) => {
                        self.focus_idx = 0;
                        config.include_lazer = !config.include_lazer;
                        false
                    }
                    Some(HitId::SettingsNoteShape) => {
                        self.focus_idx = 2;
                        config.note_shape = config.note_shape.next();
                        false
                    }
                    Some(HitId::SettingsKey(i)) => {
                        self.focus_idx = 1 + i as usize;
                        self.rebind = Some(i as usize);
                        false
                    }
                    Some(id @ HitId::SettingsOffset)
                    | Some(id @ HitId::SettingsScroll)
                    | Some(id @ HitId::SettingsNoteScale)
                    | Some(id @ HitId::SettingsEffectVol)
                    | Some(id @ HitId::SettingsMusicVol) => {
                        self.focus_idx = match id {
                            HitId::SettingsOffset => 0,
                            HitId::SettingsScroll => 0,
                            HitId::SettingsNoteScale => 1,
                            HitId::SettingsEffectVol => 0,
                            HitId::SettingsMusicVol => 1,
                            _ => self.focus_idx,
                        };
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

    fn handle_key(&mut self, k: &crossterm::event::KeyEvent, config: &mut Config) -> bool {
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
            return false;
        }

        match k.code {
            KeyCode::Esc => true,
            KeyCode::Char('1') => {
                self.set_category(Category::General);
                false
            }
            KeyCode::Char('2') => {
                self.set_category(Category::Input);
                false
            }
            KeyCode::Char('3') => {
                self.set_category(Category::Gameplay);
                false
            }
            KeyCode::Char('4') => {
                self.set_category(Category::Audio);
                false
            }
            KeyCode::Up => {
                self.focus_idx = self.focus_idx.saturating_sub(1);
                false
            }
            KeyCode::Down => {
                let max = self.category.control_count().saturating_sub(1);
                if self.focus_idx < max {
                    self.focus_idx += 1;
                }
                false
            }
            KeyCode::Left | KeyCode::Char('[') => {
                if self.focused_is_slider() {
                    self.nudge_slider(config, -1);
                } else {
                    self.set_category(self.category.prev());
                }
                false
            }
            KeyCode::Right | KeyCode::Char(']') => {
                if self.focused_is_slider() {
                    self.nudge_slider(config, 1);
                } else {
                    self.set_category(self.category.next());
                }
                false
            }
            KeyCode::Enter | KeyCode::Char(' ') => {
                self.activate(config);
                false
            }
            _ => false,
        }
    }

    fn focused_is_slider(&self) -> bool {
        match self.category {
            Category::General => false,
            Category::Input => self.focus_idx == 0,
            Category::Gameplay => self.focus_idx <= 1,
            Category::Audio => true,
        }
    }

    fn nudge_slider(&self, config: &mut Config, dir: i32) {
        let step = dir as f32;
        match (self.category, self.focus_idx) {
            (Category::Input, 0) => {
                config.offset_ms = (config.offset_ms + dir * 5).clamp(-200, 200);
            }
            (Category::Gameplay, 0) => {
                config.scroll_speed = (config.scroll_speed + step * 0.1).clamp(0.5, 4.0);
            }
            (Category::Gameplay, 1) => {
                config.note_scale = (config.note_scale + step * 0.1).clamp(0.5, 3.0);
            }
            (Category::Audio, 0) => {
                config.effect_volume = (config.effect_volume + step * 0.05).clamp(0.0, 1.0);
            }
            (Category::Audio, 1) => {
                config.music_volume = (config.music_volume + step * 0.05).clamp(0.0, 1.0);
            }
            _ => {}
        }
        config.clamp_play_visuals();
    }

    fn activate(&mut self, config: &mut Config) {
        match self.category {
            Category::General if self.focus_idx == 0 => {
                config.include_lazer = !config.include_lazer;
            }
            Category::Input if self.focus_idx >= 1 && self.focus_idx <= 4 => {
                self.rebind = Some(self.focus_idx - 1);
            }
            Category::Gameplay if self.focus_idx == 2 => {
                config.note_shape = config.note_shape.next();
            }
            _ => {}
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
