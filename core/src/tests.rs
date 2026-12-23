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
    assert_eq!(normalize_date("Mon Feb 30 09:03:00 2026 +0100"), "Mon Feb 30 09:03:00 202…");
    assert_eq!(normalize_date(&"x".repeat(100)).chars().count(), 24);
}

// ---- the app ----

fn key(app: &mut GitApp, k: Key) -> Action { app.on_key(k) }

#[test]
fn sample_log_loads_and_is_labelled() {
    let app = GitApp::new();
    assert_eq!(app.total(), 10);
    assert_eq!(app.source, Source::Sample);
    assert!(app.title().ends_with("(sample)"));
    assert_eq!(app.filtered.len(), 10);
    // The demo has no real person's address (audit: a real address was embedded).
    for c in app.log.as_ref().unwrap().iter() {
        assert!(c.email.ends_with("@example.com"), "{}", c.email);
    }
    assert!(!SAMPLE_LOG.contains("colbysdatamovers"));
    assert!(app.log.as_ref().unwrap().iter().any(|c| !c.merge.is_empty()));
    assert!(app.log.as_ref().unwrap().iter().any(|c| c.subject.contains("Zoë")));
}

#[test]
fn import_replaces_sample_and_clears_the_label() {
    let mut app = GitApp::new();
    assert_eq!(app.load(MEDIUM.to_string(), Source::Imported), Ok(3));
    assert_eq!(app.source, Source::Imported);
    assert_eq!(app.title(), "Git Log: 3");
    assert_eq!(app.log.as_ref().unwrap().get(0).unwrap().subject, "Fix the thing in parser");
}

#[test]
fn bad_import_changes_nothing() {
    let mut app = GitApp::new();
    assert!(app.load("not a log".into(), Source::Imported).is_err());
    assert_eq!(app.total(), 10);
    assert_eq!(app.source, Source::Sample);
}

#[test]
fn the_parser_is_actually_used_by_the_ui_path() {
    // Audit: parse_git_log was dead code; the app could only show the sample.
    let mut app = GitApp::new();
    app.load("1111111 imported one\n2222222 imported two\n".into(), Source::Imported).unwrap();
    let rows = app.rows(300);
    assert_eq!(rows.iter().map(|r| (r.meta.as_str(), r.subject.as_str())).collect::<Vec<_>>(), [("1111111", "imported one"), ("2222222", "imported two")]);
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
    assert!(lines[0].text() == "Add a git log viewer");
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
    assert!(app.detail_lines()[0].text().starts_with("Fix scroll"));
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
    let text = app.detail_lines().iter().map(|l| l.text()).collect::<Vec<_>>().join("\n");
    assert!(text.contains("a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6e7f8a9b0"));
    assert!(text.contains("refs: HEAD -> main, tag: v0.1"));
    assert!(text.contains("by Alice Chen <alice@example.com>"));
    assert!(text.contains("on Fri 2026-02-13 09:15"));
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
    app.load(MEDIUM.to_string(), Source::Imported).unwrap();
    key(&mut app, Key::F(3));
    assert_eq!(app.source, Source::Sample);
    assert_eq!(app.total(), 10);
}

#[test]
fn saved_roundtrip_and_versions() {
    let mut app = GitApp::new();
    let saved = GitApp::saved_for(MEDIUM);
    let json = serde_json::to_string(&saved).unwrap();
    let back: Saved = serde_json::from_str(&json).unwrap();
    assert_eq!(back, saved);
    app.load_saved(back);
    assert_eq!(app.total(), 3);
    assert!(!app.read_only);

    // A newer record is not interpreted and blocks saving.
    let mut app = GitApp::new();
    app.load_saved(Saved { version: SAVED_VERSION + 1, text: MEDIUM.into() });
    assert!(app.read_only);
    assert_eq!(app.total(), 10);

    // An unparsable stored log blocks saving, shows the sample.
    let mut app = GitApp::new();
    app.load_saved(Saved { version: SAVED_VERSION, text: "garbage".into() });
    assert!(app.read_only);
    assert_eq!(app.source, Source::Sample);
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
    app.load(log, Source::Imported).unwrap();
    for _ in 0..300 {
        key(&mut app, Key::Down);
    }
    let rows = app.rows(300);
    assert_eq!(rows.len(), app.list_rows);
    assert_eq!((rows.last().unwrap().subject.as_str(), rows.last().unwrap().meta.as_str()), ("commit 300", "000012d"));
}

// ---- 2026-12-23: graphs, pages, activity, memory ----

