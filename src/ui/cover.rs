//! Half-block album cover renderer for the select panel.

use std::path::Path;

use image::imageops::FilterType;
use image::RgbaImage;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::widgets::Widget;

pub struct CoverWidget<'a> {
    pub path: Option<&'a Path>,
}

impl Widget for CoverWidget<'_> {
    fn render(self, area: Rect, buf: &mut Buffer) {
        if area.width == 0 || area.height == 0 {
            return;
        }
        let Some(path) = self.path else {
            fill_placeholder(area, buf, "no cover");
            return;
        };
        let Ok(img) = image::open(path) else {
            fill_placeholder(area, buf, "cover?");
            return;
        };
        let w = area.width as u32;
        let h = (area.height as u32).saturating_mul(2).max(2);
        let rgba = img
            .resize_exact(w, h, FilterType::Triangle)
            .to_rgba8();
        paint_halfblocks(area, buf, &rgba);
    }
}

fn paint_halfblocks(area: Rect, buf: &mut Buffer, img: &RgbaImage) {
    for row in 0..area.height {
        for col in 0..area.width {
            let x = col as u32;
            let y_top = row as u32 * 2;
            let y_bot = y_top + 1;
            let top = pixel(img, x, y_top);
            let bot = pixel(img, x, y_bot);
            if let Some(cell) = buf.cell_mut((area.x + col, area.y + row)) {
                cell.set_symbol("▀");
                cell.set_fg(top);
                cell.set_bg(bot);
            }
        }
    }
}

fn pixel(img: &RgbaImage, x: u32, y: u32) -> Color {
    if x >= img.width() || y >= img.height() {
        return Color::Rgb(18, 18, 22);
    }
    let p = img.get_pixel(x, y).0;
    if p[3] < 16 {
        return Color::Rgb(18, 18, 22);
    }
    Color::Rgb(p[0], p[1], p[2])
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
