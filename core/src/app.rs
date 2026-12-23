//! Screen state machine. The shell maps device keys to `Key`, calls
//! [`GitApp::on_key`], performs the returned [`Action`], and draws the fields.

use crate::parse::{clip, clip_px, parse_git_log, Commit};
use crate::sample::SAMPLE_LOG;
use precursor_appkit_core::keys::Key;
use precursor_appkit_core::layout::ListState;
use precursor_appkit_core::text::{wrap, TextField};
use serde::{Deserialize, Serialize};

/// Stored-format version for [`Saved`].
pub const SAVED_VERSION: u32 = 1;
/// Longest filter text.
pub const MAX_FILTER: usize = 24;

/// The imported log as kept in the PDDB.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Saved {
    pub version: u32,
    /// The log text exactly as received (UTF-8, lossily decoded).
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    List,
    Detail,
    Search,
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

pub struct GitApp {
    pub screen: Screen,
    pub source: Source,
    pub commits: Vec<Commit>,
    /// Indices into `commits` that pass the filter.
    pub filtered: Vec<usize>,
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

impl Default for GitApp {
    fn default() -> Self { Self::new() }
}

impl GitApp {
    pub fn new() -> Self {
        let mut a = Self {
            screen: Screen::List,
            source: Source::Sample,
            commits: Vec::new(),
            filtered: Vec::new(),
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
    pub fn show_sample(&mut self) {
        self.set_commits(parse_git_log(SAMPLE_LOG), Source::Sample);
    }

    fn set_commits(&mut self, commits: Vec<Commit>, source: Source) {
        self.commits = commits;
        self.source = source;
        self.filter.clear();
        self.search.clear();
        self.detail_top = 0;
        self.screen = Screen::List;
        self.apply_filter();
    }

    /// Parse log text. On success the commits replace the current ones and the count is
    /// returned; on failure nothing changes.
    pub fn load_text(&mut self, text: &str, source: Source) -> Result<usize, String> {
        let commits = parse_git_log(text);
        if commits.is_empty() {
            return Err("No commits found (send `git log` or `git log --oneline` output)".into());
        }
        let n = commits.len();
        self.set_commits(commits, source);
        Ok(n)
    }

    /// Apply a stored log (from the PDDB). A newer-version record is refused and blocks saving.
    pub fn load_saved(&mut self, saved: Saved) {
        if saved.version > SAVED_VERSION {
            self.read_only = true;
            self.status = "Saved log is from a newer version".into();
            return;
        }
        match self.load_text(&saved.text, Source::Imported) {
            Ok(_) => {}
            Err(_) => {
                self.read_only = true;
                self.status = "Saved log couldn't be read".into();
            }
        }
    }

    pub fn saved_for(text: &str) -> Saved { Saved { version: SAVED_VERSION, text: text.to_string() } }

    /// The user's filter, applied.
    fn apply_filter(&mut self) {
        let needle = self.filter.trim().to_lowercase();
        self.filtered = (0..self.commits.len()).filter(|&i| needle.is_empty() || self.commits[i].matches(&needle)).collect();
        self.list = ListState::default();
    }

    pub fn selected_commit(&self) -> Option<&Commit> { self.filtered.get(self.list.selected).and_then(|&i| self.commits.get(i)) }

    pub fn title(&self) -> String {
        let total = self.commits.len();
        let tag = if self.source == Source::Sample { " (sample)" } else { "" };
        if self.filter.is_empty() {
            format!("Git Log: {total}{tag}")
        } else {
            format!("Git Log: {} of {total}{tag}", self.filtered.len())
        }
    }

    /// List rows, cut to about `px` pixels. Only the ones on screen are made
    /// (the rest are empty): a full log is 2000 rows, redrawn on every key.
    pub fn row_labels(&self, px: usize) -> Vec<String> {
        let seen = self.list.top..self.list.top + self.list_rows.max(24) + 1;
        let label = |(n, &i): (usize, &usize)| match self.commits.get(i) {
            Some(c) if seen.contains(&n) => clip_px(&format!("{} {}", c.short_hash(), c.subject), px),
            _ => String::new(),
        };
        self.filtered.iter().enumerate().map(label).collect()
    }

    /// Key hints for the list.
    pub fn list_hint(&self) -> &'static str {
        match (self.filter.is_empty(), self.source) {
            (false, _) => "↑↓ · ⏎ open · / find · Backspace show all · F4 quit",
            (true, Source::Sample) => "↑↓ · ⏎ open · / find · F1 import your own · F4 quit",
            (true, Source::Imported) => "↑↓ · ⏎ open · / find · F1 import · F3 sample · F4 quit",
        }
    }

    /// Author and date of the selected commit, for the line under the list.
    pub fn selected_meta(&self) -> String {
        match self.selected_commit() {
            Some(c) => {
                let d = c.date_short();
                match (c.author_name().is_empty(), d.is_empty()) {
                    (false, false) => format!("{} · {}", clip(c.author_name(), 20), d),
                    (false, true) => clip(c.author_name(), 30),
                    (true, false) => d,
                    (true, true) => String::new(),
                }
            }
            None => String::new(),
        }
    }

    /// The detail screen text, wrapped to `detail_width` characters.
    pub fn detail_lines(&self) -> Vec<String> {
        let Some(c) = self.selected_commit() else { return Vec::new() };
        let w = self.detail_width;
        let mut out = Vec::new();
        out.extend(wrap(&c.hash, w));
        if !c.refs.is_empty() {
            out.extend(wrap(&format!("refs: {}", c.refs), w));
        }
        if !c.merge.is_empty() {
            out.extend(wrap(&format!("merge: {}", c.merge), w));
        }
        if !c.author.is_empty() || !c.email.is_empty() {
            let who = if c.email.is_empty() { c.author.clone() } else { format!("{} <{}>", c.author, c.email) };
            out.extend(wrap(&format!("by {}", who.trim()), w));
        }
        if !c.date.is_empty() {
            let short = c.date_short();
            out.extend(wrap(&format!("on {short}"), w));
        }
        out.push(String::new());
        out.extend(wrap(&c.message(), w));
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
                self.filter.clear();
                self.search.clear();
                self.apply_filter();
            }
            Key::Up => self.list.step(-1, len, self.list_rows),
            Key::Down => self.list.step(1, len, self.list_rows),
            Key::Enter | Key::Right => {
                if len > 0 {
                    self.detail_top = 0;
                    self.screen = Screen::Detail;
                }
            }
            Key::F(2) | Key::Char('/') => {
                self.search.set(&self.filter.clone());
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
                }
            }
            Key::Enter => {
                self.filter = self.search.as_str().trim().to_string();
                self.apply_filter();
                self.screen = Screen::List;
            }
            Key::Left => self.search.left(),
            Key::Right => self.search.right(),
            Key::F(3) => self.search.clear(),
            Key::Char(c) if !c.is_control() => {
                self.search.insert(c);
            }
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
