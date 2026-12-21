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
use crate::error::PrayerError;
use crate::types::{
    AuthorityPolicy, BatchDayResult, BatchScheduleResult, Rules, CalculationMode, Location,
    MethodPreset, MidnightRule, PrayerDay, PrayerInstant, SunnahTimes,
};

const MIN_MS: f64 = 60_000.0;

/// Prayer-time calculation engine: one engine computes, [`Rules`] are data given to it.
///
/// The engine holds default rules ([`PrayerEngine::new`], [`PrayerEngine::default`]); change them at any
/// time with [`set_rules`](Self::set_rules), also from another thread while it computes. Every entry point
/// has a `_with` twin taking rules for that place, which fully replace the defaults for that call:
/// [`prepare`](Self::prepare) / [`prepare_with`](Self::prepare_with), [`batch_day`](Self::batch_day) /
/// [`batch_day_with`](Self::batch_day_with), and so on.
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

#[derive(Debug, Clone)]
enum PreparedInner {
    Calibrated(PreparedCalibrated),
    Astronomical(PreparedAstronomical),
    Authority(PreparedAuthority),
}

/// Pre-validated, pre-resolved prayer-time calculator bound to one [`Location`] and one set of [`Rules`].
///
/// Construct once via [`PrayerEngine::prepare`] (or `prepare_with`) and reuse for any number of days,
/// months, or years without re-parsing time zones, re-scanning city exceptions, or allocating JSON.
/// It is a fixed snapshot: later [`PrayerEngine::set_rules`] calls do not change it; check with
/// [`PrayerEngine::is_current`] and prepare again (cheap) when the rules changed.
#[derive(Debug, Clone)]
pub struct PreparedLocation {
    inner: PreparedInner,
    config: Arc<Rules>,
}

impl PreparedLocation {
    /// Calculates prayer times for a single Gregorian `date` (`NaiveDate`).
    pub fn day(&self, date: NaiveDate) -> Result<PrayerDay, PrayerError> {
        let mut day = self.compute_core_day(date)?;
        if let (Some(n), Some(m), Some(ts)) = (
            self.config.imsak_minutes,
            day.fajr.minutes,
            day.fajr.timestamp_ms,
        ) {
            let imsak_ts = ts - (n * MIN_MS).round() as i64;
            // Fajr minus n minutes on the clock, unless the clock changed in between.
            let zone = self.zone_for(date);
            let shift_min = (zone.offset_secs_at(imsak_ts) - zone.offset_secs_at(ts)) as f64 / 60.0;
            day.imsak = Some(PrayerInstant::at((m - n + shift_min).rem_euclid(1440.0), imsak_ts));
        }
        if self.config.include_sunnah {
            day.sunnah = self.compute_sunnah_for_day(date, &day).ok();
        }
        Ok(day)
    }

    /// Convenience wrapper accepting a `"YYYY-MM-DD"` date string.
    pub fn day_str(&self, date: &str) -> Result<PrayerDay, PrayerError> {
        let nd = NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|e| PrayerError::InvalidDate(e.to_string()))?;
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

    /// Computes Sunnah night divisions (`middle_of_night` and `last_third_of_night`)
    /// from `date`'s Maghrib to the following day's Fajr.
    pub fn sunnah_times(&self, date: NaiveDate) -> Result<SunnahTimes, PrayerError> {
        let today = self.compute_core_day(date)?;
        self.compute_sunnah_for_day(date, &today)
    }

    /// The rules this place was prepared with.
    pub fn rules(&self) -> &Rules {
        &self.config
    }

    fn compute_core_day(&self, date: NaiveDate) -> Result<PrayerDay, PrayerError> {
        match &self.inner {
            PreparedInner::Calibrated(c) => c.day(date),
            PreparedInner::Astronomical(a) => a.day(date),
            PreparedInner::Authority(a) => a.day(date),
        }
    }

    fn zone_for(&self, date: NaiveDate) -> &crate::tz::Zone {
        match &self.inner {
            PreparedInner::Calibrated(c) => c.zone_for(date),
            PreparedInner::Astronomical(a) => a.zone(),
            PreparedInner::Authority(a) => a.zone(),
        }
    }

    fn compute_sunnah_for_day(
        &self,
        date: NaiveDate,
        today: &PrayerDay,
    ) -> Result<SunnahTimes, PrayerError> {
        let next_date = date
            .succ_opt()
            .ok_or_else(|| PrayerError::InvalidDate("date overflow".into()))?;
        let tomorrow = self.compute_core_day(next_date)?;

        let end = match self.config.midnight_rule {
            MidnightRule::MaghribToFajr => tomorrow.fajr.timestamp_ms,
            MidnightRule::MaghribToSunrise => tomorrow.sunrise.timestamp_ms,
        };
        let (Some(mg_ts), Some(mg_min), Some(fj_ts)) = (
            today.maghrib.timestamp_ms,
            today.maghrib.minutes,
            end,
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
            let m_round = apply_rounding(m_raw, self.config.rounding);
            let ts = (mg_ts as f64 + night_ms * fraction + (m_round - m_raw) * MIN_MS).round() as i64;
            // Rounding can carry the instant across a clock change (a gap at midnight, say).
            let carry_min = (zone.offset_secs_at(ts) - zone.offset_secs_at(at_ts)) as f64 / 60.0;
            PrayerInstant::at((m_round + carry_min).rem_euclid(1440.0), ts)
        };

        Ok(SunnahTimes {
            middle_of_night: build(0.5),
            last_third_of_night: build(2.0 / 3.0),
            night_duration_minutes: night_min,
        })
    }
}

