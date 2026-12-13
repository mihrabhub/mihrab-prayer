//! `PrayerEngine`: one day, a month, a year, a date range, night thirds, and several cities at once.

use chrono::NaiveDate;
use serde_json::{json, Value};

use crate::astronomy::{apply_rounding, calculate_astronomical_day};
use crate::calibrated;
use crate::error::PrayerError;
use crate::types::{
    BatchDayResult, BatchScheduleResult, CalculationConfig, CalculationMode, CalculationSource,
    Location, MethodPreset, MidnightRule, PrayerDay, PrayerInstant, RoundingMode, SunnahTimes,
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

    /// Calculates prayer times for a single Gregorian `date` (`NaiveDate`).
    pub fn day(&self, location: &Location, date: NaiveDate) -> Result<PrayerDay, PrayerError> {
        let mut day = self.compute_core_day(location, date)?;
        if let (Some(n), Some(m), Some(ts)) = (self.config.imsak_minutes, day.fajr.minutes, day.fajr.timestamp_ms) {
            day.imsak = Some(PrayerInstant::at((m - n).rem_euclid(1440.0), ts - (n * MIN_MS).round() as i64));
        }
        if self.config.include_sunnah {
            day.sunnah = self.compute_sunnah_for_day(location, date, &day).ok();
        }
        Ok(day)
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
        let start = NaiveDate::from_ymd_opt(year, month, 1)
            .ok_or_else(|| PrayerError::InvalidDate(format!("{year}-{month:02}")))?;
        let (ny, nm) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
        let next_start = NaiveDate::from_ymd_opt(ny, nm, 1)
            .ok_or_else(|| PrayerError::InvalidDate(format!("{ny}-{nm:02}")))?;
        let end = next_start
            .pred_opt()
            .ok_or_else(|| PrayerError::InvalidDate("date underflow".into()))?;
        self.range(location, start, end)
    }

    /// Calculates prayer times for every day in a Gregorian year (`365` or `366` days).
    pub fn year(&self, location: &Location, year: i32) -> Result<Vec<PrayerDay>, PrayerError> {
        let start = NaiveDate::from_ymd_opt(year, 1, 1)
            .ok_or_else(|| PrayerError::InvalidDate(year.to_string()))?;
        let end = NaiveDate::from_ymd_opt(year, 12, 31)
            .ok_or_else(|| PrayerError::InvalidDate(year.to_string()))?;
        self.range(location, start, end)
    }

    /// Calculates prayer times for an inclusive Gregorian date range `[start, end]`.
    pub fn range(
        &self,
        location: &Location,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<PrayerDay>, PrayerError> {
        if start > end {
            return Err(PrayerError::InvalidDate(format!(
                "start ({start}) is after end ({end})"
            )));
        }
        let len = (end - start).num_days() as usize + 1;
        let mut out = Vec::with_capacity(len);
        let mut d = start;
        while d <= end {
            out.push(self.day(location, d)?);
            match d.succ_opt() {
                Some(next) => d = next,
                None => break,
            }
        }
        Ok(out)
    }

    /// Computes Sunnah night divisions (`middle_of_night` and `last_third_of_night`)
    /// from `date`'s Maghrib to the following day's Fajr.
    pub fn sunnah_times(
        &self,
        location: &Location,
        date: NaiveDate,
    ) -> Result<SunnahTimes, PrayerError> {
        let today = self.compute_core_day(location, date)?;
        self.compute_sunnah_for_day(location, date, &today)
    }

    /// The middle of the night after `date`'s maghrib, by [`CalculationConfig::midnight_rule`].
    pub fn midnight(&self, location: &Location, date: NaiveDate) -> Result<PrayerInstant, PrayerError> {
        Ok(self.sunnah_times(location, date)?.middle_of_night)
    }

    /// Calculates prayer times for multiple cities on the same `date`.
    pub fn batch_day(&self, locations: &[Location], date: NaiveDate) -> Vec<BatchDayResult> {
        locations
            .iter()
            .map(|loc| BatchDayResult {
                location: loc.clone(),
                result: self.day(loc, date),
            })
            .collect()
    }

    /// Calculates a full month's schedule for multiple cities at once.
    pub fn batch_month(
        &self,
        locations: &[Location],
        year: i32,
        month: u32,
    ) -> Vec<BatchScheduleResult> {
        locations
            .iter()
            .map(|loc| BatchScheduleResult {
                location: loc.clone(),
                result: self.month(loc, year, month),
            })
            .collect()
    }

    /// Calculates a full year's schedule for multiple cities at once.
    pub fn batch_year(&self, locations: &[Location], year: i32) -> Vec<BatchScheduleResult> {
        locations
            .iter()
            .map(|loc| BatchScheduleResult {
                location: loc.clone(),
                result: self.year(loc, year),
            })
            .collect()
    }

    /// Calculates an inclusive date range `[start, end]` for multiple cities at once.
    pub fn batch_range(
        &self,
        locations: &[Location],
        start: NaiveDate,
        end: NaiveDate,
    ) -> Vec<BatchScheduleResult> {
        locations
            .iter()
            .map(|loc| BatchScheduleResult {
                location: loc.clone(),
                result: self.range(loc, start, end),
            })
            .collect()
    }

    fn compute_core_day(
        &self,
        location: &Location,
        date: NaiveDate,
    ) -> Result<PrayerDay, PrayerError> {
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

        match self.config.mode {
            CalculationMode::CalibratedOnly => {
                let code = cc.ok_or_else(|| PrayerError::UnsupportedCountry(String::new()))?;
                if !calibrated::is_calibrated_country(&code) {
                    return Err(PrayerError::UnsupportedCountry(code));
                }
                self.run_calibrated(location, &code, date)
            }
            CalculationMode::Auto if can_calibrate => {
                self.run_calibrated(location, cc.as_deref().unwrap(), date)
            }
            CalculationMode::Auto | CalculationMode::AstronomicalOnly => {
                calculate_astronomical_day(location, date, &self.config)
            }
        }
    }

    fn run_calibrated(
        &self,
        loc: &Location,
        cc: &str,
        date: NaiveDate,
    ) -> Result<PrayerDay, PrayerError> {
        let date_str = date.format("%Y-%m-%d").to_string();
        let elev = if self.config.horizon.use_elevation {
            loc.elevation_m
        } else {
            0.0
        };
        let input = json!({
            "countryCode": cc,
            "lat": loc.latitude,
            "lng": loc.longitude,
            "dateStr": date_str,
            "timeZone": loc.time_zone,
            "city": loc.city_name,
            "cityName": loc.city_name,
            "asciiName": loc.ascii_name,
            "cityId": loc.city_id,
            "elevationM": elev,
        });
        let out = calibrated::calculate_calibrated_day(&input).map_err(|msg| {
            if msg.starts_with("Unknown time zone:") {
                PrayerError::InvalidTimeZone(loc.time_zone.clone())
            } else {
                PrayerError::Internal(msg)
            }
        })?;

        let extra = self.config.precaution.add(self.config.offsets);
        let extract = |key: &str, extra_min: f64| -> PrayerInstant {
            let p = &out["prayers"][key];
            let base_min = p["min"].as_f64();
            let base_ts = p["timeMs"].as_f64();
            match (base_min, base_ts) {
                (Some(m), Some(ts)) if extra_min == 0.0 => {
                    let mut i = PrayerInstant::at(m, ts.round() as i64);
                    // Keep the engine's own HH:MM (identical to the app).
                    i.time24 = p["time24"].as_str().unwrap_or("--:--").to_owned();
                    i
                }
                (Some(m), Some(ts)) => {
                    let adj_m = apply_rounding(m + extra_min, RoundingMode::Nearest);
                    let delta_ms = (adj_m - m) * MIN_MS;
                    PrayerInstant::at(adj_m, (ts + delta_ms).round() as i64)
                }
                _ => PrayerInstant::none(),
            }
        };

        Ok(PrayerDay {
            date: date_str,
            time_zone: out["timeZone"]
                .as_str()
                .unwrap_or(&loc.time_zone)
                .to_owned(),
            source: CalculationSource::Calibrated {
                country_code: cc.to_owned(),
            },
            is_ramadan: out["ramadan"].as_bool().unwrap_or(false),
            imsak: None,
            fajr: extract("fajr", extra.fajr),
            sunrise: extract("sunrise", extra.sunrise),
            dhuhr: extract("dhuhr", extra.dhuhr),
            asr: extract("asr", extra.asr),
            maghrib: extract("maghrib", extra.maghrib),
            isha: extract("isha", extra.isha),
            sunnah: None,
        })
    }

    fn compute_sunnah_for_day(
        &self,
        loc: &Location,
        date: NaiveDate,
        today: &PrayerDay,
    ) -> Result<SunnahTimes, PrayerError> {
        let next_date = date
            .succ_opt()
            .ok_or_else(|| PrayerError::InvalidDate("date overflow".into()))?;
        let tomorrow = self.compute_core_day(loc, next_date)?;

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
            PrayerInstant::at(m_out, (mg_ts as f64 + night_ms * fraction + (m_out - m_norm) * MIN_MS).round() as i64)
        };

        Ok(SunnahTimes {
            middle_of_night: build(0.5),
            last_third_of_night: build(2.0 / 3.0),
            night_duration_minutes: night_min,
        })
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
