// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `PrayerEngine`: one day, a month, a year, a date range, night thirds, and several cities at once.

use chrono::NaiveDate;
#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde_json::Value;
use std::sync::{Arc, RwLock};

use crate::astronomy::{apply_rounding, PreparedAstronomical};
use crate::authority::{self, PreparedAuthority};
use crate::calibrated::{self, PreparedCalibrated};
use crate::compare::Comparison;
use crate::error::PrayerError;
use crate::rules::{Applied, Config, Method, MidnightRule, RoundingMode, RegionRule, Rules, Settings};
use crate::types::{BatchDayResult, BatchScheduleResult, Location, Night, PrayerDay, PrayerInstant};

const MIN_MS: f64 = 60_000.0;

/// Prayer-time calculation engine: one engine computes, [`Rules`] are data given to it.
///
/// The engine holds default rules ([`PrayerEngine::new`], [`PrayerEngine::default`]); change them at any
/// time with [`set_rules`](Self::set_rules), also from another thread while it computes.
/// [`prepare`](Self::prepare) and every batch also take a place with its own rules, which fully replace the
/// defaults for it: see [`Place`].
#[derive(Debug)]
pub struct PrayerEngine {
    rules: RwLock<Arc<Rules>>,
}

impl Default for PrayerEngine {
    fn default() -> Self {
        Self::new(Rules::default())
    }
}

/// A clone gets its own copy of the current rules: `set_rules` on one does not change the other.
impl Clone for PrayerEngine {
    fn clone(&self) -> Self {
        Self { rules: RwLock::new(self.rules()) }
    }
}

/// A place to compute, with or without its own rules: a [`Location`] (the engine's default rules), or a pair of a
/// location and [`Rules`], or `Option<Rules>` where `None` means the defaults. References work too.
///
/// ```
/// use mihrab_prayer::{Location, MethodPreset, PrayerEngine, Rules};
/// let engine = PrayerEngine::default();
/// let paris = Location::new(48.8566, 2.3522, "Europe/Paris");
/// let isna = Rules::using([MethodPreset::Isna.into()]);
/// engine.prepare(&paris)?;
/// engine.prepare((&paris, &isna))?;
/// # Ok::<(), mihrab_prayer::PrayerError>(())
/// ```
pub trait Place {
    /// The location.
    fn location(&self) -> &Location;
    /// Its own rules, or `None` for the engine's defaults.
    fn rules(&self) -> Option<&Rules> {
        None
    }
}

impl Place for Location {
    fn location(&self) -> &Location {
        self
    }
}

impl<P: Place + ?Sized> Place for &P {
    fn location(&self) -> &Location {
        (**self).location()
    }
    fn rules(&self) -> Option<&Rules> {
        (**self).rules()
    }
}

macro_rules! place_pair {
    ($($pair:ty, $s:ident => $loc:expr, $rules:expr;)+) => { $(
        impl Place for $pair {
            fn location(&$s) -> &Location { $loc }
            fn rules(&$s) -> Option<&Rules> { $rules }
        }
    )+ };
}
place_pair! {
    (Location, Rules), self => &self.0, Some(&self.1);
    (Location, Option<Rules>), self => &self.0, self.1.as_ref();
    (&Location, &Rules), self => self.0, Some(self.1);
    (&Location, Option<&Rules>), self => self.0, self.1;
}

#[derive(Debug, Clone)]
enum PreparedInner {
    Calibrated(PreparedCalibrated),
    Astronomical(PreparedAstronomical),
    Authority(PreparedAuthority),
}

/// Pre-validated, pre-resolved prayer-time calculator bound to one [`Location`] and one set of [`Rules`].
///
/// Construct once via [`PrayerEngine::prepare`] and reuse for any number of days,
/// months, or years without re-parsing time zones, re-scanning city exceptions, or allocating JSON.
/// It is a fixed snapshot: later [`PrayerEngine::set_rules`] calls do not change it; check with
/// [`PrayerEngine::is_current`] and prepare again (cheap) when the rules changed.
#[derive(Debug, Clone)]
pub struct PreparedLocation {
    inner: PreparedInner,
    location: Location,
    rules: Arc<Rules>,
    /// The rules' settings for this place's country.
    settings: Settings,
    method: Method,
}

