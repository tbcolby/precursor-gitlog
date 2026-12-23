use crate::app::{Action, GitApp, Saved, Screen, Source, SAVED_VERSION};
use crate::parse::{clip, clip_px, normalize_date, parse_git_log, Commit, MAX_COMMITS};
use crate::sample::SAMPLE_LOG;
use precursor_appkit_core::keys::Key;

// Real `git log` output shapes (hashes and people invented).
const MEDIUM: &str = "\
commit 9fceb02d0ae598e95dc970b74767f19372d61af8 (HEAD -> main, origin/main, tag: v1.2)
Author: Ada Lovelace <ada@example.org>
Date:   Fri Nov 20 14:02:11 2026 -0800

    Fix the thing in parser

    The first paragraph explains why.
    It continues on a second line.

    Second paragraph.

    Signed-off-by: Ada Lovelace <ada@example.org>

commit 1f2e3d4c5b6a79880123456789abcdef01234567
Merge: 1111111 2222222
Author: Grace Hopper <grace@example.org>
Date:   Thu Nov 19 09:00:00 2026 +0100

    Merge branch 'feature'

commit abcdef0123456789abcdef0123456789abcdef01
Author: Zoë Müller <zoe@example.org>
Date:   Wed Nov 18 23:59:59 2026 +0000

    Ünïcode subject: 日本語のコミット
";

#[test]
fn medium_format() {
    let c = parse_git_log(MEDIUM);
    assert_eq!(c.len(), 3);
    assert_eq!(c[0].hash, "9fceb02d0ae598e95dc970b74767f19372d61af8");
    assert_eq!(c[0].refs, "HEAD -> main, origin/main, tag: v1.2");
    assert_eq!(c[0].author, "Ada Lovelace");
    assert_eq!(c[0].email, "ada@example.org");
    assert_eq!(c[0].date, "Fri Nov 20 14:02:11 2026 -0800");
    assert_eq!(c[0].subject, "Fix the thing in parser");
    assert_eq!(
        c[0].body,
        "The first paragraph explains why.\nIt continues on a second line.\n\nSecond paragraph.\n\nSigned-off-by: Ada Lovelace <ada@example.org>"
    );
    assert_eq!(c[1].merge, "1111111 2222222");
    assert_eq!(c[1].subject, "Merge branch 'feature'");
    assert_eq!(c[1].body, "");
    assert_eq!(c[2].author, "Zoë Müller");
    assert_eq!(c[2].subject, "Ünïcode subject: 日本語のコミット");
}

#[test]
fn hash_is_split_from_decorations() {
    // Audit: ref decorations stayed in the hash.
    let c = parse_git_log(MEDIUM);
    assert!(!c[0].hash.contains(' ') && !c[0].hash.contains('('));
    assert_eq!(c[0].short_hash(), "9fceb02");
}

#[test]
fn message_lines_that_look_like_headers_stay_in_the_message() {
    // Audit: an indented "commit ..." line began a bogus commit, "Date:" overwrote the date.
    let log = "\
commit aaaaaaa1111111111111111111111111111111aa
Author: A <a@example.org>
Date:   Mon Jan 5 10:00:00 2026 +0000

    Rework the approach

    commit to the new approach
    Date: was wrong before
    Author: nobody <nobody@example.org>
    commit deadbeef is the old one

commit bbbbbbb2222222222222222222222222222222bb
Author: B <b@example.org>
Date:   Sun Jan 4 10:00:00 2026 +0000

    Second
";
    let c = parse_git_log(log);
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].date, "Mon Jan 5 10:00:00 2026 +0000");
    assert_eq!(c[0].author, "A");
    assert!(c[0].body.contains("commit to the new approach"));
    assert!(c[0].body.contains("Date: was wrong before"));
    assert!(c[0].body.contains("commit deadbeef is the old one"));
    assert_eq!(c[1].subject, "Second");
}

