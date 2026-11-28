//! Component design tokens — ratatui styles for concrete UI pieces.

use ratatui::style::{Modifier, Style};

use super::semantic::SemanticTokens;

#[derive(Debug, Clone, Copy)]
pub struct NoteStyle {
    pub tap: Style,
    pub ln_head: Style,
    pub ln_body: Style,
}

#[derive(Debug, Clone, Copy)]
pub struct ReceptorStyle {
    pub idle: Style,
    pub active: Style,
}

#[derive(Debug, Clone, Copy)]
pub struct HudStyle {
    pub primary: Style,
    pub muted: Style,
    pub accent: Style,
    pub judge_perfect: Style,
    pub judge_great: Style,
    pub judge_good: Style,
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
    pub background: Style,
    pub divider: Style,
}

#[derive(Debug, Clone, Copy)]
pub struct ComponentTokens {
    pub note: NoteStyle,
    pub receptor: ReceptorStyle,
    pub hud: HudStyle,
    pub select: SelectListStyle,
    pub playfield: PlayfieldStyle,
    pub column_width: u16,
    pub column_gap: u16,
    pub receptor_row_height: u16,
    pub note_height: u16,
    pub hud_height: u16,
}

impl ComponentTokens {
    pub fn from_semantic(s: &SemanticTokens) -> Self {
        let c = &s.colors;
        Self {
            note: NoteStyle {
                tap: Style::default().fg(c.note),
                ln_head: Style::default().fg(c.ln_head).add_modifier(Modifier::BOLD),
                ln_body: Style::default().fg(c.ln_body),
            },
            receptor: ReceptorStyle {
                idle: Style::default().fg(c.receptor_idle),
                active: Style::default()
                    .fg(c.receptor_active)
                    .add_modifier(Modifier::BOLD),
            },
            hud: HudStyle {
                primary: Style::default().fg(c.hud_fg),
                muted: Style::default().fg(c.hud_muted),
                accent: Style::default().fg(c.accent).add_modifier(Modifier::BOLD),
                judge_perfect: Style::default()
                    .fg(c.judge_perfect)
                    .add_modifier(Modifier::BOLD),
                judge_great: Style::default().fg(c.judge_great),
                judge_good: Style::default().fg(c.judge_good),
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
                background: Style::default().bg(c.playfield_bg).fg(c.playfield_fg),
                divider: Style::default().fg(c.column_divider),
            },
            column_width: s.space.column_width,
            column_gap: s.space.column_gap.max(1),
            receptor_row_height: s.space.receptor_row_height.max(1),
            note_height: s.space.note_height.max(1),
            hud_height: s.space.hud_height,
        }
    }
}

impl Default for ComponentTokens {
    fn default() -> Self {
        Self::from_semantic(&SemanticTokens::default())
    }
}
