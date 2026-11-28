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
    pub judge_perfect: Color,
    pub judge_great: Color,
    pub judge_good: Color,
    pub judge_bad: Color,
    pub judge_miss: Color,
    pub hud_fg: Color,
    pub hud_muted: Color,
    pub select_selected: Color,
    pub select_normal: Color,
    pub accent: Color,
    pub on_accent: Color,
    /// Per-column note/receptor colours (4K pattern: R B B R, then cycle).
    pub column_0: Color,
    pub column_1: Color,
    pub column_2: Color,
    pub column_3: Color,
}

impl SemanticColors {
    pub fn from_primitives(p: &Primitives) -> Self {
        let c = &p.colors;
        Self {
            playfield_bg: c.slate_950,
            panel_bg: c.slate_900,
            playfield_fg: c.slate_100,
            note: c.white,
            ln_body: c.slate_400,
            ln_head: c.white,
            receptor_idle: c.slate_700,
            receptor_active: c.white,
            column_divider: c.slate_700,
            judge_line: c.slate_400,
            judge_perfect: Color::Rgb(102, 191, 255),
            judge_great: Color::Rgb(0, 228, 48),
            judge_good: Color::Rgb(255, 203, 0),
            judge_bad: Color::Rgb(255, 161, 0),
            judge_miss: Color::Rgb(230, 41, 55),
            hud_fg: c.white,
            hud_muted: c.slate_400,
            select_selected: c.pink_400,
            select_normal: c.slate_100,
            accent: c.cyan_400,
            on_accent: c.black,
            // 4K: pink / white / white / pink
            column_0: c.pink_400,
            column_1: c.white,
            column_2: c.white,
            column_3: c.pink_400,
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
