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

const CIRCLE_SIZE: u32 = 64;
const RECEPTOR_IMAGE_ID: i32 = 50;
/// Outer edge of receptor (px from center). Stroke ≈ 2.2px → matches skin rings.
const RING_OUTER_R: f64 = 30.0;
const RING_INNER_R: f64 = 27.8;
/// Filled note sits inside the hollow ring.
const NOTE_FILL_R: f64 = 26.5;

fn aa_disk(im: &mut RgbaImage, cx: f64, cy: f64, radius: f64, rgba: [u8; 4]) {
    let (w, h) = im.dimensions();
    for y in 0..h {
        for x in 0..w {
            let dx = f64::from(x) + 0.5 - cx;
            let dy = f64::from(y) + 0.5 - cy;
            let d = (dx * dx + dy * dy).sqrt();
            let a = (radius + 0.5 - d).clamp(0.0, 1.0);
            if a <= 0.001 {
                continue;
            }
            let dst = im.get_pixel(x, y).0;
            let src_a = f64::from(rgba[3]) * a / 255.0;
            let out_a = src_a + f64::from(dst[3]) / 255.0 * (1.0 - src_a);
            if out_a <= 0.001 {
                continue;
            }
            let blend = |s: u8, d: u8| {
                ((f64::from(s) * src_a + f64::from(d) * f64::from(dst[3]) / 255.0 * (1.0 - src_a))
                    / out_a)
                    .round() as u8
            };
            im.put_pixel(
                x,
                y,
                Rgba([
                    blend(rgba[0], dst[0]),
                    blend(rgba[1], dst[1]),
                    blend(rgba[2], dst[2]),
                    (out_a * 255.0).round() as u8,
                ]),
            );
        }
    }
}

/// Antialiased hollow receptor ring (transparent fill). Square bitmap → place with
/// `circle_place_rows` so it looks circular on typical 1:2 terminal cells.
pub fn render_receptor_ring() -> RgbaImage {
    let mut im: RgbaImage =
        ImageBuffer::from_pixel(CIRCLE_SIZE, CIRCLE_SIZE, Rgba([0, 0, 0, 0]));
    let cx = (CIRCLE_SIZE as f64 - 1.0) / 2.0;
    let cy = cx;
    let (cr, cg, cb) = (168u8, 172u8, 180u8);
    for y in 0..CIRCLE_SIZE {
        for x in 0..CIRCLE_SIZE {
            let dx = f64::from(x) + 0.5 - cx;
            let dy = f64::from(y) + 0.5 - cy;
            let d = (dx * dx + dy * dy).sqrt();
            let a_out = (RING_OUTER_R + 0.5 - d).clamp(0.0, 1.0);
            let a_in = (d - RING_INNER_R + 0.5).clamp(0.0, 1.0);
            let a = a_out * a_in;
            if a > 0.001 {
                im.put_pixel(x, y, Rgba([cr, cg, cb, (a * 255.0).round() as u8]));
            }
        }
    }
    im
}

pub fn render_lane_circle(color: Rgb) -> RgbaImage {
    let mut im: RgbaImage =
        ImageBuffer::from_pixel(CIRCLE_SIZE, CIRCLE_SIZE, Rgba([0, 0, 0, 0]));
    let cx = (CIRCLE_SIZE as f64 - 1.0) / 2.0;
    aa_disk(&mut im, cx, cx, NOTE_FILL_R, [color.r, color.g, color.b, 255]);
    im
}

/// Cell rows for a lane-wide circle. Terminal cells are ~1:2 (w:h); a square PNG
/// placed at `c × c/2` cells is a visual circle (not a stretched oval).
pub fn circle_place_rows(lane_cells: i32) -> i32 {
    (lane_cells / 2).max(1)
}

/// Transmit opaque circle PNGs per lane (image id = lane+1). `a=t` = transmit only.
pub fn transmit_lane_circles(key_count: u8, lane_color: impl Fn(u8) -> Rgb) -> String {
    let mut s = String::new();
    for c in 0..key_count {
        let lc = lane_color(c);
        let im = render_lane_circle(lc);
        let Some(png) = encode_png(&im) else {
            continue;
        };
        let b64 = base64_encode(&png);
        let hdr = format!("a=t,f=100,t=d,i={},q=2,", c + 1);
        s.push_str(&chunked_transmit(&b64, &hdr));
    }
    s
}

