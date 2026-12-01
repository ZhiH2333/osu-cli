//! Lightweight hit-tested widgets for PixelCanvas shell.

use crate::render::{PixelCanvas, Rgb};

use super::palette;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HitId {
    MenuSoloMania,
    MenuSoloStd,
    MenuCopyLazer,
    MenuSettings,
    MenuExit,
    MenuExitCancel,
    MenuExitConfirm,
    CopyDismiss,
    SelectSort,
    SelectGroup,
    SelectSearch,
    SelectList,
    SelectRow(u32),
    SelectDiff(u32),
    SettingsBackdrop,
    SettingsPanel,
    SettingsCat(u8),
    SettingsToggleLazer,
    SettingsOffset,
    SettingsKey(u8),
    SettingsScroll,
    SettingsNoteScale,
    SettingsNoteShape,
    SettingsEffectVol,
    SettingsMusicVol,
    SettingsClose,
}

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub fn x1(self) -> i32 {
        self.x + self.w - 1
    }

    pub fn y1(self) -> i32 {
        self.y + self.h - 1
    }

    pub fn contains(self, cx: i32, cy: i32) -> bool {
        cx >= self.x && cx <= self.x1() && cy >= self.y && cy <= self.y1()
    }

    pub fn shrink(self, n: i32) -> Self {
        Self {
            x: self.x + n,
            y: self.y + n,
            w: (self.w - 2 * n).max(0),
            h: (self.h - 2 * n).max(0),
        }
    }
}

#[derive(Debug, Clone)]
pub struct HitRegion {
    pub id: HitId,
    pub rect: Rect,
}

#[derive(Default)]
pub struct HitMap {
    regions: Vec<HitRegion>,
}

impl HitMap {
    pub fn clear(&mut self) {
        self.regions.clear();
    }

    pub fn push(&mut self, id: HitId, rect: Rect) {
        if rect.w > 0 && rect.h > 0 {
            self.regions.push(HitRegion { id, rect });
        }
    }

    pub fn hit(&self, cx: i32, cy: i32) -> Option<HitId> {
        self.regions.iter().rev().find(|r| r.rect.contains(cx, cy)).map(|r| r.id)
    }

    pub fn rect_of(&self, id: HitId) -> Option<Rect> {
        self.regions.iter().find(|r| r.id == id).map(|r| r.rect)
    }
}

pub fn draw_panel(canvas: &mut PixelCanvas, rect: Rect, radius: i32, fill: Rgb) {
    canvas.fill_round_rect_cells(rect.x, rect.y, rect.x1(), rect.y1(), radius, fill);
}

pub fn draw_button(
    canvas: &mut PixelCanvas,
    hits: &mut HitMap,
    id: HitId,
    rect: Rect,
    label: &str,
    fill: Rgb,
    text: Rgb,
    selected: bool,
) {
    let fill = if selected {
        Rgb::new(
            fill.r.saturating_add(20),
            fill.g.saturating_add(20),
            fill.b.saturating_add(20),
        )
    } else {
        fill
    };
    draw_panel(canvas, rect, 1, fill);
    let max_chars = (rect.w - 2).max(1) as usize;
    let shown = truncate(label, max_chars);
    let lx = rect.x + (rect.w.saturating_sub(shown.chars().count() as i32) / 2).max(1);
    let ly = rect.y + (rect.h / 2).max(0);
    canvas.put_text(lx, ly, &shown, text);
    hits.push(id, rect);
}

/// Selectable list item: selected = `BG_CARD_SEL` + leading `>`.
/// `rect.h` may be >1 for a larger mouse hit target; label is vertically centered.
pub fn draw_list_row(
    canvas: &mut PixelCanvas,
    hits: &mut HitMap,
    id: HitId,
    rect: Rect,
    label: &str,
    selected: bool,
) {
    if selected {
        draw_panel(canvas, rect, 0, palette::BG_CARD_SEL);
    }
    let prefix = if selected { "> " } else { "  " };
    let max = (rect.w as usize).saturating_sub(prefix.len()).max(1);
    let shown = format!("{prefix}{}", truncate(label, max));
    let ly = rect.y + (rect.h / 2).max(0);
    canvas.put_text(
        rect.x,
        ly,
        &truncate(&shown, rect.w.max(1) as usize),
        if selected {
            palette::TEXT
        } else {
            palette::TEXT_DIM
        },
    );
    hits.push(id, rect);
}

pub fn draw_label(canvas: &mut PixelCanvas, x: i32, y: i32, text: &str, color: Rgb) {
    canvas.put_text(x, y, text, color);
}

pub fn truncate(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max {
        return s.to_string();
    }
    if max <= 1 {
        return "…".into();
    }
    let take = max - 1;
    let mut out: String = s.chars().take(take).collect();
    out.push('…');
    out
}

pub fn draw_slider_track(
    canvas: &mut PixelCanvas,
    hits: &mut HitMap,
    id: HitId,
    rect: Rect,
    t: f32,
    fill: Rgb,
) {
    draw_panel(canvas, rect, 1, palette::BG_CARD);
    let inner = rect.shrink(1);
    let filled = ((inner.w as f32) * t.clamp(0.0, 1.0)).round() as i32;
    if filled > 0 {
        canvas.fill_cells(inner.x, inner.y, inner.x + filled - 1, inner.y1(), fill);
    }
    hits.push(id, rect);
}

pub fn slider_value_at(rect: Rect, cx: i32) -> f32 {
    let inner = rect.shrink(1);
    if inner.w <= 1 {
        return 0.0;
    }
    ((cx - inner.x) as f32 / (inner.w - 1) as f32).clamp(0.0, 1.0)
}

pub fn draw_toggle(
    canvas: &mut PixelCanvas,
    hits: &mut HitMap,
    id: HitId,
    rect: Rect,
    on: bool,
) {
    let fill = if on { palette::ACCENT } else { palette::BG_CARD };
    draw_panel(canvas, rect, 1, fill);
    let knob_w = (rect.w / 2).max(2);
    let kx0 = if on { rect.x1() - knob_w + 1 } else { rect.x };
    canvas.fill_cells(kx0, rect.y, kx0 + knob_w - 1, rect.y1(), palette::TEXT);
    hits.push(id, rect);
}