#[test]
fn fuller_format() {
    let log = "\
commit 0123456789abcdef0123456789abcdef01234567
Author:     Ada Lovelace <ada@example.org>
AuthorDate: Fri Nov 20 14:02:11 2026 -0800
Commit:     Charles Babbage <cb@example.org>
CommitDate: Fri Nov 20 15:00:00 2026 -0800

    Fuller format

";
    let c = parse_git_log(log);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].author, "Ada Lovelace");
    assert_eq!(c[0].date_short(), "2026-11-20 14:02");
    assert_eq!(c[0].subject, "Fuller format");
}

#[test]
fn stat_and_patch_output_is_skipped() {
    let log = "\
commit 1111111aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
Author: A <a@example.org>
Date:   Mon Jan 5 10:00:00 2026 +0000

    Change things

 src/main.rs | 4 ++--
 1 file changed, 2 insertions(+), 2 deletions(-)

diff --git a/src/main.rs b/src/main.rs
index 83db48f..bf2a6c1 100644
--- a/src/main.rs
+++ b/src/main.rs
@@ -1,3 +1,3 @@
     fn main() {
-    old();
+    new();
     }

commit 2222222bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb
Author: B <b@example.org>
Date:   Sun Jan 4 10:00:00 2026 +0000

    Previous
";
    let c = parse_git_log(log);
    assert_eq!(c.len(), 2);
    assert_eq!(c[0].subject, "Change things");
    assert_eq!(c[0].body, "");
    assert_eq!(c[1].subject, "Previous");
}

#[test]
fn oneline_format() {
    let log = "\
9fceb02 (HEAD -> main, tag: v1) Fix the thing
1f2e3d4 Add a feature
abcdef0 Ünïcode ok
";
    let c = parse_git_log(log);
    assert_eq!(c.len(), 3);
    assert_eq!(c[0].hash, "9fceb02");
    assert_eq!(c[0].refs, "HEAD -> main, tag: v1");
    assert_eq!(c[0].subject, "Fix the thing");
    assert_eq!(c[1].refs, "");
    assert_eq!(c[1].subject, "Add a feature");
    assert_eq!(c[2].subject, "Ünïcode ok");
    assert_eq!(c[0].author, "");
    assert_eq!(c[0].date_short(), "");
}

#[test]
fn oneline_full_length_hashes() {
    let c = parse_git_log("9fceb02d0ae598e95dc970b74767f19372d61af8 Subject\n");
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].subject, "Subject");
}

#[test]
fn not_a_log() {
    assert!(parse_git_log("").is_empty());
    assert!(parse_git_log("hello world\nthis is not a log\n").is_empty());
    // Ordinary words that are valid hex are too short or not followed by a log shape.
    assert!(parse_git_log("decade ago\nfaded away\n").is_empty());
    // A bare list of hashes is not a log.
    assert!(parse_git_log("9fceb02\n1f2e3d4\n").is_empty());
    assert!(parse_git_log("\n\n\n").is_empty());
    assert!(parse_git_log("commit\ncommit \ncommit zzzz\n").is_empty());
}

#[test]
fn crlf_input() {
    let log = MEDIUM.replace('\n', "\r\n");
    let c = parse_git_log(&log);
    assert_eq!(c.len(), 3);
    assert_eq!(c[0].subject, "Fix the thing in parser");
    assert_eq!(c[0].date, "Fri Nov 20 14:02:11 2026 -0800");
    assert!(!c[0].body.contains('\r'));
    let one = parse_git_log("9fceb02 Subject\r\n1f2e3d4 Other\r\n");
    assert_eq!(one[0].subject, "Subject");
}

#[test]
fn text_before_the_first_commit_is_ignored() {
    let log = format!("$ git log\nsome noise\n\n{MEDIUM}");
    assert_eq!(parse_git_log(&log).len(), 3);
}

#[test]
fn missing_trailing_newline_and_empty_message() {
    let log = "commit aaaaaaa1111111111111111111111111111111aa\nAuthor: A <a@example.org>\nDate:   Mon Jan 5 10:00:00 2026 +0000";
    let c = parse_git_log(log);
    assert_eq!(c.len(), 1);
    assert_eq!(c[0].subject, "");
    assert_eq!(c[0].author, "A");
}

