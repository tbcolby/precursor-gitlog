//! Keys, storage and drawing for Git Log Viewer. Parsing and screen rules are in
//! `gitlog-core`; the LAN import worker is in `net.rs`.

use crate::net::Import;
use gam::menu::{PixelColor, Point};
use gam::GlyphStyle;
use gitlog_core::activity::day_text;
use gitlog_core::app::{GitApp, Line, Row, Saved, Screen as View, Source, BY};
use gitlog_core::xfer::{failure_text, one_time_code, IMPORT_PORT, MAX_IMPORT_BYTES, TIMEOUT_SECS};
use gitlog_core::parse::clip_px;
use precursor_appkit::layout::rows_that_fit;
use precursor_appkit::fixed::isqrt;
use precursor_appkit::rng::Trng;
use precursor_appkit::screen::Screen;
use precursor_appkit::store::Store;

pub use gitlog_core::app::Action;
pub use precursor_appkit::keys::Key;

/// PDDB dictionary and key for the imported log.
pub const DICT: &str = "gitlog";
const LOG_KEY: &str = "log";
const MARGIN: isize = 6;
/// Where a commit's words start, right of the line down the side.
const RAIL: isize = 24;
/// Lanes of a graph there is room for.
const LANES: usize = 5;
/// Advance of one Monospace character in pixels.
const MONO_W: isize = 8;

pub struct App {
    screen: Screen,
    store: Store,
    trng: Trng,
    core: GitApp,
    import: Option<Import>,
    next_id: usize,
    self_cid: xous::CID,
    import_op: usize,
}

impl App {
    pub fn new(screen: Screen, store: Store, trng: Trng, self_cid: xous::CID, import_op: usize) -> Self {
        let mut app = Self { screen, store, trng, core: GitApp::new(), import: None, next_id: 1, self_cid, import_op };
        app.reload();
        app
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// (Re)load the stored log. Runs at start and whenever the set of open PDDB bases
    /// changes, so a log from a just-locked basis leaves memory and the screen.
    pub fn reload(&mut self) {
        self.core.read_only = false;
        self.core.status.clear();
        match self.store.load::<Saved>(LOG_KEY) {
            Ok(Some(saved)) => self.core.load_saved(saved),
            Ok(None) => self.core.show_sample(),
            Err(e) => {
                log::error!("couldn't load the saved log: {:?}", e.kind());
                self.core.show_sample();
                self.core.read_only = true;
                self.core.status = "Couldn't read the saved log".into();
            }
        }
    }

    pub fn on_foreground(&mut self) {
        self.screen.refresh_size();
        self.draw();
    }

    /// Cancel a pending import when the app quits.
    pub fn leaving(&mut self) { self.cancel_import(); }

    fn cancel_import(&mut self) {
        if let Some(i) = self.import.take() {
            i.cancel();
        }
    }

    pub fn on_key(&mut self, key: Key) -> Action {
        match self.core.on_key(key) {
            Action::StartImport => {
                self.start_import();
                Action::Stay
            }
            Action::CancelImport => {
                self.cancel_import();
                Action::Stay
            }
            other => other,
        }
    }

    fn start_import(&mut self) {
        if self.import.is_some() {
            return;
        }
        // Fail closed: no random code, no listener.
        let code = match one_time_code(&mut self.trng) {
            Ok(c) => c,
            Err(_) => {
                self.core.status = "TRNG error: import not started".into();
                return;
            }
        };
        let id = self.next_id;
        self.next_id += 1;
        self.import = Some(Import::start(id, code.clone(), self.self_cid, self.import_op));
        self.core.begin_import(code);
    }

    /// The import worker finished. A message from a cancelled import (older id) is ignored.
    pub fn import_done(&mut self, id: usize, ok: bool, value: usize) {
        let Some(import) = self.import.take_if(|i| i.id == id) else { return };
        if !ok {
            self.core.import_failed(failure_text(value));
            return;
        }
        let Some(bytes) = import.take_payload() else {
            self.core.import_failed("nothing received");
            return;
        };
        // No second copy: 64 KB is a lot here.
        let text = String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned());
        match self.core.load(text, Source::Imported) {
            Ok(n) => {
                self.core.import_code = None;
                self.core.status = self.save(n, value >= MAX_IMPORT_BYTES);
            }
            Err(msg) => {
                self.core.import_code = None;
                self.core.screen = View::List;
                self.core.status = msg;
            }
        }
    }

