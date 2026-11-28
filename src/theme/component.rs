//! Component design tokens — ratatui styles for concrete UI pieces.

use ratatui::style::{Color, Modifier, Style};

use super::semantic::SemanticTokens;

#[derive(Debug, Clone, Copy)]
pub struct HudStyle {
    pub primary: Style,
    pub muted: Style,
    pub accent: Style,
    pub judge_max: Style,
    pub judge_300: Style,
    pub judge_200: Style,
    pub judge_100: Style,
    pub judge_50: Style,
    pub judge_miss: Style,
}

#[derive(Debug, Clone, Copy)]
pub struct SelectListStyle {
    pub normal: Style,
    pub selected: Style,
    pub title: Style,
    pub muted: Style,
}

#[derive(Debug, Clone, Copy)]
pub struct PlayfieldStyle {
    pub judge_line: Style,
}

#[derive(Debug, Clone, Copy)]
pub struct ComponentTokens {
    pub hud: HudStyle,
    pub select: SelectListStyle,
    pub playfield: PlayfieldStyle,
    pub column_width: u16,
    pub column_gap: u16,
    pub hud_height: u16,
    sky: Color,
    white: Color,
    gold: Color,
}

impl ComponentTokens {
    pub fn from_semantic(s: &SemanticTokens) -> Self {
        let c = &s.colors;
        let _ = (
            c.note,
            c.ln_body,
            c.ln_head,
            c.receptor_idle,
            c.receptor_active,
            c.column_divider,
        );
        Self {
            hud: HudStyle {
                primary: Style::default().fg(c.hud_fg),
                muted: Style::default().fg(c.hud_muted),
                accent: Style::default().fg(c.accent).add_modifier(Modifier::BOLD),
                judge_max: Style::default()
                    .fg(c.judge_max)
                    .add_modifier(Modifier::BOLD),
                judge_300: Style::default().fg(c.judge_300),
                judge_200: Style::default().fg(c.judge_200),
                judge_100: Style::default().fg(c.judge_100),
                judge_50: Style::default().fg(c.judge_50),
                judge_miss: Style::default().fg(c.judge_miss),
            },
            select: SelectListStyle {
                normal: Style::default().fg(c.select_normal).bg(c.panel_bg),
                selected: Style::default()
                    .fg(c.on_accent)
                    .bg(c.select_selected)
                    .add_modifier(Modifier::BOLD),
                title: Style::default()
                    .fg(c.accent)
                    .add_modifier(Modifier::BOLD),
                muted: Style::default().fg(c.hud_muted),
            },
            playfield: PlayfieldStyle {
                judge_line: Style::default().fg(c.judge_line).add_modifier(Modifier::BOLD),
            },
            column_width: s.space.column_width,
            column_gap: s.space.column_gap,
            hud_height: s.space.hud_height,
            sky: c.sky,
            white: c.white,
            gold: c.gold,
        }
    }

    pub fn lane_color(&self, column: u8, key_count: u8) -> Color {
        let k = key_count.max(1) as usize;
        let c = column as usize % k;
        if k % 2 == 1 && c == k / 2 {
            return self.gold;
        }
        if c % 2 == 0 {
            self.sky
        } else {
            self.white
        }
    }
}

impl Default for ComponentTokens {
    fn default() -> Self {
        Self::from_semantic(&SemanticTokens::default())
    }
}
