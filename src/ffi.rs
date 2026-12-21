// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! C ABI / FFI exports for Flutter/Dart, Kotlin (JNI/JNA), Swift, C/C++, and Python ctypes.
//!
//! Every function accepts a UTF-8 JSON string (`*const c_char`) and returns a newly allocated
//! UTF-8 JSON string (`*mut c_char`) of the form `{"ok": true, "data": ...}` or
//! `{"ok": false, "error": "..."}`. Callers MUST free returned strings with [`mihrab_prayer_free_string`].

use std::ffi::{CStr, CString};
use std::os::raw::c_char;

use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::astronomy::{qibla, solar_position};
use crate::engine::{calibrated_countries, is_calibrated_country, PrayerEngine};
use crate::types::{Location, Rules};

#[derive(Deserialize)]
struct DayEnvelope {
    location: Location,
    date: String,
    #[serde(default)]
    rules: Value,
}

#[derive(Deserialize)]
struct MonthEnvelope {
    location: Location,
    year: i32,
    month: u32,
    #[serde(default)]
    rules: Value,
}

#[derive(Deserialize)]
struct YearEnvelope {
    location: Location,
    year: i32,
    #[serde(default)]
    rules: Value,
}

#[derive(Deserialize)]
struct RangeEnvelope {
    location: Location,
    start: String,
    end: String,
    #[serde(default)]
    rules: Value,
}

#[derive(Deserialize)]
struct BatchDayEnvelope {
    locations: Vec<BatchEntry>,
    date: String,
    #[serde(default)]
    rules: Value,
}

/// One batch location, with optional `"rules"` for it alone (replacing the request's).
#[derive(Deserialize)]
struct BatchEntry {
    #[serde(flatten)]
    location: Location,
    #[serde(default)]
    rules: Value,
}

#[derive(Deserialize)]
struct QiblaEnvelope {
    latitude: f64,
    longitude: f64,
}

#[derive(Deserialize)]
struct SolarEnvelope {
    timestamp_ms: f64,
    latitude: f64,
    longitude: f64,
}

/// The engine for an envelope's `rules` (see [`Rules::from_json`]).
fn engine(rules: &Value) -> Result<PrayerEngine, crate::PrayerError> {
    Ok(PrayerEngine::new(Rules::from_json(rules)?))
}

fn ok_json(data: Value) -> *mut c_char {
    let s = json!({ "ok": true, "data": data }).to_string();
    CString::new(s).unwrap_or_default().into_raw()
}

fn err_json(msg: impl ToString) -> *mut c_char {
    let s = json!({ "ok": false, "error": msg.to_string() }).to_string();
    CString::new(s).unwrap_or_default().into_raw()
}

unsafe fn read_json<T: for<'de> Deserialize<'de>>(ptr: *const c_char) -> Result<T, String> {
    if ptr.is_null() {
        return Err("null input pointer".into());
    }
    let raw = CStr::from_ptr(ptr)
        .to_str()
        .map_err(|e| format!("invalid UTF-8 input: {e}"))?;
    serde_json::from_str(raw).map_err(|e| format!("invalid JSON payload: {e}"))
}

/// Frees a C string previously returned by any `mihrab_prayer_*` FFI function.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

/// Calculates a single day's prayer times. Input JSON: `{ location, date, rules? }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_day(input_json: *const c_char) -> *mut c_char {
    match read_json::<DayEnvelope>(input_json) {
        Ok(env) => match engine(&env.rules).and_then(|e| e.day_str(&env.location, &env.date)) {
            Ok(day) => ok_json(serde_json::to_value(day).unwrap_or(Value::Null)),
            Err(e) => err_json(e),
        },
        Err(e) => err_json(e),
    }
}

/// Calculates a full Gregorian month. Input JSON: `{ location, year, month, rules? }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_month(input_json: *const c_char) -> *mut c_char {
    match read_json::<MonthEnvelope>(input_json) {
        Ok(env) => match engine(&env.rules).and_then(|e| e.month(&env.location, env.year, env.month)) {
            Ok(days) => ok_json(serde_json::to_value(days).unwrap_or(Value::Null)),
            Err(e) => err_json(e),
        },
        Err(e) => err_json(e),
    }
}

/// Calculates a full Gregorian year. Input JSON: `{ location, year, rules? }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_year(input_json: *const c_char) -> *mut c_char {
    match read_json::<YearEnvelope>(input_json) {
        Ok(env) => match engine(&env.rules).and_then(|e| e.year(&env.location, env.year)) {
            Ok(days) => ok_json(serde_json::to_value(days).unwrap_or(Value::Null)),
            Err(e) => err_json(e),
        },
        Err(e) => err_json(e),
    }
}

