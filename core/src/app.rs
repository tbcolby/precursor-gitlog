//! Screen state machine. The shell maps device keys to `Key`, calls
//! [`GitApp::on_key`], performs the returned [`Action`], and draws the fields.

use crate::activity::{day_text, Activity};
use crate::parse::{clip, clip_px, read_date, Commit, Log};
use crate::sample::SAMPLE_LOG;
use precursor_appkit_core::keys::Key;
use precursor_appkit_core::layout::ListState;
use precursor_appkit_core::text::{wrap, TextField};
use precursor_appkit_core::date::{weekday_name, Date};
use serde::{Deserialize, Serialize};

/// Stored-format version for [`Saved`].
pub const SAVED_VERSION: u32 = 1;
/// Longest filter text.
pub const MAX_FILTER: usize = 40;
/// In front of a filter: only the author's name counts.
pub const BY: &str = "by:";

/// The imported log as kept in the PDDB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub version: u32,
    /// The log text exactly as received (UTF-8, lossily decoded).
    pub text: String,
}

/// [`Saved`] for writing, without a second copy of the text.
#[derive(Debug, Serialize)]
pub struct SavedRef<'a> {
    pub version: u32,
    pub text: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    List,
    Detail,
    Search,
    /// When the work happened and who did it.
    Activity,
    Import,
}

/// What the shell must do after a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Stay,
    Leave,
    /// Generate a one-time code and start the LAN import (then call [`GitApp::begin_import`]).
    StartImport,
    /// Stop the import listener.
    CancelImport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The built-in demo log.
    Sample,
    /// A log that was imported and saved.
    Imported,
}

/// One commit as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub subject: String,
    /// Hash, names of branches and tags, author, day.
    pub meta: String,
    pub merge: bool,
    pub tagged: bool,
    /// What `--graph` drew, or nothing.
    pub graph: String,
}

/// A line of the detail screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line {
    Subject(String),
    Fact(String),
    Body(String),
}

impl Line {
    pub fn text(&self) -> &str {
        match self {
            Line::Subject(s) | Line::Fact(s) | Line::Body(s) => s,
        }
    }
}

pub struct GitApp {
    pub screen: Screen,
    pub source: Source,
    pub log: Option<Log>,
    /// Numbers of the commits that pass the filter.
    pub filtered: Vec<u16>,
    /// Matches of the text being typed on the filter screen, and that text.
    pub found: Vec<u16>,
    found_for: String,
    pub activity: Activity,
    pub people: ListState,
    pub people_rows: usize,
    pub list: ListState,
    pub list_rows: usize,
    /// Applied filter text (empty = none).
    pub filter: String,
    pub search: TextField,
    pub detail_top: usize,
    pub detail_rows: usize,
    pub detail_width: usize,
    pub status: String,
    pub import_code: Option<String>,
    /// Set when a stored log couldn't be used: importing still shows the log but doesn't save over it.
    pub read_only: bool,
}

/// Space and B turn pages, G goes to the end, as in the pager git itself uses.
fn paging(c: char) -> Option<isize> {
    match c {
        ' ' => Some(1),
        'b' | 'B' => Some(-1),
        'g' => Some(-3000),
        'G' => Some(3000),
        _ => None,
    }
}

/// One line less than a screenful, to keep your place.
fn page(rows: usize) -> isize { rows.saturating_sub(1).max(1) as isize }

impl Default for GitApp {
    fn default() -> Self { Self::new() }
}

impl GitApp {
    pub fn new() -> Self {
        let mut a = Self {
            screen: Screen::List,
            source: Source::Sample,
            log: None,
            filtered: Vec::new(),
            found: Vec::new(),
            found_for: String::new(),
            activity: Activity::default(),
            people: ListState::default(),
            people_rows: 5,
            list: ListState::default(),
            list_rows: 8,
            filter: String::new(),
            search: TextField::with_max(MAX_FILTER),
            detail_top: 0,
            detail_rows: 12,
            detail_width: 40,
            status: String::new(),
            import_code: None,
            read_only: false,
        };
        a.show_sample();
        a
    }

    /// Show the built-in demo log.
    pub fn show_sample(&mut self) { self.load(SAMPLE_LOG.to_string(), Source::Sample).ok(); }

