//! Cached half-block album cover renderer.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use image::imageops::FilterType;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;

use crate::render::{PixelCanvas, Rgb};

const MAX_CACHE: usize = 48;

#[derive(Clone)]
pub struct CachedCover {
    width: u16,
    height: u16,
    /// Row-major (fg, bg) for ▀ cells.
    cells: Vec<(Color, Color)>,
}

#[derive(Default)]
pub struct CoverCache {
    entries: HashMap<PathBuf, CachedCover>,
    order: Vec<PathBuf>,
}

impl CoverCache {
    pub fn get_or_load(&mut self, path: &Path, width: u16, height: u16) -> Option<&CachedCover> {
        if width == 0 || height == 0 {
            return None;
        }
        let key = path.to_path_buf();
        let needs = match self.entries.get(&key) {
            Some(c) => c.width != width || c.height != height,
            None => true,
        };
        if needs {
            let loaded = load_cover(path, width, height)?;
            if self.entries.len() >= MAX_CACHE {
                if let Some(old) = self.order.first().cloned() {
                    self.entries.remove(&old);
                    self.order.remove(0);
                }
            }
            self.entries.insert(key.clone(), loaded);
            self.order.retain(|p| p != &key);
            self.order.push(key.clone());
        }
        self.entries.get(&key)
    }
}

impl CachedCover {
    /// Blit half-block cover into a PixelCanvas cell rect.
    pub fn blit(&self, canvas: &mut PixelCanvas, x: i32, y: i32, max_w: i32, max_h: i32) {
        let w = (self.width as i32).min(max_w);
        let h = (self.height as i32).min(max_h);
        for row in 0..h {
            for col in 0..w {
                let idx = row as usize * self.width as usize + col as usize;
                let Some(&(fg, bg)) = self.cells.get(idx) else {
                    continue;
                };
                let cx = x + col;
                let cy = y + row;
                let py0 = cy * 8;
                let top = color_to_rgb(fg);
                let bot = color_to_rgb(bg);
                for py in py0..py0 + 4 {
                    canvas.set_pixel(cx, py, top);
                }
                for py in py0 + 4..py0 + 8 {
                    canvas.set_pixel(cx, py, bot);
                }
            }
        }
    }
}

fn color_to_rgb(c: Color) -> Rgb {
    match c {
        Color::Rgb(r, g, b) => Rgb::new(r, g, b),
        _ => Rgb::new(24, 24, 30),
    }
}

pub struct CoverWidget<'a> {
    pub cached: Option<&'a CachedCover>,
    pub label: &'a str,
}

impl Widget for CoverWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let Some(cached) = self.cached else {
            fill_placeholder(area, buf, self.label);
            return;
        };
        let w = area.width.min(cached.width);
        let h = area.height.min(cached.height);
        for row in 0..h {
            for col in 0..w {
                let idx = row as usize * cached.width as usize + col as usize;
                let Some(&(fg, bg)) = cached.cells.get(idx) else {
                    continue;
                };
                if let Some(cell) = buf.cell_mut((area.x + col, area.y + row)) {
                    cell.set_symbol("▀");
                    cell.set_fg(fg);
                    cell.set_bg(bg);
                }
            }
        }
    }
}

fn load_cover(path: &Path, width: u16, height: u16) -> Option<CachedCover> {
    let img = image::open(path).ok()?;
    let w = width as u32;
    let h = (height as u32).saturating_mul(2).max(2);
    let rgba = img.resize_exact(w, h, FilterType::Triangle).to_rgba8();
    let mut cells = Vec::with_capacity(width as usize * height as usize);
    for row in 0..height {
        for col in 0..width {
            let x = col as u32;
            let y_top = row as u32 * 2;
            let y_bot = y_top + 1;
            cells.push((pixel(&rgba, x, y_top), pixel(&rgba, x, y_bot)));
        }
    }
    Some(CachedCover {
        width,
        height,
        cells,
    })
}

fn pixel(img: &image::RgbaImage, x: u32, y: u32) -> Color {
    if x >= img.width() || y >= img.height() {
        return Color::Rgb(18, 18, 22);
    }
    let p = img.get_pixel(x, y).0;
    if p[3] < 16 {
        return Color::Rgb(18, 18, 22);
    }
    // Quantize to cut unique SGR sequences flooding the terminal.
    Color::Rgb(p[0] & !0x0F, p[1] & !0x0F, p[2] & !0x0F)
}

fn fill_placeholder(area: Rect, buf: &mut Buffer, label: &str) {
    for y in area.y..area.y + area.height {
        for x in area.x..area.x + area.width {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.set_symbol(" ");
                cell.set_bg(Color::Rgb(24, 24, 30));
            }
        }
    }
    let mid_y = area.y + area.height / 2;
    let start = area.x + area.width.saturating_sub(label.len() as u16) / 2;
    for (i, ch) in label.chars().enumerate() {
        let mut tmp = [0u8; 4];
        let sym = ch.encode_utf8(&mut tmp);
        if let Some(cell) = buf.cell_mut((start + i as u16, mid_y)) {
            cell.set_symbol(sym);
            cell.set_fg(Color::Rgb(100, 100, 110));
            cell.set_bg(Color::Rgb(24, 24, 30));
        }
    }
}
