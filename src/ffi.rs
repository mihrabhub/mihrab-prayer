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
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::astronomy::{qibla, solar_position};
use crate::engine::{calibrated_countries, is_calibrated_country, PrayerEngine, PreparedLocation};
use crate::rules::Rules;
use crate::types::{parse_date, Location, PrayerDay};
use crate::PrayerError;

/// A place in a batch, with optional `"rules"` for it alone (replacing the request's).
#[derive(Deserialize)]
struct Entry {
    #[serde(flatten)]
    location: Location,
    #[serde(default)]
    rules: Value,
}

type Out = Result<Value, String>;

fn text(e: PrayerError) -> String {
    e.to_string()
}

fn value(v: impl Serialize) -> Out {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

/// The field `key` of a request.
fn field<T: for<'de> Deserialize<'de>>(input: &Value, key: &str) -> Result<T, String> {
    let v = input.get(key).filter(|v| !v.is_null()).ok_or_else(|| format!("missing {key:?}"))?;
    T::deserialize(v).map_err(|e| format!("invalid {key:?}: {e}"))
}

fn date(input: &Value, key: &str) -> Result<NaiveDate, String> {
    parse_date(&field::<String>(input, key)?).map_err(text)
}

fn rules(input: &Value) -> Result<Rules, String> {
    Rules::from_json(&input["rules"]).map_err(text)
}

/// The request's `location`, prepared with its `rules`.
fn prepared(input: &Value) -> Result<PreparedLocation, String> {
    PrayerEngine::new(rules(input)?).prepare(&field::<Location>(input, "location")?).map_err(text)
}

/// Runs a batch over the request's `locations`: one `{location, ok, <name> | error}` each.
fn batch<R>(
    input: &Value,
    name: &str,
    run: impl Fn(&PrayerEngine, &[(Location, Option<Rules>)]) -> Vec<R>,
    split: impl Fn(R) -> (Location, Result<Value, PrayerError>),
) -> Out {
    let entries: Vec<Entry> = field(input, "locations")?;
    if entries.is_empty() {
        return Err("the list of places is empty".into());
    }
    let engine = PrayerEngine::new(rules(input)?);
    let mut places = Vec::with_capacity(entries.len());
    for e in entries {
        let own = if e.rules.is_null() { None } else { Some(Rules::from_json(&e.rules).map_err(text)?) };
        places.push((e.location, own));
    }
    let items = run(&engine, &places).into_iter().map(|r| match split(r) {
        (location, Ok(v)) => json!({ "location": location, "ok": true, name: v }),
        (location, Err(e)) => json!({ "location": location, "ok": false, "error": e.to_string() }),
    });
    Ok(Value::Array(items.collect()))
}

fn batch_days(input: &Value, run: impl Fn(&PrayerEngine, &[(Location, Option<Rules>)]) -> Vec<crate::BatchScheduleResult>) -> Out {
    batch(input, "days", run, |r| (r.location, r.result.map(|d| json!(d))))
}

fn give(out: Out) -> *mut c_char {
    let v = match out {
        Ok(data) => json!({ "ok": true, "data": data }),
        Err(e) => json!({ "ok": false, "error": e }),
    };
    CString::new(v.to_string()).unwrap_or_default().into_raw()
}

unsafe fn call(input: *const c_char, f: impl Fn(&Value) -> Out) -> *mut c_char {
    if input.is_null() {
        return give(Err("null input pointer".into()));
    }
    let read = || -> Out {
        let raw = CStr::from_ptr(input).to_str().map_err(|e| format!("invalid UTF-8 input: {e}"))?;
        f(&serde_json::from_str(raw).map_err(|e| format!("invalid JSON payload: {e}"))?)
    };
    give(read())
}

/// Frees a C string previously returned by any `mihrab_prayer_*` FFI function.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        drop(CString::from_raw(ptr));
    }
}

