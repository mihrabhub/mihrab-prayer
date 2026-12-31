// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Native port of calibrated-engine.cjs. Pure astronomy and bundled, public app calibration rules.
use chrono::{Datelike, NaiveDate};
use crate::tz::Zone;
use serde_json::{json, Value};
use std::sync::OnceLock;

use crate::rules::{Applied, Config, HighLatitudeRule, RoundingMode, RegionRule, Settings, Shafaq};
const RAD: f64 = std::f64::consts::PI / 180.;
const DAY: f64 = 86400000.;
const MIN: f64 = 60000.;
const PRAYERS: [&str; 6] = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];
pub(crate) fn is_calibrated_country(cc: &str) -> bool {
    !rules()[cc].is_null()
}
/// The whole bundled file: `generatedAt`, `source` and `countries`.
pub(crate) fn rules_file() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../data/calibrated-rules.json"))
            .expect("bundled calibration JSON")
    })
}
pub(crate) fn rules() -> &'static Value {
    let root = rules_file();
    if root["countries"].is_object() { &root["countries"] } else { root }
}
/// A JAKIM zone's reference: longitude for fajr, dhuhr, asr, maghrib and isha; longitude for sunrise; and the
/// zone's own isha angle where it differs (Kelantan).
#[derive(Debug, Clone, Copy)]
pub(crate) struct JakimZone {
    /// The zone's reference latitude, when it is not the user's own.
    pub lat: Option<f64>,
    pub prayer_lng: f64,
    pub sunrise_lng: f64,
    pub isha_angle: Option<f64>,
}

struct ZoneGrid {
    lat0: f64,
    lng0: f64,
    step: f64,
    rows: Vec<Vec<(u8, u16)>>,
    zones: Vec<JakimZone>,
}

/// Malaysia's zone grid (data/my-jakim-zones.bin, built by tools/build_my_zones.py): one zone index per
/// 0.01° cell, run-length coded per row. JAKIM computes each zone from one reference point (the westernmost
/// principle); the longitudes are fitted on JAKIM's own tables. Only these derived values ship.
fn jakim_grid() -> Option<&'static ZoneGrid> {
    static GRID: OnceLock<Option<ZoneGrid>> = OnceLock::new();
    GRID.get_or_init(|| {
        let spec = &rules()["MY"]["rule"]["jakimZones"];
        if !spec.is_object() {
            return None;
        }
        let bytes: &[u8] = include_bytes!("../data/my-jakim-zones.bin");
        let n_rows = spec["rows"].as_u64()? as usize;
        let mut rows = Vec::with_capacity(n_rows);
        let mut o = 0usize;
        let u16_at = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]);
        for _ in 0..n_rows {
            let n = u16_at(o) as usize;
            o += 2;
            let mut runs = Vec::with_capacity(n);
            for _ in 0..n {
                runs.push((bytes[o], u16_at(o + 1)));
                o += 3;
            }
            rows.push(runs);
        }
        let zones = spec["zones"]
            .as_array()?
            .iter()
            .map(|z| JakimZone {
                lat: z["lat"].as_f64(),
                prayer_lng: z["prayerLng"].as_f64().unwrap_or(f64::NAN),
                sunrise_lng: z["sunriseLng"].as_f64().unwrap_or(f64::NAN),
                isha_angle: z["ishaAngle"].as_f64(),
            })
            .collect();
        Some(ZoneGrid {
            lat0: spec["lat0"].as_f64()?,
            lng0: spec["lng0"].as_f64()?,
            step: spec["step"].as_f64()?,
            rows,
            zones,
        })
    })
    .as_ref()
}

/// The JAKIM zone containing a point, if any.
pub(crate) fn jakim_zone(lat: f64, lng: f64) -> Option<JakimZone> {
    jakim_grid()?.zones.get(jakim_zone_index(lat, lng)?).copied()
}

fn jakim_zone_index(lat: f64, lng: f64) -> Option<usize> {
    let g = jakim_grid()?;
    let r = ((lat - g.lat0) / g.step).floor();
    let c = ((lng - g.lng0) / g.step).floor();
    if r < 0. || c < 0. || r as usize >= g.rows.len() {
        return None;
    }
    let (r, c) = (r as usize, c as usize);
    let mut x = 0usize;
    for &(v, len) in &g.rows[r] {
        x += len as usize;
        if c < x {
            return (v as usize).checked_sub(1);
        }
    }
    None
}

/// Morocco's elevation grid (data/ma-srtm-elevation.bin, built by tools/build_ma_grid.py from SRTM, courtesy of
/// NASA/USGS): for each 0.025° cell from 21°N, 18°W (600 rows x 680 columns), the highest terrain within 2 km,
/// rounded up to 50 m. This is how the Ministry's published altitudes behave. Each row is a stream of bytes:
/// below 128, repeat the last value (n + 1) times; otherwise add (byte & 127) - 64 to it and emit it once.
fn ma_elevation_grid() -> &'static Vec<Vec<u8>> {
    static GRID: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
    GRID.get_or_init(|| {
        let bytes: &[u8] = include_bytes!("../data/ma-srtm-elevation.bin");
        let (mut rows, mut i) = (Vec::with_capacity(600), 0);
        for _ in 0..600 {
            let (mut row, mut prev) = (Vec::with_capacity(680), 0i32);
            while row.len() < 680 {
                let t = bytes[i];
                i += 1;
                if t < 128 {
                    row.extend(std::iter::repeat(prev as u8).take(t as usize + 1));
                } else {
                    prev += (t & 127) as i32 - 64;
                    row.push(prev as u8);
                }
            }
            rows.push(row);
        }
        rows
    })
}

/// The Ministry-style altitude for a Moroccan location, in metres, or None outside the grid.
pub(crate) fn ma_elevation(lat: f64, lng: f64) -> Option<f64> {
    let (i, j) = (((lat - 21.) / 0.025).floor(), ((lng + 18.) / 0.025).floor());
    if !(0. ..600.).contains(&i) || !(0. ..680.).contains(&j) {
        return None;
    }
    Some(50. * ma_elevation_grid()[i as usize][j as usize] as f64)
}

fn zone_for_country(cc: &str, lat: f64, lng: f64) -> Option<JakimZone> {
    if cc == "MY" {
        jakim_zone(lat, lng)
    } else {
        None
    }
}

fn num(v: &Value, key: &str, default: f64) -> f64 {
    v[key].as_f64().unwrap_or(default)
}
fn text<'a>(v: &'a Value, key: &str, default: &'a str) -> &'a str {
    v[key].as_str().unwrap_or(default)
}
fn round(v: f64) -> f64 {
    (v + 0.5).floor()
}
fn wrap(v: f64) -> f64 {
    v.rem_euclid(360.)
}
/// Low-precision solar almanac (USNO): sine of the sun's declination and the equation of time in
/// degrees (apparent minus mean right ascension, within ±180°) at `ms` UTC. Accurate to about one
/// arc-minute within two centuries of 2000, i.e. a few seconds of time, below the one-minute resolution of
/// prayer times. Every
/// engine (calibrated, astronomical and authority models) uses this one function.
#[inline]
fn sun_sin_dec_eot(ms: f64) -> (f64, f64) {
    let d = (ms - 946728000000.) / DAY; // days since 2000-01-01 12:00 UTC
    let a = wrap(357.529 + 0.98560028 * d) * RAD; // mean anomaly
    let q = wrap(280.459 + 0.98564736 * d); // mean longitude
    let l = wrap(q + 1.915 * a.sin() + 0.020 * (2. * a).sin()) * RAD; // ecliptic longitude
    let e = (23.439 - 0.00000036 * d) * RAD; // obliquity of the ecliptic
    let (sin_l, cos_l) = l.sin_cos();
    let (sin_e, cos_e) = e.sin_cos();
    let ra = wrap((cos_e * sin_l).atan2(cos_l) / RAD);
    (sin_e * sin_l, (q - ra + 180.).rem_euclid(360.) - 180.)
}

