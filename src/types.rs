// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Public data models, presets, and configuration builders for `mihrab-prayer`.

use serde::{Deserialize, Serialize};

use crate::error::PrayerError;

/// Reads `YYYY-MM-DD`.
pub(crate) fn parse_date(s: &str) -> Result<chrono::NaiveDate, PrayerError> {
    let shape = s.len() == 10 && s.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() });
    if !shape {
        return Err(PrayerError::InvalidDate(format!("{s:?}: write dates as YYYY-MM-DD, like \"2026-03-01\"")));
    }
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| PrayerError::InvalidDate(format!("{s:?}: there is no such day")))
}

/// Observer location used across single-day, month, year, range, and multi-city batch calls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Location {
    /// Latitude in decimal degrees (`-90.0..=90.0`, positive North).
    pub latitude: f64,
    /// Longitude in decimal degrees (`-180.0..=180.0`, positive East).
    pub longitude: f64,
    /// IANA time zone identifier (e.g. `"Africa/Casablanca"`, `"Asia/Riyadh"`, `"Europe/London"`).
    pub time_zone: String,
    /// Optional ISO-3166-1 alpha-2 country code (e.g. `"MA"`, `"SA"`, `"EG"`).
    #[serde(default)]
    pub country_code: Option<String>,
    /// Optional display or Arabic city name (used for city-specific calibrated exceptions & batch labels).
    #[serde(default)]
    pub city_name: Option<String>,
    /// Optional ASCII city name (used for calibrated exception matching).
    #[serde(default)]
    pub ascii_name: Option<String>,
    /// Optional stable city identifier (used for calibrated exception matching & batch keys).
    #[serde(default)]
    pub city_id: Option<String>,
    /// Observer elevation above sea level in meters (default `0.0`).
    #[serde(default)]
    pub elevation_m: f64,
}

impl Location {
    /// Creates a new observer location with sensible defaults (`elevation_m = 0.0`).
    pub fn new(latitude: f64, longitude: f64, time_zone: impl Into<String>) -> Self {
        Self {
            latitude,
            longitude,
            time_zone: time_zone.into(),
            country_code: None,
            city_name: None,
            ascii_name: None,
            city_id: None,
            elevation_m: 0.0,
        }
    }

    /// Sets the two-letter country code (any case). Official rules need it: without it only a preset can compute
    /// the place. A code that is not one is an error when the place is used.
    pub fn with_country(mut self, code: impl Into<String>) -> Self {
        self.country_code = Some(code.into().trim().to_ascii_uppercase());
        self
    }

    /// Sets the city name, which a few calibrated rules use to recognise a city.
    pub fn with_city(mut self, name: impl Into<String>) -> Self {
        let s = name.into();
        self.city_name = if s.is_empty() { None } else { Some(s) };
        self
    }

    /// Sets the city name in Latin letters, used like [`Location::with_city`].
    pub fn with_ascii_name(mut self, name: impl Into<String>) -> Self {
        let s = name.into();
        self.ascii_name = if s.is_empty() { None } else { Some(s) };
        self
    }

    /// Sets a city identifier, also used to recognise a city.
    pub fn with_city_id(mut self, id: impl Into<String>) -> Self {
        let s = id.into();
        self.city_id = if s.is_empty() { None } else { Some(s) };
        self
    }

    /// Sets the height above sea level in metres (negative values count as 0).
    pub fn with_elevation(mut self, meters: f64) -> Self {
        self.elevation_m = meters.max(0.0);
        self
    }

    /// The country code in upper case, if there is one.
    pub(crate) fn country(&self) -> Option<String> {
        self.country_code.as_deref().map(|s| s.trim().to_ascii_uppercase())
    }

    /// Checks the coordinates and the country code. Done by every entry point; call it to check early.
    pub fn validate(&self) -> Result<(), PrayerError> {
        if let Some(cc) = self.country() {
            crate::rules::check_country_code(&cc)?;
        }
        if !self.latitude.is_finite()
            || self.latitude.abs() > 90.0
            || !self.longitude.is_finite()
            || self.longitude.abs() > 180.0
        {
            return Err(PrayerError::InvalidCoordinates {
                lat: self.latitude.to_string(),
                lng: self.longitude.to_string(),
            });
        }
        Ok(())
    }
}

/// Identifies which engine produced a `PrayerDay`.
/// In JSON it is `"source"`: `"calibrated"` (with `"country_code"`), `"astronomical"` or `"authority"` (with
/// `"authority"`, its id), at the level of the day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "snake_case")]
#[non_exhaustive]
pub enum CalculationSource {
    /// A calibrated country's official rule.
    Calibrated {
        /// Two-letter country code.
        country_code: String,
    },
    /// The astronomical engine with the rules' own settings.
    Astronomical,
    /// An official authority model (see [`crate::authority`]), e.g. `"dum-rt"`.
    Authority {
        /// The authority's id, e.g. `"diyanet"`.
        #[serde(rename = "authority")]
        id: String,
    },
}