macro_rules! json_calls {
    ($($(#[doc = $doc:literal])+ $name:ident => $f:expr;)+) => { $(
        $(#[doc = $doc])+
        #[no_mangle]
        pub unsafe extern "C" fn $name(input_json: *const c_char) -> *mut c_char {
            call(input_json, $f)
        }
    )+ };
}

json_calls! {
    /// One day. Input: `{ location, date, rules? }`.
    mihrab_prayer_day => |i| value(prepared(i)?.day(date(i, "date")?).map_err(text)?);
    /// Every day of a month. Input: `{ location, year, month, rules? }`.
    mihrab_prayer_month => |i| value(prepared(i)?.month(field(i, "year")?, field(i, "month")?).map_err(text)?);
    /// Every day of a year. Input: `{ location, year, rules? }`.
    mihrab_prayer_year => |i| value(prepared(i)?.year(field(i, "year")?).map_err(text)?);
    /// Every day from `start` to `end`, both included. Input: `{ location, start, end, rules? }`.
    mihrab_prayer_range => |i| value(prepared(i)?.range(date(i, "start")?, date(i, "end")?).map_err(text)?);
    /// One day for many places. Input: `{ locations, date, rules? }`; a location may carry its own `rules`.
    mihrab_prayer_batch_day => |i| {
        let d = date(i, "date")?;
        batch(i, "day", |e, p| e.batch_day(p, d), |r| (r.location, r.result.map(|d| json!(d))))
    };
    /// A month for many places. Input: `{ locations, year, month, rules? }`.
    mihrab_prayer_batch_month => |i| {
        let (y, m) = (field(i, "year")?, field(i, "month")?);
        batch_days(i, |e, p| e.batch_month(p, y, m))
    };
    /// A year for many places. Input: `{ locations, year, rules? }`.
    mihrab_prayer_batch_year => |i| {
        let y = field(i, "year")?;
        batch_days(i, |e, p| e.batch_year(p, y))
    };
    /// A range of days for many places. Input: `{ locations, start, end, rules? }`.
    mihrab_prayer_batch_range => |i| {
        let (a, b) = (date(i, "start")?, date(i, "end")?);
        batch_days(i, |e, p| e.batch_range(p, a, b))
    };
    /// The night that begins at a day's maghrib, `{ location, date, rules? }`, or the one in progress (or coming)
    /// at a moment, `{ location, timestamp_ms, rules? }`.
    mihrab_prayer_night => |i| {
        let p = prepared(i)?;
        let night = if i["timestamp_ms"].is_null() { p.night(date(i, "date")?) } else { p.night_at(field::<f64>(i, "timestamp_ms")? as i64) };
        value(night.map_err(text)?)
    };
    /// An imsak time, `minutes` (0 to 20) before fajr. Input: `{ day, minutes }`, where `day` is a computed day.
    mihrab_prayer_imsak => |i| value(field::<PrayerDay>(i, "day")?.imsak(field(i, "minutes")?).map_err(text)?);
    /// Compares the computed times with a published table. Input: `{ location, table, rules? }`, `table` a CSV text.
    mihrab_prayer_compare => |i| value(prepared(i)?.compare_csv(&field::<String>(i, "table")?).map_err(text)?);
    /// The rule in effect at a place, `{ location, rules? }`, or in a country, `{ country_code, rules? }`.
    mihrab_prayer_resolve => |i| {
        let r = rules(i)?;
        let applied = if i["country_code"].is_null() { r.resolve(&field(i, "location")?) } else { r.resolve_country(&field::<String>(i, "country_code")?) };
        Ok(applied.map_err(text)?.to_json())
    };
    /// Checks rules and writes them in their standard form. Input: `{ rules, changes? }`; `changes` are laid over
    /// `rules` first.
    mihrab_prayer_rules => |i| Ok(rules(i)?.change_json(&i["changes"]).map_err(text)?.to_json());
    /// Direction of the Kaaba (degrees) and distance (km). Input: `{ latitude, longitude }`.
    mihrab_prayer_qibla => |i| value(qibla(field(i, "latitude")?, field(i, "longitude")?).map_err(text)?);
    /// The sun at an instant. Input: `{ timestamp_ms, latitude, longitude }`.
    mihrab_prayer_solar_position => |i| value(solar_position(field(i, "timestamp_ms")?, field(i, "latitude")?, field(i, "longitude")?));
}

/// Every method that `use` accepts, with its angles.
#[no_mangle]
pub extern "C" fn mihrab_prayer_methods() -> *mut c_char {
    give(value(crate::rules::methods()))
}

/// Returns the list of all calibrated ISO-3166-1 alpha-2 country codes.
#[no_mangle]
pub extern "C" fn mihrab_prayer_calibrated_countries() -> *mut c_char {
    give(Ok(json!(calibrated_countries())))
}

/// Returns `1` if the ISO-3166-1 alpha-2 country code is calibrated, `0` otherwise.
#[no_mangle]
pub unsafe extern "C" fn mihrab_prayer_is_calibrated_country(code: *const c_char) -> i32 {
    if code.is_null() {
        return 0;
    }
    CStr::from_ptr(code).to_str().is_ok_and(is_calibrated_country) as i32
}

/// Returns the crate version of `mihrab-prayer` (e.g. `{"ok": true, "data": "1.0.8"}`).
#[no_mangle]
pub extern "C" fn mihrab_prayer_engine_version() -> *mut c_char {
    give(Ok(json!(crate::engine_version())))
}

/// Returns the bundled calibration rules version timestamp (`generatedAt`).
#[no_mangle]
pub extern "C" fn mihrab_prayer_rules_version() -> *mut c_char {
    give(Ok(json!(crate::rules_version())))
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
    fn rules_select_authorities() {
        let plain = call(mihrab_prayer_day, json!({ "location": kazan(), "date": "2026-06-01" }));
        assert_eq!(plain["data"]["source"], "astronomical");
        let auto = call(mihrab_prayer_day, json!({ "location": kazan(), "date": "2026-06-01", "rules": { "use": ["calibrated", "local_authority", "mwl"] } }));
        assert_eq!(auto["data"]["authority"], "dum-rt");
        let want = crate::authority::year_minutes("dum-rt", "RU", 55.7963, 49.1088, "Europe/Moscow", 2026).unwrap();
        assert_eq!(auto["data"]["dhuhr"]["minutes"].as_f64(), want[151][2].map(f64::from));
        let month = call(mihrab_prayer_month, json!({ "location": kazan(), "year": 2026, "month": 2, "rules": { "use": "dum-rt" } }));
        let days = month["data"].as_array().unwrap();
        assert_eq!(days.len(), 28);
        assert!(days.iter().all(|d| d["authority"] == "dum-rt"));
        let berlin = json!({ "latitude": 52.52, "longitude": 13.405, "time_zone": "Europe/Berlin", "country_code": "DE" });
        let mut berlin_diyanet = berlin.clone();
        berlin_diyanet["rules"] = json!({ "use": "diyanet" });
        let mut nyc_isna = json!({ "latitude": 40.71, "longitude": -74.0, "time_zone": "America/New_York", "country_code": "US" });
        nyc_isna["rules"] = json!({ "use": "isna", "asr": "hanafi" });
        let batch = call(mihrab_prayer_batch_day, json!({ "locations": [kazan(), berlin, berlin_diyanet, nyc_isna], "date": "2026-06-01", "rules": { "use": ["calibrated", "local_authority", "mwl"] } }));
        let b = batch["data"].as_array().unwrap();
        assert_eq!(b[0]["day"]["authority"], "dum-rt");
        assert_eq!(b[1]["day"]["source"], "astronomical"); // Diyanet is extended in DE: not auto
        assert_eq!(b[2]["day"]["authority"], "diyanet");
        let nyc = crate::Location::new(40.71, -74.0, "America/New_York").with_country("US");
        let isna = crate::PrayerEngine::new(Rules::using([crate::MethodPreset::Isna.into()]).with(crate::Settings::new().asr(crate::Asr::Hanafi)))
            .day(&nyc, NaiveDate::from_ymd_opt(2026, 6, 1).unwrap()).unwrap();
        assert_eq!(b[3]["day"], serde_json::to_value(isna).unwrap());
    }

    #[test]
    fn year_and_range_take_rules() {
        let y = call(mihrab_prayer_year, json!({ "location": kazan(), "year": 2026, "rules": { "use": ["calibrated", "local_authority", "mwl"] } }));
        assert_eq!(y["data"].as_array().unwrap().len(), 365);
        let r = call(mihrab_prayer_range, json!({ "location": kazan(), "start": "2026-12-30", "end": "2027-01-02", "rules": { "use": "isna", "offsets": { "fajr": 2 } } }));
        let days = r["data"].as_array().unwrap();
        assert_eq!(days.len(), 4);
        let want = crate::PrayerEngine::new(Rules::using([crate::MethodPreset::Isna.into()]).with(crate::Settings::new().offsets(crate::PerPrayer::default().fajr(2.0))))
            .day(&serde_json::from_value(kazan()).unwrap(), NaiveDate::from_ymd_opt(2026, 12, 30).unwrap()).unwrap();
        assert_eq!(days[0], serde_json::to_value(want).unwrap());
        let bad = call(mihrab_prayer_batch_day, json!({ "locations": [{ "latitude": 0, "longitude": 0, "time_zone": "UTC", "rules": { "use": "nope" } }], "date": "2026-06-01" }));
        assert_eq!(bad["ok"], false);
    }

    #[test]
    fn bad_methods_are_errors() {
        let v = call(mihrab_prayer_day, json!({ "location": kazan(), "date": "2026-06-01", "rules": { "use": "nope" } }));
        assert_eq!(v["ok"], false);
        let v = call(mihrab_prayer_day, json!({ "location": kazan(), "date": "2026-06-01", "rules": { "use": 3 } }));
        assert_eq!(v["ok"], false);
    }

    #[test]
    fn nights_rules_and_comparison_match_the_engine() {
        let place: Location = serde_json::from_value(kazan()).unwrap();
        let p = PrayerEngine::default().prepare(&place).unwrap();
        let d = NaiveDate::from_ymd_opt(2026, 12, 22).unwrap();
        let night = p.night(d).unwrap();
        assert_eq!(call(mihrab_prayer_night, json!({ "location": kazan(), "date": "2026-12-22" }))["data"], json!(night));
        let at = night.middle.timestamp_ms.unwrap();
        assert_eq!(call(mihrab_prayer_night, json!({ "location": kazan(), "timestamp_ms": at }))["data"], json!(night));
        let day = call(mihrab_prayer_day, json!({ "location": kazan(), "date": "2026-12-22" }))["data"].clone();
        let imsak = call(mihrab_prayer_imsak, json!({ "day": day, "minutes": -10 }));
        assert_eq!(imsak["data"], json!(p.day(d).unwrap().imsak(10.0).unwrap()));
        assert_eq!(call(mihrab_prayer_imsak, json!({ "day": day, "minutes": 21 }))["ok"], false);
        let applied = call(mihrab_prayer_resolve, json!({ "location": kazan() }));
        assert_eq!(applied["data"], p.applied().to_json());
        assert_eq!(call(mihrab_prayer_resolve, json!({ "country_code": "YE" }))["data"], Rules::default().resolve_country("YE").unwrap().to_json());
        let table = format!("date,fajr\n2026-12-22,{}\n", day["fajr"]["time24"].as_str().unwrap());
        assert_eq!(call(mihrab_prayer_compare, json!({ "location": kazan(), "table": table }))["data"]["exact"], 100.0);
        let changed = call(mihrab_prayer_rules, json!({ "rules": { "use": "mwl", "isha_angle": 15 }, "changes": { "isha_interval": 90 } }));
        assert_eq!(changed["data"], json!({ "use": ["mwl"], "isha_interval": 90.0 }));
        assert_eq!(call(mihrab_prayer_rules, json!({ "rules": { "nope": 1 } }))["ok"], false);
    }

    #[test]
    fn batches_match_single_calls_and_bad_input_is_an_error() {
        let mut isna = kazan();
        isna["rules"] = json!({ "use": "isna" });
        let places = json!([kazan(), isna]);
        for (f, one, args) in [
            (mihrab_prayer_batch_month as unsafe extern "C" fn(*const c_char) -> *mut c_char, mihrab_prayer_month as unsafe extern "C" fn(*const c_char) -> *mut c_char, json!({ "year": 2026, "month": 2 })),
            (mihrab_prayer_batch_year, mihrab_prayer_year, json!({ "year": 2026 })),
            (mihrab_prayer_batch_range, mihrab_prayer_range, json!({ "start": "2026-02-27", "end": "2026-03-02" })),
        ] {
            let with = |k: &str, v: Value| { let mut a = args.clone(); a[k] = v; a };
            let got = call(f, with("locations", places.clone()));
            assert_eq!(got["data"][0]["days"], call(one, with("location", kazan()))["data"]);
            let mut own = with("location", kazan());
            own["rules"] = json!({ "use": "isna" });
            assert_eq!(got["data"][1]["days"], call(one, own)["data"]);
        }
        for bad in [json!({}), json!({ "location": kazan() }), json!({ "location": kazan(), "date": "2026-02-30" }), json!([1])] {
            assert_eq!(call(mihrab_prayer_day, bad.clone())["ok"], false, "{bad}");
        }
        assert_eq!(call(mihrab_prayer_batch_day, json!({ "locations": [], "date": "2026-06-01" }))["ok"], false);
    }
}
