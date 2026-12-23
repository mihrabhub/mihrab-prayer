// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Comparing computed times with a published table.

use std::fmt;

use chrono::NaiveDate;
use serde::Serialize;

use crate::error::PrayerError;
use crate::rules::PRAYERS;
use crate::types::PrayerDay;

/// How many of the largest differences a report lists.
const WORST: usize = 10;

/// How one prayer compares with the table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PrayerComparison {
    /// `"fajr"` … `"isha"`.
    pub prayer: String,
    /// Times compared.
    pub times: usize,
    /// Percent equal to the minute.
    pub exact: f64,
    /// Percent within one minute.
    pub within_1: f64,
    /// Largest difference in minutes, either way.
    pub max_diff: i32,
    /// Mean of computed minus table, in minutes: positive when the computed times are later.
    pub mean_diff: f64,
}

/// One time that differs from the table.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Difference {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// `"fajr"` … `"isha"`.
    pub prayer: String,
    /// The table's time.
    pub table: String,
    /// The computed time (`"--:--"` when there is none).
    pub computed: String,
    /// Computed minus table in minutes; `None` when nothing was computed.
    pub diff: Option<i32>,
}

/// The result of comparing with a table. `Display` prints it as text.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Comparison {
    /// Days in the table.
    pub days: usize,
    /// Times compared.
    pub times: usize,
    /// Percent of all times equal to the minute.
    pub exact: f64,
    /// Percent of all times within one minute.
    pub within_1: f64,
    /// Largest difference in minutes, either way.
    pub max_diff: i32,
    /// Times in the table for which nothing was computed. They count as neither equal nor within a minute.
    pub not_computed: usize,
    /// Each prayer in the table.
    pub prayers: Vec<PrayerComparison>,
    /// The largest differences, up to ten, largest first.
    pub worst: Vec<Difference>,
}

fn bad(line: usize, msg: String) -> PrayerError {
    PrayerError::InvalidParameter(format!("table line {line}: {msg}"))
}