impl PreparedLocation {
    /// Calculates prayer times for a single Gregorian `date` (`NaiveDate`).
    pub fn day(&self, date: NaiveDate) -> Result<PrayerDay, PrayerError> {
        match &self.inner {
            PreparedInner::Calibrated(c) => c.day(date),
            PreparedInner::Astronomical(a) => a.day(date),
            PreparedInner::Authority(a) => a.day(date),
        }
    }

    /// Convenience wrapper accepting a `"YYYY-MM-DD"` date string.
    pub fn day_str(&self, date: &str) -> Result<PrayerDay, PrayerError> {
        let nd = crate::types::parse_date(date)?;
        self.day(nd)
    }

    /// Calculates prayer times for every day in a Gregorian month (`month` in `1..=12`).
    pub fn month(&self, year: i32, month: u32) -> Result<Vec<PrayerDay>, PrayerError> {
        let start = NaiveDate::from_ymd_opt(year, month, 1)
            .ok_or_else(|| PrayerError::InvalidDate(format!("{year}-{month:02}")))?;
        let (ny, nm) = if month == 12 {
            (year + 1, 1)
        } else {
            (year, month + 1)
        };
        let next_start = NaiveDate::from_ymd_opt(ny, nm, 1)
            .ok_or_else(|| PrayerError::InvalidDate(format!("{ny}-{nm:02}")))?;
        let end = next_start
            .pred_opt()
            .ok_or_else(|| PrayerError::InvalidDate("date underflow".into()))?;
        self.range(start, end)
    }

    /// Calculates prayer times for every day in a Gregorian year (`365` or `366` days).
    pub fn year(&self, year: i32) -> Result<Vec<PrayerDay>, PrayerError> {
        let start = NaiveDate::from_ymd_opt(year, 1, 1)
            .ok_or_else(|| PrayerError::InvalidDate(year.to_string()))?;
        let end = NaiveDate::from_ymd_opt(year, 12, 31)
            .ok_or_else(|| PrayerError::InvalidDate(year.to_string()))?;
        self.range(start, end)
    }

    /// Calculates prayer times for an inclusive Gregorian date range `[start, end]`.
    pub fn range(&self, start: NaiveDate, end: NaiveDate) -> Result<Vec<PrayerDay>, PrayerError> {
        if start > end {
            return Err(PrayerError::InvalidDate(format!(
                "start ({start}) is after end ({end})"
            )));
        }
        let len = (end - start).num_days() as usize + 1;
        let mut out = Vec::with_capacity(len);
        let mut d = start;
        while d <= end {
            out.push(self.day(d)?);
            match d.succ_opt() {
                Some(next) => d = next,
                None => break,
            }
        }
        Ok(out)
    }

    /// The night that begins at `date`'s maghrib: its middle and its last third.
    pub fn night(&self, date: NaiveDate) -> Result<Night, PrayerError> {
        let today = self.day(date)?;
        self.night_of(date, &today)
    }

    /// The night in progress at `now_ms` (Unix milliseconds), or the coming one during the day. After midnight
    /// it is the night that began the evening before.
    pub fn night_at(&self, now_ms: i64) -> Result<Night, PrayerError> {
        let utc = chrono::DateTime::from_timestamp_millis(now_ms)
            .ok_or_else(|| PrayerError::InvalidDate(format!("timestamp {now_ms}")))?;
        let offset = self.zone_for(utc.date_naive()).offset_secs_at(now_ms);
        let today = (utc.naive_utc() + chrono::Duration::seconds(offset)).date();
        let yesterday = today.pred_opt().ok_or_else(|| PrayerError::InvalidDate("date underflow".into()))?;
        // A night without a maghrib or a fajr (polar day) cannot be the one in progress.
        if let Ok(n) = self.night(yesterday) {
            if n.end.timestamp_ms.is_some_and(|end| now_ms < end) {
                return Ok(n);
            }
        }
        self.night(today)
    }