#[test]
fn commit_count_is_capped() {
    let mut log = String::new();
    for i in 0..MAX_COMMITS + 50 {
        log.push_str(&format!("commit {i:040x}\nAuthor: A <a@example.org>\nDate:   2026-01-01\n\n    n{i}\n\n"));
    }
    let c = parse_git_log(&log);
    assert_eq!(c.len(), MAX_COMMITS);
    assert_eq!(c[MAX_COMMITS - 1].subject, format!("n{}", MAX_COMMITS - 1));
    let one: String = (0..MAX_COMMITS + 50).map(|i| format!("{i:07x} s{i}\n")).collect();
    assert_eq!(parse_git_log(&one).len(), MAX_COMMITS);
}

#[test]
fn author_forms() {
    let c = Commit::new("abcdef0", "Name With Spaces <n@example.org>", "", "s");
    assert_eq!((c.author.as_str(), c.email.as_str()), ("Name With Spaces", "n@example.org"));
    let c = Commit::new("abcdef0", "<only@example.org>", "", "s");
    assert_eq!(c.author, "");
    assert_eq!(c.author_name(), "only@example.org");
    let c = Commit::new("abcdef0", "No Email", "", "s");
    assert_eq!((c.author.as_str(), c.email.as_str()), ("No Email", ""));
}

// ---- audit: byte-index slicing panics ----

#[test]
fn multibyte_text_never_panics() {
    // Audit: short_hash / summary / short_date sliced by byte index. A multi-byte
    // character at byte 6 of a hash, or straddling byte 30 of the message, panicked.
    let c = Commit::new("abcdeéf0123", "Zoë <z@example.org>", "2026-01-01 é", "x");
    assert_eq!(c.short_hash(), "abcdeéf");
    let long = "é".repeat(60);
    let c = Commit::new("abcdef0", "A", "日本語日本語日本語日本語日本語", &long);
    let s = c.summary(30);
    assert!(s.starts_with("abcdef0 "));
    assert!(s.ends_with('…'));
    assert_eq!(s.chars().count(), 8 + 30);
    assert_eq!(c.date_short(), "日本語日本語日本語日本語日本語");
    let c = Commit::new("日本語日本語日本語", "A", "d", "m");
    assert_eq!(c.short_hash(), "日本語日本語日");
    // every prefix length of a multibyte string clips cleanly
    for n in 0..20 {
        let _ = clip(&long, n);
    }
}

#[test]
fn clip_behaviour() {
    assert_eq!(clip("hello", 10), "hello");
    assert_eq!(clip("hello", 5), "hello");
    assert_eq!(clip("hello", 4), "hel…");
    assert_eq!(clip("hello", 0), "…");
    assert_eq!(clip("", 3), "");
}

#[test]
fn summary_format() {
    let c = Commit::new("9fceb02d0ae598", "A", "", "A short subject");
    assert_eq!(c.summary(30), "9fceb02 A short subject");
}

// ---- dates ----

#[test]
fn date_formats() {
    assert_eq!(normalize_date("Fri Nov 20 14:02:11 2026 -0800"), "2026-11-20 14:02");
    assert_eq!(normalize_date("Mon Jan 5 09:03:00 2026 +0100"), "2026-01-05 09:03");
    assert_eq!(normalize_date("Fri Nov 20 14:02:11 2026"), "2026-11-20 14:02");
    assert_eq!(normalize_date("2026-11-20 14:02:11 -0800"), "2026-11-20 14:02");
    assert_eq!(normalize_date("2026-11-20T14:02:11-08:00"), "2026-11-20 14:02");
    assert_eq!(normalize_date("2026-11-20"), "2026-11-20");
    assert_eq!(normalize_date("Fri, 20 Nov 2026 14:02:11 -0800"), "2026-11-20 14:02");
    // Not understood: returned clipped, never panics.
    assert_eq!(normalize_date("2 days ago"), "2 days ago");
    assert_eq!(normalize_date("1763676131 -0800"), "1763676131 -0800");
    assert_eq!(normalize_date(""), "");
    assert_eq!(normalize_date("2026-13-40 99:99"), "2026-13-40 99:99");
    assert_eq!(normalize_date(&"x".repeat(100)).chars().count(), 24);
}

