//! Eighth-block pixel canvas: 8 vertical subpixels per terminal cell + truecolor diff flush.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cell {
    cp: u32,
    fr: u8,
    fg: u8,
    fb: u8,
    br: u8,
    bg: u8,
    bb: u8,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            cp: b' ' as u32,
            fr: 0,
            fg: 0,
            fb: 0,
            br: 0,
            bg: 0,
            bb: 0,
        }
    }
}

/// Lower n/8 block: n=1→▁ … n=8→█ (U+2580+n).
fn lower_eighth(n: i32) -> u32 {
    0x2580 + n as u32
}

fn append_utf8(out: &mut String, cp: u32) {
    let mut buf = [0u8; 4];
    let n = if cp < 0x80 {
        buf[0] = cp as u8;
        1
    } else if cp < 0x800 {
        buf[0] = (0xC0 | (cp >> 6)) as u8;
        buf[1] = (0x80 | (cp & 0x3F)) as u8;
        2
    } else if cp < 0x10000 {
        buf[0] = (0xE0 | (cp >> 12)) as u8;
        buf[1] = (0x80 | ((cp >> 6) & 0x3F)) as u8;
        buf[2] = (0x80 | (cp & 0x3F)) as u8;
        3
    } else {
        buf[0] = (0xF0 | (cp >> 18)) as u8;
        buf[1] = (0x80 | ((cp >> 12) & 0x3F)) as u8;
        buf[2] = (0x80 | ((cp >> 6) & 0x3F)) as u8;
        buf[3] = (0x80 | (cp & 0x3F)) as u8;
        4
    };
    // SAFETY: we emit well-formed UTF-8 for Unicode scalar values used here.
    out.push_str(std::str::from_utf8(&buf[..n]).unwrap_or(""));
}

fn display_width(cp: u32) -> i32 {
    // Basic: CJK unified ideographs and fullwidth forms are width 2.
    if (0x1100..=0x115F).contains(&cp)
        || (0x2E80..=0xA4CF).contains(&cp)
        || (0xAC00..=0xD7A3).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0xFE10..=0xFE19).contains(&cp)
        || (0xFE30..=0xFE6F).contains(&cp)
        || (0xFF00..=0xFF60).contains(&cp)
        || (0xFFE0..=0xFFE6).contains(&cp)
        || (0x1F300..=0x1F64F).contains(&cp)
        || (0x1F900..=0x1F9FF).contains(&cp)
    {
        2
    } else {
        1
    }
}

pub struct PixelCanvas {
    cols: i32,
    rows: i32,
    on: Vec<u8>,
    px: Vec<Rgb>,
    text_cp: Vec<u32>,
    text_color: Vec<Rgb>,
    bg_on: Vec<u8>,
    bg_color: Vec<Rgb>,
    prev: Vec<Cell>,
    rcx0: i32,
    rcy0: i32,
    rcx1: i32,
    rcy1: i32,
}

impl PixelCanvas {
    pub fn new(cols: i32, rows: i32) -> Self {
        let mut c = Self {
            cols: 1,
            rows: 1,
            on: Vec::new(),
            px: Vec::new(),
            text_cp: Vec::new(),
            text_color: Vec::new(),
            bg_on: Vec::new(),
            bg_color: Vec::new(),
            prev: Vec::new(),
            rcx0: 0,
            rcy0: 0,
            rcx1: -1,
            rcy1: -1,
        };
        c.resize(cols, rows);
        c
    }

    pub fn resize(&mut self, cols: i32, rows: i32) {
        self.cols = cols.max(1);
        self.rows = rows.max(1);
        let pixels = (self.cols * self.rows * 8) as usize;
        let cells = (self.cols * self.rows) as usize;
        self.on = vec![0; pixels];
        self.px = vec![Rgb::default(); pixels];
        self.text_cp = vec![0; cells];
        self.text_color = vec![Rgb::default(); cells];
        self.bg_on = vec![0; cells];
        self.bg_color = vec![Rgb::default(); cells];
        // Force full redraw on first flush.
        self.prev = vec![
            Cell {
                cp: 1,
                fr: 1,
                fg: 1,
                fb: 1,
                br: 1,
                bg: 1,
                bb: 1,
            };
            cells
        ];
    }

