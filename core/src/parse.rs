//! `git log` parser.
//!
//! Understands the default (medium) format, `--format=fuller`, `--stat` and
//! `-p` output (the extra sections are skipped), and `--oneline`. Lines are
//! matched at column 0, so message text such as `    commit to the new
//! approach` or `    Date: was wrong` is never mistaken for a header.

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

fn hhmm(t: &str) -> Option<String> {
    let mut p = t.split(':');
    let (h, m) = (num(p.next()?)?, num(p.next()?)?);
    (h < 24 && m < 60).then(|| format!("{h:02}:{m:02}"))
}

/// Turn git's date formats into `YYYY-MM-DD HH:MM` (or `YYYY-MM-DD`):
/// default (`Thu Nov 20 14:02:11 2026 -0800`), iso (`2026-11-20 14:02:11 -0800`,
/// also with `T`), rfc2822 (`Thu, 20 Nov 2026 14:02:11 -0800`) and short
/// (`2026-11-20`). Anything else (unix, relative, raw) is returned clipped to 24 characters.
/// The time zone is dropped, not applied.
pub fn normalize_date(raw: &str) -> String {
    let raw = raw.trim();
    // ISO-like.
    let iso: Vec<&str> = raw.split([' ', 'T']).filter(|p| !p.is_empty()).collect();
    if let Some(first) = iso.first() {
        let mut d = first.split('-');
        if let (Some(y), Some(m), Some(day), None) = (d.next(), d.next(), d.next(), d.next()) {
            if let (Some(y), Some(m), Some(day)) = (num(y), num(m), num(day)) {
                if y > 999 && (1..=12).contains(&m) && (1..=31).contains(&day) {
                    return match iso.get(1).and_then(|t| hhmm(t)) {
                        Some(t) => format!("{y:04}-{m:02}-{day:02} {t}"),
                        None => format!("{y:04}-{m:02}-{day:02}"),
                    };
                }
            }
        }
    }
    let tok: Vec<&str> = raw.split_whitespace().collect();
    // Default: Thu Nov 20 14:02:11 2026 [-0800]
    if tok.len() >= 5 {
        if let (Some(m), Some(day), Some(t), Some(y)) = (month_number(tok[1]), num(tok[2]), hhmm(tok[3]), num(tok[4])) {
            if (1..=31).contains(&day) && y > 999 {
                return format!("{y:04}-{m:02}-{day:02} {t}");
            }
        }
    }
    // RFC 2822: Thu, 20 Nov 2026 14:02:11 -0800
    if tok.len() >= 5 {
        if let (Some(day), Some(m), Some(y), Some(t)) = (num(tok[1]), month_number(tok[2]), num(tok[3]), hhmm(tok[4])) {
            if (1..=31).contains(&day) && y > 999 {
                return format!("{y:04}-{m:02}-{day:02} {t}");
            }
        }
    }
    clip(raw, 24)
}

fn is_hash(s: &str, min: usize) -> bool { (min..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit()) }

/// Rough width in pixels of `c` in the device's Regular font, erring wide.
fn char_px(c: char) -> usize {
    match c {
        'i' | 'j' | 'l' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' | '(' | ')' | '[' | ']' | ' ' => 5,
        'f' | 't' | 'r' | '-' | '/' | '"' => 6,
        'm' | 'w' | 'M' | 'W' | '@' | '%' => 13,
        c if c.is_ascii_uppercase() || c == '&' => 10,
        c if (c as u32) < 0x250 => 9,
        _ => 17,
    }
}