    /// Keep the imported log so it survives a restart. Only runs on a successful import.
    fn save(&mut self, n: usize, capped: bool) -> String {
        let cap = if capped { " (input cut at 64 KB)" } else { "" };
        if self.core.read_only {
            return format!("Showing {n} commits; not saved (stored log unreadable){cap}");
        }
        match self.store.save(LOG_KEY, &self.core.to_save()) {
            Ok(()) => format!("Imported {n} commits{cap}"),
            Err(e) => {
                log::error!("couldn't save the log: {:?}", e.kind());
                format!("Showing {n} commits; save failed{cap}")
            }
        }
    }

    // ---------------------------------------------------------------- drawing

    fn text(&self, y: isize, style: GlyphStyle, text: &str) -> isize {
        let w = self.screen.size().x;
        y + self.screen.text_in(Point::new(MARGIN, y), Point::new(w - MARGIN, y + 300), style, text) + 2
    }

    pub fn draw(&mut self) {
        self.screen.clear();
        match self.core.screen {
            View::List => self.draw_list(),
            View::Detail => self.draw_detail(),
            View::Search => self.draw_search(),
            View::Activity => self.draw_activity(),
            View::Import => self.draw_import(),
        }
        self.screen.flush();
    }

    /// Heights of the two lines of a row, and of the row.
    fn row_heights(&self) -> (isize, isize, isize) {
        let (big, small) = (self.screen.line_height(GlyphStyle::Regular), self.screen.line_height(GlyphStyle::Small));
        (big, small, big + small + 3)
    }

    /// Room for a subject, in pixels.
    fn subject_px(&self) -> usize { (self.screen.size().x - RAIL - MARGIN - 8).max(80) as usize }

    /// One commit: its place on the line down the side, the subject, the rest.
    fn draw_row(&self, y: isize, row: &Row, selected: bool, ends: (bool, bool)) {
        let s = &self.screen;
        let (big, small, h) = self.row_heights();
        let w = s.size().x;
        let lanes: Vec<char> = row.graph.chars().step_by(2).take(LANES).collect();
        let shift = 8 * lanes.len().saturating_sub(1) as isize;
        let left = RAIL + shift;
        s.text_in(Point::new(left, y + 1), Point::new(w - MARGIN - 4, y + 1 + big), GlyphStyle::Regular, &row.subject);
        s.text_in(Point::new(left, y + 1 + big), Point::new(w - MARGIN - 4, y + 1 + big + small), GlyphStyle::Small, &row.meta);
        let mid = y + 1 + big / 2;
        let rail = |x: isize, a: isize, b: isize| s.fill(Point::new(x, a), Point::new(x + 1, b), PixelColor::Dark);
        let mut here = MARGIN + 5;
        for (i, lane) in lanes.iter().enumerate() {
            let x = MARGIN + 5 + 8 * i as isize;
            match lane {
                '*' => here = x,
                '|' => rail(x, y, y + h - 1),
                _ => {}
            }
        }
        // Up to the newer commit and down to the older one.
        rail(here, if ends.0 { mid } else { y }, if ends.1 { mid } else { y + h - 1 });
        let square = |r: isize, c| s.fill(Point::new(here - r, mid - r), Point::new(here + 1 + r, mid + 1 + r), c);
        square(3, PixelColor::Dark);
        if row.merge {
            square(4, PixelColor::Dark);
            square(2, PixelColor::Light);
        }
        if row.tagged {
            // A small flag on its pole.
            let x = here + 5;
            s.fill(Point::new(x, mid - 7), Point::new(x, mid + 4), PixelColor::Dark);
            s.fill_rects((0..4).map(|i| (Point::new(x, mid - 7 + i), Point::new(x + 6 - 2 * (i - 1).abs(), mid - 7 + i))), PixelColor::Dark);
        }
        if selected {
            s.frame(Point::new(left - 4, y - 1), Point::new(w - MARGIN + 2, y + h - 2), 1);
        }
    }

    fn draw_list(&mut self) {
        let top = self.screen.header(&self.core.title()) + 2;
        let mut bottom = self.screen.footer(self.core.list_hint());
        let small = self.screen.line_height(GlyphStyle::Small);
        let note = match (&self.core.filter, self.core.filtered.is_empty()) {
            _ if !self.core.status.is_empty() => self.core.status.clone(),
            (f, false) if f.starts_with(BY) => format!("Only commits by {}", &f[BY.len()..]),
            (f, false) if !f.is_empty() => format!("Only commits with \u{201c}{f}\u{201d}"),
            _ => String::new(),
        };
        if !note.is_empty() {
            bottom -= small + 2;
            let (a, b) = (Point::new(MARGIN, bottom + 1), Point::new(self.screen.size().x - MARGIN, bottom + small));
            self.screen.text_in(a, b, GlyphStyle::Small, &note);
        }
        if self.core.filtered.is_empty() {
            let y = self.text(top + 12, GlyphStyle::Bold, "Nothing matches.");
            self.text(y + 6, GlyphStyle::Regular, &format!("No commit has \u{201c}{}\u{201d} in its hash, names, author or message.\n\nBackspace shows them all again.", self.core.filter));
            return;
        }
        let (_, _, h) = self.row_heights();
        let n = self.core.filtered.len();
        self.core.list_rows = rows_that_fit(bottom - top, h).max(1);
        self.core.list.clamp(n, self.core.list_rows);
        let first = self.core.list.top;
        for (i, row) in self.core.rows(self.subject_px()).iter().enumerate() {
            let y = top + i as isize * h;
            self.draw_row(y, row, first + i == self.core.list.selected, (first + i == 0, first + i + 1 == n));
        }
        self.draw_position(top, top + self.core.list_rows as isize * h - 4, n);
    }

