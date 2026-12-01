//! Main menu + Copy Lazer status on PixelCanvas.

use crate::render::PixelCanvas;

use super::input::ShellEvent;
use super::palette;
use super::widgets::{draw_label, draw_list_row, draw_panel, HitId, HitMap, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    SoloMania,
    SoloStandard,
    CopyLazer,
    Settings,
    Quit,
    None,
}

pub struct MenuScene {
    cursor: usize,
    /// Esc / Exit asks before leaving.
    confirm_quit: bool,
    /// 0 = Stay, 1 = Quit
    confirm_sel: usize,
}

impl Default for MenuScene {
    fn default() -> Self {
        Self {
            cursor: 0,
            confirm_quit: false,
            confirm_sel: 0,
        }
    }
}

const MENU_ITEMS: &[(HitId, &str)] = &[
    (HitId::MenuSoloMania, "osu!mania"),
    (HitId::MenuSoloStd, "osu!standard"),
    (HitId::MenuCopyLazer, "Copy Lazer"),
    (HitId::MenuSettings, "Settings"),
    (HitId::MenuExit, "Exit"),
];

impl MenuScene {
    pub fn draw(&self, canvas: &mut PixelCanvas, hits: &mut HitMap) {
        hits.clear();
        let cols = canvas.cols();
        let rows = canvas.rows();
        canvas.fill_cells(0, 0, cols - 1, rows - 1, palette::BG);

        let title = "mania-cli";
        let tx = (cols - title.len() as i32) / 2;
        draw_label(canvas, tx.max(0), rows / 5, title, palette::TEXT);
        let tag = "local osu! player";
        let tgx = (cols - tag.len() as i32) / 2;
        draw_label(canvas, tgx.max(0), rows / 5 + 2, tag, palette::TEXT_DIM);

        let bw = (cols * 2 / 5).clamp(18, 36);
        let bx = (cols - bw) / 2;
        let row_h = 2;
        let mut by = rows / 5 + 5;
        for (i, (id, label)) in MENU_ITEMS.iter().enumerate() {
            draw_list_row(
                canvas,
                hits,
                *id,
                Rect::new(bx, by, bw, row_h),
                label,
                self.cursor == i,
            );
            by += row_h + 1;
        }

        draw_label(
            canvas,
            2,
            rows - 2,
            "↑↓ Enter · M Mania · S Standard · L Copy · O Settings · Esc Quit",
            palette::TEXT_DIM,
        );

        if self.confirm_quit {
            self.draw_confirm(canvas, hits, cols, rows);
        }
    }

    fn draw_confirm(&self, canvas: &mut PixelCanvas, hits: &mut HitMap, cols: i32, rows: i32) {
        canvas.fill_cells(0, 0, cols - 1, rows - 1, palette::BG_OVERLAY);
        let panel_w = 28.min(cols - 4).max(20);
        let panel_h = 8;
        let px = (cols - panel_w) / 2;
        let py = (rows - panel_h) / 2;
        draw_panel(canvas, Rect::new(px, py, panel_w, panel_h), 1, palette::BG_PANEL);
        let title = "Quit mania-cli?";
        draw_label(
            canvas,
            px + (panel_w - title.len() as i32) / 2,
            py + 1,
            title,
            palette::TEXT,
        );
        draw_label(
            canvas,
            px + 2,
            py + 3,
            "↑↓ Enter · Esc cancel",
            palette::TEXT_DIM,
        );
        let choices = [(HitId::MenuExitCancel, "Stay"), (HitId::MenuExitConfirm, "Quit")];
        for (i, (id, label)) in choices.iter().enumerate() {
            draw_list_row(
                canvas,
                hits,
                *id,
                Rect::new(px + 4, py + 5 + i as i32, panel_w - 8, 1),
                label,
                self.confirm_sel == i,
            );
        }
    }

    pub fn handle(&mut self, ev: &ShellEvent, hits: &HitMap) -> MenuAction {
        if self.confirm_quit {
            return self.handle_confirm(ev, hits);
        }
        match ev {
            ShellEvent::Key(k) => match k.code {
                crossterm::event::KeyCode::Esc => {
                    self.open_confirm();
                    MenuAction::None
                }
                crossterm::event::KeyCode::Char('m') | crossterm::event::KeyCode::Char('M') => {
                    MenuAction::SoloMania
                }
                crossterm::event::KeyCode::Char('s') | crossterm::event::KeyCode::Char('S') => {
                    MenuAction::SoloStandard
                }
                crossterm::event::KeyCode::Char('l') | crossterm::event::KeyCode::Char('L') => {
                    MenuAction::CopyLazer
                }
                crossterm::event::KeyCode::Char('o') | crossterm::event::KeyCode::Char('O') => {
                    MenuAction::Settings
                }
                crossterm::event::KeyCode::Up => {
                    self.cursor = self.cursor.saturating_sub(1);
                    MenuAction::None
                }
                crossterm::event::KeyCode::Down => {
                    if self.cursor + 1 < MENU_ITEMS.len() {
                        self.cursor += 1;
                    }
                    MenuAction::None
                }
                crossterm::event::KeyCode::Enter => {
                    if self.cursor == MENU_ITEMS.len() - 1 {
                        self.open_confirm();
                        MenuAction::None
                    } else {
                        self.action_at(self.cursor)
                    }
                }
                _ => MenuAction::None,
            },
            ShellEvent::Click { col, row } => match hits.hit(*col as i32, *row as i32) {
                Some(HitId::MenuSoloMania) => {
                    self.cursor = 0;
                    MenuAction::SoloMania
                }
                Some(HitId::MenuSoloStd) => {
                    self.cursor = 1;
                    MenuAction::SoloStandard
                }
                Some(HitId::MenuCopyLazer) => {
                    self.cursor = 2;
                    MenuAction::CopyLazer
                }
                Some(HitId::MenuSettings) => {
                    self.cursor = 3;
                    MenuAction::Settings
                }
                Some(HitId::MenuExit) => {
                    self.cursor = 4;
                    self.open_confirm();
                    MenuAction::None
                }
                _ => MenuAction::None,
            },
            _ => MenuAction::None,
        }
    }