impl PrayerEngine {
    /// Creates an engine whose default rules are `rules`.
    pub fn new(rules: Rules) -> Self {
        Self { rules: RwLock::new(Arc::new(rules)) }
    }

    /// Creates an engine locked to Mihrab's calibrated country rules.
    pub fn calibrated() -> Self {
        Self::new(Rules::calibrated())
    }

    /// Creates an engine using a standard global [`MethodPreset`].
    pub fn preset(preset: MethodPreset) -> Self {
        Self::new(Rules::preset(preset))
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
        *prepared.config == *self.rules()
    }

    /// Resolves and caches all rules, city exceptions, and time-zone data for `location` once, with the
    /// engine's default rules.
    pub fn prepare(&self, location: &Location) -> Result<PreparedLocation, PrayerError> {
        prepare_resolved(location, self.rules())
    }

    /// Like [`prepare`](Self::prepare), with `rules` for this place instead of the defaults.
    pub fn prepare_with(&self, location: &Location, rules: &Rules) -> Result<PreparedLocation, PrayerError> {
        prepare_resolved(location, Arc::new(rules.clone()))
    }
    /// Calculates prayer times for a single Gregorian `date` (`NaiveDate`).
    pub fn day(&self, location: &Location, date: NaiveDate) -> Result<PrayerDay, PrayerError> {
        self.prepare(location)?.day(date)
    }

    /// Convenience wrapper accepting a `"YYYY-MM-DD"` date string.
    pub fn day_str(&self, location: &Location, date: &str) -> Result<PrayerDay, PrayerError> {
        let nd = NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map_err(|e| PrayerError::InvalidDate(e.to_string()))?;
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

    /// Computes Sunnah night divisions (`middle_of_night` and `last_third_of_night`)
    /// from `date`'s Maghrib to the following day's Fajr.
    pub fn sunnah_times(
        &self,
        location: &Location,
        date: NaiveDate,
    ) -> Result<SunnahTimes, PrayerError> {
        self.prepare(location)?.sunnah_times(date)
    }

    /// The middle of the night after `date`'s maghrib, by [`Rules::midnight_rule`].
    pub fn midnight(&self, location: &Location, date: NaiveDate) -> Result<PrayerInstant, PrayerError> {
        Ok(self.sunnah_times(location, date)?.middle_of_night)
    }

    /// Calculates prayer times for multiple cities on the same `date` (parallel when `parallel` feature is enabled).
    pub fn batch_day(&self, locations: &[Location], date: NaiveDate) -> Vec<BatchDayResult> {
        let rules = self.rules();
        batch(locations, |loc| (loc, rules.clone()), |p| p.day(date), |location, result| BatchDayResult { location, result })
    }

    /// Calculates a full month's schedule for multiple cities at once (parallel when `parallel` feature is enabled).
    pub fn batch_month(&self, locations: &[Location], year: i32, month: u32) -> Vec<BatchScheduleResult> {
        let rules = self.rules();
        batch(locations, |loc| (loc, rules.clone()), |p| p.month(year, month), sched)
    }

    /// Calculates a full year's schedule for multiple cities at once (parallel when `parallel` feature is enabled).
    pub fn batch_year(&self, locations: &[Location], year: i32) -> Vec<BatchScheduleResult> {
        let rules = self.rules();
        batch(locations, |loc| (loc, rules.clone()), |p| p.year(year), sched)
    }

    /// Calculates an inclusive date range `[start, end]` for multiple cities at once (parallel when `parallel` feature is enabled).
    pub fn batch_range(&self, locations: &[Location], start: NaiveDate, end: NaiveDate) -> Vec<BatchScheduleResult> {
        let rules = self.rules();
        batch(locations, |loc| (loc, rules.clone()), |p| p.range(start, end), sched)
    }

    /// Like [`batch_day`](Self::batch_day), each place with its own rules (`None`: the engine's defaults).
    pub fn batch_day_with(&self, places: &[(&Location, Option<&Rules>)], date: NaiveDate) -> Vec<BatchDayResult> {
        let rules = self.rules();
        batch(places, |p| place(p, &rules), |p| p.day(date), |location, result| BatchDayResult { location, result })
    }

    /// Like [`batch_month`](Self::batch_month), each place with its own rules (`None`: the engine's defaults).
    pub fn batch_month_with(&self, places: &[(&Location, Option<&Rules>)], year: i32, month: u32) -> Vec<BatchScheduleResult> {
        let rules = self.rules();
        batch(places, |p| place(p, &rules), |p| p.month(year, month), sched)
    }

    /// Like [`batch_year`](Self::batch_year), each place with its own rules (`None`: the engine's defaults).
    pub fn batch_year_with(&self, places: &[(&Location, Option<&Rules>)], year: i32) -> Vec<BatchScheduleResult> {
        let rules = self.rules();
        batch(places, |p| place(p, &rules), |p| p.year(year), sched)
    }

    /// Like [`batch_range`](Self::batch_range), each place with its own rules (`None`: the engine's defaults).
    pub fn batch_range_with(&self, places: &[(&Location, Option<&Rules>)], start: NaiveDate, end: NaiveDate) -> Vec<BatchScheduleResult> {
        let rules = self.rules();
        batch(places, |p| place(p, &rules), |p| p.range(start, end), sched)
    }
}

fn sched(location: Location, result: Result<Vec<PrayerDay>, PrayerError>) -> BatchScheduleResult {
    BatchScheduleResult { location, result }
}

fn place<'a>(p: &(&'a Location, Option<&Rules>), defaults: &Arc<Rules>) -> (&'a Location, Arc<Rules>) {
    (p.0, p.1.map_or_else(|| defaults.clone(), |r| Arc::new(r.clone())))
}

