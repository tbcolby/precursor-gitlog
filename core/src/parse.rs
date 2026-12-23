//! `git log` parser.
//!
//! Understands the default (medium) format, `--format=fuller`, `--stat` and
//! `-p` output (the extra sections are skipped), and `--oneline`. Lines are
//! matched at column 0, so message text such as `    commit to the new
//! approach` or `    Date: was wrong` is never mistaken for a header. The lines
//! `--graph` draws in front of either are kept with the commit.

use precursor_appkit_core::date::Date;

/// Largest log the app will hold.
pub const MAX_COMMITS: usize = 2000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit {
    pub hash: String,
    /// Ref decorations such as `HEAD -> main, tag: v1` (without parentheses).
    pub refs: String,
    pub author: String,
    pub email: String,
    /// As git printed it; see [`Commit::date_short`].
    pub date: String,
    /// `Merge:` header of merge commits.
    pub merge: String,
    pub subject: String,
    /// Message after the subject line, paragraphs separated by blank lines.
    pub body: String,
    /// What `--graph` drew in front of it, such as `| *`.
    pub graph: String,
}

/// Cut at `max` characters, adding `…` when something was dropped.
pub fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max.saturating_sub(1)).collect();
    out.push('…');
    out
}

impl Commit {
    pub fn new(hash: &str, author_line: &str, date: &str, message: &str) -> Self {
        let (author, email) = split_author(author_line);
        let mut lines = message.lines();
        let subject = lines.next().unwrap_or("").trim().to_string();
        let body = lines.collect::<Vec<_>>().join("\n").trim().to_string();
        Commit {
            hash: hash.to_string(),
            refs: String::new(),
            author,
            email,
            date: date.to_string(),
            merge: String::new(),
            subject,
            body,
            graph: String::new(),
        }
    }

    /// First 7 characters of the hash (never splits a UTF-8 sequence).
    pub fn short_hash(&self) -> String { self.hash.chars().take(7).collect() }

    /// `abc1234 Subject…`, with the subject clipped to `max_subject` characters.
    pub fn summary(&self, max_subject: usize) -> String {
        format!("{} {}", self.short_hash(), clip(&self.subject, max_subject))
    }

    /// Author name, or the email if git printed no name.
    pub fn author_name(&self) -> &str {
        if self.author.is_empty() {
            &self.email
        } else {
            &self.author
        }
    }

    /// `YYYY-MM-DD HH:MM` when git's date can be read, otherwise the original text clipped.
    pub fn date_short(&self) -> String { normalize_date(&self.date) }

    /// The message: subject, a blank line, body.
    pub fn message(&self) -> String {
        if self.body.is_empty() {
            self.subject.clone()
        } else {
            format!("{}\n\n{}", self.subject, self.body)
        }
    }

    /// Lowercased text searched by the filter.
    fn haystack(&self) -> String {
        format!("{}\n{}\n{}\n{}\n{}\n{}", self.hash, self.refs, self.author, self.email, self.subject, self.body)
            .to_lowercase()
    }

    /// Case-insensitive match against hash, refs, author, email and message.
    pub fn matches(&self, needle_lower: &str) -> bool { self.haystack().contains(needle_lower) }
}