    pub fn clear(&mut self) {
        self.on.fill(0);
        self.text_cp.fill(0);
        self.bg_on.fill(0);
    }

    pub fn cols(&self) -> i32 {
        self.cols
    }

    pub fn rows(&self) -> i32 {
        self.rows
    }

    pub fn px_w(&self) -> i32 {
        self.cols
    }

    pub fn px_h(&self) -> i32 {
        self.rows * 8
    }

    pub fn set_pixel(&mut self, cx: i32, py: i32, color: Rgb) {
        if cx < 0 || py < 0 || cx >= self.px_w() || py >= self.px_h() {
            return;
        }
        let idx = (py * self.cols + cx) as usize;
        self.on[idx] = 1;
        self.px[idx] = color;
    }

    pub fn fill_rect(&mut self, mut cx0: i32, mut py0: i32, mut cx1: i32, mut py1: i32, color: Rgb) {
        if cx1 < cx0 {
            std::mem::swap(&mut cx0, &mut cx1);
        }
        if py1 < py0 {
            std::mem::swap(&mut py0, &mut py1);
        }
        cx0 = cx0.max(0);
        py0 = py0.max(0);
        cx1 = cx1.min(self.px_w() - 1);
        py1 = py1.min(self.px_h() - 1);
        for y in py0..=py1 {
            for x in cx0..=cx1 {
                self.set_pixel(x, y, color);
            }
        }
    }

