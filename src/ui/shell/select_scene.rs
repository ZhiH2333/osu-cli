//! Song select: left detail + right set carousel + bottom bar.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use crossterm::event::KeyCode;

use crate::library::{build_sets, BeatmapEntry, BeatmapSet, SetGroup, SetSort};
use crate::render::{kitty_image, PixelCanvas};
use crate::scores::{map_key_for, ScoreBook};
use crate::ui::cover::CoverCache;

use super::input::ShellEvent;
use super::palette;
use super::preview::PreviewPlayer;
use super::widgets::{
    draw_button, draw_label, draw_panel, truncate, HitId, HitMap, Rect,
};

const COVER_DEBOUNCE: Duration = Duration::from_millis(120);
const PREVIEW_DEBOUNCE: Duration = Duration::from_millis(350);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectNav {
    None,
    Back,
    Play(usize),
    OpenSettings,
    ToastMods,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowKind {
    Header,
    Set,
    Diff,
}

#[derive(Debug, Clone)]
struct Row {
    kind: RowKind,
    /// set index into `sets`, or unused for header
    set_i: usize,
    /// entry index for Diff rows
    entry_i: Option<usize>,
    label: String,
}

pub struct SelectScene {
    query: String,
    /// When true, typed chars edit the query (click search or press `/`).
    search_focus: bool,
    sort: SetSort,
    group: SetGroup,
    sets: Vec<BeatmapSet>,
    rows: Vec<Row>,
    /// Selected row index in `rows`
    cursor: usize,
    /// Which set is expanded
    expanded: Option<usize>,
    scroll: i32,
    /// Visible list rows (updated each draw).
    list_visible: i32,
    covers: CoverCache,
    cover_path: Option<PathBuf>,
    last_move: Instant,
    toast: Option<(String, Instant)>,
    /// Drag-scroll: start row + whether past click threshold.
    drag_origin_row: Option<i32>,
    drag_scrolling: bool,
    /// Row/diff click deferred until mouse-up (so drag can cancel it).
    pending_list_click: Option<HitId>,
    preview: PreviewPlayer,
    preview_entry: Option<usize>,
    /// Kitty cover sequences to append after canvas flush.
    kitty_extra: String,
    kitty_cover_path: Option<PathBuf>,
}

impl SelectScene {
    pub fn new(entries: &[BeatmapEntry], filter: &str) -> Self {
        let mut s = Self {
            query: filter.to_string(),
            search_focus: !filter.is_empty(),
            sort: SetSort::Artist,
            group: SetGroup::All,
            sets: Vec::new(),
            rows: Vec::new(),
            cursor: 0,
            expanded: None,
            scroll: 0,
            list_visible: 10,
            covers: CoverCache::default(),
            cover_path: None,
            last_move: Instant::now(),
            toast: None,
            drag_origin_row: None,
            drag_scrolling: false,
            pending_list_click: None,
            preview: PreviewPlayer::default(),
            preview_entry: None,
            kitty_extra: String::new(),
            kitty_cover_path: None,
        };
        s.rebuild(entries);
        s
    }

    pub fn stop_preview(&mut self) {
        self.preview.stop();
        self.preview_entry = None;
    }

    pub fn take_kitty_extra(&mut self) -> String {
        std::mem::take(&mut self.kitty_extra)
    }

    pub fn rebuild(&mut self, entries: &[BeatmapEntry]) {
        let filtered: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| self.query.is_empty() || e.matches_query(&self.query))
            .map(|(i, _)| i)
            .collect();
        self.sets = build_sets(entries, &filtered, self.sort);
        self.rebuild_rows(entries);
        if self.cursor >= self.rows.len() {
            self.cursor = self.rows.len().saturating_sub(1);
        }
        if self.rows.is_empty() {
            self.expanded = None;
        }
    }

    fn rebuild_rows(&mut self, entries: &[BeatmapEntry]) {
        self.rows.clear();
        let mut last_artist = String::new();
        for (si, set) in self.sets.iter().enumerate() {
            if self.group == SetGroup::Artist {
                let a = set.artist.to_lowercase();
                if a != last_artist {
                    self.rows.push(Row {
                        kind: RowKind::Header,
                        set_i: si,
                        entry_i: None,
                        label: set.artist.clone(),
                    });
                    last_artist = a;
                }
            }
            self.rows.push(Row {
                kind: RowKind::Set,
                set_i: si,
                entry_i: None,
                label: format!("{} - {}", set.artist, set.title),
            });
            if self.expanded == Some(si) {
                for &di in &set.diffs {
                    let e = &entries[di];
                    self.rows.push(Row {
                        kind: RowKind::Diff,
                        set_i: si,
                        entry_i: Some(di),
                        label: format!(
                            "  [{}K] {}  {:.2}★",
                            e.key_count, e.version, e.stars
                        ),
                    });
                }
            }
        }
    }

    fn selected_entry(&self) -> Option<usize> {
        let row = self.rows.get(self.cursor)?;
        match row.kind {
            RowKind::Diff => row.entry_i,
            RowKind::Set => {
                let set = self.sets.get(row.set_i)?;
                set.diffs.first().copied()
            }
            RowKind::Header => None,
        }
    }

    fn selected_set(&self) -> Option<&BeatmapSet> {
        let row = self.rows.get(self.cursor)?;
        if matches!(row.kind, RowKind::Header) {
            return None;
        }
        self.sets.get(row.set_i)
    }

    fn tick_preview(&mut self, entries: &[BeatmapEntry], music_volume: f32) {
        let Some(ei) = self.selected_entry() else {
            self.stop_preview();
            return;
        };
        if self.last_move.elapsed() < PREVIEW_DEBOUNCE {
            if self.preview_entry != Some(ei) {
                self.preview.stop();
                self.preview_entry = None;
            }
            return;
        }
        if self.preview_entry == Some(ei) {
            return;
        }
        let e = &entries[ei];
        if !e.audio_available() {
            self.stop_preview();
            return;
        }
        self.preview
            .play(&e.audio_path, e.preview_time, music_volume);
        self.preview_entry = Some(ei);
    }

    pub fn draw(
        &mut self,
        canvas: &mut PixelCanvas,
        hits: &mut HitMap,
        entries: &[BeatmapEntry],
        scores: &ScoreBook,
        music_volume: f32,
    ) {
        hits.clear();
        let cols = canvas.cols();
        let rows = canvas.rows();
        canvas.clear_reserved();
        canvas.fill_cells(0, 0, cols - 1, rows - 1, palette::BG);
        self.tick_preview(entries, music_volume);

        let bottom_h = 4;
        let top_h = rows - bottom_h;
        let left_w = (cols * 42 / 100).clamp(24, cols / 2);
        let left = Rect::new(0, 0, left_w, top_h);
        let right = Rect::new(left_w, 0, cols - left_w, top_h);
        let bottom = Rect::new(0, top_h, cols, bottom_h);

        self.draw_left(canvas, left, entries, scores);
        self.draw_right(canvas, hits, right);
        self.draw_bottom(canvas, hits, bottom);

        if let Some((msg, at)) = &self.toast {
            if at.elapsed() < Duration::from_secs(2) {
                draw_panel(
                    canvas,
                    Rect::new(cols / 4, rows / 2 - 1, cols / 2, 3),
                    1,
                    palette::BG_PANEL,
                );
                draw_label(canvas, cols / 4 + 2, rows / 2, msg, palette::GOLD);
            } else {
                self.toast = None;
            }
        }
    }

    fn draw_left(
        &mut self,
        canvas: &mut PixelCanvas,
        area: Rect,
        entries: &[BeatmapEntry],
        scores: &ScoreBook,
    ) {
        draw_panel(canvas, area.shrink(1), 1, palette::BG_PANEL);
        let inner = area.shrink(2);

        let settled = self.last_move.elapsed() >= COVER_DEBOUNCE;
        if settled {
            let next = self.selected_set().and_then(|s| s.cover_path.clone());
            if next != self.cover_path {
                self.cover_path = next;
            }
        }

        let cover_h = ((inner.h * 2) / 5).clamp(12, 22);
        let cover_area = Rect::new(inner.x, inner.y, inner.w, cover_h);
        draw_panel(canvas, cover_area, 1, palette::BG_CARD);
        self.kitty_extra.clear();

        if settled {
            if let Some(path) = self.cover_path.clone() {
                let use_kitty = kitty_image::graphics_supported();
                if use_kitty {
                    let need_tx = self.kitty_cover_path.as_ref() != Some(&path);
                    if need_tx {
                        let px_w = (cover_area.w as u32).saturating_mul(12).max(128);
                        if let Some((tx, _w, _h)) = kitty_image::transmit_cover(&path, px_w) {
                            self.kitty_extra.push_str(&tx);
                            self.kitty_cover_path = Some(path.clone());
                        } else {
                            self.kitty_cover_path = None;
                        }
                    }
                    if self.kitty_cover_path.is_some() {
                        canvas.set_reserved(
                            cover_area.x,
                            cover_area.y,
                            cover_area.x1(),
                            cover_area.y1(),
                        );
                        self.kitty_extra.push_str(&kitty_image::place_cover(
                            cover_area.x,
                            cover_area.y,
                            cover_area.w,
                            cover_area.h,
                        ));
                    } else if let Some(cached) = self.covers.get_or_load(
                        &path,
                        cover_area.w as u16,
                        cover_area.h as u16,
                    ) {
                        cached.blit(
                            canvas,
                            cover_area.x,
                            cover_area.y,
                            cover_area.w,
                            cover_area.h,
                        );
                    }
                } else if let Some(cached) =
                    self.covers
                        .get_or_load(&path, cover_area.w as u16, cover_area.h as u16)
                {
                    cached.blit(
                        canvas,
                        cover_area.x,
                        cover_area.y,
                        cover_area.w,
                        cover_area.h,
                    );
                } else {
                    draw_label(
                        canvas,
                        cover_area.x + 1,
                        cover_area.y + cover_h / 2,
                        "no cover",
                        palette::TEXT_DIM,
                    );
                }
            } else {
                self.kitty_cover_path = None;
                draw_label(
                    canvas,
                    cover_area.x + 1,
                    cover_area.y + cover_h / 2,
                    "no cover",
                    palette::TEXT_DIM,
                );
            }
        } else {
            draw_label(
                canvas,
                cover_area.x + 1,
                cover_area.y + cover_h / 2,
                "…",
                palette::TEXT_DIM,
            );
        }

        let Some(ei) = self.selected_entry() else {
            draw_label(canvas, inner.x, cover_area.y1() + 2, "no selection", palette::TEXT_DIM);
            return;
        };
        let e = &entries[ei];
        let mut y = cover_area.y1() + 2;
        draw_label(
            canvas,
            inner.x,
            y,
            &truncate(&e.title, inner.w as usize),
            palette::TEXT,
        );
        y += 2;
        draw_label(
            canvas,
            inner.x,
            y,
            &truncate(&e.artist, inner.w as usize),
            palette::TEXT_DIM,
        );
        y += 2;
        // osu!-style star rating badge
        let pill = format!("{:.2}★  {}  mapped by {}", e.stars, e.version, e.creator);
        let pill_w = inner.w.min(pill.chars().count() as i32 + 2).max(4);
        draw_panel(
            canvas,
            Rect::new(inner.x, y, pill_w, 1),
            0,
            palette::star_rgb(e.stars),
        );
        draw_label(
            canvas,
            inner.x + 1,
            y,
            &truncate(&pill, (pill_w - 2).max(0) as usize),
            palette::TEXT_ON_LIGHT,
        );
        y += 2;
        let taps = e.note_count.saturating_sub(e.hold_count);
        draw_label(
            canvas,
            inner.x,
            y,
            &format!(
                "{}K   SN {}   LN {}   OD {:.1}",
                e.key_count, taps, e.hold_count, e.overall_difficulty
            ),
            palette::TEXT_DIM,
        );
        y += 3;
        draw_label(canvas, inner.x, y, "Personal Records", palette::ACCENT);
        y += 2;
        let key = map_key_for(&e.osu_path);
        let records = scores.records_for(&key);
        if records.is_empty() {
            draw_label(canvas, inner.x, y, "  no clears yet", palette::TEXT_DIM);
        } else {
            for (i, r) in records.iter().take((inner.y1() - y).max(0) as usize).enumerate() {
                let line = format!(
                    "#{:<2} {:>3} {:>8} {:>5.1}% {}x",
                    i + 1,
                    r.grade,
                    r.score,
                    r.accuracy,
                    r.max_combo
                );
                draw_label(
                    canvas,
                    inner.x,
                    y,
                    &truncate(&line, inner.w as usize),
                    palette::grade_rgb(&r.grade),
                );
                y += 1;
                if y >= inner.y1() {
                    break;
                }
            }
        }
    }

    fn draw_right(&mut self, canvas: &mut PixelCanvas, hits: &mut HitMap, area: Rect) {
        let inner = area.shrink(1);
        // Search + controls
        let search = Rect::new(inner.x, inner.y, inner.w, 2);
        draw_panel(
            canvas,
            search,
            1,
            if self.search_focus {
                palette::BG_CARD_SEL
            } else {
                palette::BG_CARD
            },
        );
        let q = if self.query.is_empty() {
            if self.search_focus {
                "▌ type to search".to_string()
            } else {
                "/  search…".to_string()
            }
        } else if self.search_focus {
            format!("/ {}▌", self.query)
        } else {
            format!("/ {}", self.query)
        };
        draw_label(
            canvas,
            search.x + 1,
            search.y,
            &truncate(&q, (search.w - 2).max(0) as usize),
            palette::TEXT,
        );
        hits.push(HitId::SelectSearch, search);

        let group_label = match self.group {
            SetGroup::All => "Group: All",
            SetGroup::Artist => "Group: Artist",
        };
        draw_button(
            canvas,
            hits,
            HitId::SelectSort,
            Rect::new(inner.x, inner.y + 3, 16, 2),
            self.sort.label(),
            palette::BG_CARD,
            palette::TEXT,
            false,
        );
        draw_button(
            canvas,
            hits,
            HitId::SelectGroup,
            Rect::new(inner.x + 17, inner.y + 3, 16, 2),
            group_label,
            palette::BG_CARD,
            palette::TEXT,
            false,
        );

        let list_y0 = inner.y + 6;
        let list_h = (inner.y1() - list_y0 + 1).max(1);
        self.list_visible = list_h;
        let visible = list_h as usize;
        // Keep cursor in view
        if self.cursor < self.scroll as usize {
            self.scroll = self.cursor as i32;
        }
        if self.cursor >= self.scroll as usize + visible {
            self.scroll = (self.cursor + 1).saturating_sub(visible) as i32;
        }
        self.clamp_scroll();
        let list_rect = Rect::new(inner.x, list_y0, inner.w, list_h);
        hits.push(HitId::SelectList, list_rect);

        let start = self.scroll as usize;
        let end = (start + visible).min(self.rows.len());
        for (vis_i, row_i) in (start..end).enumerate() {
            let row = &self.rows[row_i];
            let y = list_y0 + vis_i as i32;
            let rect = Rect::new(inner.x, y, inner.w, 1);
            let selected = row_i == self.cursor;
            match row.kind {
                RowKind::Header => {
                    draw_label(canvas, rect.x, y, &truncate(&row.label, rect.w as usize), palette::GOLD);
                }
                RowKind::Set => {
                    let bg = if selected {
                        palette::BG_CARD_SEL
                    } else {
                        palette::BG_CARD
                    };
                    let fg = palette::TEXT;
                    draw_panel(canvas, rect, 0, bg);
                    let set = &self.sets[row.set_i];
                    let mark = if self.expanded == Some(row.set_i) {
                        "▾ "
                    } else {
                        "▸ "
                    };
                    let label = format!(
                        "{}{}  ·{}",
                        mark,
                        truncate(
                            &format!("{} - {}", set.artist, set.title),
                            (rect.w - 8).max(4) as usize
                        ),
                        set.diffs.len()
                    );
                    draw_label(
                        canvas,
                        rect.x + 1,
                        y,
                        &truncate(&label, (rect.w - 2) as usize),
                        fg,
                    );
                    hits.push(HitId::SelectRow(row_i as u32), rect);
                }
                RowKind::Diff => {
                    let bg = if selected {
                        palette::BG_DIFF_SEL
                    } else {
                        palette::BG_DIFF
                    };
                    draw_panel(canvas, rect, 0, bg);
                    let fg = if selected {
                        palette::TEXT
                    } else {
                        palette::GREEN
                    };
                    draw_label(
                        canvas,
                        rect.x + 2,
                        y,
                        &truncate(&row.label, (rect.w - 3) as usize),
                        fg,
                    );
                    hits.push(HitId::SelectDiff(row_i as u32), rect);
                }
            }
        }
    }

    fn draw_bottom(&self, canvas: &mut PixelCanvas, hits: &mut HitMap, area: Rect) {
        draw_panel(canvas, area, 0, palette::BG);
        let gap = 2;
        let bw = ((area.w - gap * 5) / 4).max(8);
        let labels = [
            (HitId::SelectBack, "Back", palette::PINK),
            (HitId::SelectMods, "Mods", palette::GREEN),
            (HitId::SelectRandom, "Random", palette::BLUE),
            (HitId::SelectOptions, "Options", palette::PURPLE),
        ];
        let mut x = area.x + gap;
        for (id, label, color) in labels {
            let rect = Rect::new(x, area.y + 1, bw, area.h.saturating_sub(2).max(2));
            draw_button(canvas, hits, id, rect, label, color, palette::TEXT, false);
            x += bw + gap;
        }
    }

    fn scroll_max(&self) -> i32 {
        (self.rows.len() as i32 - self.list_visible).max(0)
    }

    fn clamp_scroll(&mut self) {
        self.scroll = self.scroll.clamp(0, self.scroll_max());
    }

    fn scroll_by(&mut self, delta: i32) {
        self.scroll += delta;
        self.clamp_scroll();
        self.last_move = Instant::now();
    }

    pub fn handle(
        &mut self,
        ev: &ShellEvent,
        hits: &HitMap,
        entries: &[BeatmapEntry],
    ) -> SelectNav {
        match ev {
            ShellEvent::Key(k) => self.handle_key(k, entries),
            ShellEvent::Click { col, row } => {
                self.drag_origin_row = Some(*row as i32);
                self.drag_scrolling = false;
                self.pending_list_click = None;
                match hits.hit(*col as i32, *row as i32) {
                    Some(id @ HitId::SelectRow(_)) | Some(id @ HitId::SelectDiff(_)) => {
                        self.pending_list_click = Some(id);
                        SelectNav::None
                    }
                    _ => self.handle_click(*col as i32, *row as i32, hits, entries),
                }
            }
            ShellEvent::Drag { col: _, row } => {
                let r = *row as i32;
                if let Some(origin) = self.drag_origin_row {
                    let dy = r - origin;
                    if !self.drag_scrolling && dy.abs() >= 1 {
                        self.drag_scrolling = true;
                        self.pending_list_click = None;
                    }
                    if self.drag_scrolling {
                        // Finger moves down → content follows (scroll up).
                        self.scroll_by(-dy);
                        self.drag_origin_row = Some(r);
                    }
                }
                SelectNav::None
            }
            ShellEvent::Release { col, row } => {
                let nav = if !self.drag_scrolling {
                    if let Some(id) = self.pending_list_click.take() {
                        self.apply_list_hit(id, entries)
                    } else {
                        // Tap without drag on empty list area.
                        let _ = (col, row);
                        SelectNav::None
                    }
                } else {
                    SelectNav::None
                };
                self.drag_origin_row = None;
                self.drag_scrolling = false;
                self.pending_list_click = None;
                nav
            }
            ShellEvent::Scroll { delta, .. } => {
                // Wheel: amplify so trackpads feel usable.
                self.scroll_by(*delta * 3);
                SelectNav::None
            }
            _ => SelectNav::None,
        }
    }

    fn handle_key(&mut self, key: &crossterm::event::KeyEvent, entries: &[BeatmapEntry]) -> SelectNav {
        use crossterm::event::KeyModifiers;
        let code = key.code;

        // Ctrl+F focuses search.
        if key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(code, KeyCode::Char('f') | KeyCode::Char('F'))
        {
            self.search_focus = true;
            return SelectNav::None;
        }

        match code {
            KeyCode::Esc => {
                if self.search_focus {
                    self.search_focus = false;
                    return SelectNav::None;
                }
                if !self.query.is_empty() {
                    self.query.clear();
                    self.rebuild(entries);
                    self.cursor = 0;
                    self.last_move = Instant::now();
                    return SelectNav::None;
                }
                SelectNav::Back
            }
            KeyCode::Enter => {
                if self.search_focus {
                    self.search_focus = false;
                    return SelectNav::None;
                }
                self.activate(entries)
            }
            KeyCode::Up => {
                self.search_focus = false;
                if self.cursor > 0 {
                    self.cursor -= 1;
                    self.skip_headers(-1);
                    self.last_move = Instant::now();
                }
                SelectNav::None
            }
            KeyCode::Down => {
                self.search_focus = false;
                if self.cursor + 1 < self.rows.len() {
                    self.cursor += 1;
                    self.skip_headers(1);
                    self.last_move = Instant::now();
                }
                SelectNav::None
            }
            KeyCode::PageUp => {
                self.search_focus = false;
                let step = self.list_visible.max(1);
                self.cursor = self.cursor.saturating_sub(step as usize);
                self.skip_headers(-1);
                self.scroll_by(-step);
                SelectNav::None
            }
            KeyCode::PageDown => {
                self.search_focus = false;
                let step = self.list_visible.max(1) as usize;
                self.cursor = (self.cursor + step).min(self.rows.len().saturating_sub(1));
                self.skip_headers(1);
                self.scroll_by(step as i32);
                SelectNav::None
            }
            KeyCode::Home => {
                self.search_focus = false;
                self.cursor = 0;
                self.skip_headers(1);
                self.scroll = 0;
                self.last_move = Instant::now();
                SelectNav::None
            }
            KeyCode::End => {
                self.search_focus = false;
                self.cursor = self.rows.len().saturating_sub(1);
                self.skip_headers(-1);
                self.scroll = self.scroll_max();
                self.last_move = Instant::now();
                SelectNav::None
            }
            KeyCode::Backspace => {
                if self.search_focus || !self.query.is_empty() {
                    self.search_focus = true;
                    self.query.pop();
                    self.rebuild(entries);
                    self.cursor = 0;
                    self.scroll = 0;
                    self.last_move = Instant::now();
                }
                SelectNav::None
            }
            KeyCode::Char('/') if !self.search_focus => {
                self.search_focus = true;
                SelectNav::None
            }
            KeyCode::Char(ch) => {
                // Always allow typing into search (focus on first char).
                self.search_focus = true;
                if !ch.is_control() {
                    self.query.push(ch);
                    self.rebuild(entries);
                    self.cursor = 0;
                    self.scroll = 0;
                    self.last_move = Instant::now();
                }
                SelectNav::None
            }
            _ => SelectNav::None,
        }
    }

    fn skip_headers(&mut self, dir: i32) {
        while let Some(row) = self.rows.get(self.cursor) {
            if row.kind != RowKind::Header {
                break;
            }
            if dir < 0 {
                if self.cursor == 0 {
                    break;
                }
                self.cursor -= 1;
            } else if self.cursor + 1 < self.rows.len() {
                self.cursor += 1;
            } else {
                break;
            }
        }
    }

    fn handle_click(
        &mut self,
        cx: i32,
        cy: i32,
        hits: &HitMap,
        entries: &[BeatmapEntry],
    ) -> SelectNav {
        match hits.hit(cx, cy) {
            Some(HitId::SelectBack) => SelectNav::Back,
            Some(HitId::SelectMods) => {
                self.toast = Some(("Mods — not available yet".into(), Instant::now()));
                SelectNav::ToastMods
            }
            Some(HitId::SelectRandom) => self.random_play(entries),
            Some(HitId::SelectOptions) => SelectNav::OpenSettings,
            Some(HitId::SelectSearch) => {
                self.search_focus = true;
                SelectNav::None
            }
            Some(HitId::SelectSort) => {
                self.search_focus = false;
                self.sort = self.sort.next();
                self.rebuild(entries);
                SelectNav::None
            }
            Some(HitId::SelectGroup) => {
                self.search_focus = false;
                self.group = match self.group {
                    SetGroup::All => SetGroup::Artist,
                    SetGroup::Artist => SetGroup::All,
                };
                self.rebuild(entries);
                SelectNav::None
            }
            Some(HitId::SelectRow(_)) | Some(HitId::SelectDiff(_)) => {
                // Handled via pending_list_click on release.
                SelectNav::None
            }
            Some(HitId::SelectList) => {
                self.search_focus = false;
                SelectNav::None
            }
            _ => {
                self.search_focus = false;
                SelectNav::None
            }
        }
    }

    fn apply_list_hit(&mut self, id: HitId, entries: &[BeatmapEntry]) -> SelectNav {
        match id {
            HitId::SelectRow(i) => {
                self.search_focus = false;
                let i = i as usize;
                self.cursor = i;
                self.last_move = Instant::now();
                if let Some(Row {
                    kind: RowKind::Set,
                    set_i,
                    ..
                }) = self.rows.get(i).cloned()
                {
                    if self.expanded == Some(set_i) {
                        self.expanded = None;
                    } else {
                        self.expanded = Some(set_i);
                    }
                    self.rebuild_rows(entries);
                    if let Some(pos) = self
                        .rows
                        .iter()
                        .position(|r| r.kind == RowKind::Set && r.set_i == set_i)
                    {
                        self.cursor = pos;
                    }
                }
                SelectNav::None
            }
            HitId::SelectDiff(i) => {
                self.search_focus = false;
                self.cursor = i as usize;
                self.last_move = Instant::now();
                self.activate(entries)
            }
            _ => SelectNav::None,
        }
    }

    fn activate(&mut self, entries: &[BeatmapEntry]) -> SelectNav {
        let Some(row) = self.rows.get(self.cursor).cloned() else {
            return SelectNav::None;
        };
        match row.kind {
            RowKind::Diff => {
                if let Some(ei) = row.entry_i {
                    return SelectNav::Play(ei);
                }
            }
            RowKind::Set => {
                if self.expanded == Some(row.set_i) {
                    if let Some(&ei) = self.sets.get(row.set_i).and_then(|s| s.diffs.first()) {
                        return SelectNav::Play(ei);
                    }
                } else {
                    self.expanded = Some(row.set_i);
                    self.rebuild_rows(entries);
                }
            }
            RowKind::Header => {}
        }
        SelectNav::None
    }

    fn random_play(&mut self, entries: &[BeatmapEntry]) -> SelectNav {
        use std::time::{SystemTime, UNIX_EPOCH};
        let playable: Vec<usize> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.audio_available() && (self.query.is_empty() || e.matches_query(&self.query)))
            .map(|(i, _)| i)
            .collect();
        if playable.is_empty() {
            self.toast = Some(("no playable maps".into(), Instant::now()));
            return SelectNav::None;
        }
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as usize)
            .unwrap_or(0);
        let ei = playable[seed % playable.len()];
        SelectNav::Play(ei)
    }
}
