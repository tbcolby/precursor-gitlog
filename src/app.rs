//! Keys, storage and drawing for Git Log Viewer. Parsing and screen rules are in
//! `gitlog-core`; the LAN import worker is in `net.rs`.

use crate::net::Import;
use gam::menu::Point;
use gam::GlyphStyle;
use gitlog_core::app::{GitApp, Saved, Screen as View, Source};
use gitlog_core::xfer::{failure_text, one_time_code, IMPORT_PORT, MAX_IMPORT_BYTES, TIMEOUT_SECS};
use precursor_appkit::rng::Trng;
use precursor_appkit::screen::Screen;
use precursor_appkit::store::Store;

pub use gitlog_core::app::Action;
pub use precursor_appkit::keys::Key;

/// PDDB dictionary and key for the imported log.
pub const DICT: &str = "gitlog";
const LOG_KEY: &str = "log";
const MARGIN: isize = 6;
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
        let text = String::from_utf8_lossy(&bytes).into_owned();
        match self.core.load_text(&text, Source::Imported) {
            Ok(n) => {
                self.core.import_code = None;
                self.core.status = self.save(&text, n, value >= MAX_IMPORT_BYTES);
            }
            Err(msg) => {
                self.core.import_code = None;
                self.core.screen = View::List;
                self.core.status = msg;
            }
        }
    }

    /// Keep the imported log so it survives a restart. Only runs on a successful import.
    fn save(&mut self, text: &str, n: usize, capped: bool) -> String {
        let cap = if capped { " (input cut at 64 KB)" } else { "" };
        if self.core.read_only {
            return format!("Showing {n} commits; not saved (stored log unreadable){cap}");
        }
        match self.store.save(LOG_KEY, &GitApp::saved_for(text)) {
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
            View::Import => self.draw_import(),
        }
        self.screen.flush();
    }

    fn draw_list(&mut self) {
        let top = self.screen.header(&self.core.title());
        let mut bottom = self.screen.footer(self.core.list_hint());
        let h = self.screen.line_height(GlyphStyle::Small);
        let note = if self.core.status.is_empty() { self.core.selected_meta() } else { self.core.status.clone() };
        if !note.is_empty() {
            bottom -= h + 2;
            self.screen.text_in(
                Point::new(MARGIN, bottom + 2),
                Point::new(self.screen.size().x - MARGIN, bottom + 2 + h),
                GlyphStyle::Small,
                &note,
            );
        }
        if self.core.filtered.is_empty() {
            self.text(top + 8, GlyphStyle::Regular, "No commits match the filter. Backspace clears it.");
            return;
        }
        // The box less the marker in front of the row and the scroll arrow after it.
        let labels = self.core.row_labels((self.screen.size().x - 2 * MARGIN - 34).max(80) as usize);
        self.core.list_rows = self.screen.list(top, bottom, &labels, &self.core.list);
    }

    fn draw_detail(&mut self) {
        let pos = format!("Commit {}/{}", self.core.list.selected + 1, self.core.filtered.len());
        let top = self.screen.header(&pos);
        let bottom = self.screen.footer("↑↓ scroll · ←→ prev/next · Backspace back");
        let h = self.screen.line_height(GlyphStyle::Monospace);
        self.core.detail_rows = (((bottom - top) / h).max(1)) as usize;
        self.core.detail_width = (((self.screen.size().x - 2 * MARGIN - 1) / MONO_W) as usize).max(10);
        self.core.detail_top = self.core.detail_top.min(self.core.max_detail_top());
        let lines = self.core.detail_lines();
        let mut y = top;
        for line in lines.iter().skip(self.core.detail_top).take(self.core.detail_rows) {
            self.screen.text_in(Point::new(MARGIN, y), Point::new(self.screen.size().x - MARGIN, y + h), GlyphStyle::Monospace, line);
            y += h;
        }
        if self.core.detail_top + self.core.detail_rows < lines.len() {
            self.screen.text_in(Point::new(self.screen.size().x - 24, bottom - h), Point::new(self.screen.size().x - 2, bottom), GlyphStyle::Small, "↓");
        }
    }

    fn draw_search(&self) {
        let top = self.screen.header("Filter");
        self.screen.footer("⏎ apply · F3 clear · F4 cancel");
        let y = self.text(top + 4, GlyphStyle::Regular, "Find in hash, refs, author, message:");
        self.text(y + 8, GlyphStyle::Monospace, &self.core.search.display_with_cursor('|'));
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