/// Cut to about `px` pixels of Regular text, adding `…` when something was dropped.
pub fn clip_px(s: &str, px: usize) -> String {
    if s.chars().map(char_px).sum::<usize>() <= px {
        return s.to_string();
    }
    let mut left = px.saturating_sub(13); // the ellipsis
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

#[derive(PartialEq, Eq, Clone, Copy)]
enum Mode {
    Headers,
    Message,
    /// Stat or diff output after a message: skipped until the next `commit`.
    Trailer,
}

/// Parse `git log` text. Returns an empty vector if nothing looks like a log.
/// Stops after [`MAX_COMMITS`].
pub fn parse_git_log(raw: &str) -> Vec<Commit> {
    let has_medium = raw.lines().any(|l| l.strip_prefix("commit ").and_then(|r| hash_refs_rest(r, 4)).is_some());
    if has_medium {
        parse_medium(raw)
    } else {
        parse_oneline(raw)
    }
}

fn finish(c: &mut Option<(Commit, Vec<String>)>, out: &mut Vec<Commit>) {
    if let Some((mut commit, lines)) = c.take() {
        // As git does it: the subject is the whole first paragraph on one line.
        let mut it = lines.iter().map(|l| l.as_str()).skip_while(|l| l.trim().is_empty());
        let subject: Vec<&str> = it.by_ref().take_while(|l| !l.trim().is_empty()).map(str::trim).collect();
        commit.subject = subject.join(" ");
        commit.body = it.collect::<Vec<_>>().join("\n").trim_matches('\n').trim_end().to_string();
        out.push(commit);
    }
}

fn parse_medium(raw: &str) -> Vec<Commit> {
    let mut out = Vec::new();
    let mut cur: Option<(Commit, Vec<String>)> = None;
    let mut mode = Mode::Headers;
    for line in raw.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if let Some(rest) = line.strip_prefix("commit ") {
            if let Some((hash, refs, _)) = hash_refs_rest(rest, 4) {
                finish(&mut cur, &mut out);
                if out.len() >= MAX_COMMITS {
                    return out;
                }
                let mut c = Commit::new(hash, "", "", "");
                c.refs = refs;
                cur = Some((c, Vec::new()));
                mode = Mode::Headers;
                continue;
            }
        }
        let Some((commit, msg)) = cur.as_mut() else { continue };
        match mode {
            Mode::Headers => {
                if let Some(v) = line.strip_prefix("Author:") {
                    let (a, e) = split_author(v);
                    commit.author = a;
                    commit.email = e;
                } else if let Some(v) = line.strip_prefix("Date:") {
                    commit.date = v.trim().to_string();
                } else if let Some(v) = line.strip_prefix("AuthorDate:") {
                    commit.date = v.trim().to_string();
                } else if let Some(v) = line.strip_prefix("Merge:") {
                    commit.merge = v.trim().to_string();
                } else if line.trim().is_empty() {
                    mode = Mode::Message;
                }
            }
            Mode::Message => {
                if let Some(text) = line.strip_prefix("    ").or_else(|| line.strip_prefix('\t')) {
                    msg.push(text.trim_end().to_string());
                } else if line.trim().is_empty() {
                    msg.push(String::new());
                } else {
                    mode = Mode::Trailer;
                }
            }
            Mode::Trailer => {}
        }
    }
    finish(&mut cur, &mut out);
    out
}

fn parse_oneline(raw: &str) -> Vec<Commit> {
    let mut out = Vec::new();
    // `abc1234 (fix) the parser` is a subject, unless this log is decorated at
    // all: then HEAD or a tag shows up somewhere. (Git adds no decorations to
    // piped output unless told to.)
    let decorated = raw.lines().filter_map(|l| hash_refs_rest(l, 7)).any(|(_, refs, _)| {
        refs.split(", ").any(|r| r == "HEAD" || r.starts_with("HEAD -> ") || r.starts_with("tag: "))
    });
    for line in raw.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        // Graph characters (`--graph`) before the hash are not handled: lines must start with it.
        if let Some((hash, refs, subject)) = hash_refs_rest(line, 7) {
            if subject.is_empty() && refs.is_empty() {
                continue; // a bare hash is more likely a hash list than a log
            }
            let mut c = Commit::new(hash, "", "", "");
            if decorated {
                c.refs = refs;
                c.subject = subject.trim().to_string();
            } else {
                c.subject = line[hash.len()..].trim().to_string();
            }
            out.push(c);
            if out.len() >= MAX_COMMITS {
                break;
            }
        }
    }
    out
}