// What git 2 printed for a small merge.
const GRAPH: &str = "\
* commit 248d2d6cbc02b26a4e13a2d59047f77725d0428c
| Author: Ada B <ada@example.org>
| Date:   Wed Dec 23 10:32:19 2026 -0600
|\x20
|     four
|    \x20
|     * commit abcdef1 broke it
|  \x20
*   commit fe8ce27e8dc66ca022cc9f49b1be2c5582988b3d
|\\  Merge: 9ea06d9 0b59f33
| | Author: Ada B <ada@example.org>
| | Date:   Wed Dec 23 10:32:18 2026 -0600
| |\x20
| |     Merge branch 'side'
| |\x20
| * commit 0b59f330a6e7f3a8975ee6c0c4f870c97dc4c6b6
| | Author: Bea C <bea@example.org>
| | Date:   Wed Dec 23 10:32:17 2026 -0600
| |\x20
| |     two
| |\x20
* | commit 9ea06d91471b491834231d3f7b47a95056b4bab5
|/  Author: Ada B <ada@example.org>
|   Date:   Wed Dec 23 10:32:16 2026 -0600
|  \x20
|       three
|\x20
* commit 66a8bc77e8b3d78004a9eea83bb8b03a1c73e470
  Author: Ada B <ada@example.org>
  Date:   Wed Dec 23 10:32:15 2026 -0600
 \x20
      one
";

#[test]
fn a_graph_is_read_like_the_log_without_it() {
    let c = parse_git_log(GRAPH);
    assert_eq!(c.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), ["four", "Merge branch 'side'", "two", "three", "one"]);
    assert_eq!(c.iter().map(|c| c.graph.as_str()).collect::<Vec<_>>(), ["*", "*", "| *", "* |", "*"]);
    assert_eq!((c[0].body.as_str(), c[1].merge.as_str()), ("* commit abcdef1 broke it", "9ea06d9 0b59f33"));
    assert_eq!((c[2].author.as_str(), c[3].date_short().as_str()), ("Bea C", "2026-12-23 10:32"));
    let one = parse_git_log("* 248d2d6 (HEAD -> main) four\n*   fe8ce27 Merge branch 'side'\n|\\  \n| * 0b59f33 (side) two\n* | 9ea06d9 three\n|/  \n* 66a8bc7 one\n");
    assert_eq!(one.iter().map(|c| c.subject.as_str()).collect::<Vec<_>>(), ["four", "Merge branch 'side'", "two", "three", "one"]);
    assert_eq!((one[2].graph.as_str(), one[2].refs.as_str()), ("| *", "side"));
}

#[test]
fn a_starred_line_in_a_message_is_not_a_graph() {
    let c = parse_git_log("commit 1111111\nAuthor: A <a@b>\nDate:   now\n\n    Subject\n\n    * commit abcdef1 is not one\n* commit abcdef2\n");
    assert_eq!(c.len(), 1);
    assert_eq!((c[0].body.as_str(), c[0].graph.as_str()), ("* commit abcdef1 is not one", ""));
}

#[test]
fn cut_anywhere_or_mangled_never_panics() {
    for text in [MEDIUM, GRAPH] {
        for i in (0..=text.len()).filter(|&i| text.is_char_boundary(i)) {
            parse_git_log(&text[i..]);
            for c in parse_git_log(&text[..i]) {
                assert!(!c.hash.is_empty());
            }
        }
        for (i, ch) in text.char_indices() {
            let mut t = text.to_string();
            t.replace_range(i..i + ch.len_utf8(), "é");
            parse_git_log(&t);
        }
    }
}

#[test]
fn a_full_log_is_kept_as_text_and_offsets() {
    let text: String = (0..MAX_COMMITS + 9).map(|i| format!("{:07x} commit number {i}\n", i + 1)).collect();
    let log = crate::parse::Log::parse(text.clone()).unwrap();
    assert_eq!((log.len(), log.text()), (MAX_COMMITS, text.as_str()));
    assert_eq!(log.get(MAX_COMMITS - 1).unwrap().subject, format!("commit number {}", MAX_COMMITS - 1));
    assert!(log.get(MAX_COMMITS).is_none());
}

fn typed(app: &mut GitApp, text: &str) {
    for ch in text.chars() {
        key(app, Key::Char(ch));
    }
}