fn minutes(s: &str) -> Option<i32> {
    let (h, m) = s.split_once(':')?;
    let digits = |x: &str, max: usize| !x.is_empty() && x.len() <= max && x.bytes().all(|b| b.is_ascii_digit());
    if !digits(h, 2) || m.len() != 2 || !digits(m, 2) {
        return None;
    }
    let (h, m): (i32, i32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

pub(crate) fn compare(
    csv: &str,
    day: impl Fn(NaiveDate) -> Result<PrayerDay, PrayerError>,
) -> Result<Comparison, PrayerError> {
    let mut lines = csv.trim_start_matches('\u{feff}').lines().enumerate().map(|(i, l)| (i + 1, l.trim())).filter(|(_, l)| !l.is_empty());
    let cells = |l: &str| l.split(',').map(|c| c.trim().trim_matches('"').trim().to_owned()).collect::<Vec<_>>();
    let (head_line, head) = lines.next().ok_or_else(|| bad(1, "the table is empty".into()))?;
    let head = cells(&head.to_lowercase());
    let mut date_col = None;
    let mut cols: Vec<(usize, usize)> = Vec::new(); // (column, prayer)
    for (c, name) in head.iter().enumerate() {
        if name == "date" && date_col.is_none() {
            date_col = Some(c);
        } else if let Some(p) = PRAYERS.iter().position(|p| p == name).filter(|p| cols.iter().all(|x| x.1 != *p)) {
            cols.push((c, p));
        } else {
            return Err(bad(head_line, format!("column {name:?} is unknown or repeated: use date, {}", PRAYERS.join(", "))));
        }
    }
    let date_col = date_col.ok_or_else(|| bad(head_line, "the first line must name the columns, with one called date".into()))?;
    if cols.is_empty() {
        return Err(bad(head_line, format!("no prayer column: use {}", PRAYERS.join(", "))));
    }

    let mut diffs: [Vec<i32>; 6] = Default::default();
    let mut missing = [0usize; 6];
    let mut all: Vec<Difference> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (n, line) in lines {
        let row = cells(line);
        if row.len() != head.len() {
            return Err(bad(n, format!("{} values, the first line has {}", row.len(), head.len())));
        }
        let ds = &row[date_col];
        let date = crate::types::parse_date(ds).map_err(|e| bad(n, e.to_string()))?;
        if !seen.insert(date) {
            return Err(bad(n, format!("{ds} appears twice")));
        }
        let computed = day(date)?;
        for &(c, p) in &cols {
            if row[c].is_empty() {
                continue;
            }
            let want = minutes(&row[c]).ok_or_else(|| bad(n, format!("{} is {:?}: use 24-hour HH:MM", PRAYERS[p], row[c])))?;
            let got = &computed.times()[p].time24;
            let diff = minutes(got).map(|g| (g - want + 720).rem_euclid(1440) - 720);
            match diff {
                Some(d) => diffs[p].push(d),
                None => missing[p] += 1,
            }
            if diff != Some(0) {
                all.push(Difference { date: ds.clone(), prayer: PRAYERS[p].into(), table: row[c].clone(), computed: got.clone(), diff });
            }
        }
    }
    if seen.is_empty() {
        return Err(bad(head_line, "the table has no days".into()));
    }

    let percent = |n: usize, of: usize| if of == 0 { 0.0 } else { 100.0 * n as f64 / of as f64 };
    let near = |v: &[i32], by: i32| v.iter().filter(|d| d.abs() <= by).count();
    let largest = |v: &[i32]| v.iter().map(|d| d.abs()).max().unwrap_or(0);
    cols.sort_by_key(|c| c.1);
    let prayers = cols
        .iter()
        .map(|&(_, p)| {
            let (v, times) = (&diffs[p], diffs[p].len() + missing[p]);
            PrayerComparison {
                prayer: PRAYERS[p].into(),
                times,
                exact: percent(near(v, 0), times),
                within_1: percent(near(v, 1), times),
                max_diff: largest(v),
                mean_diff: if v.is_empty() { 0.0 } else { v.iter().sum::<i32>() as f64 / v.len() as f64 },
            }
        })
        .collect();
    let every: Vec<i32> = diffs.concat();
    let not_computed: usize = missing.iter().sum();
    let times = every.len() + not_computed;
    all.sort_by(|a, b| {
        let size = |d: &Difference| d.diff.map_or(i32::MAX, i32::abs);
        size(b).cmp(&size(a)).then_with(|| a.date.cmp(&b.date))
    });
    all.truncate(WORST);
    Ok(Comparison {
        days: seen.len(),
        times,
        exact: percent(near(&every, 0), times),
        within_1: percent(near(&every, 1), times),
        max_diff: largest(&every),
        not_computed,
        prayers,
        worst: all,
    })
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "{} days, {} times: {:.2}% exact, {:.2}% within 1 minute, largest difference {} min",
            self.days, self.times, self.exact, self.within_1, self.max_diff)?;
        if self.not_computed > 0 {
            writeln!(f, "{} times of the table could not be computed", self.not_computed)?;
        }
        writeln!(f, "\n{:<8} {:>6} {:>8} {:>8} {:>5} {:>6}", "prayer", "times", "exact%", "±1 min%", "max", "mean")?;
        for p in &self.prayers {
            writeln!(f, "{:<8} {:>6} {:>8.2} {:>8.2} {:>5} {:>+6.2}", p.prayer, p.times, p.exact, p.within_1, p.max_diff, p.mean_diff)?;
        }
        if !self.worst.is_empty() {
            writeln!(f, "\n{:<11} {:<8} {:>6} {:>9} {:>5}", "date", "prayer", "table", "computed", "diff")?;
            for d in &self.worst {
                let diff = d.diff.map_or("-".to_owned(), |v| format!("{v:+}"));
                writeln!(f, "{:<11} {:<8} {:>6} {:>9} {:>5}", d.date, d.prayer, d.table, d.computed, diff)?;
            }
        }
        Ok(())
    }
}
