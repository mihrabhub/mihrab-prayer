// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Pure astronomical prayer-time solver, solar position, and Qibla calculations.

use chrono::{Datelike, NaiveDate};
use crate::tz::{Local, Zone};

use crate::calibrated;
use crate::error::PrayerError;
use crate::ramadan;
use crate::types::{
    AsrMadhhab, Rules, CalculationSource, HighLatitudeRule, Location, PrayerDay,
    PrayerInstant, QiblaInfo, RoundingMode, Shafaq, SolarPosition, TwilightModel,
};

const RAD: f64 = std::f64::consts::PI / 180.0;
const MIN_MS: f64 = 60_000.0;
const KAABA_LAT: f64 = 21.422487;
const KAABA_LNG: f64 = 39.826206;
const EARTH_RADIUS_KM: f64 = 6_371.0088;

/// Computes topocentric solar altitude, declination, and hour angle at `timestamp_ms` (UTC).
pub fn solar_position(timestamp_ms: f64, latitude: f64, longitude: f64) -> SolarPosition {
    let (altitude_deg, declination_deg, hour_angle_deg) =
        calibrated::horizontal(timestamp_ms, latitude, longitude);
    SolarPosition {
        altitude_deg,
        declination_deg,
        hour_angle_deg,
    }
}

/// Computes Great-Circle Qibla bearing (`0..360°`) and Haversine distance (km) to the Kaaba.
pub fn qibla(latitude: f64, longitude: f64) -> Result<QiblaInfo, PrayerError> {
    if !latitude.is_finite() || latitude.abs() > 90.0 || !longitude.is_finite() || longitude.abs() > 180.0 {
        return Err(PrayerError::InvalidCoordinates {
            lat: latitude.to_string(),
            lng: longitude.to_string(),
        });
    }
    let phi1 = latitude * RAD;
    let phi2 = KAABA_LAT * RAD;
    let d_phi = (KAABA_LAT - latitude) * RAD;
    let d_lam = (KAABA_LNG - longitude) * RAD;

    let y = d_lam.sin();
    let x = phi1.cos() * phi2.tan() - phi1.sin() * d_lam.cos();
    let bearing_deg = (y.atan2(x) / RAD).rem_euclid(360.0);

    let a = (d_phi / 2.0).sin().powi(2) + phi1.cos() * phi2.cos() * (d_lam / 2.0).sin().powi(2);
    let distance_km = 2.0 * EARTH_RADIUS_KM * a.sqrt().min(1.0).asin();

    Ok(QiblaInfo {
        bearing_deg,
        distance_km,
    })
}

pub(crate) fn local_midnight_ms(date: NaiveDate, tz: &Zone) -> Result<f64, PrayerError> {
    let naive = date
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| PrayerError::InvalidDate(date.to_string()))?;
    let ms = match tz.from_local(naive) {
        Local::Single(d) => d,
        Local::Ambiguous(d) => d,
        Local::None => {
            // DST spring-forward gap at midnight: anchor from 01:00 and subtract 1h.
            let n1 = date
                .and_hms_opt(1, 0, 0)
                .ok_or_else(|| PrayerError::InvalidDate(date.to_string()))?;
            let d1 = match tz.from_local(n1) {
                Local::Single(d) | Local::Ambiguous(d) => d,
                Local::None => return Err(PrayerError::InvalidDate(date.to_string())),
            };
            return Ok((d1 - 3_600_000) as f64);
        }
    };
    Ok(ms as f64)
}

pub(crate) fn apply_rounding(minutes: f64, mode: RoundingMode) -> f64 {
    match mode {
        RoundingMode::None => minutes,
        RoundingMode::Floor => minutes.floor(),
        RoundingMode::Nearest => (minutes + 0.5).floor(),
        RoundingMode::Ceil => minutes.ceil(),
    }
}

/// `raw_minutes` are minutes elapsed since local midnight. On a day the clock changes (DST), elapsed
/// minutes and the wall clock differ after the change, so the shown minutes are moved by the change in
/// UTC offset between the midnight anchor and the prayer; the instant itself is unchanged.
pub(crate) fn make_instant(
    midnight_ms: f64,
    raw_minutes: Option<f64>,
    offset_min: f64,
    mode: RoundingMode,
    tz: &Zone,
    midnight_offset_secs: i64,
) -> PrayerInstant {
    let Some(v) = raw_minutes else {
        return PrayerInstant::none();
    };
    let m = apply_rounding(v + offset_min, mode);
    let ts = (midnight_ms + m * MIN_MS).round() as i64;
    let shift_secs = tz.offset_secs_at(ts) - midnight_offset_secs;
    PrayerInstant::at(m + shift_secs as f64 / 60.0, ts)
}