    /// Compares these times with a table: CSV text with the header
    /// `date,fajr,sunrise,dhuhr,asr,maghrib,isha` (columns may be missing or in another order), dates as
    /// `YYYY-MM-DD` and times as 24-hour `HH:MM`. Nothing is changed by it.
    pub fn compare_csv(&self, csv: &str) -> Result<Comparison, PrayerError> {
        crate::compare::compare(csv, |d| self.day(d))
    }

    /// The rules this place was prepared with.
    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// The place.
    pub fn location(&self) -> &Location {
        &self.location
    }

    /// The same place prepared with other rules; this one does not change.
    pub fn with_rules(&self, rules: &Rules) -> Result<Self, PrayerError> {
        prepare_resolved(&self.location, Arc::new(rules.clone()))
    }

    /// The rule in effect here: the method that covers the place, with your settings applied.
    pub fn applied(&self) -> Applied {
        applied_place(&self.location, self.method, &self.settings)
    }

    fn zone_for(&self, date: NaiveDate) -> &crate::tz::Zone {
        match &self.inner {
            PreparedInner::Calibrated(c) => c.zone_for(date),
            PreparedInner::Astronomical(a) => a.zone(),
            PreparedInner::Authority(a) => a.zone(),
        }
    }

    fn night_of(&self, date: NaiveDate, today: &PrayerDay) -> Result<Night, PrayerError> {
        let next_date = date
            .succ_opt()
            .ok_or_else(|| PrayerError::InvalidDate("date overflow".into()))?;
        let tomorrow = self.day(next_date)?;

        let end = match self.settings.midnight_rule.unwrap_or_default() {
            MidnightRule::MaghribToFajr => tomorrow.fajr,
            MidnightRule::MaghribToSunrise => tomorrow.sunrise,
        };
        let rounding = self.settings.rounding.values()[5].unwrap_or(RoundingMode::Nearest);
        let (Some(mg_ts), Some(mg_min), Some(fj_ts)) = (
            today.maghrib.timestamp_ms,
            today.maghrib.minutes,
            end.timestamp_ms,
        ) else {
            return Err(PrayerError::Internal(
                "cannot compute the night without maghrib and the next day's fajr or sunrise".into(),
            ));
        };

        let night_ms = (fj_ts - mg_ts).max(0) as f64;
        let night_min = night_ms / MIN_MS;

        // Elapsed minutes after maghrib differ from the wall clock if the clock changes during the night.
        let zone = self.zone_for(date);
        let mg_off = zone.offset_secs_at(mg_ts);
        let build = |fraction: f64| -> PrayerInstant {
            let at_ts = (mg_ts as f64 + night_ms * fraction).round() as i64;
            let shift_min = (zone.offset_secs_at(at_ts) - mg_off) as f64 / 60.0;
            // Round before wrapping to 0..1440, so rounding up to midnight never moves the instant a day back.
            let m_raw = mg_min + night_min * fraction + shift_min;
            let m_round = apply_rounding(m_raw, rounding);
            let ts = (mg_ts as f64 + night_ms * fraction + (m_round - m_raw) * MIN_MS).round() as i64;
            // Rounding can carry the instant across a clock change (a gap at midnight, say).
            let carry_min = (zone.offset_secs_at(ts) - zone.offset_secs_at(at_ts)) as f64 / 60.0;
            PrayerInstant::at((m_round + carry_min).rem_euclid(1440.0), ts)
        };

        Ok(Night {
            date: today.date.clone(),
            time_zone: today.time_zone.clone(),
            start: today.maghrib.clone(),
            middle: build(0.5),
            last_third: build(2.0 / 3.0),
            end,
            duration_minutes: night_min,
        })
    }
}