    fn open_confirm(&mut self) {
        self.confirm_quit = true;
        self.confirm_sel = 0;
    }

    fn handle_confirm(&mut self, ev: &ShellEvent, hits: &HitMap) -> MenuAction {
        match ev {
            ShellEvent::Key(k) => match k.code {
                crossterm::event::KeyCode::Esc => {
                    self.confirm_quit = false;
                    MenuAction::None
                }
                crossterm::event::KeyCode::Up => {
                    self.confirm_sel = 0;
                    MenuAction::None
                }
                crossterm::event::KeyCode::Down => {
                    self.confirm_sel = 1;
                    MenuAction::None
                }
                crossterm::event::KeyCode::Char('y') | crossterm::event::KeyCode::Char('Y') => {
                    MenuAction::Quit
                }
                crossterm::event::KeyCode::Char('n') | crossterm::event::KeyCode::Char('N') => {
                    self.confirm_quit = false;
                    MenuAction::None
                }
                crossterm::event::KeyCode::Enter => {
                    if self.confirm_sel == 1 {
                        MenuAction::Quit
                    } else {
                        self.confirm_quit = false;
                        MenuAction::None
                    }
                }
                _ => MenuAction::None,
            },
            ShellEvent::Click { col, row } => match hits.hit(*col as i32, *row as i32) {
                Some(HitId::MenuExitConfirm) => MenuAction::Quit,
                Some(HitId::MenuExitCancel) => {
                    self.confirm_quit = false;
                    MenuAction::None
                }
                _ => {
                    self.confirm_quit = false;
                    MenuAction::None
                }
            },
            _ => MenuAction::None,
        }
    }

    fn action_at(&self, i: usize) -> MenuAction {
        match i {
            0 => MenuAction::SoloMania,
            1 => MenuAction::SoloStandard,
            2 => MenuAction::CopyLazer,
            3 => MenuAction::Settings,
            _ => MenuAction::Quit,
        }
    }
}

pub struct CopyLazerScene {
    pub lines: Vec<String>,
    pub done: bool,
}

impl CopyLazerScene {
    pub fn new() -> Self {
        Self {
            lines: vec!["starting…".into()],
            done: false,
        }
    }

    pub fn draw(&self, canvas: &mut PixelCanvas, hits: &mut HitMap) {
        hits.clear();
        let cols = canvas.cols();
        let rows = canvas.rows();
        canvas.fill_cells(0, 0, cols - 1, rows - 1, palette::BG);
        draw_panel(canvas, Rect::new(2, 1, cols - 4, 2), 1, palette::BG_PANEL);
        draw_label(canvas, 4, 1, "Copy Lazer → library/Lazer", palette::TEXT);

        let body = Rect::new(2, 4, cols - 4, rows - 7);
        draw_panel(canvas, body, 1, palette::BG_PANEL);
        let max_lines = (body.h - 2).max(1) as usize;
        let start = self.lines.len().saturating_sub(max_lines);
        for (i, line) in self.lines[start..].iter().enumerate() {
            draw_label(
                canvas,
                body.x + 1,
                body.y + 1 + i as i32,
                &super::widgets::truncate(line, (body.w - 2).max(0) as usize),
                palette::TEXT_DIM,
            );
        }

        let footer = if self.done {
            "Enter / Esc  back"
        } else {
            "working…"
        };
        draw_label(canvas, 4, rows - 2, footer, palette::TEXT_DIM);
        if self.done {
            hits.push(HitId::CopyDismiss, Rect::new(0, 0, cols, rows));
        }
    }

    pub fn handle(&self, ev: &ShellEvent, hits: &HitMap) -> bool {
        if !self.done {
            return false;
        }
        match ev {
            ShellEvent::Key(k) => matches!(
                k.code,
                crossterm::event::KeyCode::Enter | crossterm::event::KeyCode::Esc
            ),
            ShellEvent::Click { col, row } => {
                hits.hit(*col as i32, *row as i32) == Some(HitId::CopyDismiss)
            }
            _ => false,
        }
    }
}
