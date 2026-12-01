//! Shell input: keyboard + mouse/touch (as mouse events).

use std::io::{stdout, Write};
use std::time::Duration;

use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyEvent, KeyEventKind, MouseButton,
    MouseEvent, MouseEventKind,
};
use crossterm::execute;

#[derive(Debug, Clone)]
pub enum ShellEvent {
    Key(KeyEvent),
    Click { col: u16, row: u16 },
    Drag { col: u16, row: u16 },
    Scroll { col: u16, row: u16, delta: i32 },
    Release { col: u16, row: u16 },
    Resize,
}

pub fn enable_mouse() -> std::io::Result<()> {
    execute!(stdout(), EnableMouseCapture)?;
    Ok(())
}

pub fn disable_mouse() -> std::io::Result<()> {
    execute!(stdout(), DisableMouseCapture)?;
    Ok(())
}

pub fn poll_events(timeout: Duration) -> std::io::Result<Vec<ShellEvent>> {
    let mut out = Vec::new();
    if !event::poll(timeout)? {
        return Ok(out);
    }
    while event::poll(Duration::from_millis(0))? {
        if let Some(e) = map_event(event::read()?) {
            out.push(e);
        }
    }
    Ok(out)
}

/// Discard any pending input (startup / after leaving play).
pub fn drain_events() -> std::io::Result<()> {
    while event::poll(Duration::from_millis(0))? {
        let _ = event::read()?;
    }
    Ok(())
}

fn map_event(ev: Event) -> Option<ShellEvent> {
    match ev {
        Event::Key(k) => {
            if k.kind == KeyEventKind::Press || k.kind == KeyEventKind::Repeat {
                Some(ShellEvent::Key(k))
            } else {
                None
            }
        }
        Event::Mouse(m) => map_mouse(m),
        Event::Resize(_, _) => Some(ShellEvent::Resize),
        _ => None,
    }
}

fn map_mouse(m: MouseEvent) -> Option<ShellEvent> {
    match m.kind {
        MouseEventKind::Down(MouseButton::Left) => Some(ShellEvent::Click {
            col: m.column,
            row: m.row,
        }),
        MouseEventKind::Drag(MouseButton::Left) => Some(ShellEvent::Drag {
            col: m.column,
            row: m.row,
        }),
        MouseEventKind::Up(MouseButton::Left) => Some(ShellEvent::Release {
            col: m.column,
            row: m.row,
        }),
        MouseEventKind::ScrollUp => Some(ShellEvent::Scroll {
            col: m.column,
            row: m.row,
            delta: -1,
        }),
        MouseEventKind::ScrollDown => Some(ShellEvent::Scroll {
            col: m.column,
            row: m.row,
            delta: 1,
        }),
        _ => None,
    }
}

pub fn flush_canvas(canvas: &mut crate::render::PixelCanvas) -> std::io::Result<()> {
    flush_canvas_extra(canvas, "")
}

pub fn flush_canvas_extra(
    canvas: &mut crate::render::PixelCanvas,
    extra: &str,
) -> std::io::Result<()> {
    let mut buf = String::new();
    canvas.flush(&mut buf);
    buf.push_str(extra);
    let mut out = stdout();
    out.write_all(buf.as_bytes())?;
    out.flush()?;
    Ok(())
}