impl PrayerEngine {
    /// Creates an engine whose default rules are `rules`.
    pub fn new(rules: Rules) -> Self {
        Self { rules: RwLock::new(Arc::new(rules)) }
    }

    /// A snapshot of the current default rules.
    pub fn rules(&self) -> Arc<Rules> {
        self.rules.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Replaces the default rules. Safe while other threads compute: each call takes a full snapshot
    /// when it starts and never sees half-changed rules. Places prepared before keep their rules
    /// (see [`is_current`](Self::is_current)).
    pub fn set_rules(&self, rules: Rules) {
        *self.rules.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(rules);
    }

    /// Whether `prepared` was prepared with rules equal to this engine's current default rules.
    pub fn is_current(&self, prepared: &PreparedLocation) -> bool {
        *prepared.rules == *self.rules()
    }

    /// Resolves and caches all rules, city exceptions, and time-zone data for a place once: `prepare(&location)`
    /// with the engine's default rules, `prepare((&location, &rules))` with others.
    pub fn prepare(&self, place: impl Place) -> Result<PreparedLocation, PrayerError> {
        prepare_resolved(place.location(), own_or(&place, &self.rules()))
    }

    /// Calculates prayer times for a single Gregorian `date` (`NaiveDate`).
    pub fn day(&self, location: &Location, date: NaiveDate) -> Result<PrayerDay, PrayerError> {
        self.prepare(location)?.day(date)
    }

    /// Convenience wrapper accepting a `"YYYY-MM-DD"` date string.
    pub fn day_str(&self, location: &Location, date: &str) -> Result<PrayerDay, PrayerError> {
        let nd = crate::types::parse_date(date)?;
        self.day(location, nd)
    }

    /// Calculates prayer times for every day in a Gregorian month (`month` in `1..=12`).
    pub fn month(
        &self,
        location: &Location,
        year: i32,
        month: u32,
    ) -> Result<Vec<PrayerDay>, PrayerError> {
        self.prepare(location)?.month(year, month)
    }

    /// Calculates prayer times for every day in a Gregorian year (`365` or `366` days).
    pub fn year(&self, location: &Location, year: i32) -> Result<Vec<PrayerDay>, PrayerError> {
        self.prepare(location)?.year(year)
    }

    /// Calculates prayer times for an inclusive Gregorian date range `[start, end]`.
    pub fn range(
        &self,
        location: &Location,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<PrayerDay>, PrayerError> {
        self.prepare(location)?.range(start, end)
    }

    /// The night that begins at `date`'s maghrib: its middle and its last third.
    pub fn night(&self, location: &Location, date: NaiveDate) -> Result<Night, PrayerError> {
        self.prepare(location)?.night(date)
    }

    /// The night in progress at `now_ms` (Unix milliseconds), or the coming one during the day.
    pub fn night_at(&self, location: &Location, now_ms: i64) -> Result<Night, PrayerError> {
        self.prepare(location)?.night_at(now_ms)
    }

    /// Calculates prayer times for multiple cities on the same `date` (parallel when `parallel` feature is enabled).
    /// Each [`Place`] may have its own rules; an error stays with its place.
    pub fn batch_day<P: Place + Sync>(&self, places: &[P], date: NaiveDate) -> Vec<BatchDayResult> {
        batch(places, self.rules(), |p| p.day(date), |location, result| BatchDayResult { location, result })
    }

    /// Calculates a full month's schedule for multiple cities at once, like [`batch_day`](Self::batch_day).
    pub fn batch_month<P: Place + Sync>(&self, places: &[P], year: i32, month: u32) -> Vec<BatchScheduleResult> {
        batch(places, self.rules(), |p| p.month(year, month), sched)
    }

    /// Calculates a full year's schedule for multiple cities at once, like [`batch_day`](Self::batch_day).
    pub fn batch_year<P: Place + Sync>(&self, places: &[P], year: i32) -> Vec<BatchScheduleResult> {
        batch(places, self.rules(), |p| p.year(year), sched)
    }

    /// Calculates an inclusive date range `[start, end]` for multiple cities at once, like [`batch_day`](Self::batch_day).
    pub fn batch_range<P: Place + Sync>(&self, places: &[P], start: NaiveDate, end: NaiveDate) -> Vec<BatchScheduleResult> {
        batch(places, self.rules(), |p| p.range(start, end), sched)
    }
}

fn sched(location: Location, result: Result<Vec<PrayerDay>, PrayerError>) -> BatchScheduleResult {
    BatchScheduleResult { location, result }
}

fn own_or(place: &impl Place, defaults: &Arc<Rules>) -> Arc<Rules> {
    place.rules().map_or_else(|| defaults.clone(), |r| Arc::new(r.clone()))
}

/// Runs one computation per item (in parallel with the `parallel` feature), each prepared once.
fn batch<P: Place + Sync, T: Send, R: Send>(
    items: &[P],
    defaults: Arc<Rules>,
    compute: impl Fn(&PreparedLocation) -> Result<T, PrayerError> + Sync + Send,
    wrap: impl Fn(Location, Result<T, PrayerError>) -> R + Sync + Send,
) -> Vec<R> {
    #[cfg(feature = "parallel")]
    let iter = items.par_iter();
    #[cfg(not(feature = "parallel"))]
    let iter = items.iter();
    iter.map(|item| {
        let loc = item.location();
        wrap(loc.clone(), prepare_resolved(loc, own_or(item, &defaults)).and_then(|p| compute(&p)))
    })
    .collect()
}

/// The first method that covers the place, authorities resolved to one.
fn choose(methods: &[Method], cc: Option<&str>, lat: f64, lng: f64) -> Result<Method, PrayerError> {
    methods
        .iter()
        .find_map(|m| match (*m, cc) {
            (Method::Preset(_), _) => Some(*m),
            (Method::Calibrated, Some(cc)) => calibrated::is_calibrated_country(cc).then_some(*m),
            (Method::LocalAuthority, Some(cc)) => authority::default_for_location(cc, lat, lng).map(Method::Authority),
            (Method::Authority(id), Some(cc)) => authority::covers_location(id, cc, lat, lng).then_some(*m),
            _ => None,
        })
        .ok_or_else(|| not_covered(methods, cc))
}

fn not_covered(methods: &[Method], cc: Option<&str>) -> PrayerError {
    PrayerError::NotCovered {
        country: cc.unwrap_or_default().to_owned(),
        methods: methods.iter().map(|m| m.as_str().to_owned()).collect(),
    }
}

/// The one place that decides how a location is computed (used by `prepare` and every batch).
fn prepare_resolved(location: &Location, rules: Arc<Rules>) -> Result<PreparedLocation, PrayerError> {
    location.validate()?;
    rules.validate()?;
    let cc = location.country();
    let (methods, settings) = rules.for_country(cc.as_deref());
    let method = choose(methods, cc.as_deref(), location.latitude, location.longitude)?;
    let inner = match (method, cc.as_deref()) {
        (Method::Calibrated, Some(cc)) => PreparedInner::Calibrated(PreparedCalibrated::new(location, cc, &settings)?),
        (Method::Authority(id), Some(cc)) => PreparedInner::Authority(PreparedAuthority::new(id, cc, location, &settings)?),
        (Method::Preset(p), _) => {
            PreparedInner::Astronomical(PreparedAstronomical::new(location, Config::preset(p).apply(&settings))?)
        }
        _ => return Err(not_covered(methods, cc.as_deref())),
    };
    Ok(PreparedLocation { inner, location: location.clone(), rules, settings, method })
}

fn applied_preset(p: crate::rules::MethodPreset, cc: Option<&str>, s: &Settings) -> Applied {
    Applied::from_config(p.as_str(), cc, &Config::preset(p).apply(s), s)
}

fn applied_place(loc: &Location, method: Method, s: &Settings) -> Applied {
    let cc = loc.country();
    let code = cc.as_deref().unwrap_or_default();
    match method {
        Method::Calibrated => calibrated::applied_place(loc, code, s),
        Method::Authority(id) => authority::applied(id, code, Some((loc.latitude, loc.longitude)), s)
            .expect("the method was chosen because it covers the place"),
        Method::Preset(p) => applied_preset(p, cc.as_deref(), s),
        Method::LocalAuthority => unreachable!("resolved to one authority"),
    }
}

impl Rules {
    /// The rule in effect at a place, without computing any time.
    pub fn resolve(&self, location: &Location) -> Result<Applied, PrayerError> {
        location.validate()?;
        self.validate()?;
        let cc = location.country();
        let (methods, settings) = self.for_country(cc.as_deref());
        let method = choose(methods, cc.as_deref(), location.latitude, location.longitude)?;
        Ok(applied_place(location, method, &settings))
    }

    /// The rule in effect in a country (two-letter code), with every region whose rule differs in
    /// [`Applied::exceptions`].
    pub fn resolve_country(&self, country_code: &str) -> Result<Applied, PrayerError> {
        self.validate()?;
        let cc = country_code.trim().to_ascii_uppercase();
        crate::rules::check_country_code(&cc)?;
        let (methods, settings) = self.for_country(Some(&cc));
        let mut regional: Vec<&'static str> = Vec::new();
        for m in methods {
            let mut found = match *m {
                Method::Preset(p) => applied_preset(p, Some(&cc), &settings),
                Method::Calibrated if calibrated::is_calibrated_country(&cc) => calibrated::applied_country(&cc, &settings),
                Method::Calibrated => continue,
                Method::LocalAuthority => {
                    regional.extend(authority::regional_officials(&cc));
                    match authority::default_for_country(&cc).and_then(|id| authority::applied(id, &cc, None, &settings)) {
                        Some(a) => a,
                        None => continue,
                    }
                }
                Method::Authority(id) => {
                    if !authority::regions(id, &cc).is_empty() {
                        regional.push(id);
                        continue;
                    }
                    match authority::applied(id, &cc, None, &settings) {
                        Some(a) => a,
                        None => continue,
                    }
                }
            };
            let mut own: Vec<RegionRule> = Vec::new();
            for id in regional {
                let Some(there) = authority::applied(id, &cc, None, &settings) else { continue };
                let changes = found.changes_to(&there);
                own.extend(authority::regions(id, &cc).into_iter().map(|name| RegionRule {
                    name,
                    name_ar: None,
                    method: Some(id.to_owned()),
                    changes: changes.clone(),
                }));
                own.extend(there.exceptions);
            }
            own.append(&mut found.exceptions);
            found.exceptions = own;
            return Ok(found);
        }
        if let Some(id) = regional.first() {
            return Err(PrayerError::InvalidParameter(format!(
                "in {cc}, {id} covers only {}: resolve a place there, or add a method that covers every place at the end of use",
                authority::regions(id, &cc).join(", ")
            )));
        }
        Err(not_covered(methods, Some(&cc)))
    }
}

/// Low-level JSON entry point for WASM / FFI bindings.
pub fn calculate_calibrated_json(input: &Value) -> Result<Value, PrayerError> {
    calibrated::calculate_calibrated_day(input).map_err(PrayerError::Internal)
}

/// Returns `true` if the given ISO-3166-1 alpha-2 country code has a calibrated profile.
pub fn is_calibrated_country(country_code: &str) -> bool {
    calibrated::is_calibrated_country(&country_code.trim().to_ascii_uppercase())
}

/// Returns the sorted list of all calibrated ISO-3166-1 alpha-2 country codes.
pub fn calibrated_countries() -> Vec<String> {
    let mut codes: Vec<String> = calibrated::rules()
        .as_object()
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default();
    codes.sort();
    codes
}
