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
use crate::types::{CalculationConfig, Location};

#[derive(Deserialize)]
struct DayEnvelope {
    location: Location,
    date: String,
    #[serde(default)]
    config: CalculationConfig,
}

#[derive(Deserialize)]
struct MonthEnvelope {
    location: Location,
    year: i32,
    month: u32,
    #[serde(default)]
    config: CalculationConfig,
}

#[derive(Deserialize)]
struct YearEnvelope {
    location: Location,
    year: i32,
    #[serde(default)]
    config: CalculationConfig,
}

#[derive(Deserialize)]
struct RangeEnvelope {
    location: Location,
    start: String,
    end: String,
    #[serde(default)]
    config: CalculationConfig,
}

#[derive(Deserialize)]
struct BatchDayEnvelope {
    locations: Vec<Location>,
    date: String,
    #[serde(default)]
    config: CalculationConfig,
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

/// Calculates a single day's prayer times. Input JSON: `{ location, date, config? }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_day(input_json: *const c_char) -> *mut c_char {
    match read_json::<DayEnvelope>(input_json) {
        Ok(env) => match PrayerEngine::new(env.config).day_str(&env.location, &env.date) {
            Ok(day) => ok_json(serde_json::to_value(day).unwrap_or(Value::Null)),
            Err(e) => err_json(e),
        },
        Err(e) => err_json(e),
    }
}

/// Calculates a full Gregorian month. Input JSON: `{ location, year, month, config? }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_month(input_json: *const c_char) -> *mut c_char {
    match read_json::<MonthEnvelope>(input_json) {
        Ok(env) => match PrayerEngine::new(env.config).month(&env.location, env.year, env.month) {
            Ok(days) => ok_json(serde_json::to_value(days).unwrap_or(Value::Null)),
            Err(e) => err_json(e),
        },
        Err(e) => err_json(e),
    }
}

/// Calculates a full Gregorian year. Input JSON: `{ location, year, config? }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_year(input_json: *const c_char) -> *mut c_char {
    match read_json::<YearEnvelope>(input_json) {
        Ok(env) => match PrayerEngine::new(env.config).year(&env.location, env.year) {
            Ok(days) => ok_json(serde_json::to_value(days).unwrap_or(Value::Null)),
            Err(e) => err_json(e),
        },
        Err(e) => err_json(e),
    }
}

/// Calculates an inclusive date range. Input JSON: `{ location, start, end, config? }`.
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
            match PrayerEngine::new(env.config).range(&env.location, start, end) {
                Ok(days) => ok_json(serde_json::to_value(days).unwrap_or(Value::Null)),
                Err(e) => err_json(e),
            }
        }
        Err(e) => err_json(e),
    }
}

/// Calculates a single day for multiple cities at once. Input JSON: `{ locations: [...], date, config? }`.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_batch_day(input_json: *const c_char) -> *mut c_char {
    match read_json::<BatchDayEnvelope>(input_json) {
        Ok(env) => {
            let date = match NaiveDate::parse_from_str(&env.date, "%Y-%m-%d") {
                Ok(d) => d,
                Err(e) => return err_json(format!("invalid date: {e}")),
            };
            let batch = PrayerEngine::new(env.config).batch_day(&env.locations, date);
            let items: Vec<Value> = batch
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