// ---- the app ----

fn key(app: &mut GitApp, k: Key) -> Action { app.on_key(k) }

#[test]
fn sample_log_loads_and_is_labelled() {
    let app = GitApp::new();
    assert_eq!(app.commits.len(), 10);
    assert_eq!(app.source, Source::Sample);
    assert!(app.title().ends_with("(sample)"));
    assert_eq!(app.filtered.len(), 10);
    // The demo has no real person's address (audit: a real address was embedded).
    for c in &app.commits {
        assert!(c.email.ends_with("@example.com"), "{}", c.email);
    }
    assert!(!SAMPLE_LOG.contains("colbysdatamovers"));
    assert!(app.commits.iter().any(|c| !c.merge.is_empty()));
    assert!(app.commits.iter().any(|c| c.subject.contains("Zoë")));
}

#[test]
fn import_replaces_sample_and_clears_the_label() {
    let mut app = GitApp::new();
    assert_eq!(app.load_text(MEDIUM, Source::Imported), Ok(3));
    assert_eq!(app.source, Source::Imported);
    assert_eq!(app.title(), "Git Log: 3");
    assert_eq!(app.commits[0].subject, "Fix the thing in parser");
}

#[test]
fn bad_import_changes_nothing() {
    let mut app = GitApp::new();
    assert!(app.load_text("not a log", Source::Imported).is_err());
    assert_eq!(app.commits.len(), 10);
    assert_eq!(app.source, Source::Sample);
}

#[test]
fn the_parser_is_actually_used_by_the_ui_path() {
    // Audit: parse_git_log was dead code; the app could only show the sample.
    let mut app = GitApp::new();
    app.load_text("1111111 imported one\n2222222 imported two\n", Source::Imported).unwrap();
    assert_eq!(app.row_labels(300), ["1111111 imported one", "2222222 imported two"]);
}

#[test]
fn list_navigation_clamps_and_scrolls() {
    let mut app = GitApp::new();
    app.list_rows = 4;
    for _ in 0..50 {
        key(&mut app, Key::Down);
    }
    assert_eq!(app.list.selected, 9);
    assert_eq!(app.list.top, 6);
    for _ in 0..50 {
        key(&mut app, Key::Up);
    }
    assert_eq!((app.list.selected, app.list.top), (0, 0));
}

#[test]
fn filter_matches_message_author_hash_refs_case_insensitively() {
    let mut app = GitApp::new();
    for (q, n) in [("SCROLL", 2), ("alice", 3), ("a1b2c3d", 1), ("tag: v0.1", 1), ("zoë", 1), ("ZOË", 1), ("nothing-here", 0), ("", 10)] {
        key(&mut app, Key::Char('/'));
        assert_eq!(app.screen, Screen::Search);
        app.search.clear();
        for ch in q.chars() {
            key(&mut app, Key::Char(ch));
        }
        key(&mut app, Key::Enter);
        assert_eq!(app.screen, Screen::List);
        assert_eq!(app.filtered.len(), n, "{q}");
    }
}

#[test]
fn filter_title_and_clear() {
    let mut app = GitApp::new();
    key(&mut app, Key::F(2));
    for ch in "alice".chars() {
        key(&mut app, Key::Char(ch));
    }
    key(&mut app, Key::Enter);
    assert_eq!(app.title(), "Git Log: 3 of 10 (sample)");
    // Backspace clears the filter first; a second Backspace leaves.
    assert_eq!(key(&mut app, Key::Backspace), Action::Stay);
    assert_eq!(app.filtered.len(), 10);
    assert_eq!(key(&mut app, Key::Backspace), Action::Leave);
}

#[test]
fn search_text_is_capped() {
    // Audit: the search buffer had no length limit.
    let mut app = GitApp::new();
    key(&mut app, Key::Char('/'));
    for _ in 0..200 {
        key(&mut app, Key::Char('x'));
    }
    assert_eq!(app.search.len(), crate::app::MAX_FILTER);
}