/// Sun's declination and equation of time, both in degrees, at `ms` UTC.
pub(crate) fn sun_declination_eot(ms: f64) -> (f64, f64) {
    let (sin_dec, eq) = sun_sin_dec_eot(ms);
    (sin_dec.asin() / RAD, eq)
}

#[inline]
fn horizontal_precomp(ms: f64, sin_lat: f64, cos_lat: f64, lng: f64) -> (f64, f64, f64) {
    let (sin_dec, eq) = sun_sin_dec_eot(ms);
    let dec = sin_dec.asin() / RAD;
    let cos_dec = (1. - sin_dec * sin_dec).max(0.).sqrt();
    let ha = (ms / MIN / 4. + eq + lng).rem_euclid(360.) - 180.;
    let up = sin_lat * sin_dec + cos_lat * cos_dec * (ha * RAD).cos();
    (up.clamp(-1., 1.).asin() / RAD, dec, ha)
}
pub(crate) fn horizontal(ms: f64, lat: f64, lng: f64) -> (f64, f64, f64) {
    let (sin_lat, cos_lat) = (lat * RAD).sin_cos();
    horizontal_precomp(ms, sin_lat, cos_lat, lng)
}
fn crossing(mut a: f64, mut b: f64, lat: f64, lng: f64, target: f64) -> Option<f64> {
    let (sin_lat, cos_lat) = (lat * RAD).sin_cos();
    let mut fa = horizontal_precomp(a, sin_lat, cos_lat, lng).0 - target;
    let mut fb = horizontal_precomp(b, sin_lat, cos_lat, lng).0 - target;
    if (fa > 0. && fb > 0.) || (fa < 0. && fb < 0.) {
        return None;
    }
    // Bracketed secant with bisection safeguard: converges to < 50ms in ~6-8 iterations.
    for i in 0..24 {
        if (b - a) <= 50.0 {
            break;
        }
        let m = if i % 3 != 2 && (fb - fa).abs() > 1e-12 {
            let s = a - fa * (b - a) / (fb - fa);
            if s > a + 0.05 * (b - a) && s < b - 0.05 * (b - a) {
                s
            } else {
                0.5 * (a + b)
            }
        } else {
            0.5 * (a + b)
        };
        let fm = horizontal_precomp(m, sin_lat, cos_lat, lng).0 - target;
        if (fa <= 0. && fm <= 0.) || (fa >= 0. && fm >= 0.) {
            a = m;
            fa = fm;
        } else {
            b = m;
            fb = fm;
        }
    }
    Some(0.5 * (a + b))
}
fn asr(
    mut a: f64,
    mut b: f64,
    lat: f64,
    lng: f64,
    factor: f64,
    refraction_scale: f64,
    zawal: bool,
    signed: bool,
) -> f64 {
    let (sin_lat, cos_lat) = (lat * RAD).sin_cos();
    let noon_dec = horizontal_precomp(a, sin_lat, cos_lat, lng).1;
    let f = |t| {
        let (alt, dec, _) = horizontal_precomp(t, sin_lat, cos_lat, lng);
        let z = lat - if zawal { noon_dec } else { dec };
        let z = if signed { z } else { z.abs() };
        let mut target = (1. / (factor + (z * RAD).tan())).atan() / RAD;
        if refraction_scale > 0. && target > 5. {
            target -=
                refraction_scale * (1.02 / ((target + 10.3 / (target + 5.11)) * RAD).tan()) / 60.;
        }
        alt - target
    };
    let mut fa = f(a);
    let mut fb = f(b);
    for i in 0..24 {
        if (b - a) <= 50.0 {
            break;
        }
        let m = if i % 3 != 2 && (fb - fa).abs() > 1e-12 {
            let s = a - fa * (b - a) / (fb - fa);
            if s > a + 0.05 * (b - a) && s < b - 0.05 * (b - a) {
                s
            } else {
                0.5 * (a + b)
            }
        } else {
            0.5 * (a + b)
        };
        let fm = f(m);
        if (fa <= 0. && fm <= 0.) || (fa >= 0. && fm >= 0.) {
            a = m;
            fa = fm;
        } else {
            b = m;
            fb = fm;
        }
    }
    0.5 * (a + b)
}
fn dip(h: f64, mode: &str, p: &str) -> f64 {
    match mode {
        "eg_esa_horizon" => 0.0103,
        "jo_iac_horizon" => (10. + 2.20 * h.max(0.).sqrt()) / 60.,
        "id_kemenag_horizon" => {
            if h >= 600. {
                1.20
            } else {
                0.167
            }
        }
        "my_jakim_highland" => {
            if h >= 500. {
                (6371000. / (6371000. + h)).acos() / RAD
            } else {
                0.
            }
        }
        "usno_geom" | "geom_twilight" if h > 0. => (6371000. / (6371000. + h)).acos() / RAD,
        "refract" | "refract_twilight" if h > 0. => 0.0347 * h.sqrt(),
        "almanac" if h > 0. => (1.76 / 60.) * h.sqrt(),
        "uae_terrain_almanac" if h > 0. => {
            let k = if h >= 750. {
                1.76
            } else if h > 450. {
                0.88 + (h - 450.) / 300. * 0.88
            } else {
                0.88
            };
            k / 60. * h.sqrt()
        }
        // Habous, fitted on the Ministry's own city altitudes: geometric dip at sunrise; at maghrib a dip that
        // grows more slowly with height (h^0.43), which keeps cities above 2000 m as exact as the low ones.
        "ma_habous" if h > 0. => match p {
            "sunrise" => 0.0321 * h.sqrt(),
            "maghrib" => 0.049 * h.powf(0.43),
            _ => 0.,
        },
        _ => 0.,
    }
}
fn fold(s: &str) -> String {
    s.chars()
        .filter_map(|c| match c {
            '\u{064b}'..='\u{065f}' | '\u{0670}' | '\u{0300}'..='\u{036f}' => None,
            'أ' | 'إ' | 'آ' => Some('ا'),
            'ى' => Some('ي'),
            _ => Some(c),
        })
        .collect::<String>()
        .trim()
        .to_lowercase()
}
fn exception<'a>(country: &'a Value, input: &Value, lat: f64, lng: f64) -> Option<&'a Value> {
    let es = country["exceptions"].as_array()?;
    let id = input["studyCityId"].as_str().or_else(|| {
        input["cityId"]
            .as_str()
            .and_then(|s| s.strip_prefix("cal_"))
    });
    if let Some(id) = id {
        if let Some(e) = es.iter().find(|e| e["cityId"].as_str() == Some(id)) {
            return Some(e);
        }
    }
    let best = es
        .iter()
        .filter_map(|e| {
            let dy = e["lat"].as_f64()? - lat;
            let dx = (e["lng"].as_f64()? - lng) * (lat * RAD).cos();
            let d = dy.hypot(dx);
            if d <= num(e, "maxRadiusDeg", 0.08) {
                Some((e, d))
            } else {
                None
            }
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((e, _)) = best {
        return Some(e);
    }
    let names: [String; 3] = ["city", "asciiName", "nativeName"].map(|k| fold(text(input, k, "")));
    es.iter().find(|e| {
        names.iter().any(|n| {
            !n.is_empty()
                && [
                    fold(text(e, "officialName", "")),
                    fold(text(e, "geoCity", "")),
                ]
                .contains(n)
        })
    })
}
fn rounding(v: f64, mode: &str, p: &str) -> f64 {
    match mode {
        "nearest" => round(v),
        "ceil" => v.ceil(),
        "assabile_safe" => {
            if p == "sunrise" {
                v.floor()
            } else {
                v.ceil()
            }
        }
        "bh_zubarah_floor" => {
            if p == "maghrib" {
                round(v)
            } else {
                v.floor()
            }
        }
        "kg_dhuhr_nearest" => {
            if p == "dhuhr" {
                round(v)
            } else {
                v.floor()
            }
        }
        _ => v.floor(),
    }
}
fn midnight(date: NaiveDate, zone: &Zone) -> Result<f64, String> {
    // Match Intl's noon-probe offset, including dates on a DST transition.
    let offset = zone.offset_secs_at_utc_noon(date) * 1000;
    Ok((date
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_utc()
        .timestamp_millis()
        - offset) as f64)
}
/// The local calendar date at noon UTC of `date`.
fn local_date_at_utc_noon(date: NaiveDate, tz: &Zone) -> NaiveDate {
    let local = date.and_hms_opt(12, 0, 0).unwrap() + chrono::Duration::seconds(tz.offset_secs_at_utc_noon(date));
    local.date()
}
pub fn calculate_calibrated_day(input: &Value) -> Result<Value, String> {
    let cc = text(input, "countryCode", "").trim().to_uppercase();
    let country = &rules()[&cc];
    if country.is_null() {
        return Err(format!("Unsupported calibrated country: {cc}"));
    }
    let lat = input["lat"].as_f64().ok_or("lat required")?;
    let lng = input["lng"].as_f64().ok_or("lng required")?;
    if !lat.is_finite() || lat.abs() > 90. || !lng.is_finite() || lng.abs() > 180. {
        return Err("Invalid observer coordinates".into());
    }
    let date_str = text(input, "dateStr", "");
    let date = NaiveDate::parse_from_str(date_str, "%Y-%m-%d").map_err(|e| e.to_string())?;
    let base_zone = text(input, "timeZone", "UTC");
    let zone = if cc == "MA" && date_str >= "2026-09-20" {
        text(country, "fixedTimeZone", "Etc/UTC")
    } else if (cc == "KZ" || base_zone.is_empty()) && country["fixedTimeZone"].is_string() {
        country["fixedTimeZone"].as_str().unwrap()
    } else {
        base_zone
    };
    let tz = Zone::parse(zone).ok_or_else(|| format!("Unknown time zone: {zone}"))?;
    let mid = midnight(date, &tz)?;
    let local_date = local_date_at_utc_noon(date, &tz).to_string();
    let ramadan = if let Some(r) = input["ramadan"].as_bool() {
        r
    } else {
        super::ramadan::is_ramadan(&local_date).ok_or(
            "Ramadan date outside supported calendar 1900..2100; supply ramadan explicitly",
        )?
    };
    let null = Value::Null;
    let exc = exception(country, input, lat, lng).unwrap_or(&null);
    let rule = &country["rule"];
    let mode = text(rule, "elevMode", "sea");
    let bh = mode == "bh_zubarah_twopoint";
    let jz = zone_for_country(&cc, lat, lng);
    let obs = if bh {
        (26.22, 50.44)
    } else if exc["localAnchorCoords"].is_object() {
        (
            num(&exc["localAnchorCoords"], "lat", lat),
            num(&exc["localAnchorCoords"], "lng", lng),
        )
    } else if let Some(z) = jz {
        (z.lat.unwrap_or(lat), z.prayer_lng)
    } else {
        (lat, lng)
    };
    let east = if bh { (26.27, 50.68) } else { obs };
    let sun = jz.map_or(east, |z| (z.lat.unwrap_or(lat), z.sunrise_lng));
    let noon_for = |(y, x)| {
        let mut n = mid + 43200000.;
        for _ in 0..5 {
            n -= horizontal(n, y, x).2 * 4. * MIN;
        }
        n
    };
    let noon = noon_for(obs);
    let noon_e = noon_for(east);
    let input_elev = num(input, "elevationM", 0.);
    let input_elev = if cc == "MA" { ma_elevation(lat, lng).unwrap_or(input_elev) } else { input_elev };
    let elev = num(exc, "localElevationM", input_elev).max(0.);
    let ds = dip(elev, mode, "sunrise");
    let dm = dip(elev, mode, "maghrib");
    let tw = mode.ends_with("_twilight");
    let fa = num(exc, "localFajrAngle", num(rule, "fajrAngle", 18.));
    let ia = exc["localIshaAngle"]
        .as_f64()
        .or(jz.and_then(|z| z.isha_angle))
        .or(rule["ishaSpec"]["angle"].as_f64());
    let f_alt = -fa - if tw { ds } else { 0. };
    let s_alt = -0.833 - ds;
    let m_alt = -0.833 - dm;
    let i_alt = ia.map(|a| -a - if tw { ds } else { 0. });
    let factor = if text(input, "madhab", text(rule, "madhab", "shafi")) == "hanafi" {
        2.
    } else {
        1.
    };
    let interval = if ramadan {
        rule["ishaSpec"]["ramadanMinutes"]
            .as_f64()
            .or(rule["ishaSpec"]["minutes"].as_f64())
    } else {
        rule["ishaSpec"]["minutes"].as_f64()
    };
    let fixed_interval = interval.is_some() && exc["localIshaAngle"].is_null();
    let ref_year = if exc.get("localEphemRefYear").is_some() {
        exc["localEphemRefYear"].as_i64()
    } else {
        rule["ephemRefYear"].as_i64()
    };
    let utc0 = rule["ephemUtc0h"].as_bool().unwrap_or(false);
    let mut raw: [Option<f64>; 6];
    if utc0 || ref_year.unwrap_or(0) != 0 {
        let ed = if utc0 {
            date
        } else {
            NaiveDate::from_ymd_opt(ref_year.unwrap() as i32, date.month(), date.day())
                .or_else(|| NaiveDate::from_ymd_opt(ref_year.unwrap() as i32, 3, 1))
                .ok_or("Invalid reference ephemeris date")?
        };
        let ephem = ed
            .and_hms_opt(if utc0 { 0 } else { 10 }, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp_millis() as f64;
        let (_, dec, ha) = horizontal(ephem, obs.0, obs.1);
        let utc_mid = date
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp_millis() as f64;
        let offset = (utc_mid - mid) / 3600000.;
        let mut eot = ((ha / 15. + if utc0 { 12. } else { 2. }) - obs.1 / 15.) * 60.;
        while eot > 720. {
            eot -= 1440.
        }
        while eot < -720. {
            eot += 1440.
        }
        let nm = (12. + offset - obs.1 / 15.) * 60. - eot;
        let dr = dec * RAD;
        let lr = obs.0 * RAD;
        let angle = |alt: f64| {
            let v = ((alt * RAD).sin() - lr.sin() * dr.sin()) / (lr.cos() * dr.cos());
            if (-1.0..=1.0).contains(&v) {
                Some(v.acos() / RAD * 4.)
            } else {
                None
            }
        };
        let ah = angle((1. / (factor + (lr - dr).abs().tan())).atan() / RAD);
        let mh = angle(m_alt);
        let mut dh = 0.;
        let mut ash = 0.;
        if !utc0 && exc["tripoliSeasonalIhtiyat"].as_bool().unwrap_or(false) {
            let months = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
            let day = date.day() - 1 + months[..date.month0() as usize].iter().sum::<u32>();
            let harmonic = |c: [f64; 7]| {
                let mut v = c[0];
                for k in 1..=3 {
                    let t = 2. * std::f64::consts::PI * k as f64 * day as f64 / 366.;
                    v += c[2 * k - 1] * t.cos() + c[2 * k] * t.sin();
                }
                v
            };
            dh = harmonic([3.088, 2.385, 0.152, 0.234, -0.179, -0.450, 0.089]);
            ash = harmonic([3.538, 0.486, 0.374, 1.409, -0.773, 1.114, 0.146]);
        }
        let ish = if utc0 && fixed_interval {
            mh.map(|m| nm + m + interval.unwrap())
        } else {
            i_alt.and_then(angle).map(|h| nm + h)
        };
        raw = [
            angle(f_alt).map(|h| nm - h),
            angle(s_alt).map(|h| nm - h),
            Some(nm + dh),
            ah.map(|h| nm + h + ash),
            mh.map(|h| nm + h),
            ish,
        ];
    } else {
        let mb = noon_e - DAY / 2.;
        let ma = noon + DAY / 2.;
        let f = crossing(mb, noon_e, east.0, east.1, f_alt);
        let s = if sun == east {
            crossing(mb, noon_e, east.0, east.1, s_alt)
        } else {
            let noon_s = noon_for(sun);
            crossing(noon_s - DAY / 2., noon_s, sun.0, sun.1, s_alt)
        };
        let a = asr(
            noon,
            ma,
            obs.0,
            obs.1,
            factor,
            if mode == "jo_iac_horizon" {
                1.0
            } else if mode == "ma_habous" {
                (-elev / 8434.0).exp()
            } else {
                0.0
            },
            mode == "eg_esa_horizon" || mode == "ma_habous",
            rule["asrSignedZenith"].as_bool().unwrap_or(false),
        );
        let m = crossing(noon, ma, obs.0, obs.1, m_alt);
        let i = if fixed_interval {
            m.map(|m| m + interval.unwrap() * MIN)
        } else {
            i_alt.and_then(|alt| crossing(noon, ma, obs.0, obs.1, alt))
        };
        raw = [f, s, Some(noon), Some(a), m, i].map(|v| v.map(|t| (t - mid) / MIN));
    }
    if text(rule, "highLatRule", "") == "angle_based" {
        if let (Some(s), Some(m)) = (raw[1], raw[4]) {
            let night = 1440. - (m - s);
            let fp = fa / 60. * night;
            if raw[0].map_or(true, |f| s - f > fp) {
                raw[0] = Some(s - fp)
            }
            if let Some(ia) = ia {
                let ip = ia / 60. * night;
                if raw[5].map_or(true, |i| i - m > ip) {
                    raw[5] = Some(m + ip)
                }
            }
        }
    }
    let offsets = if rule["northLatMin"].as_f64().is_some_and(|n| lat >= n)
        && rule["northOffsets"].is_object()
    {
        &rule["northOffsets"]
    } else {
        &rule["offsets"]
    };
    let mut prayers = serde_json::Map::new();
    for (idx, p) in PRAYERS.iter().enumerate() {
        let extra = if ramadan && (*p == "maghrib" || (*p == "isha" && interval.is_some())) {
            num(rule, "ramadanMaghribExtraMin", 0.)
        } else {
            0.
        };
        let off = num(offsets, p, 0.) + num(&exc["localDeltaOffsets"], p, 0.) + extra;
        let value = if let Some(v) = raw[idx] {
            let m = rounding(v + off, text(rule, "rounding", "floor"), p);
            let shown = round(m).rem_euclid(1440.) as i32;
            json!({"min":m,"timeMs":mid+m*MIN,"time24":format!("{:02}:{:02}",shown/60,shown%60),"offsetMin":off})
        } else {
            json!({"min":null,"timeMs":null,"time24":"--:--","offsetMin":0})
        };
        prayers.insert(p.to_string(), value);
    }
    Ok(
        json!({"dateStr":date_str,"countryCode":cc,"timeZone":zone,"elevationM":elev,"ramadan":ramadan,"isFriday":date.weekday().num_days_from_sunday()==5,"exceptionMatched":exc,"prayers":prayers}),
    )
}

/// An official rounding rule, as one mode per prayer.
fn rounding_modes(mode: &str) -> [RoundingMode; 6] {
    use RoundingMode::{Ceil, Floor, Nearest};
    match mode {
        "nearest" => [Nearest; 6],
        "ceil" => [Ceil; 6],
        "assabile_safe" => [Ceil, Floor, Ceil, Ceil, Ceil, Ceil],
        "bh_zubarah_floor" => [Floor, Floor, Floor, Floor, Nearest, Floor],
        "kg_dhuhr_nearest" => [Floor, Floor, Nearest, Floor, Floor, Floor],
        _ => [Floor; 6],
    }
}

#[inline]
pub(crate) fn format_date_fast(date: NaiveDate) -> String {
    let y = date.year();
    let m = date.month();
    let d = date.day();
    if (0..=9999).contains(&y) {
        let mut buf = [0u8; 10];
        let yu = y as u32;
        buf[0] = b'0' + (yu / 1000) as u8;
        buf[1] = b'0' + ((yu / 100) % 10) as u8;
        buf[2] = b'0' + ((yu / 10) % 10) as u8;
        buf[3] = b'0' + (yu % 10) as u8;
        buf[4] = b'-';
        buf[5] = b'0' + (m / 10) as u8;
        buf[6] = b'0' + (m % 10) as u8;
        buf[7] = b'-';
        buf[8] = b'0' + (d / 10) as u8;
        buf[9] = b'0' + (d % 10) as u8;
        // Safety: all bytes are ASCII digits and '-'.
        unsafe { String::from_utf8_unchecked(buf.to_vec()) }
    } else {
        date.format("%Y-%m-%d").to_string()
    }
}

#[inline]
fn format_hhmm_fast(shown_min: i32) -> String {
    let h = (shown_min / 60) as u8;
    let m = (shown_min % 60) as u8;
    let buf = [
        b'0' + h / 10,
        b'0' + h % 10,
        b':',
        b'0' + m / 10,
        b'0' + m % 10,
    ];
    // Safety: all bytes are ASCII digits and ':'.
    unsafe { String::from_utf8_unchecked(buf.to_vec()) }
}

fn find_exception<'a>(
    country: &'a Value,
    loc: &crate::types::Location,
    lat: f64,
    lng: f64,
) -> Option<&'a Value> {
    let es = country["exceptions"].as_array()?;
    let id = loc.city_id.as_deref().and_then(|s| s.strip_prefix("cal_"));
    if let Some(id) = id {
        if let Some(e) = es.iter().find(|e| e["cityId"].as_str() == Some(id)) {
            return Some(e);
        }
    }
    let cos_lat = (lat * RAD).cos();
    let best = es
        .iter()
        .filter_map(|e| {
            let dy = e["lat"].as_f64()? - lat;
            let dx = (e["lng"].as_f64()? - lng) * cos_lat;
            let d = dy.hypot(dx);
            if d <= num(e, "maxRadiusDeg", 0.08) {
                Some((e, d))
            } else {
                None
            }
        })
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((e, _)) = best {
        return Some(e);
    }
    let city_folded = loc.city_name.as_deref().map(fold).unwrap_or_default();
    let ascii_folded = loc.ascii_name.as_deref().map(fold).unwrap_or_default();
    if city_folded.is_empty() && ascii_folded.is_empty() {
        return None;
    }
    es.iter().find(|e| {
        let off = fold(text(e, "officialName", ""));
        let geo = fold(text(e, "geoCity", ""));
        (!city_folded.is_empty() && (off == city_folded || geo == city_folded))
            || (!ascii_folded.is_empty() && (off == ascii_folded || geo == ascii_folded))
    })
}

