//! Semantic design tokens — purpose-based aliases over primitives.

use ratatui::style::Color;

use super::primitive::Primitives;

#[derive(Debug, Clone, Copy)]
pub struct SemanticColors {
    pub playfield_bg: Color,
    pub panel_bg: Color,
    #[allow(dead_code)]
    pub playfield_fg: Color,
    pub note: Color,
    pub ln_body: Color,
    pub ln_head: Color,
    pub receptor_idle: Color,
    pub receptor_active: Color,
    pub column_divider: Color,
    pub judge_line: Color,
    pub judge_max: Color,
    pub judge_300: Color,
    pub judge_200: Color,
    pub judge_100: Color,
    pub judge_50: Color,
    pub judge_miss: Color,
    pub hud_fg: Color,
    pub hud_muted: Color,
    pub select_selected: Color,
    pub select_normal: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub sky: Color,
    pub white: Color,
    pub gold: Color,
}

impl SemanticColors {
    pub fn from_primitives(p: &Primitives) -> Self {
        let c = &p.colors;
        Self {
            playfield_bg: c.bg,
            panel_bg: c.panel,
            playfield_fg: c.white,
            note: c.sky,
            ln_body: c.sky,
            ln_head: c.white,
            receptor_idle: c.rule,
            receptor_active: c.sky,
            column_divider: c.rule,
            judge_line: c.white,
            judge_max: c.purple,
            judge_300: c.gold,
            judge_200: c.green,
            judge_100: c.sky,
            judge_50: c.orange,
            judge_miss: c.red,
            hud_fg: c.white,
            hud_muted: c.gray,
            select_selected: c.sel_bg,
            select_normal: c.white,
            accent: c.gold,
            on_accent: c.white,
            sky: c.sky,
            white: c.white,
            gold: c.gold,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SemanticSpace {
    pub column_width: u16,
    pub column_gap: u16,
    #[allow(dead_code)]
    pub receptor_row_height: u16,
    #[allow(dead_code)]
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
