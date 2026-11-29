//! Main menu + Copy Lazer status on PixelCanvas.

use crate::render::PixelCanvas;

use super::input::ShellEvent;
use super::palette;
use super::widgets::{draw_button, draw_label, draw_panel, HitId, HitMap, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Solo,
    CopyLazer,
    Settings,
    Quit,
    None,
}

pub struct MenuScene {
    cursor: usize,
}

impl Default for MenuScene {
    fn default() -> Self {
        Self { cursor: 0 }
    }
}

impl MenuScene {
    pub fn draw(&self, canvas: &mut PixelCanvas, hits: &mut HitMap) {
        hits.clear();
        let cols = canvas.cols();
        let rows = canvas.rows();
        canvas.fill_cells(0, 0, cols - 1, rows - 1, palette::BG);

        let title = "mania-cli";
        let tx = (cols - title.len() as i32) / 2;
        draw_label(canvas, tx.max(0), rows / 5, title, palette::TEXT);
        let tag = "local osu!mania";
        let tgx = (cols - tag.len() as i32) / 2;
        draw_label(canvas, tgx.max(0), rows / 5 + 2, tag, palette::TEXT_DIM);

        let items = [
            (HitId::MenuSolo, "Solo", palette::PINK),
            (HitId::MenuCopyLazer, "Copy Lazer", palette::GREEN),
            (HitId::MenuSettings, "Settings", palette::PURPLE),
            (HitId::MenuExit, "Exit", palette::BG_CARD),
        ];
        let bw = (cols * 2 / 5).clamp(18, 36);
        let bx = (cols - bw) / 2;
        let mut by = rows / 5 + 5;
        for (i, (id, label, color)) in items.iter().enumerate() {
            let rect = Rect::new(bx, by, bw, 3);
            draw_button(
                canvas,
                hits,
                *id,
                rect,
                label,
                *color,
                if *id == HitId::MenuExit {
                    palette::TEXT
                } else {
                    palette::TEXT
                },
                self.cursor == i,
            );
            by += 4;
        }

        draw_label(
            canvas,
            2,
            rows - 2,
            "↑/↓ Enter · click/touch",
            palette::TEXT_DIM,
        );
    }

    pub fn handle(&mut self, ev: &ShellEvent, hits: &HitMap) -> MenuAction {
        match ev {
            ShellEvent::Key(k) => match k.code {
                crossterm::event::KeyCode::Esc => MenuAction::Quit,
                crossterm::event::KeyCode::Char('p') | crossterm::event::KeyCode::Char('P') => {
                    MenuAction::Solo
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
                    if self.cursor < 3 {
                        self.cursor += 1;
                    }
                    MenuAction::None
                }
                crossterm::event::KeyCode::Enter => self.action_at(self.cursor),
                _ => MenuAction::None,
            },
            ShellEvent::Click { col, row } => match hits.hit(*col as i32, *row as i32) {
                Some(HitId::MenuSolo) => {
                    self.cursor = 0;
                    MenuAction::Solo
                }
                Some(HitId::MenuCopyLazer) => {
                    self.cursor = 1;
                    MenuAction::CopyLazer
                }
                Some(HitId::MenuSettings) => {
                    self.cursor = 2;
                    MenuAction::Settings
                }
                Some(HitId::MenuExit) => {
                    self.cursor = 3;
                    MenuAction::Quit
                }
                _ => MenuAction::None,
            },
            _ => MenuAction::None,
        }
    }

    fn action_at(&self, i: usize) -> MenuAction {
        match i {
            0 => MenuAction::Solo,
            1 => MenuAction::CopyLazer,
            2 => MenuAction::Settings,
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
            "Enter / Esc / click  back"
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