// Moonsighting Committee Worldwide seasonal twilight, as implemented in adhan-js (Astronomical.ts,
// MIT license, https://github.com/batoulapps/adhan-js). Returns minutes before sunrise (fajr) or after sunset
// (isha) for a latitude and day of the year.
fn days_since_solstice(day_of_year: i32, year: i32, lat: f64) -> i32 {
    let leap = NaiveDate::from_ymd_opt(year, 2, 29).is_some();
    let days_in_year = if leap { 366 } else { 365 };
    if lat >= 0.0 {
        let d = day_of_year + 10;
        if d >= days_in_year { d - days_in_year } else { d }
    } else {
        let d = day_of_year - if leap { 173 } else { 172 };
        if d < 0 { d + days_in_year } else { d }
    }
}

fn seasonal(a: f64, b: f64, c: f64, d: f64, dyy: i32) -> f64 {
    let t = dyy as f64;
    if dyy < 91 {
        a + (b - a) / 91.0 * t
    } else if dyy < 137 {
        b + (c - b) / 46.0 * (t - 91.0)
    } else if dyy < 183 {
        c + (d - c) / 46.0 * (t - 137.0)
    } else if dyy < 229 {
        d + (c - d) / 46.0 * (t - 183.0)
    } else if dyy < 275 {
        c + (b - c) / 46.0 * (t - 229.0)
    } else {
        b + (a - b) / 91.0 * (t - 275.0)
    }
}

/// Seconds-rounded minutes, as the reference adds `Math.round(adjustment * 60)` seconds.
fn whole_seconds(minutes: f64) -> f64 {
    (minutes * 60.0).round() / 60.0
}

pub(crate) fn msc_morning_minutes(lat: f64, date: NaiveDate) -> f64 {
    let l = lat.abs();
    let a = 75.0 + 28.65 / 55.0 * l;
    let b = 75.0 + 19.44 / 55.0 * l;
    let c = 75.0 + 32.74 / 55.0 * l;
    let d = 75.0 + 48.1 / 55.0 * l;
    whole_seconds(seasonal(a, b, c, d, days_since_solstice(date.ordinal() as i32, date.year(), lat)))
}

pub(crate) fn msc_evening_minutes(lat: f64, date: NaiveDate, shafaq: Shafaq) -> f64 {
    let l = lat.abs();
    let (a, b, c, d) = match shafaq {
        Shafaq::Ahmer => (62.0 + 17.4 / 55.0 * l, 62.0 - 7.16 / 55.0 * l, 62.0 + 5.12 / 55.0 * l, 62.0 + 19.44 / 55.0 * l),
        Shafaq::Abyad => (75.0 + 25.6 / 55.0 * l, 75.0 + 7.16 / 55.0 * l, 75.0 + 36.84 / 55.0 * l, 75.0 + 81.84 / 55.0 * l),
        Shafaq::General => (75.0 + 25.6 / 55.0 * l, 75.0 + 2.05 / 55.0 * l, 75.0 - 9.21 / 55.0 * l, 75.0 + 6.14 / 55.0 * l),
    };
    whole_seconds(seasonal(a, b, c, d, days_since_solstice(date.ordinal() as i32, date.year(), lat)))
}

fn solve_noon(midnight_ms: f64, lat: f64, lng: f64) -> f64 {
    let mut n = midnight_ms + 43_200_000.0;
    for _ in 0..6 {
        n -= calibrated::horizontal(n, lat, lng).2 * 4.0 * MIN_MS;
    }
    (n - midnight_ms) / MIN_MS
}

fn solve_altitude(midnight_ms: f64, lat: f64, lng: f64, target_deg: f64, mut lo: f64, mut hi: f64, rising: bool) -> Option<f64> {
    let eval = |m: f64| calibrated::horizontal(midnight_ms + m * MIN_MS, lat, lng).0 - target_deg;
    let mut flo = eval(lo);
    let mut fhi = eval(hi);
    if (flo > 0.0 && fhi > 0.0) || (flo < 0.0 && fhi < 0.0) {
        return None;
    }
    for i in 0..26 {
        if (hi - lo) <= 1e-3 {
            break;
        }
        let mid = if i % 3 != 2 && (fhi - flo).abs() > 1e-12 {
            let s = lo - flo * (hi - lo) / (fhi - flo);
            if s > lo + 0.05 * (hi - lo) && s < hi - 0.05 * (hi - lo) {
                s
            } else {
                0.5 * (lo + hi)
            }
        } else {
            0.5 * (lo + hi)
        };
        let fm = eval(mid);
        if (rising && fm < 0.0) || (!rising && fm > 0.0) {
            lo = mid;
            flo = fm;
        } else {
            hi = mid;
            fhi = fm;
        }
    }
    Some(0.5 * (lo + hi))
}