    /// How far down a long list this is.
    fn draw_position(&self, top: isize, bottom: isize, n: usize) {
        let rows = self.core.list_rows;
        if n <= rows {
            return;
        }
        let (all, x) = (bottom - top, self.screen.size().x - 3);
        let size = (all * rows as isize / n as isize).max(12);
        let y = top + (all - size) * self.core.list.top as isize / (n - rows) as isize;
        self.screen.fill(Point::new(x, y), Point::new(x + 1, y + size), PixelColor::Dark);
    }

    fn draw_detail(&mut self) {
        let pos = format!("Commit {} of {}", self.core.list.selected + 1, self.core.filtered.len());
        let top = self.screen.header(&pos);
        let bottom = self.screen.footer("↑↓ scroll · ←→ next one · Backspace back");
        let h = self.screen.line_height(GlyphStyle::Bold).max(self.screen.line_height(GlyphStyle::Monospace)) - 1;
        self.core.detail_rows = (((bottom - top) / h).max(1)) as usize;
        self.core.detail_width = (((self.screen.size().x - 2 * MARGIN - 1) / MONO_W) as usize).max(10);
        let lines = self.core.detail_lines();
        self.core.detail_top = self.core.detail_top.min(lines.len().saturating_sub(self.core.detail_rows));
        let mut y = top;
        for line in lines.iter().skip(self.core.detail_top).take(self.core.detail_rows) {
            let style = match line {
                Line::Subject(_) => GlyphStyle::Bold,
                Line::Fact(_) | Line::Body(_) => GlyphStyle::Monospace,
            };
            if !line.text().is_empty() {
                self.screen.text_in(Point::new(MARGIN, y), Point::new(self.screen.size().x - MARGIN, y + h), style, line.text());
            }
            y += h;
        }
        let w = self.screen.size().x;
        if self.core.detail_top + self.core.detail_rows < lines.len() {
            self.screen.text_in(Point::new(w - 20, bottom - h), Point::new(w - 2, bottom), GlyphStyle::Small, "↓");
        }
    }

    fn draw_search(&mut self) {
        let top = self.screen.header("Find");
        let bottom = self.screen.footer("⏎ keep these · F3 clear · F4 cancel");
        let y = self.text(top + 4, GlyphStyle::Small, "In hash, names, author and message. by:ann for one author.");
        let y = self.text(y + 4, GlyphStyle::Monospace, &self.core.search.display_with_cursor('|'));
        self.screen.line(Point::new(MARGIN, y + 1), Point::new(self.screen.size().x - MARGIN, y + 1));
        let found = match self.core.found.len() {
            0 => "Nothing matches".to_string(),
            1 => "1 commit".to_string(),
            n => format!("{n} commits"),
        };
        let y = self.text(y + 5, GlyphStyle::Small, &found) + 4;
        let (_, _, h) = self.row_heights();
        let rows = self.core.found_rows(rows_that_fit(bottom - y, h), self.subject_px());
        for (i, row) in rows.iter().enumerate() {
            let last = i + 1 == self.core.found.len();
            self.draw_row(y + i as isize * h, row, false, (i == 0, last));
        }
    }