/// A country's rule (with a region's exception or zone, if any) and the user's settings, resolved.
struct CalRule {
    /// The parameters that have a name in [`Config`]; `isha_angle` is NaN when the rule gives none.
    config: Config,
    has_isha_angle: bool,
    /// The interval applies although the region has its own isha angle.
    interval_first: bool,
    elev_mode: &'static str,
    /// The user's own dip per square root of a metre, in place of the rule's elevation model.
    own_coeff: Option<f64>,
    /// The altitude the exception fixes.
    fixed_elevation: Option<f64>,
    ref_year: Option<i32>,
    utc0: bool,
    tripoli_seasonal: bool,
    asr_signed: bool,
    ramadan_extra: f64,
}

/// Elevation models in which height changes nothing.
fn ignores_elevation(mode: &str) -> bool {
    matches!(mode, "sea" | "bh_zubarah_twopoint" | "eg_esa_horizon")
}

impl CalRule {
    fn new(country: &'static Value, exc: &Value, zone: Option<JakimZone>, north: bool, s: &Settings) -> Self {
        let rule = &country["rule"];
        let elev_mode = text(rule, "elevMode", "sea");
        let local_ia = exc["localIshaAngle"].as_f64().or(zone.and_then(|z| z.isha_angle));
        let ia = local_ia.or(rule["ishaSpec"]["angle"].as_f64());
        let spec = &rule["ishaSpec"];
        // A region's own isha angle replaces the country's interval.
        let interval = if local_ia.is_some() { None } else { spec["minutes"].as_f64() };
        let ramadan_interval = if local_ia.is_some() { None } else { spec["ramadanMinutes"].as_f64() };
        let offsets = if north && rule["northOffsets"].is_object() { &rule["northOffsets"] } else { &rule["offsets"] };
        let mut method_offsets = [0.0; 6];
        for (i, p) in PRAYERS.iter().enumerate() {
            method_offsets[i] = num(offsets, p, 0.) + num(&exc["localDeltaOffsets"], p, 0.);
        }
        let own_minutes = s.method_offsets != Some(false);
        let mut config = Config {
            fajr_angle: num(exc, "localFajrAngle", num(rule, "fajrAngle", 18.)),
            isha_angle: ia.unwrap_or(f64::NAN),
            isha_interval: interval,
            ramadan_isha_interval: ramadan_interval,
            maghrib_angle: None,
            shadow: if text(rule, "madhab", "shafi") == "hanafi" { 2. } else { 1. },
            sunrise_dip: 0.833,
            sunset_dip: 0.833,
            elevation: !ignores_elevation(elev_mode),
            elevation_on_twilight: elev_mode.ends_with("_twilight"),
            elevation_coeff: 0.0347,
            high_latitude: if text(rule, "highLatRule", "") == "angle_based" {
                HighLatitudeRule::AngleBased
            } else {
                HighLatitudeRule::None
            },
            rounding: rounding_modes(text(rule, "rounding", "floor")),
            method_offsets,
            ramadan_isha_shift: 0.0,
            offsets: [0.0; 6],
            moonsighting: false,
            shafaq: Shafaq::General,
        }
        .apply(s);
        let own_coeff = match (s.elevation, s.elevation_coeff) {
            (Some(false), _) => None,
            (_, Some(c)) => Some(c),
            (Some(true), None) if ignores_elevation(elev_mode) => Some(config.elevation_coeff),
            _ => None,
        };
        config.elevation |= own_coeff.is_some();
        let ref_year = if exc.get("localEphemRefYear").is_some() {
            exc["localEphemRefYear"].as_i64()
        } else {
            rule["ephemRefYear"].as_i64()
        };
        let utc0 = rule["ephemUtc0h"].as_bool().unwrap_or(false);
        Self {
            has_isha_angle: ia.is_some() || s.isha_angle.is_some(),
            interval_first: s.isha_interval.is_some() || s.ramadan_isha_interval.is_some(),
            elev_mode,
            own_coeff,
            fixed_elevation: exc["localElevationM"].as_f64().filter(|_| s.elevation != Some(true)),
            ref_year: ref_year.map(|y| y as i32),
            utc0,
            tripoli_seasonal: own_minutes && !utc0 && exc["tripoliSeasonalIhtiyat"].as_bool().unwrap_or(false),
            asr_signed: rule["asrSignedZenith"].as_bool().unwrap_or(false),
            ramadan_extra: if own_minutes { num(rule, "ramadanMaghribExtraMin", 0.) } else { 0. },
            config,
        }
    }

