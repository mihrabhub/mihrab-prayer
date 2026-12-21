//! Model `diyanet-2026`: Diyanet (Türkiye Diyanet İşleri Başkanlığı) worldwide prayer-time model.
//!
//! A line-by-line port of the frozen study model `polar_model_frozen.py` (SHA-256 1A4F5B02…FB413), which
//! reproduces Diyanet's published tables for cities outside Türkiye: 98.6 % within a minute on the polar
//! holdout, 99.74 % on the 208-country survey (excluding source anomalies). Kept self-contained: it shares
//! no function with the calibrated or astronomical engines, so neither can change through it.
//!
//! The sun is evaluated once a day at 00:00 UTC (Meeus ch. 25), on a sea-level horizon (−0.8333°), fajr at
//! 18°, isha at the country's angle (16° or 17°), Shafi'i asr, with Diyanet's temkin, then rounded half-up.
//! North of 44.5°N the year is built whole, because several rules look at other days of the same year
//! (21 June anchor, the day fajr vanishes, the 5-hour minimum night and day).
//! Local time comes from the IANA zone, never from Diyanet's own clock (whose tables carry known shifts).

use chrono::{Datelike, NaiveDate};
use crate::tz::Zone;

use crate::error::PrayerError;

const RAD: f64 = std::f64::consts::PI / 180.0;
const DAY_MS: f64 = 86_400_000.0;
const T_SUNRISE: f64 = -7.0;
const T_DHUHR: f64 = 5.0;
const T_ASR: f64 = 4.0;
const T_MAGHRIB: f64 = 7.0;
const T_FAJR: f64 = 0.0;
const T_ISHA: f64 = 0.0;
/// Temkin in spec order (fajr, sunrise, dhuhr, asr, maghrib, isha); checked against the spec.
#[cfg_attr(not(test), allow(dead_code))]
pub(super) const TEMKIN: [f64; 6] = [T_FAJR, T_SUNRISE, T_DHUHR, T_ASR, T_MAGHRIB, T_ISHA];
pub(super) const FAJR_DEG: f64 = 18.0;
pub(super) const HORIZON_DEG: f64 = -0.8333;
pub(super) const POLAR_FROM_LAT: f64 = 44.5;

/// One day of the Diyanet model: minutes since local midnight, `None` where Diyanet publishes no time.
/// Order: fajr, sunrise, dhuhr, asr, maghrib, isha.
pub(super) type DiyanetDay = super::AuthorityDay;

/// Python's float `%` (result takes the divisor's sign).
fn pymod(a: f64, b: f64) -> f64 {
    a.rem_euclid(b)
}

pub(super) fn ephem_meeus(ms: f64) -> (f64, f64) {
    let jd = ms / DAY_MS + 2_440_587.5;
    let t = (jd - 2_451_545.0) / 36_525.0;
    let l0 = pymod(280.46646 + t * (36_000.76983 + 0.0003032 * t), 360.0);
    let m = pymod(357.52911 + t * (35_999.05029 - 0.0001537 * t), 360.0);
    let mrad = m * RAD;
    let e = 0.016708634 - t * (0.000042037 + 0.0000001267 * t);
    let c = (1.914602 - t * (0.004817 + 0.000014 * t)) * mrad.sin()
        + (0.019993 - 0.000101 * t) * (2.0 * mrad).sin()
        + 0.000289 * (3.0 * mrad).sin();
    let omega = 125.04 - 1934.136 * t;
    let lam = l0 + c - 0.00569 - 0.00478 * (omega * RAD).sin();
    let eps0 = 23.0 + (26.0 + (21.448 - t * (46.8150 + t * (0.00059 - t * 0.001813))) / 60.0) / 60.0;
    let eps = eps0 + 0.00256 * (omega * RAD).cos();
    let dec = ((eps * RAD).sin() * (lam * RAD).sin()).asin() / RAD;
    let y = ((eps / 2.0) * RAD).tan().powi(2);
    let l0r = l0 * RAD;
    let eq_rad = y * (2.0 * l0r).sin() - 2.0 * e * mrad.sin() + 4.0 * e * y * mrad.sin() * (2.0 * l0r).cos()
        - 0.5 * y * y * (4.0 * l0r).sin()
        - 1.25 * e * e * (2.0 * mrad).sin();
    (dec, eq_rad / RAD)
}