    /// Read log text. On success it replaces the current log and the count is
    /// returned; on failure nothing changes.
    pub fn load(&mut self, text: String, source: Source) -> Result<usize, String> {
        let log = Log::parse(text).ok_or("That isn't a git log. Send what git log prints.")?;
        let n = log.len();
        self.log = Some(log);
        self.source = source;
        self.filter.clear();
        self.search.clear();
        self.activity = Activity::default();
        self.detail_top = 0;
        self.screen = Screen::List;
        self.apply_filter();
        Ok(n)
    }

    /// How many commits the log has.
    pub fn total(&self) -> usize { self.log.as_ref().map_or(0, Log::len) }

    /// The log's text, for saving.
    pub fn to_save(&self) -> SavedRef<'_> {
        SavedRef { version: SAVED_VERSION, text: self.log.as_ref().map_or("", Log::text) }
    }

    /// Apply a stored log (from the PDDB). A newer-version record is refused and blocks saving.
    pub fn load_saved(&mut self, saved: Saved) {
        if saved.version > SAVED_VERSION {
            self.read_only = true;
            self.status = "Saved log is from a newer version".into();
            return;
        }
        match self.load(saved.text, Source::Imported) {
            Ok(_) => {}
            Err(_) => {
                self.read_only = true;
                self.status = "Saved log couldn't be read".into();
            }
        }
    }

    pub fn saved_for(text: &str) -> Saved { Saved { version: SAVED_VERSION, text: text.to_string() } }

    fn matching(&self, needle: &str, among: Option<&[u16]>) -> Vec<u16> {
        let needle = needle.trim().to_lowercase();
        let all = 0..self.total() as u16;
        if let Some(name) = needle.strip_prefix(BY).map(str::trim).filter(|n| !n.is_empty()) {
            // Someone called exactly that, or else everyone whose name has it in it.
            let by = |test: &dyn Fn(&str) -> bool| -> Vec<u16> {
                all.clone().filter(|&i| self.commit(i).is_some_and(|c| test(&c.author_name().to_lowercase()))).collect()
            };
            let exact = by(&|n| n == name);
            return if exact.is_empty() { by(&|n| n.contains(name)) } else { exact };
        }
        let hit = |i: &u16| needle.is_empty() || self.commit(*i).is_some_and(|c| c.matches(&needle));
        match among {
            Some(v) => v.iter().copied().filter(hit).collect(),
            None => all.filter(hit).collect(),
        }
    }

    /// The user's filter, applied.
    fn apply_filter(&mut self) {
        self.filtered = self.matching(&self.filter, None);
        self.list = ListState::default();
    }

    /// Show every commit again, staying on the one that was chosen.
    fn clear_filter(&mut self) {
        let at = self.filtered.get(self.list.selected).copied();
        self.filter.clear();
        self.search.clear();
        self.apply_filter();
        self.list.step(at.unwrap_or(0) as isize, self.filtered.len(), self.list_rows);
    }

    /// Bring `found` up to date with what has been typed.
    fn look(&mut self) {
        let text = self.search.as_str().to_string();
        if text == self.found_for && !text.is_empty() {
            return;
        }
        // One more letter can only leave fewer of them.
        let narrower = !text.starts_with(BY) && !self.found_for.trim().is_empty() && text.starts_with(&self.found_for);
        let found = self.matching(&text, narrower.then_some(self.found.as_slice()));
        self.found = found;
        self.found_for = text;
    }

    fn commit(&self, i: u16) -> Option<Commit> { self.log.as_ref()?.get(i as usize) }

    pub fn selected_commit(&self) -> Option<Commit> { self.commit(*self.filtered.get(self.list.selected)?) }

    pub fn title(&self) -> String {
        let total = self.total();
        let tag = if self.source == Source::Sample { " (sample)" } else { "" };
        if self.filter.is_empty() {
            format!("Git Log: {total}{tag}")
        } else {
            format!("Git Log: {} of {total}{tag}", self.filtered.len())
        }
    }

    fn row(&self, i: u16) -> Option<Row> {
        let c = self.commit(i)?;
        let mut meta = c.short_hash();
        let names: Vec<&str> = c.refs.split(", ").map(|r| r.trim_start_matches("HEAD -> ").trim_start_matches("tag: ")).filter(|r| !r.is_empty()).collect();
        let day = read_date(&c.date).and_then(|(y, m, d, _)| Date::new(y as i32, m as u8, d as u8)).map(day_text);
        for part in [clip(&names.join(", "), 16), clip(c.author_name(), 18), day.unwrap_or_else(|| c.date_short())] {
            if !part.is_empty() {
                meta.push_str(" · ");
                meta.push_str(&part);
            }
        }
        Some(Row { subject: c.subject, meta, merge: !c.merge.is_empty(), tagged: !names.is_empty(), graph: c.graph })
    }

    /// The rows on screen, their subjects cut to about `px` pixels: a full log is
    /// 2000 of them, redrawn on every key.
    pub fn rows(&self, px: usize) -> Vec<Row> {
        let seen = self.list.visible_range(self.filtered.len(), self.list_rows);
        self.cut_rows(&self.filtered[seen], px)
    }

    /// The first few matches of what is being typed.
    pub fn found_rows(&self, n: usize, px: usize) -> Vec<Row> { self.cut_rows(&self.found[..n.min(self.found.len())], px) }

    fn cut_rows(&self, which: &[u16], px: usize) -> Vec<Row> {
        let cut = |i: &u16| self.row(*i).map(|r| Row { subject: clip_px(&r.subject, px), ..r });
        which.iter().filter_map(cut).collect()
    }

    /// Key hints for the list.
    pub fn list_hint(&self) -> &'static str {
        match (self.filter.is_empty(), self.source) {
            (false, _) => "⏎ open · / find · A activity · Backspace show all",
            (true, Source::Sample) => "⏎ open · / find · A activity · F1 import yours",
            (true, Source::Imported) => "⏎ open · / find · A activity · F1 import · F3 sample",
        }
    }

    /// The detail screen, wrapped to `detail_width` characters.
    pub fn detail_lines(&self) -> Vec<Line> {
        let Some(c) = self.selected_commit() else { return Vec::new() };
        let w = self.detail_width;
        let mut out: Vec<Line> = Vec::new();
        let subject = if c.subject.is_empty() { "(no message)" } else { c.subject.as_str() };
        // Bold letters are wider than the fixed ones the width is counted in.
        out.extend(wrap(subject, w * 9 / 10).into_iter().map(Line::Subject));
        out.push(Line::Fact(String::new()));
        let mut fact = |s: String| out.extend(wrap(&s, w).into_iter().map(Line::Fact));
        fact(c.hash.clone());
        if !c.author.is_empty() || !c.email.is_empty() {
            let who = if c.email.is_empty() { c.author.clone() } else { format!("{} <{}>", c.author, c.email) };
            fact(format!("by {}", who.trim()));
        }
        if !c.date.is_empty() {
            let day = read_date(&c.date).and_then(|(y, m, d, _)| Date::new(y as i32, m as u8, d as u8));
            fact(format!("on {}{}", day.map_or(String::new(), |d| format!("{} ", weekday_name(d))), c.date_short()));
        }
        if !c.refs.is_empty() {
            fact(format!("refs: {}", c.refs));
        }
        if !c.merge.is_empty() {
            fact(format!("merge of {}", c.merge.replacen(' ', " and ", 1)));
        }
        if !c.body.is_empty() {
            out.push(Line::Body(String::new()));
            out.extend(wrap(&c.body, w).into_iter().map(Line::Body));
        }
        out
    }

    pub fn max_detail_top(&self) -> usize { self.detail_lines().len().saturating_sub(self.detail_rows) }

    /// The shell started listening; show the code.
    pub fn begin_import(&mut self, code: String) {
        self.import_code = Some(code);
        self.screen = Screen::Import;
    }

    /// An import ended without a usable log.
    pub fn import_failed(&mut self, why: &str) {
        self.import_code = None;
        self.screen = Screen::List;
        self.status = format!("Import failed: {why}");
    }

    pub fn on_key(&mut self, key: Key) -> Action {
        match self.screen {
            Screen::List => self.key_list(key),
            Screen::Detail => self.key_detail(key),
            Screen::Search => self.key_search(key),
            Screen::Activity => self.key_activity(key),
            Screen::Import => self.key_import(key),
        }
    }

    fn key_list(&mut self, key: Key) -> Action {
        self.status.clear();
        let len = self.filtered.len();
        match key {
            Key::F(4) => return Action::Leave,
            Key::Backspace => {
                if self.filter.is_empty() {
                    return Action::Leave;
                }
                self.clear_filter();
            }
            Key::Up => self.list.step(-1, len, self.list_rows),
            Key::Down => self.list.step(1, len, self.list_rows),
            Key::Char(c) if paging(c).is_some() => self.list.step(paging(c).unwrap_or(0) * page(self.list_rows), len, self.list_rows),
            Key::Char('a') | Key::Char('A') => {
                let shown = self.filtered.iter().filter_map(|&i| self.commit(i));
                self.activity = Activity::of(shown);
                self.people = ListState::default();
                self.screen = Screen::Activity;
            }
            Key::Enter | Key::Right => {
                if len > 0 {
                    self.detail_top = 0;
                    self.screen = Screen::Detail;
                }
            }
            Key::F(2) | Key::Char('/') => {
                self.search.set(&self.filter.clone());
                self.found_for.clear();
                self.look();
                self.screen = Screen::Search;
            }
            Key::F(1) | Key::Char('i') | Key::Char('I') => return Action::StartImport,
            Key::F(3) => {
                if self.source == Source::Imported {
                    self.show_sample();
                }
            }
            _ => {}
        }
        Action::Stay
    }

    fn key_detail(&mut self, key: Key) -> Action {
        let len = self.filtered.len();
        match key {
            Key::F(4) | Key::Backspace | Key::Char('q') => self.screen = Screen::List,
            Key::Up => self.detail_top = self.detail_top.saturating_sub(1),
            Key::Down => self.detail_top = (self.detail_top + 1).min(self.max_detail_top()),
            Key::Char(c) if paging(c).is_some() => {
                let to = self.detail_top as isize + paging(c).unwrap_or(0) * page(self.detail_rows);
                self.detail_top = to.clamp(0, self.max_detail_top() as isize) as usize;
            }
            Key::Left | Key::Right => {
                let delta = if key == Key::Left { -1 } else { 1 };
                self.list.step(delta, len, self.list_rows);
                self.detail_top = 0;
            }
            _ => {}
        }
        Action::Stay
    }

    fn key_search(&mut self, key: Key) -> Action {
        match key {
            Key::F(4) => self.screen = Screen::List,
            Key::Backspace => {
                if self.search.is_empty() {
                    self.screen = Screen::List;
                } else {
                    self.search.backspace();
                    self.look();
                }
            }
            Key::Enter => {
                self.filter = self.search.as_str().trim().to_string();
                self.look();
                self.filtered = core::mem::take(&mut self.found);
                self.list = ListState::default();
                self.screen = Screen::List;
            }
            Key::Left => self.search.left(),
            Key::Right => self.search.right(),
            Key::F(3) => {
                self.search.clear();
                self.look();
            }
            Key::Char(c) if !c.is_control() => {
                if self.search.insert(c) {
                    self.look();
                }
            }
            _ => {}
        }
        Action::Stay
    }

    fn key_activity(&mut self, key: Key) -> Action {
        let n = self.activity.people.len();
        match key {
            Key::Up => self.people.step(-1, n, self.people_rows),
            Key::Down => self.people.step(1, n, self.people_rows),
            Key::Enter => {
                if let Some((name, _)) = self.activity.people.get(self.people.selected) {
                    self.filter = format!("{BY}{name}");
                    self.search.set(&self.filter);
                    self.apply_filter();
                }
                self.screen = Screen::List;
            }
            k if k.is_back() || matches!(k, Key::Char('a' | 'A')) => self.screen = Screen::List,
            _ => {}
        }
        Action::Stay
    }

    fn key_import(&mut self, key: Key) -> Action {
        if key.is_back() || key == Key::Char('q') {
            self.import_code = None;
            self.screen = Screen::List;
            self.status = "Import cancelled".into();
            return Action::CancelImport;
        }
        Action::Stay
    }
}