/// Pre-resolved astronomical solver state for a single observer location + config.
#[derive(Debug, Clone)]
pub(crate) struct PreparedAstronomical {
    lat: f64,
    lng: f64,
    tz: Zone,
    time_zone: String,
    sunrise_alt: f64,
    sunset_alt: f64,
    fajr_alt: f64,
    isha_alt: f64,
    shadow: f64,
    total_off: crate::types::PrayerOffsets,
    config: Rules,
}

impl PreparedAstronomical {
    pub(crate) fn new(loc: &Location, config: &Rules) -> Result<Self, PrayerError> {
        loc.validate()?;
        config.validate()?;
        let tz = Zone::parse(&loc.time_zone)
            .ok_or_else(|| PrayerError::InvalidTimeZone(loc.time_zone.clone()))?;
        let elev_dip = config.horizon.elevation_dip(loc.elevation_m);
        let twilight_dip = if config.horizon.apply_elevation_to_twilight {
            elev_dip
        } else {
            0.0
        };
        Ok(Self {
            lat: loc.latitude,
            lng: loc.longitude,
            tz,
            time_zone: loc.time_zone.clone(),
            sunrise_alt: -(config.horizon.sunrise_dip_deg + elev_dip),
            sunset_alt: -(config.horizon.sunset_dip_deg + elev_dip),
            fajr_alt: -(config.fajr_angle + twilight_dip),
            isha_alt: -(config.isha_angle + twilight_dip),
            shadow: match config.asr_madhhab {
                AsrMadhhab::Shafii => 1.0,
                AsrMadhhab::Hanafi => 2.0,
            },
            total_off: config.precaution.add(config.offsets),
            config: config.clone(),
        })
    }

    pub(crate) fn zone(&self) -> &Zone {
        &self.tz
    }