    /// Degrees added below the horizon by the height, at sunrise and at sunset.
    fn dips(&self, elevation_m: f64) -> (f64, f64) {
        match self.own_coeff {
            Some(c) => (c * elevation_m.sqrt(), c * elevation_m.sqrt()),
            None => (dip(elevation_m, self.elev_mode, "sunrise"), dip(elevation_m, self.elev_mode, "maghrib")),
        }
    }

    fn applied(&self, cc: &str, s: &Settings) -> Applied {
        let mut a = Applied::from_config("calibrated", Some(cc), &self.config, s);
        a.isha_angle = a.isha_angle.filter(|v| !v.is_nan());
        a.ramadan_method_offset = self.ramadan_extra;
        a
    }
}

/// English names of the exceptions whose data entry has only an Arabic one.
fn english_name(e: &Value) -> &'static str {
    match e["cityId"].as_str().unwrap_or("") {
        "AE_50141" => "Al Ain",
        "AE_50512" => "Dibba Al-Fujairah",
        "awqaf_50527" => "Yas Island",
        "LB_TRIPOLI" => "Tripoli",
        "LB_HERMEL" => "Hermel",
        "LB_ZAHLE" => "Zahle",
        "LB_CHMISTAR" => "Chmistar",
        _ => "",
    }
}

