//! When the work happened, and who did it: the numbers behind the Activity screen.
//! Hours and days are the ones on the author's own clock, as git prints them.

use crate::parse::{read_date, Commit};
use precursor_appkit_core::date::{month_name, Date};

/// Weeks the bars at the bottom can show.
pub const WEEKS: usize = 52;
/// People counted one by one. A log holds 2000 commits at most.
const MAX_PEOPLE: usize = 200;
const DAYS: [&str; 7] = ["Mondays", "Tuesdays", "Wednesdays", "Thursdays", "Fridays", "Saturdays", "Sundays"];

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Activity {
    pub commits: usize,
    /// Commits per weekday (Monday first) and hour.
    pub hours: [[u16; 24]; 7],
    /// Commits with an hour to count.
    pub timed: usize,
    /// Commits per week, oldest first, ending with the newest week.
    pub weeks: Vec<u16>,
    pub first: Option<Date>,
    pub last: Option<Date>,
    /// Names with how many commits, most first.
    pub people: Vec<(String, usize)>,
}

impl Activity {
    pub fn of(commits: impl Iterator<Item = Commit>) -> Activity {
        let mut a = Activity::default();
        let mut days: Vec<i32> = Vec::new();
        for c in commits {
            a.commits += 1;
            let name = c.author_name();
            match a.people.iter().position(|p| p.0 == name) {
                _ if name.is_empty() => {}
                Some(i) => a.people[i].1 += 1,
                None if a.people.len() < MAX_PEOPLE => a.people.push((name.to_string(), 1)),
                None => {}
            }
            let Some((y, m, d, time)) = read_date(&c.date) else { continue };
            let Some(date) = Date::new(y as i32, m as u8, d as u8) else { continue };
            days.push(date.to_days() as i32);
            if let Some((h, _)) = time {
                a.timed += 1;
                a.hours[date.weekday() as usize % 7][h as usize % 24] += 1;
            }
        }
        a.people.sort_by(|x, y| y.1.cmp(&x.1).then_with(|| x.0.cmp(&y.0)));
        if let (Some(&lo), Some(&hi)) = (days.iter().min(), days.iter().max()) {
            a.first = Some(Date::from_days(lo as i64));
            a.last = Some(Date::from_days(hi as i64));
            // Weeks are counted back from the newest day.
            let span = ((hi - lo) / 7 + 1) as usize;
            a.weeks = vec![0; span.min(WEEKS)];
            for d in days {
                let back = ((hi - d) / 7) as usize;
                if back < a.weeks.len() {
                    let at = a.weeks.len() - 1 - back;
                    a.weeks[at] += 1;
                }
            }
        }
        a
    }

    pub fn busiest_hour(&self) -> u16 { self.hours.iter().flatten().copied().max().unwrap_or(0) }

    /// One sentence about the pattern, or what is missing.
    pub fn sentence(&self) -> String {
        if self.timed == 0 {
            return "This log has no times in it. Send plain git log, not oneline, to see when the work happened.".into();
        }
        let per_day: Vec<usize> = self.hours.iter().map(|d| d.iter().map(|&n| n as usize).sum()).collect();
        let day = (0..7).max_by_key(|&i| (per_day[i], 7 - i)).unwrap_or(0);
        let part = |from: usize, to: usize| -> usize { self.hours.iter().map(|d| (from..to).map(|h| d[h] as usize).sum::<usize>()).sum() };
        let parts = [(part(5, 12), "in the morning"), (part(12, 18), "in the afternoon"), (part(18, 24) + part(0, 5), "in the evening or at night")];
        let (n, when) = parts.iter().copied().max_by_key(|p| p.0).unwrap_or((0, ""));
        let weekend = per_day[5] + per_day[6];
        let mut s = format!("Most often on {}. {}% {when}", DAYS[day], n * 100 / self.timed);
        match weekend * 100 / self.timed {
            0 if weekend == 0 => s.push_str(", never at a weekend."),
            p => s.push_str(&format!(", {p}% at weekends.")),
        }
        s
    }
}

/// `13 Feb 2026`
pub fn day_text(d: Date) -> String {
    let m: String = month_name(d.month).chars().take(3).collect();
    format!("{} {m} {}", d.day, d.year)
}