#[test]
fn matches_show_while_typing() {
    let mut app = GitApp::new();
    key(&mut app, Key::Char('/'));
    assert_eq!(app.found.len(), 10);
    for (n, ch) in "scroll".char_indices() {
        key(&mut app, Key::Char(ch));
        // The same answer as looking through all of them.
        let mut fresh = GitApp::new();
        key(&mut fresh, Key::Char('/'));
        fresh.search.set(&"scroll"[..n]);
        key(&mut fresh, Key::Char(ch));
        assert_eq!(app.found, fresh.found);
    }
    assert_eq!((app.found.len(), app.filtered.len()), (2, 10));
    assert_eq!(app.found_rows(5, 300).len(), 2);
    key(&mut app, Key::Backspace);
    key(&mut app, Key::F(3));
    assert_eq!(app.found.len(), 10);
}

#[test]
fn clearing_the_filter_stays_on_the_commit() {
    let mut app = GitApp::new();
    key(&mut app, Key::Char('/'));
    typed(&mut app, "eve");
    key(&mut app, Key::Enter);
    key(&mut app, Key::Down);
    let was = app.selected_commit().unwrap().hash;
    key(&mut app, Key::Backspace);
    assert_eq!(app.filtered.len(), 10);
    assert_eq!(app.selected_commit().unwrap().hash, was);
}

#[test]
fn pages_turn_as_in_a_pager() {
    let log: String = (0..100).map(|i| format!("{:07x} commit {i}\n", i + 1)).collect();
    let mut app = GitApp::new();
    app.load(log, Source::Imported).unwrap();
    app.list_rows = 11;
    typed(&mut app, "  ");
    assert_eq!(app.list.selected, 20);
    typed(&mut app, "b");
    assert_eq!(app.list.selected, 10);
    typed(&mut app, "G");
    assert_eq!(app.list.selected, 99);
    typed(&mut app, "g");
    assert_eq!(app.list.selected, 0);
    key(&mut app, Key::Enter);
    typed(&mut app, "G g b");
    assert_eq!(app.detail_top, 0);
}

#[test]
fn activity_counts_days_hours_weeks_and_people() {
    let mut app = GitApp::new();
    typed(&mut app, "a");
    assert_eq!(app.screen, Screen::Activity);
    let a = &app.activity;
    assert_eq!((a.commits, a.timed), (10, 10));
    // Friday 13 Feb 2026 at 09:15, as printed.
    assert_eq!(a.hours[4][9], 1);
    assert_eq!(a.hours.iter().flatten().map(|&n| n as usize).sum::<usize>(), 10);
    assert_eq!(a.weeks, [3, 7]);
    assert_eq!(a.people[0], ("Alice Chen".to_string(), 3));
    assert_eq!(a.people.iter().map(|p| p.1).sum::<usize>(), 10);
    assert!(a.sentence().starts_with("Most often on "), "{}", a.sentence());
    // Someone's own commits, from there; not those that only mention them.
    key(&mut app, Key::Enter);
    assert_eq!((app.screen, app.filter.as_str(), app.filtered.len()), (Screen::List, "by:Alice Chen", 3));
    let mut app = GitApp::new();
    app.load("commit 1111111\nAuthor: Otto <o@x>\n\n    Mine\n\ncommit 2222222\nAuthor: Finn <f@x>\n\n    Stop watering Otto\n\ncommit 3333333\nAuthor: Ottoline <l@x>\n\n    Hm\n".into(), Source::Imported).unwrap();
    for (q, n) in [("otto", 3), ("by:otto", 1), ("by:ott", 2), ("by:", 0), ("by:zed", 0)] {
        key(&mut app, Key::Char('/'));
        app.search.clear();
        typed(&mut app, q);
        key(&mut app, Key::Enter);
        assert_eq!(app.filtered.len(), n, "{q}");
    }
}

#[test]
fn activity_without_dates_says_so() {
    let a = crate::activity::Activity::of(parse_git_log("1111111 one\n2222222 two\n").into_iter());
    assert_eq!((a.commits, a.timed, a.people.len(), a.weeks.len()), (2, 0, 0, 0));
    assert!(a.sentence().contains("no times"));
    // Dates far apart only keep the last year of weeks.
    let far = "commit 1111111\nDate: 2026-01-01\n\n    a\n\ncommit 2222222\nDate: 1999-01-01\n\n    b\n";
    let a = crate::activity::Activity::of(parse_git_log(far).into_iter());
    assert_eq!((a.weeks.len(), a.weeks.iter().sum::<u16>()), (crate::activity::WEEKS, 1));
}

#[test]
fn what_is_saved_is_what_the_old_version_wrote() {
    let mut app = GitApp::new();
    app.load(MEDIUM.to_string(), Source::Imported).unwrap();
    let new = serde_json::to_string(&app.to_save()).unwrap();
    assert_eq!(new, serde_json::to_string(&GitApp::saved_for(MEDIUM)).unwrap());
}