    /// Fill a cell-space rectangle (`cy` in rows). `radius` ≈ corner cut in cells.
    pub fn fill_round_rect_cells(
        &mut self,
        mut cx0: i32,
        mut cy0: i32,
        mut cx1: i32,
        mut cy1: i32,
        radius: i32,
        color: Rgb,
    ) {
        if cx1 < cx0 {
            std::mem::swap(&mut cx0, &mut cx1);
        }
        if cy1 < cy0 {
            std::mem::swap(&mut cy0, &mut cy1);
        }
        let r = radius.max(0).min((cx1 - cx0).max(0) / 2).min((cy1 - cy0).max(0) / 2);
        let py0 = cy0 * 8;
        let py1 = (cy1 + 1) * 8 - 1;
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                let mut skip = false;
                if r > 0 {
                    let in_tl = cx < cx0 + r && cy < cy0 + r;
                    let in_tr = cx > cx1 - r && cy < cy0 + r;
                    let in_bl = cx < cx0 + r && cy > cy1 - r;
                    let in_br = cx > cx1 - r && cy > cy1 - r;
                    if in_tl || in_tr || in_bl || in_br {
                        let ox = if in_tl || in_bl {
                            (cx - cx0) as f32 + 0.5
                        } else {
                            (cx1 - cx) as f32 + 0.5
                        };
                        let oy = if in_tl || in_tr {
                            (cy - cy0) as f32 + 0.5
                        } else {
                            (cy1 - cy) as f32 + 0.5
                        };
                        // Corner circle centered at (r,r) in cell space.
                        let dx = ox - r as f32;
                        let dy = oy - r as f32;
                        if dx * dx + dy * dy > (r as f32) * (r as f32) {
                            skip = true;
                        }
                    }
                }
                if skip {
                    continue;
                }
                // Solid fill must wipe prior text so overlays don't stack glyphs.
                if (0..self.cols).contains(&cx) && (0..self.rows).contains(&cy) {
                    let tidx = (cy * self.cols + cx) as usize;
                    self.text_cp[tidx] = 0;
                }
                let y0 = cy * 8;
                let y1 = y0 + 7;
                for py in y0.max(py0)..=y1.min(py1) {
                    self.set_pixel(cx, py, color);
                }
            }
        }
    }

    /// Cell-aligned solid fill (full row height).
    pub fn fill_cells(&mut self, cx0: i32, cy0: i32, cx1: i32, cy1: i32, color: Rgb) {
        self.fill_round_rect_cells(cx0, cy0, cx1, cy1, 0, color);
    }

    /// Sample a representative pixel color for one terminal cell, if any lit.
    fn sample_cell_pixel(&self, cx: i32, cy: i32) -> Option<Rgb> {
        if cx < 0 || cy < 0 || cx >= self.cols || cy >= self.rows {
            return None;
        }
        // Prefer the vertical middle of the cell (where glyphs sit).
        for s in [3, 4, 2, 5, 1, 6, 0, 7] {
            let pidx = ((cy * 8 + s) * self.cols + cx) as usize;
            if self.on[pidx] != 0 {
                return Some(self.px[pidx]);
            }
        }
        None
    }

    /// Clear text glyphs in a cell rectangle (keeps pixels).
    pub fn clear_text_cells(&mut self, mut cx0: i32, mut cy0: i32, mut cx1: i32, mut cy1: i32) {
        if cx1 < cx0 {
            std::mem::swap(&mut cx0, &mut cx1);
        }
        if cy1 < cy0 {
            std::mem::swap(&mut cy0, &mut cy1);
        }
        cx0 = cx0.max(0);
        cy0 = cy0.max(0);
        cx1 = cx1.min(self.cols - 1);
        cy1 = cy1.min(self.rows - 1);
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                let idx = (cy * self.cols + cx) as usize;
                self.text_cp[idx] = 0;
            }
        }
    }

    pub fn fill_rect_bg(
        &mut self,
        mut cx0: i32,
        mut cy0: i32,
        mut cx1: i32,
        mut cy1: i32,
        color: Rgb,
    ) {
        if cx1 < cx0 {
            std::mem::swap(&mut cx0, &mut cx1);
        }
        if cy1 < cy0 {
            std::mem::swap(&mut cy0, &mut cy1);
        }
        cx0 = cx0.max(0);
        cy0 = cy0.max(0);
        cx1 = cx1.min(self.cols - 1);
        cy1 = cy1.min(self.rows - 1);
        for y in cy0..=cy1 {
            for x in cx0..=cx1 {
                let idx = (y * self.cols + x) as usize;
                self.bg_on[idx] = 1;
                self.bg_color[idx] = color;
            }
        }
    }

    pub fn put_text(&mut self, cx: i32, cy: i32, s: &str, color: Rgb) {
        if cy < 0 || cy >= self.rows {
            return;
        }
        let mut x = cx;
        for ch in s.chars() {
            let cp = ch as u32;
            let w = display_width(cp);
            if x + w > self.cols {
                break;
            }
            if x >= 0 {
                let idx = (cy * self.cols + x) as usize;
                self.text_cp[idx] = cp;
                self.text_color[idx] = color;
                if w == 2 && x + 1 < self.cols {
                    self.text_cp[idx + 1] = b' ' as u32;
                    self.text_color[idx + 1] = color;
                }
            }
            x += w;
        }
    }

    pub fn set_reserved(&mut self, cx0: i32, cy0: i32, cx1: i32, cy1: i32) {
        self.rcx0 = cx0;
        self.rcy0 = cy0;
        self.rcx1 = cx1;
        self.rcy1 = cy1;
    }

    pub fn clear_reserved(&mut self) {
        self.rcx1 = -1;
        self.rcx0 = 0;
    }

    pub fn force_redraw(&mut self) {
        for c in &mut self.prev {
            *c = Cell {
                cp: 0xFFFF_FFFF,
                fr: 1,
                fg: 1,
                fb: 1,
                br: 1,
                bg: 1,
                bb: 1,
            };
        }
    }

    pub fn flush(&mut self, out: &mut String) {
        out.clear();
        out.push_str("\x1b[?2026h");
        let mut sgr_set = false;
        let mut lr = -1i32;
        let mut lg = -1i32;
        let mut lb = -1i32;
        let mut lbr = -1i32;
        let mut lbg = -1i32;
        let mut lbb = -1i32;
        let mut cur_row = -1i32;
        let mut cur_col = -1i32;

        for y in 0..self.rows {
            for x in 0..self.cols {
                if x >= self.rcx0 && x <= self.rcx1 && y >= self.rcy0 && y <= self.rcy1 {
                    continue;
                }
                let cidx = (y * self.cols + x) as usize;
                let mut cell = Cell::default();
                if self.text_cp[cidx] != 0 {
                    cell.cp = self.text_cp[cidx];
                    let c = self.text_color[cidx];
                    cell.fr = c.r;
                    cell.fg = c.g;
                    cell.fb = c.b;
                    // Prefer explicit bg, else sample pixel underlay so text
                    // does not sit on default black over colored panels.
                    let under = if self.bg_on[cidx] != 0 {
                        self.bg_color[cidx]
                    } else {
                        self.sample_cell_pixel(x, y)
                            .unwrap_or(Rgb::new(18, 18, 24))
                    };
                    cell.br = under.r;
                    cell.bg = under.g;
                    cell.bb = under.b;
                } else {
                    let mut first = -1i32;
                    let mut last = -1i32;
                    let mut color = Rgb::default();
                    for s in 0..8 {
                        let pidx = ((y * 8 + s) * self.cols + x) as usize;
                        if self.on[pidx] != 0 {
                            if first < 0 {
                                first = s;
                                color = self.px[pidx];
                            }
                            last = s;
                        }
                    }
                    if first < 0 {
                        cell.cp = b' ' as u32;
                        if self.bg_on[cidx] != 0 {
                            let b = self.bg_color[cidx];
                            cell.br = b.r;
                            cell.bg = b.g;
                            cell.bb = b.b;
                        }
                    } else if first == 0 && last == 7 {
                        cell.cp = lower_eighth(8);
                        cell.fr = color.r;
                        cell.fg = color.g;
                        cell.fb = color.b;
                    } else if first == 0 {
                        cell.cp = lower_eighth(8 - (last + 1));
                        cell.br = color.r;
                        cell.bg = color.g;
                        cell.bb = color.b;
                    } else {
                        cell.cp = lower_eighth(last - first + 1);
                        cell.fr = color.r;
                        cell.fg = color.g;
                        cell.fb = color.b;
                    }
                }

                if cell == self.prev[cidx] {
                    continue;
                }
                self.prev[cidx] = cell;

                if y != cur_row || x != cur_col {
                    out.push_str(&format!("\x1b[{};{}H", y + 1, x + 1));
                }
                if !sgr_set
                    || cell.fr as i32 != lr
                    || cell.fg as i32 != lg
                    || cell.fb as i32 != lb
                    || cell.br as i32 != lbr
                    || cell.bg as i32 != lbg
                    || cell.bb as i32 != lbb
                {
                    out.push_str(&format!(
                        "\x1b[38;2;{};{};{};48;2;{};{};{}m",
                        cell.fr, cell.fg, cell.fb, cell.br, cell.bg, cell.bb
                    ));
                    lr = cell.fr as i32;
                    lg = cell.fg as i32;
                    lb = cell.fb as i32;
                    lbr = cell.br as i32;
                    lbg = cell.bg as i32;
                    lbb = cell.bb as i32;
                    sgr_set = true;
                }
                append_utf8(out, cell.cp);
                cur_row = y;
                cur_col = x + 1;
            }
        }
        out.push_str("\x1b[0m\x1b[?2026l");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_rect_emits_full_block() {
        let mut c = PixelCanvas::new(4, 2);
        c.fill_rect(1, 0, 1, 7, Rgb::new(255, 0, 0));
        let mut out = String::new();
        c.flush(&mut out);
        assert!(out.contains('\u{2588}') || out.contains("█"));
        assert!(out.contains("38;2;255;0;0"));
    }

    #[test]
    fn put_text_shows_ascii() {
        let mut c = PixelCanvas::new(10, 2);
        c.put_text(0, 0, "HI", Rgb::new(255, 255, 255));
        let mut out = String::new();
        c.flush(&mut out);
        assert!(out.contains('H'));
        assert!(out.contains('I'));
    }
}
