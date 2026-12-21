//! IANA time zones, backed by jiff with its embedded tz database (jiff-tzdb).
//!
//! The database is always the one compiled into the crate, never the operating system's, so a given engine
//! version gives the same times on every platform (desktop, phone, WASM, Python). Names are matched
//! exactly as before (case-sensitive): `africa/casablanca` is still rejected.

use chrono::{NaiveDate, NaiveDateTime, Timelike, Datelike};
use jiff::tz::{AmbiguousOffset, TimeZone};

/// A parsed IANA time zone.
#[derive(Debug, Clone)]
pub(crate) struct Zone(TimeZone);

/// The tz database version embedded in this build (e.g. `"2026f"`).
pub fn tzdb_version() -> &'static str {
    jiff_tzdb::VERSION
}

pub(crate) enum Local {
    /// One UTC instant (milliseconds).
    Single(i64),
    /// The wall time occurs twice; the earlier UTC instant.
    Ambiguous(i64),
    /// The wall time is skipped (spring-forward gap).
    None,
}

impl Zone {
    pub(crate) fn parse(name: &str) -> Option<Zone> {
        let tz = jiff::tz::db().get(name).ok()?;
        (tz.iana_name() == Some(name)).then_some(Zone(tz))
    }

    /// UTC offset in seconds at the UTC instant `utc_ms`.
    pub(crate) fn offset_secs_at(&self, utc_ms: i64) -> i64 {
        let ts = jiff::Timestamp::from_millisecond(utc_ms).expect("timestamp in range");
        self.0.to_offset(ts).seconds() as i64
    }

    /// UTC offset in seconds at noon UTC of `date` (the engine's per-day probe).
    pub(crate) fn offset_secs_at_utc_noon(&self, date: NaiveDate) -> i64 {
        self.offset_secs_at(date.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp_millis())
    }

    /// UTC offset in seconds at a local wall time, resolving folds and gaps to the offset in force before
    /// the transition (Python zoneinfo's `fold=0`, which the Diyanet study used).
    pub(crate) fn offset_secs_at_local_fold0(&self, naive: NaiveDateTime) -> i64 {
        match self.0.to_ambiguous_timestamp(civil(naive)).offset() {
            AmbiguousOffset::Unambiguous { offset } => offset.seconds() as i64,
            AmbiguousOffset::Fold { before, .. } | AmbiguousOffset::Gap { before, .. } => before.seconds() as i64,
        }
    }

    /// Resolves a local wall time to UTC.
    pub(crate) fn from_local(&self, naive: NaiveDateTime) -> Local {
        let civil = civil(naive);
        let local_ms = naive.and_utc().timestamp_millis();
        match self.0.to_ambiguous_timestamp(civil).offset() {
            AmbiguousOffset::Unambiguous { offset } => Local::Single(local_ms - offset.seconds() as i64 * 1000),
            AmbiguousOffset::Fold { before, after } => {
                let a = local_ms - before.seconds() as i64 * 1000;
                let b = local_ms - after.seconds() as i64 * 1000;
                Local::Ambiguous(a.min(b))
            }
            AmbiguousOffset::Gap { .. } => Local::None,
        }
    }
}

fn civil(naive: NaiveDateTime) -> jiff::civil::DateTime {
    jiff::civil::DateTime::new(
        naive.year() as i16,
        naive.month() as i8,
        naive.day() as i8,
        naive.hour() as i8,
        naive.minute() as i8,
        naive.second() as i8,
        0,
    )
    .expect("civil date in range")
}