/// (hour angle in minutes, flag): flag 0 = crossed, −1 = always above, +1 = always below.
pub(super) fn ha_with_flag(alt_deg: f64, lat: f64, dec: f64) -> (Option<f64>, i8) {
    let c = ((alt_deg * RAD).sin() - (lat * RAD).sin() * (dec * RAD).sin()) / ((lat * RAD).cos() * (dec * RAD).cos());
    if c < -1.0 {
        return (None, -1);
    }
    if c > 1.0 {
        return (None, 1);
    }
    (Some(c.acos() / RAD * 4.0), 0)
}

#[derive(Clone, Copy)]
struct Base {
    tzm: f64,
    sr: Option<f64>,
    dh: f64,
    asr: Option<f64>,
    mg: Option<f64>,
    f18: Option<f64>,
    i_real: Option<f64>,
    fl_sr: i8,
}

fn utc_offset_min_at_noon(tz: &Zone, d: NaiveDate) -> f64 {
    tz.offset_secs_at_local_fold0(d.and_hms_opt(12, 0, 0).unwrap()) as f64 / 60.0
}

fn solve_base(year: i32, lat: f64, lng: f64, tz: &Zone, isha_angle: f64) -> Vec<Base> {
    let mut out = Vec::with_capacity(366);
    let mut d = NaiveDate::from_ymd_opt(year, 1, 1).unwrap();
    while d.year() == year {
        let ms = d.and_hms_opt(0, 0, 0).unwrap().and_utc().timestamp_millis() as f64;
        let (dec, eq_deg) = ephem_meeus(ms);
        let tzm = utc_offset_min_at_noon(tz, d);
        let noon = 720.0 - 4.0 * lng - 4.0 * eq_deg;
        let (ha_sr, fl_sr) = ha_with_flag(HORIZON_DEG, lat, dec);
        let (ha_f18, _) = ha_with_flag(-FAJR_DEG, lat, dec);
        let (ha_is, _) = ha_with_flag(-isha_angle, lat, dec);
        let asr_alt = (1.0 / (1.0 + ((lat - dec).abs() * RAD).tan())).atan() / RAD;
        let (ha_asr, _) = ha_with_flag(asr_alt, lat, dec);
        out.push(Base {
            tzm,
            sr: ha_sr.map(|h| (noon - h) + T_SUNRISE),
            dh: noon + T_DHUHR,
            asr: ha_asr.map(|h| (noon + h) + T_ASR),
            mg: ha_sr.map(|h| (noon + h) + T_MAGHRIB),
            f18: ha_f18.map(|h| (noon - h) + T_FAJR),
            i_real: ha_is.map(|h| (noon + h) + T_ISHA),
            fl_sr,
        });
        d = d.succ_opt().unwrap();
    }
    out
}

fn rnear(v: f64) -> i32 {
    ((v + 0.5).floor() as i64).rem_euclid(1440) as i32
}

/// Python list index: negative wraps from the end.
fn py(i: isize, n: usize) -> usize {
    if i < 0 { (i + n as isize) as usize } else { i as usize }
}

