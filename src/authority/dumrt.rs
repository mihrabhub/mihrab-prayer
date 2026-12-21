//! Model `dum-rt-2026`: Spiritual Administration of Muslims of the Republic of Tatarstan (ДУМ РТ).
//!
//! A line-by-line port of `predict_dumrt_tatarstan` in the frozen study model
//! `authorities_models_v2_frozen.py` (SHA-256 C2BDEA88…3BED2B). Against DUM RT's official 2026
//! workbook (13 cities × 365 days) it gives 99.89 % of times within a minute.
//!
//! The sun is evaluated per prayer (Meeus ch. 25, one refinement at each prayer's time), on a
//! sea-level horizon (−0.8333°), fajr at 18°, isha at 15°, Hanafi asr. Fajr is floored, sunrise,
//! maghrib and isha ceiled, asr is `ceil(raw + 0.5)`. Dhuhr is 12:00 on the local clock, except
//! for the cities listed under `cities` in the spec (fixed dhuhr). White nights: when the 18° fajr
//! does not occur, or falls before midnight, fajr = sunrise − 121 min (rounded half-up); when
//! tomorrow's 18° fajr does not occur, isha = maghrib + 90 min. Known limit: on the first and last
//! white-night day of each season DUM RT keeps a different time (27 of 9,490 fajr/isha values).

use chrono::{Datelike, NaiveDate};

use super::diyanet::{ephem_meeus, ha_with_flag};
use super::AuthorityDay;
use crate::error::PrayerError;
use crate::tz::Zone;

const RAD: f64 = std::f64::consts::PI / 180.0;
pub(super) const FAJR_DEG: f64 = 18.0;
pub(super) const ISHA_DEG: f64 = 15.0;
const HORIZON: f64 = -0.8333;
const ASR_SHADOW: f64 = 2.0;
const WHITE_FAJR_BEFORE_SUNRISE: f64 = 121.0;
const WHITE_ISHA_AFTER_MAGHRIB: f64 = 90.0;

fn ha(alt: f64, lat: f64, dec: f64) -> Option<f64> {
    ha_with_flag(alt, lat, dec).0
}

struct Raw {
    fajr: Option<f64>,
    sunrise: Option<f64>,
    asr: Option<f64>,
    maghrib: Option<f64>,
    isha: Option<f64>,
}

fn solve(d: NaiveDate, lat: f64, lng: f64, tz: &Zone) -> Raw {
    let ms0 = d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis() as f64;
    let tzm = tz.offset_secs_at_local_fold0(d.and_hms_opt(12, 0, 0).unwrap()) as f64 / 60.0;
    let at = |utcm: f64| ephem_meeus(ms0 + utcm * 60_000.0);
    let (_, eq0) = at(720.0 - 4.0 * lng);
    let noon0 = 720.0 - 4.0 * lng - 4.0 * eq0;
    let (dec_n, eq_n) = at(noon0);
    let noon = 720.0 - 4.0 * lng - 4.0 * eq_n;
    let ha_sr0 = ha(HORIZON, lat, dec_n).filter(|v| *v != 0.0);
    let sr0 = ha_sr0.map_or(noon - 360.0, |h| noon - h);
    let mg0 = ha_sr0.map_or(noon + 360.0, |h| noon + h);
    let asr_alt = |dec: f64| (1.0 / (ASR_SHADOW + ((lat - dec).abs() * RAD).tan())).atan() / RAD;
    let ha_as0 = ha(asr_alt(dec_n), lat, dec_n);
    let ha_fj0 = ha(-FAJR_DEG, lat, dec_n);
    let ha_is0 = ha(-ISHA_DEG, lat, dec_n);
    let refine = |guess: f64, alt: f64, sign: f64| {
        let (dd, ee) = at(guess);
        let nn = 720.0 - 4.0 * lng - 4.0 * ee;
        ha(alt, lat, dd).map(|h| nn + sign * h)
    };
    let asr = ha_as0.and_then(|h| {
        let (dd, ee) = at(noon + h);
        let nn = 720.0 - 4.0 * lng - 4.0 * ee;
        ha(asr_alt(dd), lat, dd).map(|hh| nn + hh)
    });
    let local = |v: Option<f64>| v.map(|x| x + tzm);
    Raw {
        fajr: local(ha_fj0.and_then(|h| refine(noon - h, -FAJR_DEG, -1.0))),
        sunrise: local(refine(sr0, HORIZON, -1.0)),
        asr: local(asr),
        maghrib: local(refine(mg0, HORIZON, 1.0)),
        isha: local(ha_is0.and_then(|h| refine(noon + h, -ISHA_DEG, 1.0))),
    }
}

fn wrap(v: f64) -> i32 {
    (v as i64).rem_euclid(1440) as i32
}

fn rnear(v: f64) -> i32 {
    wrap((v + 0.5).floor())
}

/// A whole year of the model for one place. `fixed` overrides prayers (index, minutes) for a listed city.
pub(super) fn year_minutes(
    lat: f64,
    lng: f64,
    time_zone: &str,
    year: i32,
    fixed: &[(usize, i32)],
) -> Result<Vec<AuthorityDay>, PrayerError> {
    if !(lat.is_finite() && lng.is_finite()) || !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lng) {
        return Err(PrayerError::InvalidCoordinates { lat: lat.to_string(), lng: lng.to_string() });
    }
    let tz = Zone::parse(time_zone).ok_or_else(|| PrayerError::InvalidTimeZone(time_zone.to_string()))?;
    let first = NaiveDate::from_ymd_opt(year, 1, 1)
        .ok_or_else(|| PrayerError::InvalidParameter(format!("invalid year {year}")))?;
    let days: Vec<NaiveDate> = first.iter_days().take_while(|d| d.year() == year).collect();
    let ser: Vec<Raw> = days.iter().map(|&d| solve(d, lat, lng, &tz)).collect();
    let mut out = Vec::with_capacity(ser.len());
    for (i, s) in ser.iter().enumerate() {
        let fajr = match (s.sunrise, s.fajr) {
            (Some(sr), f) if f.is_none_or(|f| f < 0.0) => Some(rnear(sr - WHITE_FAJR_BEFORE_SUNRISE)),
            (_, Some(f)) => Some(wrap(f.floor())),
            _ => None,
        };
        let next_white = ser.get(i + 1).is_some_and(|n| n.fajr.is_none());
        let isha = match (s.maghrib, s.isha) {
            (Some(mg), _) if next_white => Some(rnear(mg + WHITE_ISHA_AFTER_MAGHRIB)),
            (_, Some(v)) => Some(wrap(v.ceil())),
            _ => None,
        };
        let mut day: AuthorityDay = [
            fajr,
            s.sunrise.map(|v| wrap(v.ceil())),
            Some(720),
            s.asr.map(|v| wrap((v + 0.5).ceil())),
            s.maghrib.map(|v| wrap(v.ceil())),
            isha,
        ];
        for &(k, m) in fixed {
            day[k] = Some(m);
        }
        out.push(day);
    }
    Ok(out)
}