pub fn transmit_receptor_ring() -> String {
    let im = render_receptor_ring();
    let Some(png) = encode_png(&im) else {
        return String::new();
    };
    let b64 = base64_encode(&png);
    chunked_transmit(
        &b64,
        &format!("a=t,f=100,t=d,i={RECEPTOR_IMAGE_ID},q=2,"),
    )
}

pub fn place_receptor(row_top: i32, col: i32, placement_id: i32, c: i32, r: i32) -> String {
    place_circle(row_top, col, RECEPTOR_IMAGE_ID, placement_id, c, r)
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn alpha_extent(im: &RgbaImage) -> (i32, i32, i32, i32) {
        let (w, h) = im.dimensions();
        let mut min_x = w as i32;
        let mut max_x = -1i32;
        let mut min_y = h as i32;
        let mut max_y = -1i32;
        for y in 0..h {
            for x in 0..w {
                if im.get_pixel(x, y).0[3] > 32 {
                    min_x = min_x.min(x as i32);
                    max_x = max_x.max(x as i32);
                    min_y = min_y.min(y as i32);
                    max_y = max_y.max(y as i32);
                }
            }
        }
        (min_x, max_x, min_y, max_y)
    }

    #[test]
    fn receptor_ring_is_round_and_hollow() {
        let im = render_receptor_ring();
        let (min_x, max_x, min_y, max_y) = alpha_extent(&im);
        let w = max_x - min_x + 1;
        let h = max_y - min_y + 1;
        assert!((w - h).abs() <= 2, "ring bbox not square: {w}x{h}");
        // Center must be transparent (hollow).
        let mid = im.get_pixel(31, 31).0[3];
        assert!(mid < 16, "ring center not hollow: alpha={mid}");
        // Edge of stroke near outer radius should be opaque-ish.
        let edge = im.get_pixel(31, (31.5 - RING_OUTER_R + 1.0) as u32).0[3];
        assert!(edge > 100, "ring stroke too faint: alpha={edge}");
    }

    #[test]
    fn note_fits_inside_ring() {
        let note = render_lane_circle(Rgb::new(200, 220, 255));
        let (n0, n1, _, _) = alpha_extent(&note);
        let ring = render_receptor_ring();
        let (r0, r1, _, _) = alpha_extent(&ring);
        let note_d = n1 - n0 + 1;
        let ring_d = r1 - r0 + 1;
        assert!(
            note_d < ring_d,
            "note diameter {note_d} should be inside ring {ring_d}"
        );
    }

    #[test]
    fn write_preview_pngs() {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/round_preview");
        std::fs::create_dir_all(&dir).unwrap();
        let ring = render_receptor_ring();
        ring.save(dir.join("receptor.png")).unwrap();
        let note = render_lane_circle(Rgb::new(200, 220, 255));
        note.save(dir.join("note.png")).unwrap();
        // Composite: dark bg, ring, note centered — what the skin should look like.
        let mut comp: RgbaImage = ImageBuffer::from_pixel(128, 128, Rgba([20, 22, 28, 255]));
        for y in 0..64u32 {
            for x in 0..64u32 {
                let px = ring.get_pixel(x, y);
                if px.0[3] > 0 {
                    let a = f64::from(px.0[3]) / 255.0;
                    let d = comp.get_pixel_mut(x + 32, y + 32);
                    d.0[0] = ((1.0 - a) * f64::from(d.0[0]) + a * f64::from(px.0[0])) as u8;
                    d.0[1] = ((1.0 - a) * f64::from(d.0[1]) + a * f64::from(px.0[1])) as u8;
                    d.0[2] = ((1.0 - a) * f64::from(d.0[2]) + a * f64::from(px.0[2])) as u8;
                }
                let np = note.get_pixel(x, y);
                if np.0[3] > 0 {
                    let a = f64::from(np.0[3]) / 255.0;
                    let d = comp.get_pixel_mut(x + 32, y + 32);
                    d.0[0] = ((1.0 - a) * f64::from(d.0[0]) + a * f64::from(np.0[0])) as u8;
                    d.0[1] = ((1.0 - a) * f64::from(d.0[1]) + a * f64::from(np.0[1])) as u8;
                    d.0[2] = ((1.0 - a) * f64::from(d.0[2]) + a * f64::from(np.0[2])) as u8;
                }
            }
        }
        comp.save(dir.join("composite.png")).unwrap();
        assert!(dir.join("composite.png").is_file());
    }

    #[test]
    fn place_rows_half_lane_for_visual_circle() {
        assert_eq!(circle_place_rows(8), 4);
        assert_eq!(circle_place_rows(6), 3);
        assert_eq!(circle_place_rows(1), 1);
    }
}
