//! UI rendering for Git Log Viewer.

extern crate alloc;
use alloc::format;
use alloc::string::String;

use gam::{Gam, Point, Line, TextView, TextBounds, GlyphStyle};
use crate::app::{GitLogApp, AppState};

const SCREEN_W: i16 = 336;
const HEADER_H: i16 = 30;
const FOOTER_Y: i16 = 490;

fn draw_header(gam: &Gam, title: &str) {
    gam.draw_rectangle(Point::new(0, 0), Point::new(SCREEN_W, HEADER_H)).ok();
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, 2), Point::new(SCREEN_W - 8, HEADER_H)));
    tv.style = GlyphStyle::Bold; tv.invert = true;
    tv.text = String::from(title);
    gam.post_textview(&mut tv).ok();
}

fn draw_footer(gam: &Gam, text: &str) {
    gam.draw_line(Line::new(Point::new(0, FOOTER_Y), Point::new(SCREEN_W, FOOTER_Y))).ok();
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, FOOTER_Y + 4), Point::new(SCREEN_W - 8, FOOTER_Y + 40)));
    tv.style = GlyphStyle::Small;
    tv.text = String::from(text);
    gam.post_textview(&mut tv).ok();
}

pub fn draw(gam: &Gam, app: &GitLogApp) {
    gam.clear().ok();
    match app.state {
        AppState::CommitList => draw_list(gam, app),
        AppState::CommitDetail => draw_detail(gam, app),
        AppState::Search => draw_search(gam, app),
    }
    gam.redraw().ok();
}

fn draw_list(gam: &Gam, app: &GitLogApp) {
    let title = if app.search_buf.is_empty() {
        format!("Git Log ({} commits)", app.filtered.len())
    } else {
        format!("Git Log [{}] ({})", app.search_buf, app.filtered.len())
    };
    draw_header(gam, &title);

    let start_y: i16 = 38;
    let line_h: i16 = 48;
    let visible = 9;

    if app.filtered.is_empty() {
        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, start_y + 20), Point::new(SCREEN_W - 12, start_y + 60)));
        tv.style = GlyphStyle::Regular;
        tv.text = String::from("No commits match filter.");
        gam.post_textview(&mut tv).ok();
    } else {
        let end = (app.scroll + visible).min(app.filtered.len());
        for vi in app.scroll..end {
            let row = vi - app.scroll;
            let y = start_y + (row as i16) * line_h;
            let idx = app.filtered[vi];
            let commit = &app.commits[idx];
            let selected = vi == app.cursor;

            if selected {
                gam.draw_rectangle(Point::new(4, y - 2), Point::new(SCREEN_W - 4, y + line_h - 4)).ok();
            }

            // Line 1: short hash + message summary
            let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, y), Point::new(SCREEN_W - 12, y + 22)));
            tv.style = GlyphStyle::Regular;
            if selected { tv.invert = true; }
            tv.text = commit.summary();
            gam.post_textview(&mut tv).ok();

            // Line 2: author + date
            let meta = format!("{} | {}", commit.author_name(), commit.short_date());
            let mut tv2 = TextView::new(TextBounds::BoundingBox(Point::new(16, y + 22), Point::new(SCREEN_W - 12, y + line_h)));
            tv2.style = GlyphStyle::Small;
            if selected { tv2.invert = true; }
            tv2.text = meta;
            gam.post_textview(&mut tv2).ok();
        }

        // Scroll indicator
        if app.filtered.len() > visible {
            let ind = format!("{}-{} of {}", app.scroll + 1, end, app.filtered.len());
            let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(SCREEN_W - 120, FOOTER_Y - 18), Point::new(SCREEN_W - 8, FOOTER_Y)));
            tv.style = GlyphStyle::Small;
            tv.text = ind;
            gam.post_textview(&mut tv).ok();
        }
    }

    draw_footer(gam, "Up/Down: scroll  Enter: detail  /: search  Menu: quit");
}

fn draw_detail(gam: &Gam, app: &GitLogApp) {
    if let Some(commit) = app.selected_commit() {
        let pos = format!("Commit {}/{}", app.cursor + 1, app.filtered.len());
        draw_header(gam, &pos);

        let mut y: i16 = 40;

        // Hash
        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, y), Point::new(SCREEN_W - 8, y + 20)));
        tv.style = GlyphStyle::Bold; tv.text = String::from("Hash:");
        gam.post_textview(&mut tv).ok();
        y += 20;

        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, y), Point::new(SCREEN_W - 8, y + 20)));
        tv.style = GlyphStyle::Small; tv.text = commit.hash.clone();
        gam.post_textview(&mut tv).ok();
        y += 24;

        // Separator
        gam.draw_line(Line::new(Point::new(8, y), Point::new(SCREEN_W - 8, y))).ok();
        y += 8;

        // Author
        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, y), Point::new(SCREEN_W - 8, y + 20)));
        tv.style = GlyphStyle::Bold; tv.text = String::from("Author:");
        gam.post_textview(&mut tv).ok();
        y += 20;

        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, y), Point::new(SCREEN_W - 8, y + 20)));
        tv.style = GlyphStyle::Regular; tv.text = commit.author.clone();
        gam.post_textview(&mut tv).ok();
        y += 24;

        // Date
        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, y), Point::new(SCREEN_W - 8, y + 20)));
        tv.style = GlyphStyle::Bold; tv.text = String::from("Date:");
        gam.post_textview(&mut tv).ok();
        y += 20;

        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, y), Point::new(SCREEN_W - 8, y + 20)));
        tv.style = GlyphStyle::Regular; tv.text = commit.date.clone();
        gam.post_textview(&mut tv).ok();
        y += 28;

        // Separator
        gam.draw_line(Line::new(Point::new(8, y), Point::new(SCREEN_W - 8, y))).ok();
        y += 8;

        // Message
        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, y), Point::new(SCREEN_W - 8, y + 20)));
        tv.style = GlyphStyle::Bold; tv.text = String::from("Message:");
        gam.post_textview(&mut tv).ok();
        y += 22;

        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, y), Point::new(SCREEN_W - 12, FOOTER_Y - 10)));
        tv.style = GlyphStyle::Regular; tv.text = commit.message.clone();
        gam.post_textview(&mut tv).ok();

        draw_footer(gam, "Left/Backspace: back  Menu: back");
    }
}

fn draw_search(gam: &Gam, app: &GitLogApp) {
    draw_header(gam, "Search Commits");

    let mut y: i16 = 50;
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, y), Point::new(SCREEN_W - 8, y + 22)));
    tv.style = GlyphStyle::Regular; tv.text = String::from("Filter by keyword:");
    gam.post_textview(&mut tv).ok();
    y += 30;

    // Input box
    gam.draw_line(Line::new(Point::new(8, y + 24), Point::new(SCREEN_W - 8, y + 24))).ok();
    let display = if app.search_buf.is_empty() { String::from("_") } else { let mut s = app.search_buf.clone(); s.push('_'); s };
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, y), Point::new(SCREEN_W - 12, y + 22)));
    tv.style = GlyphStyle::Regular; tv.text = display;
    gam.post_textview(&mut tv).ok();
    y += 40;

    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, y), Point::new(SCREEN_W - 8, y + 40)));
    tv.style = GlyphStyle::Small; tv.text = String::from("Searches messages, authors, hashes");
    gam.post_textview(&mut tv).ok();

    draw_footer(gam, "Enter: apply  Menu: cancel");
}