fn split_author(s: &str) -> (String, String) {
    let s = s.trim();
    match (s.find('<'), s.rfind('>')) {
        (Some(a), Some(b)) if a < b => (s[..a].trim().to_string(), s[a + 1..b].trim().to_string()),
        _ => (s.to_string(), String::new()),
    }
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

fn month_number(s: &str) -> Option<u32> {
    let l = s.to_ascii_lowercase();
    MONTHS.iter().position(|m| *m == l).map(|i| i as u32 + 1)
}

fn num(s: &str) -> Option<u32> {
    (!s.is_empty() && s.len() <= 4 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten()
}

fn hhmm(t: &str) -> Option<(u32, u32)> {
    let mut p = t.split(':');
    let (h, m) = (num(p.next()?)?, num(p.next()?)?);
    (h < 24 && m < 60).then_some((h, m))
}

/// Year, month, day, and hour and minute if there are any.
pub type When = (u32, u32, u32, Option<(u32, u32)>);

/// Read git's date formats: default (`Thu Nov 20 14:02:11 2026 -0800`), iso
/// (`2026-11-20 14:02:11 -0800`, also with `T`), rfc2822 (`Thu, 20 Nov 2026 14:02:11
/// -0800`) and short (`2026-11-20`). The time zone is dropped, not applied: this is
/// what the author's own clock said.
pub fn read_date(raw: &str) -> Option<When> {
    let raw = raw.trim();
    let ok = |y: u32, m: u32, d: u32| y > 999 && Date::new(y as i32, m as u8, d as u8).is_some();
    // ISO-like.
    let mut iso = raw.split([' ', 'T']).filter(|p| !p.is_empty());
    if let Some(first) = iso.next() {
        let mut d = first.split('-');
        if let (Some(y), Some(m), Some(day), None) = (d.next(), d.next(), d.next(), d.next()) {
            if let (Some(y), Some(m @ 1..=12), Some(day @ 1..=31)) = (num(y), num(m), num(day)) {
                return ok(y, m, day).then(|| (y, m, day, iso.next().and_then(hhmm)));
            }
        }
    }
    let mut t = raw.split_whitespace();
    let tok: [&str; 5] = [t.next()?, t.next()?, t.next()?, t.next()?, t.next()?];
    let (y, m, day, time) = match month_number(tok[1]) {
        Some(m) => (num(tok[4])?, m, num(tok[2])?, hhmm(tok[3])?),
        None => (num(tok[3])?, month_number(tok[2])?, num(tok[1])?, hhmm(tok[4])?),
    };
    (day < 32 && ok(y, m, day)).then_some((y, m, day, Some(time)))
}

/// `YYYY-MM-DD HH:MM` (or `YYYY-MM-DD`). A date [`read_date`] can't read (unix,
/// relative, raw) is returned clipped to 24 characters.
pub fn normalize_date(raw: &str) -> String {
    match read_date(raw) {
        Some((y, m, d, Some((h, min)))) => format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}"),
        Some((y, m, d, None)) => format!("{y:04}-{m:02}-{d:02}"),
        None => clip(raw.trim(), 24),
    }
}

fn is_hash(s: &str, min: usize) -> bool { (min..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit()) }

/// Widths of ` ` to `~` in the device's Regular font, one hex digit each.
const REGULAR: &[u8; 95] = b"51375781335525156266766666124546876665566166576666667679555252382555554551351955555545595653136";

/// Width in pixels of `c` in the Regular font, with the gap after it.
fn char_px(c: char) -> usize {
    match (c as usize).checked_sub(32).and_then(|i| REGULAR.get(i)) {
        Some(d) => (*d as char).to_digit(16).unwrap_or(10) as usize + 1,
        None if (c as u32) < 0x250 => 9, // accented letters: erring wide
        None if c == '…' => 8,
        None => 17,
    }
}

/// Cut to `px` pixels of Regular text, adding `…` when something was dropped.
pub fn clip_px(s: &str, px: usize) -> String {
    if s.chars().map(char_px).sum::<usize>() <= px {
        return s.to_string();
    }
    let mut left = px.saturating_sub(char_px('…'));
    let mut out = String::new();
    for c in s.chars() {
        let w = char_px(c);
        if w > left {
            break;
        }
        left -= w;
        out.push(c);
    }
    out.truncate(out.trim_end().len());
    out.push('…');
    out
}

/// Is `s` what git prints between the parentheses: `HEAD -> main, tag: v1, origin/main`?
/// Ref names have no spaces, so most other text in parentheses isn't.
fn is_decoration(s: &str) -> bool {
    s.split(", ").all(|r| {
        let name = r.strip_prefix("HEAD -> ").or_else(|| r.strip_prefix("tag: ")).unwrap_or(r);
        !name.is_empty() && !name.contains(' ')
    })
}

/// Split `abc123 (HEAD -> main) rest` into hash, decorations and the rest.
fn hash_refs_rest(line: &str, min_hash: usize) -> Option<(&str, String, &str)> {
    let line = line.trim_end();
    let (hash, rest) = match line.split_once(' ') {
        Some((h, r)) => (h, r.trim_start()),
        None => (line, ""),
    };
    if !is_hash(hash, min_hash) {
        return None;
    }
    if let Some(inner) = rest.strip_prefix('(') {
        // A ref name can hold parentheses, so the end is one followed by a space or nothing.
        let close = inner.match_indices(')').map(|(i, _)| i).find(|&i| matches!(inner[i + 1..].chars().next(), None | Some(' ')));
        if let Some(close) = close.filter(|&i| is_decoration(&inner[..i])) {
            return Some((hash, inner[..close].to_string(), inner[close + 1..].trim_start()));
        }
    }
    Some((hash, String::new(), rest))
}

/// Length of the lines `git log --graph` draws in front of a commit: `* `, `| * `, `*   `.
/// `None` if this isn't the line with the commit's own star.
fn graph_width(line: &str) -> Option<usize> {
    if !line.starts_with(['*', '|']) {
        return None;
    }
    let width = line.find(|c: char| !matches!(c, '*' | '|' | '/' | '\\' | '_' | '-' | '.' | ' '))?;
    let drawn = &line[..width];
    // Four spaces and it is a message that has a star in it.
    (drawn.contains('*') && drawn.ends_with(' ') && !drawn.contains("    ")).then_some(width)
}

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
enum Kind {
    /// `commit <hash>` headers with the message below.
    Medium { graph: bool },
    /// `<hash> subject`. A decorated log has ref names in parentheses.
    Oneline { decorated: bool },
}

/// A whole log. It keeps the text and where each commit starts in it, and reads a
/// commit when it is asked for: 2000 of them taken apart would not fit in an app's memory.
#[derive(Debug)]
pub struct Log {
    text: String,
    /// Byte offsets of the commits, and of the end of the last one.
    starts: Vec<u32>,
    kind: Kind,
}

impl Log {
    /// `None` if nothing in it looks like a log. Keeps the first [`MAX_COMMITS`].
    pub fn parse(text: String) -> Option<Log> {
        let mut log = Log { text, starts: Vec::new(), kind: Kind::Medium { graph: false } };
        log.kind = log.guess_kind();
        let mut at = 0;
        for line in log.text.split_inclusive('\n') {
            if log.starts_commit(line.trim_end_matches(['\n', '\r'])) {
                log.starts.push(at as u32);
                if log.starts.len() > MAX_COMMITS {
                    return Some(log);
                }
            }
            at += line.len();
        }
        if log.starts.is_empty() {
            return None;
        }
        log.starts.push(at as u32);
        Some(log)
    }

    fn guess_kind(&self) -> Kind {
        let is_header = |l: &str| l.strip_prefix("commit ").and_then(|r| hash_refs_rest(r, 4)).is_some();
        let mut graph = false;
        for l in self.text.lines() {
            if is_header(l) {
                return Kind::Medium { graph: false };
            }
            graph = graph || graph_width(l).is_some_and(|w| is_header(&l[w..]));
        }
        if graph {
            return Kind::Medium { graph: true };
        }
        // `abc1234 (fix) the parser` is a subject, unless this log is decorated at
        // all: then HEAD or a tag shows up somewhere. (Git adds no decorations to
        // piped output unless told to.)
        let decorated = self.text.lines().filter_map(|l| hash_refs_rest(&l[graph_width(l).unwrap_or(0)..], 7)).any(|(_, refs, _)| {
            refs.split(", ").any(|r| r == "HEAD" || r.starts_with("HEAD -> ") || r.starts_with("tag: "))
        });
        Kind::Oneline { decorated }
    }

    fn starts_commit(&self, line: &str) -> bool {
        match self.kind {
            Kind::Medium { graph } => {
                let line = if graph { graph_width(line).map_or("", |w| &line[w..]) } else { line };
                line.strip_prefix("commit ").and_then(|r| hash_refs_rest(r, 4)).is_some()
            }
            // A bare hash is more likely a hash list than a log.
            Kind::Oneline { .. } => {
                hash_refs_rest(&line[graph_width(line).unwrap_or(0)..], 7).is_some_and(|(_, refs, subject)| !subject.is_empty() || !refs.is_empty())
            }
        }
    }

    pub fn len(&self) -> usize { self.starts.len().saturating_sub(1) }

    pub fn is_empty(&self) -> bool { self.len() == 0 }

    /// The text as it was received.
    pub fn text(&self) -> &str { &self.text }

    pub fn get(&self, i: usize) -> Option<Commit> {
        let chunk = self.text.get(*self.starts.get(i)? as usize..*self.starts.get(i + 1)? as usize)?;
        match self.kind {
            Kind::Medium { .. } => read_medium(chunk),
            Kind::Oneline { decorated } => read_oneline(chunk, decorated),
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = Commit> + '_ { (0..self.len()).filter_map(|i| self.get(i)) }
}

/// Every commit of a log at once.
pub fn parse_git_log(raw: &str) -> Vec<Commit> { Log::parse(raw.to_string()).map_or(Vec::new(), |l| l.iter().collect()) }

#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Headers,
    Message,
    /// Stat or diff output after a message: skipped until the next `commit`.
    Trailer,
}

/// One commit, from its `commit` line to the next.
fn read_medium(chunk: &str) -> Option<Commit> {
    let mut lines = chunk.lines().map(|l| l.strip_suffix('\r').unwrap_or(l));
    let first = lines.next()?;
    let graph = graph_width(first).unwrap_or(0);
    let (hash, refs, _) = hash_refs_rest(first[graph..].strip_prefix("commit ")?, 4)?;
    let mut commit = Commit::new(hash, "", "", "");
    commit.refs = refs;
    commit.graph = first[..graph].trim_end().to_string();
    let mut msg: Vec<&str> = Vec::new();
    let mut mode = Mode::Headers;
    for line in lines {
        // The graph's lines run down beside every line of the commit.
        let line = line.get(graph..).unwrap_or("");
        match mode {
            Mode::Headers => {
                if let Some(v) = line.strip_prefix("Author:") {
                    (commit.author, commit.email) = split_author(v);
                } else if let Some(v) = line.strip_prefix("Date:").or_else(|| line.strip_prefix("AuthorDate:")) {
                    commit.date = v.trim().to_string();
                } else if let Some(v) = line.strip_prefix("Merge:") {
                    commit.merge = v.trim().to_string();
                } else if line.trim().is_empty() {
                    mode = Mode::Message;
                }
            }
            Mode::Message => {
                if let Some(text) = line.strip_prefix("    ").or_else(|| line.strip_prefix('\t')) {
                    msg.push(text.trim_end());
                } else if line.trim().is_empty() {
                    msg.push("");
                } else {
                    mode = Mode::Trailer;
                }
            }
            Mode::Trailer => break,
        }
    }
    // As git does it: the subject is the whole first paragraph on one line.
    let mut it = msg.iter().copied().skip_while(|l| l.trim().is_empty());
    let subject: Vec<&str> = it.by_ref().take_while(|l| !l.trim().is_empty()).map(str::trim).collect();
    commit.subject = subject.join(" ");
    commit.body = it.collect::<Vec<_>>().join("\n").trim_matches('\n').trim_end().to_string();
    Some(commit)
}

fn read_oneline(chunk: &str, decorated: bool) -> Option<Commit> {
    let line = chunk.lines().next()?;
    let line = line.strip_suffix('\r').unwrap_or(line);
    let graph = graph_width(line).unwrap_or(0);
    let line_after = &line[graph..];
    let (hash, refs, subject) = hash_refs_rest(line_after, 7)?;
    let mut c = Commit::new(hash, "", "", "");
    c.graph = line[..graph].trim_end().to_string();
    if decorated {
        c.refs = refs;
        c.subject = subject.trim().to_string();
    } else {
        c.subject = line_after[hash.len()..].trim().to_string();
    }
    Some(c)
}
