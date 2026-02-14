//! Git log parser and sample data.

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;

/// A parsed git commit.
pub struct Commit {
    pub hash: String,
    pub author: String,
    pub date: String,
    pub message: String,
}

impl Commit {
    pub fn new(hash: &str, author: &str, date: &str, message: &str) -> Self {
        Self {
            hash: String::from(hash),
            author: String::from(author),
            date: String::from(date),
            message: String::from(message),
        }
    }

    /// First 7 chars of hash.
    pub fn short_hash(&self) -> &str {
        if self.hash.len() >= 7 { &self.hash[..7] } else { &self.hash }
    }

    /// One-line summary: "abc1234 Fix the thing..."
    pub fn summary(&self) -> String {
        let max_msg = 30;
        let msg = if self.message.len() > max_msg {
            let mut s = String::from(&self.message[..max_msg]);
            s.push_str("...");
            s
        } else {
            self.message.clone()
        };
        alloc::format!("{} {}", self.short_hash(), msg)
    }

    /// Extract just the name from "Name <email>".
    pub fn author_name(&self) -> &str {
        if let Some(pos) = self.author.find('<') {
            let name = self.author[..pos].trim();
            if !name.is_empty() { return name; }
        }
        &self.author
    }

    /// Short date: first 10 chars (YYYY-MM-DD).
    pub fn short_date(&self) -> &str {
        if self.date.len() >= 10 { &self.date[..10] } else { &self.date }
    }
}

/// Parse raw `git log` output into commits.
pub fn parse_git_log(raw: &str) -> Vec<Commit> {
    let mut commits = Vec::new();
    let mut hash = String::new();
    let mut author = String::new();
    let mut date = String::new();
    let mut message = String::new();
    let mut in_message = false;

    for line in raw.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("commit ") {
            if !hash.is_empty() {
                commits.push(Commit::new(&hash, &author, &date, message.trim()));
                message = String::new();
            }
            hash = String::from(rest.trim());
            author = String::new();
            date = String::new();
            in_message = false;
        } else if let Some(rest) = trimmed.strip_prefix("Author: ") {
            author = String::from(rest.trim());
        } else if let Some(rest) = trimmed.strip_prefix("Date: ") {
            date = String::from(rest.trim());
        } else if !hash.is_empty() && trimmed.is_empty() && !author.is_empty() && !in_message {
            in_message = true;
        } else if in_message && !trimmed.is_empty() {
            if !message.is_empty() { message.push(' '); }
            message.push_str(trimmed);
        }
    }
    if !hash.is_empty() {
        commits.push(Commit::new(&hash, &author, &date, message.trim()));
    }
    commits
}

/// 10 sample commits for demo purposes.
pub fn sample_commits() -> Vec<Commit> {
    let mut c = Vec::new();
    c.push(Commit::new("a1b2c3d4e5f6789", "Tyler Colby <tyler@colbysdatamovers.com>", "2026-02-13 09:15", "Add git log viewer for Precursor"));
    c.push(Commit::new("b2c3d4e5f6a7890", "Tyler Colby <tyler@colbysdatamovers.com>", "2026-02-12 16:42", "Fix scroll bounds in commit list"));
    c.push(Commit::new("c3d4e5f6a7b8901", "Alice Chen <alice@example.com>", "2026-02-11 14:30", "Implement detail view with word wrap"));
    c.push(Commit::new("d4e5f6a7b8c9012", "Bob Martinez <bob@example.com>", "2026-02-10 11:05", "Add keyboard navigation for list"));
    c.push(Commit::new("e5f6a7b8c9d0123", "Tyler Colby <tyler@colbysdatamovers.com>", "2026-02-09 08:20", "Set up Cargo.toml with Xous deps"));
    c.push(Commit::new("f6a7b8c9d0e1234", "Carol Zhang <carol@example.com>", "2026-02-08 17:55", "Add header and footer helpers"));
    c.push(Commit::new("a7b8c9d0e1f2345", "Tyler Colby <tyler@colbysdatamovers.com>", "2026-02-07 13:10", "Parse git log into Commit structs"));
    c.push(Commit::new("b8c9d0e1f2a3456", "Dave Wilson <dave@example.com>", "2026-02-06 10:00", "Initial project skeleton"));
    c.push(Commit::new("c9d0e1f2a3b4567", "Tyler Colby <tyler@colbysdatamovers.com>", "2026-02-05 09:30", "Add search/filter by keyword"));
    c.push(Commit::new("d0e1f2a3b4c5678", "Eve Adams <eve@example.com>", "2026-02-04 15:45", "Implement commit diff placeholder"));
    c
}
