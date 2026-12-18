// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `PrayerEngine`: one day, a month, a year, a date range, night thirds, and several cities at once.

use chrono::NaiveDate;
#[cfg(feature = "parallel")]
use rayon::prelude::*;
use serde_json::Value;

use crate::astronomy::{apply_rounding, PreparedAstronomical};
use crate::calibrated::{self, PreparedCalibrated};
use crate::error::PrayerError;
use crate::types::{
    BatchDayResult, BatchScheduleResult, CalculationConfig, CalculationMode, Location,
    MethodPreset, MidnightRule, PrayerDay, PrayerInstant, SunnahTimes,
};

const MIN_MS: f64 = 60_000.0;

/// Prayer-time calculation engine.
///
/// Configure once with [`CalculationConfig`] (or use [`PrayerEngine::default()`]), then call
/// [`day`](Self::day), [`month`](Self::month), [`year`](Self::year), [`range`](Self::range),
/// or multi-city [`batch_day`](Self::batch_day) / [`batch_month`](Self::batch_month) / [`batch_year`](Self::batch_year).
#[derive(Debug, Clone)]
pub struct PrayerEngine {
    config: CalculationConfig,
}

impl Default for PrayerEngine {
    fn default() -> Self {
        Self::new(CalculationConfig::default())
    }
}

#[derive(Debug, Clone)]
enum PreparedInner {
    Calibrated(PreparedCalibrated),
    Astronomical(PreparedAstronomical),
}

/// Pre-validated, pre-resolved prayer-time calculator bound to one [`Location`] and [`CalculationConfig`].
///
/// Construct once via [`PrayerEngine::prepare`] and reuse for any number of days, months, or years
/// without re-parsing time zones, re-scanning city exceptions, or allocating JSON.
#[derive(Debug, Clone)]
pub struct PreparedLocation {
    inner: PreparedInner,
    config: CalculationConfig,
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
            day.imsak = Some(PrayerInstant::at(
                (m - n).rem_euclid(1440.0),
                ts - (n * MIN_MS).round() as i64,
            ));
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

    fn compute_core_day(&self, date: NaiveDate) -> Result<PrayerDay, PrayerError> {
        match &self.inner {
            PreparedInner::Calibrated(c) => c.day(date),
            PreparedInner::Astronomical(a) => a.day(date),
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

        let build = |fraction: f64| -> PrayerInstant {
            let m_norm = (mg_min + night_min * fraction).rem_euclid(1440.0);
            let m_out = apply_rounding(m_norm, self.config.rounding).rem_euclid(1440.0);
            PrayerInstant::at(
                m_out,
                (mg_ts as f64 + night_ms * fraction + (m_out - m_norm) * MIN_MS).round() as i64,
            )
        };

        Ok(SunnahTimes {
            middle_of_night: build(0.5),
            last_third_of_night: build(2.0 / 3.0),
            night_duration_minutes: night_min,
        })
    }
}

impl PrayerEngine {
    /// Creates an engine with the supplied [`CalculationConfig`].
    pub fn new(config: CalculationConfig) -> Self {
        Self { config }
    }

    /// Creates an engine locked to Mihrab's calibrated country rules.
    pub fn calibrated() -> Self {
        Self::new(CalculationConfig::calibrated())
    }

    /// Creates an engine using a standard global [`MethodPreset`].
    pub fn preset(preset: MethodPreset) -> Self {
        Self::new(CalculationConfig::preset(preset))
    }

    /// Returns a reference to the active configuration.
    pub fn config(&self) -> &CalculationConfig {
        &self.config
    }

    /// Resolves and caches all rules, city exceptions, and time-zone data for `location` once.
    pub fn prepare(&self, location: &Location) -> Result<PreparedLocation, PrayerError> {
        location.validate()?;
        self.config.validate()?;

        let cc = location
            .country_code
            .as_deref()
            .map(|s| s.trim().to_ascii_uppercase())
            .filter(|s| !s.is_empty());

        let can_calibrate = cc
            .as_deref()
            .map(calibrated::is_calibrated_country)
            .unwrap_or(false);

        let inner = match self.config.mode {
            CalculationMode::CalibratedOnly => {
                let code = cc.ok_or_else(|| PrayerError::UnsupportedCountry(String::new()))?;
                if !calibrated::is_calibrated_country(&code) {
                    return Err(PrayerError::UnsupportedCountry(code));
                }
                PreparedInner::Calibrated(PreparedCalibrated::new(location, &code, &self.config)?)
            }
            CalculationMode::Auto if can_calibrate => PreparedInner::Calibrated(
                PreparedCalibrated::new(location, cc.as_deref().unwrap(), &self.config)?,
            ),
            CalculationMode::Auto | CalculationMode::AstronomicalOnly => {
                PreparedInner::Astronomical(PreparedAstronomical::new(location, &self.config)?)
            }
        };

        Ok(PreparedLocation {
            inner,
            config: self.config.clone(),
        })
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

    /// The middle of the night after `date`'s maghrib, by [`CalculationConfig::midnight_rule`].
    pub fn midnight(&self, location: &Location, date: NaiveDate) -> Result<PrayerInstant, PrayerError> {
        Ok(self.sunnah_times(location, date)?.middle_of_night)
    }

    /// Calculates prayer times for multiple cities on the same `date` (parallel when `parallel` feature is enabled).
    pub fn batch_day(&self, locations: &[Location], date: NaiveDate) -> Vec<BatchDayResult> {
        #[cfg(feature = "parallel")]
        let iter = locations.par_iter();
        #[cfg(not(feature = "parallel"))]
        let iter = locations.iter();
        iter.map(|loc| BatchDayResult {
            location: loc.clone(),
            result: self.day(loc, date),
        })
        .collect()
    }

    /// Calculates a full month's schedule for multiple cities at once (parallel when `parallel` feature is enabled).
    pub fn batch_month(
        &self,
        locations: &[Location],
        year: i32,
        month: u32,
    ) -> Vec<BatchScheduleResult> {
        #[cfg(feature = "parallel")]
        let iter = locations.par_iter();
        #[cfg(not(feature = "parallel"))]
        let iter = locations.iter();
        iter.map(|loc| BatchScheduleResult {
            location: loc.clone(),
            result: self.month(loc, year, month),
        })
        .collect()
    }

    /// Calculates a full year's schedule for multiple cities at once (parallel when `parallel` feature is enabled).
    pub fn batch_year(&self, locations: &[Location], year: i32) -> Vec<BatchScheduleResult> {
        #[cfg(feature = "parallel")]
        let iter = locations.par_iter();
        #[cfg(not(feature = "parallel"))]
        let iter = locations.iter();
        iter.map(|loc| BatchScheduleResult {
            location: loc.clone(),
            result: self.year(loc, year),
        })
        .collect()
    }

    /// Calculates an inclusive date range `[start, end]` for multiple cities at once (parallel when `parallel` feature is enabled).
    pub fn batch_range(
        &self,
        locations: &[Location],
        start: NaiveDate,
        end: NaiveDate,
    ) -> Vec<BatchScheduleResult> {
        #[cfg(feature = "parallel")]
        let iter = locations.par_iter();
        #[cfg(not(feature = "parallel"))]
        let iter = locations.iter();
        iter.map(|loc| BatchScheduleResult {
            location: loc.clone(),
            result: self.range(loc, start, end),
        })
        .collect()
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