/// Named prayer slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrayerName {
    /// Fajr.
    Fajr,
    /// Sunrise (the end of fajr's time).
    Sunrise,
    /// Dhuhr.
    Dhuhr,
    /// Asr.
    Asr,
    /// Maghrib.
    Maghrib,
    /// Isha.
    Isha,
}

impl PrayerName {
    /// The six times in order.
    pub const ALL: [Self; 6] = [
        Self::Fajr,
        Self::Sunrise,
        Self::Dhuhr,
        Self::Asr,
        Self::Maghrib,
        Self::Isha,
    ];

    /// Lowercase name, e.g. `"fajr"`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fajr => "fajr",
            Self::Sunrise => "sunrise",
            Self::Dhuhr => "dhuhr",
            Self::Asr => "asr",
            Self::Maghrib => "maghrib",
            Self::Isha => "isha",
        }
    }
}

/// A single computed prayer instant with formatted 24h time, fractional local minutes, and UTC timestamp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrayerInstant {
    /// Local time `HH:MM`.
    pub time24: String,
    /// Local time with seconds `HH:MM:SS` (seconds are `00` when the time was rounded to the minute).
    pub time_hms: String,
    /// Minutes after the local midnight that begins the day (fractional when unrounded; 1440 or more: after the next
    /// midnight), or `None` when there is no such time.
    pub minutes: Option<f64>,
    /// Unix time in milliseconds (UTC), or `None`.
    pub timestamp_ms: Option<i64>,
}

impl PrayerInstant {
    /// No time (`"--:--"`), as in the polar day or night.
    pub fn none() -> Self {
        Self {
            time24: "--:--".to_owned(),
            time_hms: "--:--:--".to_owned(),
            minutes: None,
            timestamp_ms: None,
        }
    }

    /// Builds an instant from local minutes since midnight and its UTC timestamp.
    pub(crate) fn at(minutes: f64, timestamp_ms: i64) -> Self {
        let shown = ((minutes + 0.5).floor() as i64).rem_euclid(1440);
        let secs = ((minutes * 60.0).round() as i64).rem_euclid(86_400);
        Self {
            time24: format!("{:02}:{:02}", shown / 60, shown % 60),
            time_hms: format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60),
            minutes: Some(minutes),
            timestamp_ms: Some(timestamp_ms),
        }
    }
}

/// `&later - &earlier`: the time between two instants, on the same day or not. `None` when one of them has no time.
impl std::ops::Sub for &PrayerInstant {
    type Output = Option<chrono::Duration>;

    fn sub(self, earlier: Self) -> Self::Output {
        Some(chrono::Duration::milliseconds(self.timestamp_ms?.checked_sub(earlier.timestamp_ms?)?))
    }
}

/// The order of the moments themselves. No order where one of them has no time, or for the same moment shown in two
/// time zones, which `==` tells apart.
impl PartialOrd for PrayerInstant {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        if self == other {
            return Some(std::cmp::Ordering::Equal);
        }
        Some(self.timestamp_ms?.cmp(&other.timestamp_ms?)).filter(|o| o.is_ne())
    }
}

/// One night: from maghrib to the next day's fajr (or sunrise, by [`crate::MidnightRule`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Night {
    /// `YYYY-MM-DD`: the day whose maghrib begins the night.
    pub date: String,
    /// IANA time zone name of the times.
    pub time_zone: String,
    /// Maghrib of that day.
    pub start: PrayerInstant,
    /// The middle of the night.
    pub middle: PrayerInstant,
    /// The start of the last third of the night.
    pub last_third: PrayerInstant,
    /// The next day's fajr (or sunrise).
    pub end: PrayerInstant,
    /// Length of the night in minutes.
    pub duration_minutes: f64,
}

/// Current and next prayer relative to a given UTC timestamp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrayerProgress {
    /// The prayer whose time it is, if any.
    pub current: Option<PrayerName>,
    /// The next prayer, if known.
    pub next: Option<PrayerName>,
    /// Local time `HH:MM` of the next prayer.
    pub next_time24: Option<String>,
    /// Seconds until the next prayer.
    pub remaining_seconds: Option<i64>,
    /// Normalized progress `0.0..=1.0` between `current` and `next` (when both are known).
    pub progress: Option<f64>,
}