fn region(country: &'static Value, cc: &str, e: &Value, s: &Settings) -> Option<RegionRule> {
    let null = Value::Null;
    let (base, own) = (CalRule::new(country, &null, None, false, s), CalRule::new(country, e, None, false, s));
    let mut changes = base.applied(cc, s).changes_to(&own.applied(cc, s));
    if e["localAnchorCoords"].is_object() {
        changes.insert("reference".into(), e["localAnchorCoords"].clone());
    }
    if base.ref_year != own.ref_year && !own.utc0 {
        changes.insert("solar_year".into(), json!(own.ref_year));
    }
    if base.fixed_elevation != own.fixed_elevation {
        changes.insert("elevation_m".into(), json!(own.fixed_elevation));
    }
    if own.tripoli_seasonal {
        changes.insert("seasonal_minutes".into(), json!(["dhuhr", "asr"]));
    }
    let geo = text(e, "geoCity", "");
    let name = match english_name(e) { "" => geo, n => n };
    (!changes.is_empty()).then(|| RegionRule {
        name: name.to_owned(),
        name_ar: e["officialName"].as_str().map(str::to_owned),
        method: None,
        changes,
    })
}

fn zone_exception(country: &'static Value, cc: &str, code: &str, z: JakimZone, s: &Settings) -> RegionRule {
    let null = Value::Null;
    let base = CalRule::new(country, &null, None, false, s).applied(cc, s);
    let mut changes = base.changes_to(&CalRule::new(country, &null, Some(z), false, s).applied(cc, s));
    changes.insert("reference".into(), json!({ "lat": z.lat, "lng": z.prayer_lng, "sunrise_lng": z.sunrise_lng }));
    RegionRule { name: format!("JAKIM zone {code}"), name_ar: None, method: None, changes }
}

