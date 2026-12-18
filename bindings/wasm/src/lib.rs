// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! WebAssembly / JavaScript / TypeScript bindings for `mihrab-prayer`.
//!
//! Build for npm with:
//! `wasm-pack build --target bundler --scope mihrabhub`

use chrono::NaiveDate;
use mihrab_prayer::{
    calibrated_countries, is_calibrated_country, qibla as core_qibla,
    solar_position as core_solar_position, CalculationConfig, Location, PrayerEngine,
};
use serde::Serialize;
use wasm_bindgen::prelude::*;

fn to_js<T: Serialize>(v: &T) -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(v).map_err(|e| JsValue::from_str(&e.to_string()))
}

fn parse_location(val: JsValue) -> Result<Location, JsValue> {
    serde_wasm_bindgen::from_value(val).map_err(|e| JsValue::from_str(&format!("invalid location: {e}")))
}

fn parse_config(val: JsValue) -> Result<CalculationConfig, JsValue> {
    if val.is_null() || val.is_undefined() {
        return Ok(CalculationConfig::default());
    }
    serde_wasm_bindgen::from_value(val).map_err(|e| JsValue::from_str(&format!("invalid config: {e}")))
}

fn parse_date(s: &str) -> Result<NaiveDate, JsValue> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|e| JsValue::from_str(&format!("invalid date `{s}`: {e}")))
}

#[wasm_bindgen(js_name = calculateDay)]
pub fn calculate_day(location: JsValue, date: &str, config: JsValue) -> Result<JsValue, JsValue> {
    let loc = parse_location(location)?;
    let cfg = parse_config(config)?;
    let day = PrayerEngine::new(cfg)
        .day_str(&loc, date)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    to_js(&day)
}

#[wasm_bindgen(js_name = calculateMonth)]
pub fn calculate_month(
    location: JsValue,
    year: i32,
    month: u32,
    config: JsValue,
) -> Result<JsValue, JsValue> {
    let loc = parse_location(location)?;
    let cfg = parse_config(config)?;
    let days = PrayerEngine::new(cfg)
        .month(&loc, year, month)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    to_js(&days)
}

#[wasm_bindgen(js_name = calculateYear)]
pub fn calculate_year(location: JsValue, year: i32, config: JsValue) -> Result<JsValue, JsValue> {
    let loc = parse_location(location)?;
    let cfg = parse_config(config)?;
    let days = PrayerEngine::new(cfg)
        .year(&loc, year)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    to_js(&days)
}

#[wasm_bindgen(js_name = calculateRange)]
pub fn calculate_range(
    location: JsValue,
    start: &str,
    end: &str,
    config: JsValue,
) -> Result<JsValue, JsValue> {
    let loc = parse_location(location)?;
    let cfg = parse_config(config)?;
    let days = PrayerEngine::new(cfg)
        .range(&loc, parse_date(start)?, parse_date(end)?)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    to_js(&days)
}

#[wasm_bindgen(js_name = batchDay)]
pub fn batch_day(locations: JsValue, date: &str, config: JsValue) -> Result<JsValue, JsValue> {
    let locs: Vec<Location> = serde_wasm_bindgen::from_value(locations)
        .map_err(|e| JsValue::from_str(&format!("invalid locations array: {e}")))?;
    let cfg = parse_config(config)?;
    let d = parse_date(date)?;
    let out: Vec<serde_json::Value> = PrayerEngine::new(cfg)
        .batch_day(&locs, d)
        .into_iter()
        .map(|b| match b.result {
            Ok(day) => serde_json::json!({ "location": b.location, "ok": true, "day": day }),
            Err(e) => serde_json::json!({ "location": b.location, "ok": false, "error": e.to_string() }),
        })
        .collect();
    to_js(&out)
}

#[wasm_bindgen(js_name = sunnahTimes)]
pub fn sunnah_times(location: JsValue, date: &str, config: JsValue) -> Result<JsValue, JsValue> {
    let loc = parse_location(location)?;
    let cfg = parse_config(config)?;
    let s = PrayerEngine::new(cfg)
        .sunnah_times(&loc, parse_date(date)?)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    to_js(&s)
}

#[wasm_bindgen(js_name = qibla)]
pub fn qibla_js(latitude: f64, longitude: f64) -> Result<JsValue, JsValue> {
    let q = core_qibla(latitude, longitude).map_err(|e| JsValue::from_str(&e.to_string()))?;
    to_js(&q)
}

#[wasm_bindgen(js_name = solarPosition)]
pub fn solar_position_js(timestamp_ms: f64, latitude: f64, longitude: f64) -> Result<JsValue, JsValue> {
    to_js(&core_solar_position(timestamp_ms, latitude, longitude))
}

#[wasm_bindgen(js_name = calibratedCountries)]
pub fn calibrated_countries_js() -> Result<JsValue, JsValue> {
    to_js(&calibrated_countries())
}

#[wasm_bindgen(js_name = isCalibratedCountry)]
pub fn is_calibrated_country_js(code: &str) -> bool {
    is_calibrated_country(code)
}

#[wasm_bindgen(js_name = engineVersion)]
pub fn engine_version_js() -> String {
    mihrab_prayer::engine_version().to_string()
}

#[wasm_bindgen(js_name = rulesVersion)]
pub fn rules_version_js() -> String {
    mihrab_prayer::rules_version().to_string()
}