    pub(crate) fn day(&self, date: NaiveDate) -> Result<PrayerDay, PrayerError> {
        let mid = local_midnight_ms(date, &self.tz)?;
        // The UTC offset the midnight anchor was taken in (the new offset when midnight falls in a gap).
        let mid_off = (date.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis() - mid as i64) / 1000;
        let is_ramadan = ramadan::is_ramadan_date(date).unwrap_or(false);
        let lat = self.lat;
        let lng = self.lng;
        let config = &self.config;
        let noon = solve_noon(mid, lat, lng);

        // Near the midnight sun the sun can set after local midnight (Reykjavik in June) or rise before it, so
        // when the calendar day holds no crossing the search goes on to the solar midnight.
        let sunrise_raw = solve_altitude(mid, lat, lng, self.sunrise_alt, (noon - 720.0).max(0.0), noon, true)
            .or_else(|| solve_altitude(mid, lat, lng, self.sunrise_alt, noon - 720.0, noon, true));
        let maghrib_raw = solve_altitude(mid, lat, lng, self.sunset_alt, noon, (noon + 720.0).min(1440.0), false)
            .or_else(|| solve_altitude(mid, lat, lng, self.sunset_alt, noon, noon + 720.0, false));

        // Asr altitude from solar declination at local solar noon.
        let (_, dec_noon, _) = calibrated::horizontal(mid + noon * MIN_MS, lat, lng);
        let asr_alt = (1.0 / (self.shadow + ((lat - dec_noon).abs() * RAD).tan())).atan() / RAD;
        let asr_raw = solve_altitude(mid, lat, lng, asr_alt, noon, maghrib_raw.unwrap_or(1380.0), false);

        let msc = config.twilight == TwilightModel::MoonsightingCommittee;
        let needs_night = matches!(
            config.high_latitude,
            HighLatitudeRule::MiddleOfTheNight
                | HighLatitudeRule::OneSeventhOfTheNight
                | HighLatitudeRule::AngleBased
        ) || (msc && lat >= 55.0);

        let (morning_night, evening_night) = if needs_night {
            let prev_sunset = solve_altitude(mid, lat, lng, self.sunset_alt, noon - 1440.0, noon - 720.0, false);
            let next_sunrise = solve_altitude(mid, lat, lng, self.sunrise_alt, noon + 720.0, noon + 1440.0, true);
            let night = |start: Option<f64>, end: Option<f64>| match (start, end) {
                (Some(s), Some(e)) if e > s => e - s,
                _ => 720.0,
            };
            (night(prev_sunset, sunrise_raw), night(maghrib_raw, next_sunrise))
        } else {
            (720.0, 720.0)
        };

        let portion = |angle: f64, night_min: f64| match config.high_latitude {
            HighLatitudeRule::MiddleOfTheNight => Some(night_min / 2.0),
            HighLatitudeRule::OneSeventhOfTheNight => Some(night_min / 7.0),
            HighLatitudeRule::AngleBased => Some(night_min * angle / 60.0),
            _ => None,
        };

        let mut fajr_raw = if msc {
            if lat >= 55.0 {
                sunrise_raw.map(|sr| sr - morning_night / 7.0)
            } else {
                solve_altitude(mid, lat, lng, self.fajr_alt, (noon - 720.0).max(-180.0), sunrise_raw.unwrap_or(noon), true)
            }
        } else {
            let mut f = solve_altitude(mid, lat, lng, self.fajr_alt, (noon - 720.0).max(-180.0), sunrise_raw.unwrap_or(noon), true);
            if let (Some(p), Some(sr)) = (portion(config.fajr_angle, morning_night), sunrise_raw) {
                if f.map_or(true, |fv| sr - fv > p) {
                    f = Some(sr - p);
                }
            } else if f.is_none() && config.high_latitude == HighLatitudeRule::NearestLatitude {
                let clamped = 48.5_f64.copysign(lat);
                let sr48 = solve_altitude(mid, clamped, lng, self.sunrise_alt, 0.0, noon, true);
                f = solve_altitude(mid, clamped, lng, self.fajr_alt, -180.0, sr48.unwrap_or(noon), true);
            }
            f
        };
        if msc {
            if let Some(sr) = sunrise_raw {
                let safe = sr - msc_morning_minutes(lat, date);
                fajr_raw = Some(match fajr_raw {
                    Some(f) if f >= safe && f < sr => f,
                    _ => safe,
                });
            }
        }

        let active_interval = if is_ramadan {
            config.ramadan_isha_interval_min.or(config.isha_interval_min)
        } else {
            config.isha_interval_min
        };

        let mut isha_raw = match active_interval {
            Some(mins) => maghrib_raw.map(|m| m + mins),
            None if msc => {
                if lat >= 55.0 {
                    maghrib_raw.map(|mg| mg + evening_night / 7.0)
                } else {
                    solve_altitude(mid, lat, lng, self.isha_alt, maghrib_raw.unwrap_or(noon), noon + 720.0, false)
                }
            }
            None => {
                let mut i = solve_altitude(mid, lat, lng, self.isha_alt, maghrib_raw.unwrap_or(noon), noon + 720.0, false);
                if let (Some(p), Some(mg)) = (portion(config.isha_angle, evening_night), maghrib_raw) {
                    if i.map_or(true, |iv| iv - mg > p) {
                        i = Some(mg + p);
                    }
                } else if i.is_none() && config.high_latitude == HighLatitudeRule::NearestLatitude {
                    let clamped = 48.5_f64.copysign(lat);
                    let mg48 = solve_altitude(mid, clamped, lng, self.sunset_alt, noon, 1440.0, false);
                    i = solve_altitude(mid, clamped, lng, self.isha_alt, mg48.unwrap_or(noon), 1620.0, false);
                }
                i
            }
        };
        if msc && active_interval.is_none() {
            if let Some(mg) = maghrib_raw {
                let safe = mg + msc_evening_minutes(lat, date, config.shafaq);
                isha_raw = Some(match isha_raw {
                    Some(i) if i <= safe && i > mg => i,
                    _ => safe,
                });
            }
        }

        Ok(PrayerDay {
            date: calibrated::format_date_fast(date),
            time_zone: self.time_zone.clone(),
            source: CalculationSource::Astronomical,
            is_ramadan,
            imsak: None,
            fajr: make_instant(mid, fajr_raw, self.total_off.fajr, config.rounding, &self.tz, mid_off),
            sunrise: make_instant(mid, sunrise_raw, self.total_off.sunrise, config.rounding, &self.tz, mid_off),
            dhuhr: make_instant(mid, Some(noon), self.total_off.dhuhr, config.rounding, &self.tz, mid_off),
            asr: make_instant(mid, asr_raw, self.total_off.asr, config.rounding, &self.tz, mid_off),
            maghrib: make_instant(mid, maghrib_raw, self.total_off.maghrib, config.rounding, &self.tz, mid_off),
            isha: make_instant(mid, isha_raw, self.total_off.isha, config.rounding, &self.tz, mid_off),
            sunnah: None,
        })
    }
}

/// Calculates a full day of prayer times using the pure astronomical solver with all `Rules` options.
pub fn calculate_astronomical_day(
    loc: &Location,
    date: NaiveDate,
    config: &Rules,
) -> Result<PrayerDay, PrayerError> {
    PreparedAstronomical::new(loc, config)?.day(date)
}