fn north_exception(country: &'static Value, cc: &str, s: &Settings) -> Option<RegionRule> {
    let null = Value::Null;
    let lat = country["rule"]["northLatMin"].as_f64()?;
    let at = |north| CalRule::new(country, &null, None, north, s).applied(cc, s);
    let changes = at(false).changes_to(&at(true));
    (!changes.is_empty()).then(|| RegionRule { name: format!("North of {lat}°N"), name_ar: None, method: None, changes })
}

/// The rule of a whole country, with every region that differs.
pub(crate) fn applied_country(cc: &str, s: &Settings) -> Applied {
    let country = &rules()[cc];
    let mut a = CalRule::new(country, &Value::Null, None, false, s).applied(cc, s);
    a.exceptions.extend(north_exception(country, cc, s));
    a.exceptions.extend(country["exceptions"].as_array().into_iter().flatten().filter_map(|e| region(country, cc, e, s)));
    if cc == "MY" {
        let codes = country["rule"]["jakimZones"]["zones"].as_array();
        for (z, g) in codes.into_iter().flatten().zip(jakim_grid().map(|g| g.zones.as_slice()).unwrap_or_default()) {
            a.exceptions.push(zone_exception(country, cc, text(z, "code", "?"), *g, s));
        }
    }
    a
}

/// The rule at a place, its exception applied.
pub(crate) fn applied_place(loc: &crate::types::Location, cc: &str, s: &Settings) -> Applied {
    let country = &rules()[cc];
    let null = Value::Null;
    let exc = find_exception(country, loc, loc.latitude, loc.longitude).unwrap_or(&null);
    let zone = zone_for_country(cc, loc.latitude, loc.longitude);
    let north = is_north(country, loc.latitude);
    let mut a = CalRule::new(country, exc, zone, north, s).applied(cc, s);
    if north {
        a.exceptions.extend(north_exception(country, cc, s));
    }
    if !exc.is_null() {
        a.exceptions.extend(region(country, cc, exc, s));
    }
    if let (Some(z), Some(i)) = (zone, jakim_zone_index(loc.latitude, loc.longitude)) {
        let code = text(&country["rule"]["jakimZones"]["zones"][i], "code", "?");
        a.exceptions.push(zone_exception(country, cc, code, z, s));
    }
    a
}

fn is_north(country: &Value, lat: f64) -> bool {
    country["rule"]["northLatMin"].as_f64().is_some_and(|n| lat >= n)
}

/// Pre-resolved calibrated rule set for a single observer location.
/// Eliminates all per-day JSON allocation, exception scanning, and timezone string parsing.
#[derive(Debug, Clone)]
pub(crate) struct PreparedCalibrated {
    cc: String,
    is_ma: bool,
    ma_cutoff: NaiveDate,
    tz_base: Zone,
    tz_base_name: String,
    tz_ma_fixed: Option<(Zone, String)>,
    obs: (f64, f64),
    east: (f64, f64),
    sun: (f64, f64),
    same_obs_east: bool,
    f_alt: f64,
    s_alt: f64,
    m_alt: f64,
    /// Maghrib's own angle, when it is not sunset.
    maghrib_alt: Option<f64>,
    i_alt: Option<f64>,
    fa: f64,
    ia: Option<f64>,
    factor: f64,
    interval_normal: Option<f64>,
    interval_ramadan: Option<f64>,
    interval_first: bool,
    ref_year: Option<i32>,
    utc0: bool,
    tripoli_seasonal: bool,
    high_latitude: HighLatitudeRule,
    asr_refraction_scale: f64,
    asr_zawal: bool,
    asr_signed: bool,
    rounding: [RoundingMode; 6],
    /// The user's own rounding: applied once, after every minute is added.
    own_rounding: [bool; 6],
    base_offsets: [f64; 6],
    ramadan_maghrib_extra: f64,
    ramadan_isha_shift: f64,
    extra_offsets: [f64; 6],
}

impl PreparedCalibrated {
    pub(crate) fn new(
        loc: &crate::types::Location,
        cc: &str,
        settings: &Settings,
    ) -> Result<Self, crate::error::PrayerError> {
        let country = &rules()[cc];
        if country.is_null() {
            return Err(crate::error::PrayerError::UnsupportedCountry(cc.to_owned()));
        }
        let lat = loc.latitude;
        let lng = loc.longitude;
        let base_zone = if (cc == "KZ" || loc.time_zone.is_empty())
            && country["fixedTimeZone"].is_string()
        {
            country["fixedTimeZone"].as_str().unwrap()
        } else if loc.time_zone.is_empty() {
            "UTC"
        } else {
            loc.time_zone.as_str()
        };
        let tz_base = Zone::parse(base_zone)
            .ok_or_else(|| crate::error::PrayerError::InvalidTimeZone(base_zone.to_owned()))?;
        let is_ma = cc == "MA";
        let tz_ma_fixed = if is_ma {
            let z = text(country, "fixedTimeZone", "Etc/UTC");
            let parsed = Zone::parse(z)
                .ok_or_else(|| crate::error::PrayerError::InvalidTimeZone(z.to_owned()))?;
            Some((parsed, z.to_owned()))
        } else {
            None
        };

        let null = Value::Null;
        let exc = find_exception(country, loc, lat, lng).unwrap_or(&null);
        let jz = zone_for_country(cc, lat, lng);
        let rule = CalRule::new(country, exc, jz, is_north(country, lat), settings);
        let c = &rule.config;
        let mode = rule.elev_mode;
        let bh = mode == "bh_zubarah_twopoint";
        let obs = if bh {
            (26.22, 50.44)
        } else if exc["localAnchorCoords"].is_object() {
            (
                num(&exc["localAnchorCoords"], "lat", lat),
                num(&exc["localAnchorCoords"], "lng", lng),
            )
        } else if let Some(z) = jz {
            (z.lat.unwrap_or(lat), z.prayer_lng)
        } else {
            (lat, lng)
        };
        let east = if bh { (26.27, 50.68) } else { obs };
        let sun = jz.map_or(east, |z| (z.lat.unwrap_or(lat), z.sunrise_lng));
        let elev = if settings.elevation == Some(false) {
            0.0
        } else if let Some(e) = rule.fixed_elevation {
            e
        } else if cc == "MA" {
            ma_elevation(lat, lng).unwrap_or(loc.elevation_m)
        } else {
            loc.elevation_m
        }
        .max(0.);
        let (ds, dm) = rule.dips(elev);
        let twilight_dip = if c.elevation_on_twilight { ds } else { 0. };
        let interval_normal = c.isha_interval;

        Ok(Self {
            cc: cc.to_owned(),
            is_ma,
            ma_cutoff: NaiveDate::from_ymd_opt(2026, 9, 20).unwrap(),
            tz_base,
            tz_base_name: base_zone.to_owned(),
            tz_ma_fixed,
            obs,
            east,
            sun,
            same_obs_east: obs == east,
            f_alt: -c.fajr_angle - twilight_dip,
            s_alt: -c.sunrise_dip - ds,
            m_alt: -c.sunset_dip - dm,
            maghrib_alt: c.maghrib_angle.map(|a| -a),
            i_alt: rule.has_isha_angle.then_some(-c.isha_angle - twilight_dip),
            fa: c.fajr_angle,
            ia: rule.has_isha_angle.then_some(c.isha_angle),
            factor: c.shadow,
            interval_normal,
            interval_ramadan: c.ramadan_isha_interval.or(interval_normal),
            interval_first: rule.interval_first,
            ref_year: rule.ref_year,
            utc0: rule.utc0,
            tripoli_seasonal: rule.tripoli_seasonal,
            high_latitude: c.high_latitude,
            asr_refraction_scale: if mode == "jo_iac_horizon" {
                1.0
            } else if mode == "ma_habous" {
                (-elev / 8434.0).exp()
            } else {
                0.0
            },
            asr_zawal: mode == "eg_esa_horizon" || mode == "ma_habous",
            asr_signed: rule.asr_signed,
            rounding: c.rounding,
            own_rounding: settings.rounding.values().map(|r| r.is_some()),
            base_offsets: c.method_offsets,
            ramadan_maghrib_extra: rule.ramadan_extra,
            ramadan_isha_shift: c.ramadan_isha_shift,
            extra_offsets: c.offsets,
        })
    }

