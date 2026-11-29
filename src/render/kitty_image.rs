//! Kitty graphics protocol helpers (transmit / place / delete).

use std::io::Cursor;
use std::path::Path;

use image::{ImageBuffer, ImageFormat, Rgba, RgbaImage};

use super::pixel_canvas::Rgb;

const CHUNK: usize = 4000;

pub fn base64_encode(data: &[u8]) -> String {
    const TBL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut i = 0;
    while i < data.len() {
        let b0 = data[i] as u32;
        let b1 = if i + 1 < data.len() {
            data[i + 1] as u32
        } else {
            0
        };
        let b2 = if i + 2 < data.len() {
            data[i + 2] as u32
        } else {
            0
        };
        out.push(TBL[(b0 >> 2) as usize] as char);
        out.push(TBL[(((b0 & 0x03) << 4) | (b1 >> 4)) as usize] as char);
        if i + 1 < data.len() {
            out.push(TBL[(((b1 & 0x0F) << 2) | (b2 >> 6)) as usize] as char);
        } else {
            out.push('=');
        }
        if i + 2 < data.len() {
            out.push(TBL[(b2 & 0x3F) as usize] as char);
        } else {
            out.push('=');
        }
        i += 3;
    }
    out
}

pub fn delete_all() -> &'static str {
    "\x1b_Ga=d,d=A,q=2\x1b\\"
}

pub fn clear_placements() -> &'static str {
    "\x1b_Ga=d,d=a,q=2\x1b\\"
}

fn chunked_transmit(b64: &str, first_header: &str) -> String {
    let mut s = String::new();
    let mut i = 0;
    while i < b64.len() {
        let end = (i + CHUNK).min(b64.len());
        let first = i == 0;
        let last = end >= b64.len();
        s.push_str("\x1b_G");
        if first {
            s.push_str(first_header);
        }
        s.push_str(if last { "m=0" } else { "m=1" });
        s.push(';');
        s.push_str(&b64[i..end]);
        s.push_str("\x1b\\");
        i = end;
    }
    s
}

fn encode_png(img: &RgbaImage) -> Option<Vec<u8>> {
    let mut buf = Cursor::new(Vec::new());
    img.write_to(&mut buf, ImageFormat::Png).ok()?;
    Some(buf.into_inner())
}

/// Transmit opaque circle PNGs per lane (image id = lane+1). `a=t` = transmit only.
pub fn transmit_lane_circles(key_count: u8, lane_color: impl Fn(u8) -> Rgb) -> String {
    let mut s = String::new();
    for c in 0..key_count {
        let lc = lane_color(c);
        let mut im: RgbaImage = ImageBuffer::from_pixel(64, 64, Rgba([0, 0, 0, 0]));
        // Draw filled circle r=31 at (32,32).
        for y in 0..64i32 {
            for x in 0..64i32 {
                let dx = x - 32;
                let dy = y - 32;
                if dx * dx + dy * dy <= 31 * 31 {
                    im.put_pixel(x as u32, y as u32, Rgba([lc.r, lc.g, lc.b, 255]));
                }
            }
        }
        let Some(png) = encode_png(&im) else {
            continue;
        };
        let b64 = base64_encode(&png);
        let hdr = format!("a=t,f=100,t=d,i={},q=2,", c + 1);
        s.push_str(&chunked_transmit(&b64, &hdr));
    }
    s
}

/// Load, shrink, dim, and transmit background as image id 200 (`a=t`).
pub fn transmit_background(path: &Path, dim: f64) -> Option<(String, u32, u32)> {
    let mut img = image::open(path).ok()?.into_rgba8();
    let (mut w, mut h) = img.dimensions();
    if w > 480 {
        let nh = h * 480 / w;
        img = image::imageops::resize(&img, 480, nh, image::imageops::FilterType::Triangle);
        w = 480;
        h = nh;
    }
    for p in img.pixels_mut() {
        p.0[0] = (f64::from(p.0[0]) * dim) as u8;
        p.0[1] = (f64::from(p.0[1]) * dim) as u8;
        p.0[2] = (f64::from(p.0[2]) * dim) as u8;
    }
    let png = encode_png(&img)?;
    let b64 = base64_encode(&png);
    let hdr = "a=t,f=100,t=d,i=200,q=2,";
    Some((chunked_transmit(&b64, hdr), w, h))
}

