//! Semantic design tokens — purpose-based aliases over primitives.

use ratatui::style::Color;

use super::primitive::Primitives;

#[derive(Debug, Clone, Copy)]
pub struct SemanticColors {
    pub playfield_bg: Color,
    pub panel_bg: Color,
    pub playfield_fg: Color,
    pub note: Color,
    pub ln_body: Color,
    pub ln_head: Color,
    pub receptor_idle: Color,
    pub receptor_active: Color,
    pub column_divider: Color,
    pub judge_perfect: Color,
    pub judge_great: Color,
    pub judge_good: Color,
    pub judge_miss: Color,
    pub hud_fg: Color,
    pub hud_muted: Color,
    pub select_selected: Color,
    pub select_normal: Color,
    pub accent: Color,
    pub on_accent: Color,
}

impl SemanticColors {
    pub fn from_primitives(p: &Primitives) -> Self {
        let c = &p.colors;
        Self {
            playfield_bg: c.slate_950,
            panel_bg: c.slate_900,
            playfield_fg: c.slate_100,
            note: c.teal_400,
            ln_body: c.teal_300,
            ln_head: c.sky_400,
            receptor_idle: c.slate_700,
            receptor_active: c.amber_400,
            column_divider: c.slate_700,
            judge_perfect: c.sky_400,
            judge_great: c.lime_400,
            judge_good: c.orange_400,
            judge_miss: c.rose_400,
            hud_fg: c.slate_100,
            hud_muted: c.slate_400,
            select_selected: c.teal_400,
            select_normal: c.slate_100,
            accent: c.amber_400,
            on_accent: c.white,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SemanticSpace {
    pub column_width: u16,
    pub column_gap: u16,
    pub receptor_row_height: u16,
    pub note_height: u16,
    pub hud_height: u16,
}

impl SemanticSpace {
    pub fn from_primitives(p: &Primitives) -> Self {
        Self {
            column_width: p.space.column_width,
            column_gap: p.space.column_gap,
            receptor_row_height: p.space.receptor_row_height,
            note_height: p.space.note_height,
            hud_height: p.space.hud_height,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SemanticTokens {
    pub colors: SemanticColors,
    pub space: SemanticSpace,
}

impl SemanticTokens {
    pub fn from_primitives(p: &Primitives) -> Self {
        Self {
            colors: SemanticColors::from_primitives(p),
            space: SemanticSpace::from_primitives(p),
        }
    }
}

impl Default for SemanticTokens {
    fn default() -> Self {
        Self::from_primitives(&Primitives::default())
    }
}
