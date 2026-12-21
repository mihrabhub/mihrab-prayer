//! Model `takvim-izbih-2026`: Islamska zajednica u Bosni i Hercegovini (Takvim, vaktija.ba).
//!
//! A line-by-line port of `predict_takvim_izbih` in the frozen study model
//! `authorities_models_v2_frozen.py` (SHA-256 C2BDEA88…3BED2B).
//!
//! Every place is shifted from a Sarajevo master day (43.8486 N, 18.3564 E, Europe/Sarajevo): the sun
//! once a day at 00:00 UTC (Meeus ch. 25), fajr 18°, isha 16°, Shafi'i asr, Ottoman temkin (sunrise
//! −6, dhuhr +1, maghrib +6). The city shift is 4 min per degree of longitude, plus the change in the
//! half-day length `ha_sr(lat) − ha_sr(43.8486)` taken with the *signed* latitude. Rounding half-up.
//!
//! Source error, corrected (spec `source_errors`, id `abs-dlat`): the published tables use
//! `|lat − 43.8486|`, so places south of Sarajevo get the day length of a place as far north.
//! The model computes the correct astronomy; those places are reported, not gated.

use chrono::{Datelike, NaiveDate};

use super::diyanet::{ephem_meeus, ha_with_flag};
use super::AuthorityDay;
use crate::error::PrayerError;
use crate::tz::Zone;

const RAD: f64 = std::f64::consts::PI / 180.0;
pub(super) const SARAJEVO_LAT: f64 = 43.8486;
pub(super) const SARAJEVO_LNG: f64 = 18.3564;
const SARAJEVO_TZ: &str = "Europe/Sarajevo";
pub(super) const FAJR_DEG: f64 = 18.0;
pub(super) const ISHA_DEG: f64 = 16.0;
const HORIZON: f64 = -0.8333;
/// Temkin in spec order (fajr, sunrise, dhuhr, asr, maghrib, isha); checked against the spec.
pub(super) const TEMKIN: [f64; 6] = [0.0, -6.0, 1.0, 0.0, 6.0, 0.0];

fn ha(alt: f64, lat: f64, dec: f64) -> Option<f64> {
    ha_with_flag(alt, lat, dec).0
}

fn rnear(v: f64) -> i32 {
    ((v + 0.5).floor() as i64).rem_euclid(1440) as i32
}

pub(super) fn year_minutes(lat: f64, lng: f64, year: i32) -> Result<Vec<AuthorityDay>, PrayerError> {
    if !(lat.is_finite() && lng.is_finite()) || !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lng) {
        return Err(PrayerError::InvalidCoordinates { lat: lat.to_string(), lng: lng.to_string() });
    }
    let tz = Zone::parse(SARAJEVO_TZ).ok_or_else(|| PrayerError::InvalidTimeZone(SARAJEVO_TZ.to_string()))?;
    let first = NaiveDate::from_ymd_opt(year, 1, 1)
        .ok_or_else(|| PrayerError::InvalidParameter(format!("invalid year {year}")))?;
    let dlng = 4.0 * (SARAJEVO_LNG - lng);
    let t = TEMKIN;
    Ok(first
        .iter_days()
        .take_while(|d| d.year() == year)
        .map(|d| {
            let ms0 = d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis() as f64;
            let tzm = tz.offset_secs_at_local_fold0(d.and_hms_opt(12, 0, 0).unwrap()) as f64 / 60.0;
            let (dec, eq) = ephem_meeus(ms0);
            let noon = 720.0 - 4.0 * SARAJEVO_LNG - 4.0 * eq;
            let (la, sdec) = (SARAJEVO_LAT, dec);
            let a_alt = (1.0 / (1.0 + ((la - sdec).abs() * RAD).tan())).atan() / RAD;
            let ha_sr = ha(HORIZON, la, dec);
            let at = |h: Option<f64>, sign: f64| h.map(|h| noon + sign * h + tzm);
            let fajr = at(ha(-FAJR_DEG, la, dec), -1.0);
            let sunrise = at(ha_sr, -1.0);
            let asr = at(ha(a_alt, la, dec), 1.0);
            let maghrib = at(ha_sr, 1.0);
            let isha = at(ha(-ISHA_DEG, la, dec), 1.0);
            let dha = ha(HORIZON, lat, dec).unwrap_or(0.0) - ha_sr.unwrap_or(0.0);
            let shift = |v: Option<f64>, tk: f64, s: f64| v.map(|v| rnear(v + tk + dlng + s));
            [
                shift(fajr, t[0], -dha),
                shift(sunrise, t[1], -dha),
                Some(rnear(noon + tzm + t[2] + dlng)),
                shift(asr, t[3], dha),
                shift(maghrib, t[4], dha),
                shift(isha, t[5], dha),
            ]
        })
        .collect())
}