/// Place background image id 200 on left and right of the playfield.
pub fn place_background_sides(
    cols: i32,
    rows: i32,
    origin_col: i32,
    play_cells: i32,
    img_w: u32,
    img_h: u32,
) -> String {
    let aspect = f64::from(img_w) / f64::from(img_h.max(1));
    let mut out = String::from(clear_placements());
    // Left panel: [0, origin_col)
    if origin_col > 1 {
        let box_cols = origin_col;
        let mut c = box_cols;
        let mut r = (c as f64 * 0.5 / aspect).round() as i32;
        if r > rows {
            r = rows;
            c = (r as f64 * 2.0 * aspect).round() as i32;
        }
        c = c.clamp(1, box_cols);
        r = r.clamp(1, rows);
        let left = (box_cols - c) / 2;
        out.push_str(&format!(
            "\x1b[1;{}H\x1b_Ga=p,i=200,p=1,c={c},r={r},C=1,q=2\x1b\\",
            left + 1
        ));
    }
    // Right panel
    let right0 = origin_col + play_cells;
    let margin = cols - right0;
    if margin > 1 {
        let box_cols = margin;
        let mut c = box_cols;
        let mut r = (c as f64 * 0.5 / aspect).round() as i32;
        if r > rows {
            r = rows;
            c = (r as f64 * 2.0 * aspect).round() as i32;
        }
        c = c.clamp(1, box_cols);
        r = r.clamp(1, rows);
        let left = right0 + (box_cols - c) / 2;
        out.push_str(&format!(
            "\x1b[1;{}H\x1b_Ga=p,i=200,p=2,c={c},r={r},C=1,q=2\x1b\\",
            left + 1
        ));
    }
    out
}

const COVER_IMAGE_ID: i32 = 201;

/// Whether this terminal likely supports Kitty graphics.
pub fn graphics_supported() -> bool {
    if std::env::var_os("KITTY_WINDOW_ID").is_some() {
        return true;
    }
    let term = std::env::var("TERM").unwrap_or_default();
    if term.contains("kitty") || term.contains("xterm-kitty") {
        return true;
    }
    matches!(
        std::env::var("TERM_PROGRAM").as_deref(),
        Ok("WezTerm") | Ok("iTerm.app")
    )
}

/// Transmit a cover image (id 201), scaled to fit roughly `max_cell_w` cells wide.
pub fn transmit_cover(path: &Path, max_px_w: u32) -> Option<(String, u32, u32)> {
    let mut img = image::open(path).ok()?.into_rgba8();
    let (mut w, mut h) = img.dimensions();
    let max_w = max_px_w.max(64);
    if w > max_w {
        let nh = (h as u64 * max_w as u64 / w as u64) as u32;
        img = image::imageops::resize(&img, max_w, nh.max(1), image::imageops::FilterType::Lanczos3);
        w = max_w;
        h = nh.max(1);
    }
    let png = encode_png(&img)?;
    let b64 = base64_encode(&png);
    let hdr = format!("a=t,f=100,t=d,i={COVER_IMAGE_ID},q=2,");
    Some((chunked_transmit(&b64, &hdr), w, h))
}

/// Place cover image id 201 at cell `(col, row)` spanning `c`×`r` cells.
pub fn place_cover(col: i32, row: i32, c: i32, r: i32) -> String {
    format!(
        "\x1b[{};{}H\x1b_Ga=p,i={COVER_IMAGE_ID},p=10,c={c},r={r},C=1,q=2\x1b\\",
        row + 1,
        col + 1
    )
}

pub fn place_circle(row_top: i32, col: i32, image_id: i32, placement_id: i32, c: i32, r: i32) -> String {
    format!(
        "\x1b[{};{}H\x1b_Ga=p,i={image_id},p={placement_id},c={c},r={r},C=1,q=2\x1b\\",
        row_top + 1,
        col + 1
    )
}