    /// The zone whose clock the day's times are shown in.
    pub(crate) fn zone_for(&self, date: NaiveDate) -> &Zone {
        if self.is_ma && date >= self.ma_cutoff {
            &self.tz_ma_fixed.as_ref().unwrap().0
        } else {
            &self.tz_base
        }
    }

    pub(crate) fn day(&self, date: NaiveDate) -> Result<crate::types::PrayerDay, crate::error::PrayerError> {
        let (tz, tz_name) = if self.is_ma && date >= self.ma_cutoff {
            let (t, n) = self.tz_ma_fixed.as_ref().unwrap();
            (t, n.as_str())
        } else {
            (&self.tz_base, self.tz_base_name.as_str())
        };

        let offset_ms = tz.offset_secs_at_utc_noon(date) * 1000;
        let utc_mid_i64 = date
            .and_hms_opt(0, 0, 0)
            .unwrap()
            .and_utc()
            .timestamp_millis();
        let mid = (utc_mid_i64 - offset_ms) as f64;
        let ramadan = super::ramadan::is_ramadan_date(local_date_at_utc_noon(date, tz)).ok_or_else(|| {
            crate::error::PrayerError::Internal(
                "Ramadan date outside supported calendar 1900..2100; supply ramadan explicitly"
                    .into(),
            )
        })?;

        let interval = if ramadan {
            self.interval_ramadan
        } else {
            self.interval_normal
        };
        let fixed_interval = interval.is_some();

        let mut raw: [Option<f64>; 6];
        // The night is counted from sunset, also when maghrib has its own angle.
        let sunset_raw: Option<f64>;
        if self.utc0 || self.ref_year.unwrap_or(0) != 0 {
            let ed = if self.utc0 {
                date
            } else {
                let ry = self.ref_year.unwrap();
                NaiveDate::from_ymd_opt(ry, date.month(), date.day())
                    .or_else(|| NaiveDate::from_ymd_opt(ry, 3, 1))
                    .ok_or_else(|| {
                        crate::error::PrayerError::Internal(
                            "Invalid reference ephemeris date".into(),
                        )
                    })?
            };
            let ephem = ed
                .and_hms_opt(if self.utc0 { 0 } else { 10 }, 0, 0)
                .unwrap()
                .and_utc()
                .timestamp_millis() as f64;
            let (_, dec, ha) = horizontal(ephem, self.obs.0, self.obs.1);
            let offset = (utc_mid_i64 as f64 - mid) / 3600000.;
            let mut eot =
                ((ha / 15. + if self.utc0 { 12. } else { 2. }) - self.obs.1 / 15.) * 60.;
            while eot > 720. {
                eot -= 1440.
            }
            while eot < -720. {
                eot += 1440.
            }
            let nm = (12. + offset - self.obs.1 / 15.) * 60. - eot;
            let dr = dec * RAD;
            let lr = self.obs.0 * RAD;
            let sin_lr_dr = lr.sin() * dr.sin();
            let cos_lr_dr = lr.cos() * dr.cos();
            let sunset;
            let angle = |alt: f64| {
                let v = ((alt * RAD).sin() - sin_lr_dr) / cos_lr_dr;
                if (-1.0..=1.0).contains(&v) {
                    Some(v.acos() / RAD * 4.)
                } else {
                    None
                }
            };
            let ah = angle((1. / (self.factor + (lr - dr).abs().tan())).atan() / RAD);
            sunset = angle(self.m_alt).map(|h| nm + h);
            let mh = angle(self.maghrib_alt.unwrap_or(self.m_alt));
            let mut dh = 0.;
            let mut ash = 0.;
            if self.tripoli_seasonal {
                const MONTHS: [u32; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
                let day =
                    date.day() - 1 + MONTHS[..date.month0() as usize].iter().sum::<u32>();
                let harmonic = |c: [f64; 7]| {
                    let mut v = c[0];
                    for k in 1..=3 {
                        let t = 2. * std::f64::consts::PI * k as f64 * day as f64 / 366.;
                        v += c[2 * k - 1] * t.cos() + c[2 * k] * t.sin();
                    }
                    v
                };
                dh = harmonic([3.088, 2.385, 0.152, 0.234, -0.179, -0.450, 0.089]);
                ash = harmonic([3.538, 0.486, 0.374, 1.409, -0.773, 1.114, 0.146]);
            }
            let ish = if (self.utc0 || self.interval_first) && fixed_interval {
                mh.map(|m| nm + m + interval.unwrap())
            } else {
                self.i_alt.and_then(angle).map(|h| nm + h)
            };
            raw = [
                angle(self.f_alt).map(|h| nm - h),
                angle(self.s_alt).map(|h| nm - h),
                Some(nm + dh),
                ah.map(|h| nm + h + ash),
                mh.map(|h| nm + h),
                ish,
            ];
            if self.high_latitude == HighLatitudeRule::NearestLatitude {
                let lat = 48.5_f64.copysign(self.obs.0) * RAD;
                let at = |alt: f64| {
                    let v = ((alt * RAD).sin() - lat.sin() * dr.sin()) / (lat.cos() * dr.cos());
                    (-1.0..=1.0).contains(&v).then(|| v.acos() / RAD * 4.)
                };
                raw[0] = raw[0].or_else(|| at(self.f_alt).map(|h| nm - h));
                if !fixed_interval {
                    raw[5] = raw[5].or_else(|| self.i_alt.and_then(at).map(|h| nm + h));
                }
            }
            sunset_raw = sunset;
        } else {
            let noon_for = |(y, x)| {
                let mut n = mid + 43200000.;
                for _ in 0..5 {
                    n -= horizontal(n, y, x).2 * 4. * MIN;
                }
                n
            };
            let noon = noon_for(self.obs);
            let noon_e = if self.same_obs_east {
                noon
            } else {
                noon_for(self.east)
            };
            let mb = noon_e - DAY / 2.;
            let ma = noon + DAY / 2.;
            let f = crossing(mb, noon_e, self.east.0, self.east.1, self.f_alt);
            let s = if self.sun == self.east {
                crossing(mb, noon_e, self.east.0, self.east.1, self.s_alt)
            } else {
                let noon_s = noon_for(self.sun);
                crossing(noon_s - DAY / 2., noon_s, self.sun.0, self.sun.1, self.s_alt)
            };
            let a = asr(
                noon,
                ma,
                self.obs.0,
                self.obs.1,
                self.factor,
                self.asr_refraction_scale,
                self.asr_zawal,
                self.asr_signed,
            );
            let set = crossing(noon, ma, self.obs.0, self.obs.1, self.m_alt);
            let m = match self.maghrib_alt {
                None => set,
                Some(alt) => crossing(noon, ma, self.obs.0, self.obs.1, alt),
            };
            let i = if fixed_interval {
                m.map(|m| m + interval.unwrap() * MIN)
            } else {
                self.i_alt
                    .and_then(|alt| crossing(noon, ma, self.obs.0, self.obs.1, alt))
            };
            raw = [f, s, Some(noon), Some(a), m, i].map(|v| v.map(|t| (t - mid) / MIN));
            sunset_raw = set.map(|t| (t - mid) / MIN);
            if self.high_latitude == HighLatitudeRule::NearestLatitude {
                let lat = 48.5_f64.copysign(self.obs.0);
                if raw[0].is_none() {
                    raw[0] = crossing(mb, noon_e, lat, self.east.1, self.f_alt).map(|t| (t - mid) / MIN);
                }
                if raw[5].is_none() && !fixed_interval {
                    raw[5] = self.i_alt.and_then(|alt| crossing(noon, ma, lat, self.obs.1, alt)).map(|t| (t - mid) / MIN);
                }
            }
        }

        let portion = |angle: f64| match self.high_latitude {
            HighLatitudeRule::AngleBased => Some(angle / 60.),
            HighLatitudeRule::MiddleOfTheNight => Some(0.5),
            HighLatitudeRule::OneSeventhOfTheNight => Some(1. / 7.),
            HighLatitudeRule::None | HighLatitudeRule::NearestLatitude => None,
        };
        if let (Some(part), Some(s), Some(m)) = (portion(self.fa), raw[1], sunset_raw) {
            let night = 1440. - (m - s);
            let fp = part * night;
            if raw[0].map_or(true, |f| s - f > fp) {
                raw[0] = Some(s - fp);
            }
            if let (Some(part), false) = (self.ia.and_then(portion), fixed_interval) {
                let ip = part * night;
                if raw[5].map_or(true, |i| i - m > ip) {
                    raw[5] = Some(m + ip);
                }
            }
        }

        let make = |idx: usize| -> crate::types::PrayerInstant {
            let Some(v) = raw[idx] else {
                return crate::types::PrayerInstant::none();
            };
            let ram_extra = if ramadan && (idx == 4 || (idx == 5 && interval.is_some())) {
                self.ramadan_maghrib_extra
            } else {
                0.
            };
            let shift = if ramadan && idx == 5 { self.ramadan_isha_shift } else { 0. };
            let off = self.base_offsets[idx] + ram_extra + shift;
            let extra_min = self.extra_offsets[idx];
            if self.own_rounding[idx] {
                let m = crate::astronomy::apply_rounding(v + off + extra_min, self.rounding[idx]);
                return crate::types::PrayerInstant::at(m, (mid + m * MIN).round() as i64);
            }
            let m = crate::astronomy::apply_rounding(v + off, self.rounding[idx]);
            let ts_f = mid + m * MIN;
            if extra_min == 0.0 {
                let shown = round(m).rem_euclid(1440.) as i32;
                let mut i = crate::types::PrayerInstant::at(m, ts_f.round() as i64);
                i.time24 = format_hhmm_fast(shown);
                i
            } else {
                let adj_m = crate::astronomy::apply_rounding(
                    m + extra_min,
                    RoundingMode::Nearest,
                );
                let delta_ms = (adj_m - m) * MIN;
                crate::types::PrayerInstant::at(adj_m, (ts_f + delta_ms).round() as i64)
            }
        };

        Ok(crate::types::PrayerDay {
            date: format_date_fast(date),
            time_zone: tz_name.to_owned(),
            source: crate::types::CalculationSource::Calibrated {
                country_code: self.cc.clone(),
            },
            is_ramadan: ramadan,
            fajr: make(0),
            sunrise: make(1),
            dhuhr: make(2),
            asr: make(3),
            maghrib: make(4),
            isha: make(5),
        })
    }
}



#[cfg(test)]
mod jakim_zone_tests {
    use super::*;