/// Calculates an inclusive date range. Input JSON: `{ location, start, end, rules? }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_range(input_json: *const c_char) -> *mut c_char {
    match read_json::<RangeEnvelope>(input_json) {
        Ok(env) => {
            let start = match NaiveDate::parse_from_str(&env.start, "%Y-%m-%d") {
                Ok(d) => d,
                Err(e) => return err_json(format!("invalid start date: {e}")),
            };
            let end = match NaiveDate::parse_from_str(&env.end, "%Y-%m-%d") {
                Ok(d) => d,
                Err(e) => return err_json(format!("invalid end date: {e}")),
            };
            match engine(&env.rules).and_then(|e| e.range(&env.location, start, end)) {
                Ok(days) => ok_json(serde_json::to_value(days).unwrap_or(Value::Null)),
                Err(e) => err_json(e),
            }
        }
        Err(e) => err_json(e),
    }
}

/// Calculates a single day for multiple cities at once. Input JSON: `{ locations: [...], date, rules? }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_batch_day(input_json: *const c_char) -> *mut c_char {
    match read_json::<BatchDayEnvelope>(input_json) {
        Ok(env) => {
            let date = match NaiveDate::parse_from_str(&env.date, "%Y-%m-%d") {
                Ok(d) => d,
                Err(e) => return err_json(format!("invalid date: {e}")),
            };
            let eng = match engine(&env.rules) {
                Ok(e) => e,
                Err(e) => return err_json(e),
            };
            let mut own = Vec::with_capacity(env.locations.len());
            for b in &env.locations {
                own.push(match &b.rules {
                    Value::Null => None,
                    r => match Rules::from_json(r) {
                        Ok(r) => Some(r),
                        Err(e) => return err_json(e),
                    },
                });
            }
            let places: Vec<_> = env.locations.iter().zip(&own).map(|(b, r)| (&b.location, r.as_ref())).collect();
            let items: Vec<Value> = eng
                .batch_day_with(&places, date)
                .into_iter()
                .map(|b| match b.result {
                    Ok(day) => json!({ "location": b.location, "ok": true, "day": day }),
                    Err(e) => json!({ "location": b.location, "ok": false, "error": e.to_string() }),
                })
                .collect();
            ok_json(Value::Array(items))
        }
        Err(e) => err_json(e),
    }
}

/// Computes Qibla bearing (degrees) and distance (km). Input JSON: `{ latitude, longitude }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_qibla(input_json: *const c_char) -> *mut c_char {
    match read_json::<QiblaEnvelope>(input_json) {
        Ok(env) => match qibla(env.latitude, env.longitude) {
            Ok(info) => ok_json(serde_json::to_value(info).unwrap_or(Value::Null)),
            Err(e) => err_json(e),
        },
        Err(e) => err_json(e),
    }
}

/// Computes solar position. Input JSON: `{ timestamp_ms, latitude, longitude }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_solar_position(input_json: *const c_char) -> *mut c_char {
    match read_json::<SolarEnvelope>(input_json) {
        Ok(env) => {
            let pos = solar_position(env.timestamp_ms, env.latitude, env.longitude);
            ok_json(serde_json::to_value(pos).unwrap_or(Value::Null))
        }
        Err(e) => err_json(e),
    }
}

/// Returns the list of all calibrated ISO-3166-1 alpha-2 country codes.
#[no_mangle]
pub extern "C" fn mihrab_prayer_calibrated_countries() -> *mut c_char {
    ok_json(json!(calibrated_countries()))
}

/// Returns `1` if the ISO-3166-1 alpha-2 country code is calibrated, `0` otherwise.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_is_calibrated_country(code: *const c_char) -> i32 {
    if code.is_null() {
        return 0;
    }
    match CStr::from_ptr(code).to_str() {
        Ok(s) if is_calibrated_country(s) => 1,
        _ => 0,
    }
}

/// Returns the crate version of `mihrab-prayer` (e.g. `{"ok": true, "data": "1.0.8"}`).
#[no_mangle]
pub extern "C" fn mihrab_prayer_engine_version() -> *mut c_char {
    ok_json(json!(crate::engine_version()))
}