/// Runs one computation per item (in parallel with the `parallel` feature), each prepared once.
fn batch<I: Sync, T: Send, R: Send>(
    items: &[I],
    resolve: impl Fn(&I) -> (&Location, Arc<Rules>) + Sync + Send,
    compute: impl Fn(&PreparedLocation) -> Result<T, PrayerError> + Sync + Send,
    wrap: impl Fn(Location, Result<T, PrayerError>) -> R + Sync + Send,
) -> Vec<R> {
    #[cfg(feature = "parallel")]
    let iter = items.par_iter();
    #[cfg(not(feature = "parallel"))]
    let iter = items.iter();
    iter.map(|item| {
        let (loc, rules) = resolve(item);
        wrap(loc.clone(), prepare_resolved(loc, rules).and_then(|p| compute(&p)))
    })
    .collect()
}

/// The one place that decides how a location is computed (used by `prepare`, `prepare_with` and every
/// batch): `Only(id)` → `CalibratedOnly` → `AstronomicalOnly` → `Auto` (calibrated → official authority
/// when authorities are `Auto` → configured method).
fn prepare_resolved(location: &Location, rules: Arc<Rules>) -> Result<PreparedLocation, PrayerError> {
    location.validate()?;
    rules.validate()?;

    let cc = location
        .country_code
        .as_deref()
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty());

    let can_calibrate = cc
        .as_deref()
        .map(calibrated::is_calibrated_country)
        .unwrap_or(false);

    let authority = |id: &'static str, code: &str| -> Result<PreparedInner, PrayerError> {
        Ok(PreparedInner::Authority(PreparedAuthority::new(
            id, code, location.latitude, location.longitude, &location.time_zone,
        )?))
    };
    if let AuthorityPolicy::Only(want) = &rules.authorities {
        let code = cc.clone().ok_or_else(|| PrayerError::UnsupportedCountry(String::new()))?;
        let id = authority::ids()
            .into_iter()
            .find(|i| i.eq_ignore_ascii_case(want.trim()))
            .ok_or_else(|| PrayerError::InvalidParameter(format!("unknown authority {want:?}")))?;
        return Ok(PreparedLocation { inner: authority(id, &code)?, config: rules });
    }
    let chain_authority = match (&rules.authorities, rules.mode, cc.as_deref()) {
        (AuthorityPolicy::Auto, CalculationMode::Auto, Some(code)) if !can_calibrate => {
            authority::default_for_location(code, location.latitude, location.longitude)
        }
        _ => None,
    };
    if let (Some(id), Some(code)) = (chain_authority, cc.as_deref()) {
        return Ok(PreparedLocation { inner: authority(id, code)?, config: rules });
    }

    let inner = match rules.mode {
        CalculationMode::CalibratedOnly => {
            let code = cc.ok_or_else(|| PrayerError::UnsupportedCountry(String::new()))?;
            if !calibrated::is_calibrated_country(&code) {
                return Err(PrayerError::UnsupportedCountry(code));
            }
            PreparedInner::Calibrated(PreparedCalibrated::new(location, &code, &rules)?)
        }
        CalculationMode::Auto if can_calibrate => PreparedInner::Calibrated(
            PreparedCalibrated::new(location, cc.as_deref().unwrap(), &rules)?,
        ),
        CalculationMode::Auto | CalculationMode::AstronomicalOnly => {
            PreparedInner::Astronomical(PreparedAstronomical::new(location, &rules)?)
        }
    };

    Ok(PreparedLocation {
        inner,
        config: rules,
    })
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
