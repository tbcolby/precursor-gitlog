//! State machine for Git Log Viewer.
//! States: CommitList, CommitDetail, Search

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use crate::gitlog::{self, Commit};

const KEY_UP: char = '\u{F700}';
const KEY_DOWN: char = '\u{F701}';
const KEY_LEFT: char = '\u{F702}';
const KEY_RIGHT: char = '\u{F703}';
const KEY_ENTER: char = '\u{000D}';
const KEY_BACKSPACE: char = '\u{0008}';
const KEY_MENU: char = '\u{2234}';

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppState { CommitList, CommitDetail, Search }

pub struct GitLogApp {
    pub state: AppState,
    pub needs_redraw: bool,
    pub commits: Vec<Commit>,
    pub filtered: Vec<usize>,
    pub cursor: usize,
    pub scroll: usize,
    pub detail_scroll: usize,
    pub search_buf: String,
    pub error: Option<String>,
}

impl GitLogApp {
    pub fn new() -> Self {
        let commits = gitlog::sample_commits();
        let count = commits.len();
        Self {
            state: AppState::CommitList,
            needs_redraw: true,
            commits,
            filtered: (0..count).collect(),
            cursor: 0,
            scroll: 0,
            detail_scroll: 0,
            search_buf: String::new(),
            error: None,
        }
    }

    pub fn selected_commit(&self) -> Option<&Commit> {
        if self.cursor < self.filtered.len() {
            self.commits.get(self.filtered[self.cursor])
        } else {
            None
        }
    }

    fn apply_filter(&mut self) {
        if self.search_buf.is_empty() {
            self.filtered = (0..self.commits.len()).collect();
        } else {
            self.filtered = Vec::new();
            for (i, c) in self.commits.iter().enumerate() {
                let hay = alloc::format!("{} {} {}", c.message, c.author, c.hash);
                if contains_ci(&hay, &self.search_buf) {
                    self.filtered.push(i);
                }
            }
        }
        self.cursor = 0;
        self.scroll = 0;
    }

    pub fn handle_key(&mut self, key: char) -> bool {
        self.needs_redraw = true;
        match self.state {
            AppState::CommitList => self.key_list(key),
            AppState::CommitDetail => self.key_detail(key),
            AppState::Search => self.key_search(key),
        }
    }

    fn key_list(&mut self, key: char) -> bool {
        match key {
            KEY_MENU => return false,
            KEY_UP => { if self.cursor > 0 { self.cursor -= 1; if self.cursor < self.scroll { self.scroll = self.cursor; } } }
            KEY_DOWN => {
                if !self.filtered.is_empty() && self.cursor < self.filtered.len() - 1 {
                    self.cursor += 1;
                    if self.cursor >= self.scroll + 9 { self.scroll = self.cursor - 8; }
                }
            }
            KEY_ENTER | KEY_RIGHT => {
                if !self.filtered.is_empty() { self.detail_scroll = 0; self.state = AppState::CommitDetail; }
            }
            '/' => { self.search_buf = String::new(); self.state = AppState::Search; }
            _ => {}
        }
        true
    }

    fn key_detail(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT | KEY_BACKSPACE => { self.state = AppState::CommitList; }
            KEY_DOWN => { self.detail_scroll += 1; }
            KEY_UP => { if self.detail_scroll > 0 { self.detail_scroll -= 1; } }
            _ => {}
        }
        true
    }

    fn key_search(&mut self, key: char) -> bool {
        match key {
            KEY_MENU => { self.search_buf = String::new(); self.apply_filter(); self.state = AppState::CommitList; }
            KEY_ENTER => { self.apply_filter(); self.state = AppState::CommitList; }
            KEY_BACKSPACE => { self.search_buf.pop(); }
            c if c >= ' ' && c <= '~' => { self.search_buf.push(c); }
            _ => {}
        }
        true
    }
}

fn contains_ci(haystack: &str, needle: &str) -> bool {
    let h: Vec<char> = haystack.chars().map(|c| to_lower(c)).collect();
    let n: Vec<char> = needle.chars().map(|c| to_lower(c)).collect();
    if n.is_empty() { return true; }
    if n.len() > h.len() { return false; }
    for i in 0..=(h.len() - n.len()) {
        if h[i..i + n.len()] == n[..] { return true; }
    }
    false
}

fn to_lower(c: char) -> char {
    if c >= 'A' && c <= 'Z' { (c as u8 + 32) as char } else { c }
}