#[test]
fn search_keeps_the_previous_filter_for_editing_and_cancels() {
    let mut app = GitApp::new();
    key(&mut app, Key::Char('/'));
    for ch in "bob".chars() {
        key(&mut app, Key::Char(ch));
    }
    key(&mut app, Key::Enter);
    key(&mut app, Key::Char('/'));
    assert_eq!(app.search.as_str(), "bob");
    key(&mut app, Key::F(4)); // cancel: filter unchanged
    assert_eq!(app.screen, Screen::List);
    assert_eq!(app.filter, "bob");
    assert_eq!(app.filtered.len(), 1);
}

#[test]
fn detail_scrolls_and_steps_between_commits() {
    let mut app = GitApp::new();
    app.detail_rows = 5;
    app.detail_width = 30;
    key(&mut app, Key::Enter);
    assert_eq!(app.screen, Screen::Detail);
    let lines = app.detail_lines();
    assert!(lines.len() > 5);
    assert!(lines[0].starts_with("a1b2c3d4"));
    // Audit: detail_scroll changed but was never used; long messages were clipped.
    for _ in 0..100 {
        key(&mut app, Key::Down);
    }
    assert_eq!(app.detail_top, lines.len() - 5);
    for _ in 0..100 {
        key(&mut app, Key::Up);
    }
    assert_eq!(app.detail_top, 0);
    key(&mut app, Key::Right);
    assert_eq!(app.list.selected, 1);
    assert!(app.detail_lines()[0].starts_with("b2c3d4e5"));
    key(&mut app, Key::Left);
    key(&mut app, Key::Left);
    assert_eq!(app.list.selected, 0);
    assert_eq!(key(&mut app, Key::Backspace), Action::Stay);
    assert_eq!(app.screen, Screen::List);
    key(&mut app, Key::Enter);
    key(&mut app, Key::F(4));
    assert_eq!(app.screen, Screen::List);
}

#[test]
fn detail_lines_contain_every_part() {
    let mut app = GitApp::new();
    app.detail_width = 60;
    let text = app.detail_lines().join("\n");
    assert!(text.contains("a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0"));
    assert!(text.contains("refs: HEAD -> main, tag: v0.1"));
    assert!(text.contains("by Alice Chen <alice@example.com>"));
    assert!(text.contains("on 2026-02-13 09:15"));
    assert!(text.contains("Add a git log viewer"));
    assert!(text.contains("Search covers hash, author and message."));
    key(&mut app, Key::Down);
    key(&mut app, Key::Down);
    assert!(app.detail_lines().is_empty() || app.selected_commit().is_some());
}

#[test]
fn enter_on_an_empty_filter_result_does_nothing() {
    let mut app = GitApp::new();
    key(&mut app, Key::Char('/'));
    for ch in "zzzzzz".chars() {
        key(&mut app, Key::Char(ch));
    }
    key(&mut app, Key::Enter);
    assert!(app.filtered.is_empty());
    assert_eq!(key(&mut app, Key::Enter), Action::Stay);
    assert_eq!(app.screen, Screen::List);
    assert_eq!(app.selected_meta(), "");
    assert!(app.detail_lines().is_empty());
}

#[test]
fn import_flow_keys() {
    let mut app = GitApp::new();
    assert_eq!(key(&mut app, Key::F(1)), Action::StartImport);
    assert_eq!(app.screen, Screen::List, "the shell enters the import screen once it has a code");
    app.begin_import("123456".into());
    assert_eq!(app.screen, Screen::Import);
    assert_eq!(key(&mut app, Key::Down), Action::Stay);
    assert_eq!(key(&mut app, Key::Backspace), Action::CancelImport);
    assert_eq!(app.screen, Screen::List);
    assert!(app.import_code.is_none());
    assert_eq!(app.status, "Import cancelled");
    app.begin_import("654321".into());
    assert_eq!(key(&mut app, Key::F(4)), Action::CancelImport);
    app.begin_import("000000".into());
    app.import_failed("no client within 2 minutes");
    assert_eq!(app.screen, Screen::List);
    assert_eq!(app.status, "Import failed: no client within 2 minutes");
}