/// Returns the bundled calibration rules version timestamp (`generatedAt`).
#[no_mangle]
pub extern "C" fn mihrab_prayer_rules_version() -> *mut c_char {
    ok_json(json!(crate::rules_version()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(f: unsafe extern "C" fn(*const c_char) -> *mut c_char, input: Value) -> Value {
        let c = CString::new(input.to_string()).unwrap();
        unsafe {
            let out = f(c.as_ptr());
            let v: Value = serde_json::from_str(CStr::from_ptr(out).to_str().unwrap()).unwrap();
            mihrab_prayer_free_string(out);
            v
        }
    }

    fn kazan() -> Value {
        json!({ "latitude": 55.7963, "longitude": 49.1088, "time_zone": "Europe/Moscow", "country_code": "RU" })
    }

    #[test]
    fn rules_select_authorities_and_off_is_unchanged() {
        let plain = call(mihrab_prayer_day, json!({ "location": kazan(), "date": "2026-06-01" }));
        let off = call(mihrab_prayer_day, json!({ "location": kazan(), "date": "2026-06-01", "rules": { "authorities": "off" } }));
        assert_eq!(plain, off);
        assert_eq!(plain["data"]["source"], "Astronomical");
        let auto = call(mihrab_prayer_day, json!({ "location": kazan(), "date": "2026-06-01", "rules": { "authorities": "auto" } }));
        assert_eq!(auto["data"]["source"]["Authority"]["id"], "dum-rt");
        let want = crate::authority::year_minutes("dum-rt", "RU", 55.7963, 49.1088, "Europe/Moscow", 2026).unwrap();
        assert_eq!(auto["data"]["dhuhr"]["minutes"].as_f64(), want[151][2].map(f64::from));
        let month = call(mihrab_prayer_month, json!({ "location": kazan(), "year": 2026, "month": 2, "rules": { "authorities": "dum-rt" } }));
        let days = month["data"].as_array().unwrap();
        assert_eq!(days.len(), 28);
        assert!(days.iter().all(|d| d["source"]["Authority"]["id"] == "dum-rt"));
        let berlin = json!({ "latitude": 52.52, "longitude": 13.405, "time_zone": "Europe/Berlin", "country_code": "DE" });
        let mut berlin_diyanet = berlin.clone();
        berlin_diyanet["rules"] = json!({ "authorities": "diyanet" });
        let mut nyc_isna = json!({ "latitude": 40.71, "longitude": -74.0, "time_zone": "America/New_York", "country_code": "US" });
        nyc_isna["rules"] = json!({ "preset": "isna", "asr_madhhab": "Hanafi" });
        let batch = call(mihrab_prayer_batch_day, json!({ "locations": [kazan(), berlin, berlin_diyanet, nyc_isna], "date": "2026-06-01", "rules": { "authorities": "auto" } }));
        let b = batch["data"].as_array().unwrap();
        assert_eq!(b[0]["day"]["source"]["Authority"]["id"], "dum-rt");
        assert_eq!(b[1]["day"]["source"], "Astronomical"); // Diyanet is extended in DE: not auto
        assert_eq!(b[2]["day"]["source"]["Authority"]["id"], "diyanet");
        let nyc = crate::Location::new(40.71, -74.0, "America/New_York").with_country("US");
        let isna = crate::PrayerEngine::new(Rules::preset(crate::MethodPreset::Isna).with_asr_madhhab(crate::AsrMadhhab::Hanafi))
            .day(&nyc, NaiveDate::from_ymd_opt(2026, 6, 1).unwrap()).unwrap();
        assert_eq!(b[3]["day"], serde_json::to_value(isna).unwrap());
    }

    #[test]
    fn year_and_range_take_rules() {
        let y = call(mihrab_prayer_year, json!({ "location": kazan(), "year": 2026, "rules": { "authorities": "auto" } }));
        assert_eq!(y["data"].as_array().unwrap().len(), 365);
        let r = call(mihrab_prayer_range, json!({ "location": kazan(), "start": "2026-12-30", "end": "2027-01-02", "rules": { "preset": "isna", "offsets": { "fajr": 2 } } }));
        let days = r["data"].as_array().unwrap();
        assert_eq!(days.len(), 4);
        let want = crate::PrayerEngine::new(Rules::preset(crate::MethodPreset::Isna).with_offsets(crate::PrayerOffsets::zero().fajr(2.0)))
            .day(&serde_json::from_value(kazan()).unwrap(), NaiveDate::from_ymd_opt(2026, 12, 30).unwrap()).unwrap();
        assert_eq!(days[0], serde_json::to_value(want).unwrap());
        let bad = call(mihrab_prayer_batch_day, json!({ "locations": [{ "latitude": 0, "longitude": 0, "time_zone": "UTC", "rules": { "preset": "nope" } }], "date": "2026-06-01" }));
        assert_eq!(bad["ok"], false);
    }

    #[test]
    fn bad_authorities_are_errors() {
        let v = call(mihrab_prayer_day, json!({ "location": kazan(), "date": "2026-06-01", "rules": { "authorities": "nope" } }));
        assert_eq!(v["ok"], false);
        let v = call(mihrab_prayer_day, json!({ "location": kazan(), "date": "2026-06-01", "rules": { "authorities": 3 } }));
        assert_eq!(v["ok"], false);
    }
}