/// Full prayer schedule for a single Gregorian day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrayerDay {
    /// `YYYY-MM-DD`.
    pub date: String,
    /// IANA time zone the times are shown in.
    pub time_zone: String,
    /// What computed the day.
    #[serde(flatten)]
    pub source: CalculationSource,
    /// Whether the day is in Ramadan.
    pub is_ramadan: bool,
    /// Fajr.
    pub fajr: PrayerInstant,
    /// Sunrise.
    pub sunrise: PrayerInstant,
    /// Dhuhr.
    pub dhuhr: PrayerInstant,
    /// Asr.
    pub asr: PrayerInstant,
    /// Maghrib.
    pub maghrib: PrayerInstant,
    /// Isha.
    pub isha: PrayerInstant,
}

impl PrayerDay {
    /// One of the six times by name.
    pub fn get(&self, name: PrayerName) -> &PrayerInstant {
        match name {
            PrayerName::Fajr => &self.fajr,
            PrayerName::Sunrise => &self.sunrise,
            PrayerName::Dhuhr => &self.dhuhr,
            PrayerName::Asr => &self.asr,
            PrayerName::Maghrib => &self.maghrib,
            PrayerName::Isha => &self.isha,
        }
    }

    /// The six times in order: fajr, sunrise, dhuhr, asr, maghrib, isha.
    pub fn times(&self) -> [&PrayerInstant; 6] {
        PrayerName::ALL.map(|n| self.get(n))
    }

    /// An imsak time: `minutes` before fajr (0 to 20; the sign does not matter, `-10` is `10`). For products that
    /// show such a time: the fast begins at fajr. No time when there is no fajr.
    pub fn imsak(&self, minutes: f64) -> Result<PrayerInstant, PrayerError> {
        let n = minutes.abs();
        if !(0.0..=20.0).contains(&n) {
            return Err(PrayerError::InvalidParameter(format!("imsak must be from 0 to 20 minutes before fajr, got {minutes}")));
        }
        let (Some(m), Some(ts)) = (self.fajr.minutes, self.fajr.timestamp_ms) else { return Ok(PrayerInstant::none()) };
        let zone = crate::tz::Zone::parse(&self.time_zone)
            .ok_or_else(|| PrayerError::InvalidTimeZone(self.time_zone.clone()))?;
        let at = ts - (n * 60_000.0).round() as i64;
        // Fajr minus n minutes on the clock, unless the clock changed in between.
        let shift_min = (zone.offset_secs_at(at) - zone.offset_secs_at(ts)) as f64 / 60.0;
        Ok(PrayerInstant::at((m - n + shift_min).rem_euclid(1440.0), at))
    }

    /// Computes the current prayer, next prayer, remaining seconds, and interval progress for `now_ms` (UTC epoch ms).
    pub fn progress_at(&self, now_ms: i64) -> PrayerProgress {
        let mut current = None;
        let mut current_ts = None;
        let mut next = None;
        let mut next_ts = None;
        let mut next_time24 = None;

        for name in PrayerName::ALL {
            let inst = self.get(name);
            if let Some(ts) = inst.timestamp_ms {
                if ts <= now_ms {
                    current = Some(name);
                    current_ts = Some(ts);
                } else if next.is_none() {
                    next = Some(name);
                    next_ts = Some(ts);
                    next_time24 = Some(inst.time24.clone());
                }
            }
        }

        let remaining_seconds = next_ts.map(|ts| ((ts - now_ms) / 1000).max(0));
        let progress = match (current_ts, next_ts) {
            (Some(c), Some(n)) if n > c => {
                Some(((now_ms - c) as f64 / (n - c) as f64).clamp(0.0, 1.0))
            }
            _ => None,
        };

        PrayerProgress {
            current,
            next,
            next_time24,
            remaining_seconds,
            progress,
        }
    }
}

/// Topocentric solar coordinates at a given UTC instant and observer location.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SolarPosition {
    /// Degrees above the horizon (negative: below).
    pub altitude_deg: f64,
    /// Declination in degrees.
    pub declination_deg: f64,
    /// Hour angle in degrees (0 at solar noon, positive after it).
    pub hour_angle_deg: f64,
}

/// Qibla direction and geodesic distance from an observer to the Kaaba.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct QiblaInfo {
    /// Clockwise bearing from true North in degrees (`0.0..360.0`).
    pub bearing_deg: f64,
    /// Great-circle distance to the Kaaba in kilometers.
    pub distance_km: f64,
}

/// Result of calculating a single day for one city in a multi-city batch call.
#[derive(Debug, Clone)]
pub struct BatchDayResult {
    /// The place.
    pub location: Location,
    /// Its day, or why it could not be computed.
    pub result: Result<PrayerDay, PrayerError>,
}

/// Result of calculating a multi-day schedule (month/year/range) for one city in a batch call.
#[derive(Debug, Clone)]
pub struct BatchScheduleResult {
    /// The place.
    pub location: Location,
    /// Its days, or why they could not be computed.
    pub result: Result<Vec<PrayerDay>, PrayerError>,
}