/// Computes a whole year of the Diyanet model for one place. `isha_angle` is the country's angle
/// (from the authority spec); `time_zone` an IANA name.
pub(super) fn year_minutes(lat: f64, lng: f64, time_zone: &str, year: i32, isha_angle: f64) -> Result<Vec<DiyanetDay>, PrayerError> {
    if !(lat.is_finite() && lng.is_finite()) || !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lng) {
        return Err(PrayerError::InvalidCoordinates { lat: lat.to_string(), lng: lng.to_string() });
    }
    if !isha_angle.is_finite() || isha_angle <= 0.0 {
        return Err(PrayerError::InvalidParameter(format!("isha angle {isha_angle}")));
    }
    let tz = Zone::parse(time_zone).ok_or_else(|| PrayerError::InvalidTimeZone(time_zone.to_string()))?;
    if NaiveDate::from_ymd_opt(year, 1, 1).is_none() {
        return Err(PrayerError::InvalidDate(year.to_string()));
    }
    let angle = isha_angle;
    let mut base = solve_base(year, lat, lng, &tz, angle);
    let n = base.len();
    let j21 = NaiveDate::from_ymd_opt(year, 6, 21).unwrap().ordinal0() as usize;

    // 1) 5-hour minimum night (summer), 5-hour minimum day (winter), polar asr
    if lat >= POLAR_FROM_LAT {
        for b in base.iter_mut() {
            if b.fl_sr == -1 || b.sr.is_some_and(|s| b.dh - s > 570.0) {
                b.sr = Some(b.dh - 570.0);
            }
            if b.fl_sr == -1 || b.mg.is_some_and(|m| m - b.dh > 570.0) {
                b.mg = Some(b.dh + 570.0);
            }
            if b.fl_sr == 1 || b.sr.is_some_and(|s| b.dh - s < 150.0) {
                b.sr = Some(b.dh - 150.0);
            }
            if b.fl_sr == 1 || b.mg.is_some_and(|m| m - b.dh < 150.0) {
                b.mg = Some(b.dh + 150.0);
            }
            if b.fl_sr == 1 || b.asr.is_none() {
                b.asr = Some(b.dh);
            }
        }
    }

    let mut min_night: Option<f64> = None;
    for i in 0..n.saturating_sub(1) {
        if let (Some(s), Some(m)) = (base[i + 1].sr, base[i].mg) {
            let v = (s + 1440.0) - m;
            min_night = Some(min_night.map_or(v, |x: f64| x.min(v)));
        }
    }
    let sr_floor_active = lat >= POLAR_FROM_LAT && min_night.is_some_and(|x| x <= 300.5) && n > j21 && base[j21].sr.is_some();
    if sr_floor_active {
        let sr_j = base[j21].sr.unwrap();
        for b in base.iter_mut().take(j21).skip(120) {
            if b.sr.is_some_and(|s| s < sr_j) {
                b.sr = Some(sr_j);
            }
        }
        if let Some(mg_j) = base[j21].mg {
            for b in base.iter_mut().take(260.min(n)).skip(j21 + 1) {
                if b.mg.is_some_and(|m| m > mg_j) {
                    b.mg = Some(mg_j);
                }
            }
        }
    }

    let mut fajr_out: Vec<Option<f64>> = base.iter().map(|b| b.f18).collect();
    let mut isha_out: Vec<Option<f64>> = base.iter().map(|b| b.i_real).collect();
    // Python compares None > x as an error; the study data never reaches it. Here None never satisfies.
    let gt = |v: Option<f64>, x: f64| v.is_some_and(|v| v > x);
    let lt = |v: Option<f64>, x: f64| v.is_some_and(|v| v < x);

    if lat >= POLAR_FROM_LAT && n >= 365 {
        let fail: Vec<usize> = (0..n).filter(|&i| base[i].f18.is_none()).collect();
        if fail.is_empty() && base[j21].sr.is_some() && base[j21].mg.is_some() {
            // Case A: 18° fajr all year, anchored on 21 June
            let j = j21;
            let sh_j = (base[j].f18.unwrap() + 1440.0) - base[j].mg.unwrap();
            let im_j = sh_j / 3.0;
            let sf_j = im_j * (FAJR_DEG / angle);
            let isha_j = base[j].mg.unwrap() + im_j;
            let fajr_j = base[j].sr.unwrap() - sf_j;
            let margin = 20.0;
            let mut is_s = j;
            while is_s > 0 && gt(base[is_s - 1].i_real, isha_j - margin) {
                is_s -= 1;
            }
            let mut is_e = j;
            while is_e + 1 < n && gt(base[is_e + 1].i_real, isha_j - margin) {
                is_e += 1;
            }
            let mut fj_s = j;
            while fj_s > 0 && lt(base[fj_s - 1].f18, fajr_j + margin) {
                fj_s -= 1;
            }
            let mut fj_e = j;
            while fj_e + 1 < n && lt(base[fj_e + 1].f18, fajr_j + margin) {
                fj_e += 1;
            }
            let (j_, is_s_, fj_s_) = (j as f64, is_s as f64, fj_s as f64);
            for i in is_s..=j {
                let t = (i as f64 - (is_s_ - 1.0)) / (j_ - (is_s_ - 1.0));
                isha_out[i] = Some((isha_j - 20.0) + t * 20.0);
            }
            for i in (j + 1)..=is_e {
                let t = (i as f64 - j_) / ((is_e as f64 + 1.0) - j_);
                isha_out[i] = Some(isha_j - t * 20.0);
            }
            for i in fj_s..=j {
                let t = (i as f64 - (fj_s_ - 1.0)) / (j_ - (fj_s_ - 1.0));
                fajr_out[i] = Some((fajr_j + 20.0) - t * 20.0);
            }
            for i in (j + 1)..=fj_e {
                let t = (i as f64 - j_) / ((fj_e as f64 + 1.0) - j_);
                fajr_out[i] = Some(fajr_j + t * 20.0);
            }
        } else if !fail.is_empty() && fail[0] > 0 && *fail.last().unwrap() < n - 1 {
            // Case B: 18° fajr vanishes in summer; night ratios frozen on the last day it exists
            let d_last = fail[0] - 1;
            let d_ret = fail.last().unwrap() + 1;
            let ok = base[d_last].f18.is_some()
                && base[d_last].mg.is_some()
                && base[d_last + 1].sr.is_some()
                && base[d_ret].sr.is_some()
                && base[d_ret - 1].mg.is_some()
                && base[d_ret].mg.is_some();
            if ok {
                let n_last = (base[d_last + 1].sr.unwrap() + 1440.0) - base[d_last].mg.unwrap();
                let sh_last = (base[d_last].f18.unwrap() + 1440.0) - base[d_last].mg.unwrap();
                let k_is = (sh_last / 3.0) / n_last;
                let k_fj = k_is * (FAJR_DEG / angle);
                let mut tak_is: Vec<Option<f64>> = vec![None; n];
                let mut tak_fj: Vec<Option<f64>> = vec![None; n];
                for i in d_last..=d_ret {
                    // Python would raise past the end here; not reachable in practice (d_ret is in autumn)
                    if i + 1 < n {
                        if let (Some(s), Some(m)) = (base[i + 1].sr, base[i].mg) {
                            tak_is[i] = Some(m + k_is * ((s + 1440.0) - m));
                        }
                    }
                    let prev = py(i as isize - 1, n);
                    if let (Some(s), Some(m)) = (base[i].sr, base[prev].mg) {
                        tak_fj[i] = Some(s - k_fj * ((s + 1440.0) - m));
                    }
                }
                if sr_floor_active {
                    if let Some(fj_j) = tak_fj[j21] {
                        for i in d_last..j21 {
                            if tak_fj[i].is_some_and(|v| v < fj_j) {
                                tak_fj[i] = Some(fj_j);
                            }
                        }
                    }
                    if let Some(is_j) = tak_is[j21] {
                        for i in (j21 + 1)..=d_ret {
                            if tak_is[i].is_some_and(|v| v > is_j) {
                                tak_is[i] = Some(is_j);
                            }
                        }
                    }
                }
                for i in d_last..=d_ret {
                    if tak_is[i].is_some() {
                        isha_out[i] = tak_is[i];
                    }
                    if tak_fj[i].is_some() {
                        fajr_out[i] = tak_fj[i];
                    }
                }
                if let (Some(il), Some(fl), Some(ir), Some(fr)) =
                    (tak_is[d_last], tak_fj[d_last], tak_is[d_ret], tak_fj[d_ret])
                {
                    let mut is_s = d_last;
                    while is_s > 0 && gt(base[is_s - 1].i_real, il - 20.0) {
                        is_s -= 1;
                    }
                    let mut fj_s = d_last;
                    while fj_s > 0 && lt(base[fj_s - 1].f18, fl + 20.0) {
                        fj_s -= 1;
                    }
                    let mut is_e = d_ret;
                    while is_e + 1 < n && gt(base[is_e + 1].i_real, ir - 20.0) {
                        is_e += 1;
                    }
                    let mut fj_e = d_ret;
                    while fj_e + 1 < n && lt(base[fj_e + 1].f18, fr + 20.0) {
                        fj_e += 1;
                    }
                    let (dl, dr) = (d_last as f64, d_ret as f64);
                    for i in is_s..d_last {
                        let t = (i as f64 - (is_s as f64 - 1.0)) / (dl - (is_s as f64 - 1.0));
                        isha_out[i] = Some((il - 20.0) + t * 20.0);
                    }
                    for i in fj_s..d_last {
                        let t = (i as f64 - (fj_s as f64 - 1.0)) / (dl - (fj_s as f64 - 1.0));
                        fajr_out[i] = Some((fl + 20.0) - t * 20.0);
                    }
                    for i in (d_ret + 1)..=is_e {
                        let t = (i as f64 - dr) / ((is_e as f64 + 1.0) - dr);
                        isha_out[i] = Some(ir - t * 20.0);
                    }
                    for i in (d_ret + 1)..=fj_e {
                        let t = (i as f64 - dr) / ((fj_e as f64 + 1.0) - dr);
                        fajr_out[i] = Some(fr + t * 20.0);
                    }
                }
            }
        }
    }

    Ok(base
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let z = b.tzm;
            [
                fajr_out[i].map(|v| rnear(v + z)),
                b.sr.map(|v| rnear(v + z)),
                Some(rnear(b.dh + z)),
                b.asr.map(|v| rnear(v + z)),
                b.mg.map(|v| rnear(v + z)),
                isha_out[i].map(|v| rnear(v + z)),
            ]
        })
        .collect())
}