#[test]
fn leaving() {
    let mut app = GitApp::new();
    assert_eq!(key(&mut app, Key::F(4)), Action::Leave);
    assert_eq!(key(&mut app, Key::Backspace), Action::Leave);
}

#[test]
fn f3_returns_to_the_sample_only_from_an_import() {
    let mut app = GitApp::new();
    key(&mut app, Key::F(3));
    assert_eq!(app.source, Source::Sample);
    app.load_text(MEDIUM, Source::Imported).unwrap();
    key(&mut app, Key::F(3));
    assert_eq!(app.source, Source::Sample);
    assert_eq!(app.commits.len(), 10);
}

#[test]
fn saved_roundtrip_and_versions() {
    let mut app = GitApp::new();
    let saved = GitApp::saved_for(MEDIUM);
    let json = serde_json::to_string(&saved).unwrap();
    let back: Saved = serde_json::from_str(&json).unwrap();
    assert_eq!(back, saved);
    app.load_saved(back);
    assert_eq!(app.commits.len(), 3);
    assert!(!app.read_only);

    // A newer record is not interpreted and blocks saving.
    let mut app = GitApp::new();
    app.load_saved(Saved { version: SAVED_VERSION + 1, text: MEDIUM.into() });
    assert!(app.read_only);
    assert_eq!(app.commits.len(), 10);

    // An unparsable stored log blocks saving, shows the sample.
    let mut app = GitApp::new();
    app.load_saved(Saved { version: SAVED_VERSION, text: "garbage".into() });
    assert!(app.read_only);
    assert_eq!(app.source, Source::Sample);
}

#[test]
fn selected_meta_shows_author_and_date() {
    let app = GitApp::new();
    assert_eq!(app.selected_meta(), "Alice Chen · 2026-02-13 09:15");
}

#[test]
fn a_subject_in_parentheses_is_not_a_decoration() {
    let c = parse_git_log("1111111 (fix) the parser\n2222222 (see below) tidy up\n3333333 plain\n");
    assert_eq!(c.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), ["(fix) the parser", "(see below) tidy up", "plain"]);
    assert!(c.iter().all(|c| c.refs.is_empty()));
    // A decorated log still splits, except where the text can't be ref names.
    let c = parse_git_log("1111111 (HEAD -> main, origin/main) one\n2222222 (tag: v1(b)) two\n3333333 (see below) three\n");
    assert_eq!(c[0].refs, "HEAD -> main, origin/main");
    assert_eq!((c[1].refs.as_str(), c[1].subject.as_str()), ("tag: v1(b)", "two"));
    assert_eq!((c[2].refs.as_str(), c[2].subject.as_str()), ("", "(see below) three"));
}

#[test]
fn a_subject_over_several_lines_is_joined_like_git_does() {
    let c = parse_git_log("commit 1111111\nAuthor: A <a@b>\nDate:   now\n\n    First line\n    of the subject\n\n        indented code\n    rest\n");
    assert_eq!(c[0].subject, "First line of the subject");
    assert_eq!(c[0].body, "    indented code\nrest");
}

#[test]
fn rows_are_cut_by_width_not_count() {
    let narrow = clip_px(&"i".repeat(100), 200);
    let wide = clip_px(&"W".repeat(100), 200);
    assert!(narrow.chars().count() > 2 * wide.chars().count());
    assert!(wide.ends_with('…'));
    assert_eq!(clip_px("short", 200), "short");
    assert_eq!(clip_px("", 0), "");
    // A long log only makes the rows that can be seen, and always the selected one.
    let log: String = (0..500).map(|i| format!("{:07x} commit {i}\n", i + 1)).collect();
    let mut app = GitApp::new();
    app.load_text(&log, Source::Imported).unwrap();
    for _ in 0..300 {
        key(&mut app, Key::Down);
    }
    let rows = app.row_labels(300);
    assert_eq!(rows.len(), 500);
    assert_eq!(rows[300], "000012d commit 300");
    assert!(rows[0].is_empty() && rows[499].is_empty());
}