    /// Days against hours as squares that grow, weeks as bars, people as a list.
    fn draw_activity(&mut self) {
        let title = match self.core.activity.commits {
            1 => "1 commit".to_string(),
            n => format!("{n} commits"),
        };
        let top = self.screen.header(&title);
        let bottom = self.screen.footer("↑↓ people · ⏎ their commits · Backspace back");
        let s = &self.screen;
        let a = &self.core.activity;
        let (w, small) = (s.size().x, s.line_height(GlyphStyle::Small));
        let mut y = top + 2;
        if a.timed > 0 {
            let (left, cell, row_h) = (30, (w - 30 - MARGIN) / 24, 15);
            let most = a.busiest_hour().max(3) as i32;
            for (d, name) in ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"].iter().enumerate() {
                s.text_in(Point::new(MARGIN, y + d as isize * row_h - 1), Point::new(left - 2, y + d as isize * row_h + small - 1), GlyphStyle::Small, name);
            }
            let hours = &a.hours;
            let square = move |d: usize, h: usize| {
                let n = hours[d][h] as i32;
                let (cx, cy) = (left + h as isize * cell + cell / 2, y + d as isize * row_h + row_h / 2);
                // The area says how many: the side goes with the root.
                let r = match n {
                    0 => 0,
                    _ => (isqrt((n * 1600 / most) as u64) / 8).clamp(1, 5) as isize,
                };
                (Point::new(cx - r, cy - r), Point::new(cx + r, cy + r))
            };
            s.fill_rects((0..7 * 24).map(|i| square(i / 24, i % 24)), PixelColor::Dark);
            y += 7 * row_h + 2;
            for h in [0, 6, 12, 18] {
                s.text_in(Point::new(left + h * cell, y), Point::new(left + h * cell + 40, y + small), GlyphStyle::Small, &format!("{h}:00"));
            }
            y += small + 2;
        }
        y = s.para(y, y + 4 * small, GlyphStyle::Regular, &a.sentence()) + 2;
        if let (Some(first), Some(last)) = (a.first, a.last) {
            let (tall, step) = (34, (w - 2 * MARGIN) / a.weeks.len().clamp(12, 52) as isize);
            let most = a.weeks.iter().copied().max().unwrap_or(1).max(1) as isize;
            let x0 = w - MARGIN - step * a.weeks.len() as isize;
            s.fill_rects(
                a.weeks.iter().enumerate().filter(|(_, &n)| n > 0).map(|(i, &n)| {
                    let x = x0 + i as isize * step;
                    (Point::new(x, y + tall - (n as isize * tall / most).max(2)), Point::new(x + step - 2, y + tall))
                }),
                PixelColor::Dark,
            );
            s.line(Point::new(MARGIN, y + tall + 1), Point::new(w - MARGIN, y + tall + 1));
            y += tall + 4;
            let line = if a.weeks.len() < 2 { day_text(last) } else { format!("By week, {} to {}", day_text(first), day_text(last)) };
            s.text_in(Point::new(MARGIN, y), Point::new(w - MARGIN, y + small), GlyphStyle::Small, &line);
            y += small + 4;
        }
        let row_h = s.line_height(GlyphStyle::Regular) + 4;
        let rows = rows_that_fit(bottom - y, row_h).max(1);
        let most = a.people.first().map_or(1, |p| p.1).max(1) as isize;
        let shown = self.core.people.visible_range(a.people.len(), rows);
        for (i, (name, n)) in a.people.iter().enumerate().skip(shown.start).take(shown.len()) {
            let y0 = y + (i - shown.start) as isize * row_h;
            s.text_in(Point::new(MARGIN + 4, y0 + 1), Point::new(180, y0 + row_h - 2), GlyphStyle::Regular, &clip_px(name, 160));
            let long = (w - 240) * *n as isize / most;
            s.fill(Point::new(186, y0 + 6), Point::new(186 + long.max(2), y0 + row_h - 8), PixelColor::Dark);
            s.text_right(Point::new(w - MARGIN - 4, y0 + 3), 44, GlyphStyle::Small, &n.to_string());
            if i == self.core.people.selected {
                s.frame(Point::new(MARGIN - 1, y0 - 1), Point::new(w - MARGIN, y0 + row_h - 2), 1);
            }
        }
        self.core.people_rows = rows;
    }

    fn draw_import(&self) {
        let top = self.screen.header("Import a git log");
        let bottom = self.screen.footer("Backspace: cancel and stop listening");
        let code = self.core.import_code.clone().unwrap_or_default();
        let s = &self.screen;
        let y = s.para(top, bottom, GlyphStyle::Small, "One-time code:");
        let y = s.para(y, bottom, GlyphStyle::ExtraLarge, &code);
        let y = s.para(y, bottom, GlyphStyle::Small, "On a computer on the same network, in a git repository:");
        let y = s.para(y, bottom, GlyphStyle::Monospace, &format!("(echo {code}; git log) | nc <ip> {IMPORT_PORT}"));
        let y = s.para(y, bottom, GlyphStyle::Small, "<ip> is this device's address, in its network settings.");
        let y = s.para(
            y,
            bottom,
            GlyphStyle::Small,
            &format!("Waits up to {} minutes; up to {} KB. `git log --oneline` works too.", TIMEOUT_SECS / 60, MAX_IMPORT_BYTES / 1024),
        );
        s.para(y, bottom, GlyphStyle::Small, "Not encrypted: the code and the log cross the network in plain text.");
    }
}