    #[test]
    fn zones_resolve_to_their_reference_points() {
        // Kuantan (PHG02), Kota Bharu (KTN01, isha 17°), Kuching (SWK08).
        let kuantan = jakim_zone(3.8077, 103.326).expect("Kuantan is in a zone");
        assert!((kuantan.prayer_lng - 103.031).abs() < 1e-9);
        assert_eq!(kuantan.lat, Some(3.072));
        assert!(kuantan.isha_angle.is_none());
        assert_eq!(jakim_zone(6.1254, 102.243).and_then(|z| z.isha_angle), Some(17.0));
        assert!(jakim_zone(1.5535, 110.333).is_some());
        // Outside Malaysia: Singapore, the open sea, and a point far from the grid.
        assert!(jakim_zone(1.29, 103.85).is_none());
        assert!(jakim_zone(5.0, 106.0).is_none());
        assert!(jakim_zone(35.0, 10.0).is_none());
    }

    #[test]
    fn json_and_prepared_paths_agree_in_a_zone() {
        let input = json!({"countryCode":"MY","lat":3.8077,"lng":103.326,"elevationM":8,
            "timeZone":"Asia/Kuala_Lumpur","dateStr":"2026-03-01"});
        let j = calculate_calibrated_day(&input).unwrap();
        let loc = crate::types::Location::new(3.8077, 103.326, "Asia/Kuala_Lumpur").with_elevation(8.0);
        let p = PreparedCalibrated::new(&loc, "MY", &Settings::default()).unwrap();
        let d = p.day(NaiveDate::from_ymd_opt(2026, 3, 1).unwrap()).unwrap();
        for (k, v) in [("fajr", &d.fajr), ("sunrise", &d.sunrise), ("dhuhr", &d.dhuhr),
                       ("asr", &d.asr), ("maghrib", &d.maghrib), ("isha", &d.isha)] {
            assert_eq!(j["prayers"][k]["time24"].as_str().unwrap(), v.time24, "{k}");
        }
    }
}

#[cfg(test)]
mod ma_grid_tests {
    use super::*;

    #[test]
    fn grid_decodes_and_gives_plausible_altitudes() {
        let g = ma_elevation_grid();
        assert_eq!((g.len(), g[0].len()), (600, 680));
        // Ifrane sits on the Middle Atlas (~1650 m); Casablanca is on the coast.
        assert!(ma_elevation(33.53, -5.11).unwrap() >= 1600.);
        assert!(ma_elevation(33.59, -7.62).unwrap() <= 150.);
        assert!(ma_elevation(40.0, -5.0).is_none());
    }
}
