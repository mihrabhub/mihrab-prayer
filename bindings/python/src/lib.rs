//! Python (PyO3 / maturin) bindings for `mihrab-prayer`.
//!
//! Build & install locally with: `maturin develop --release`
//! Publish to PyPI with:        `maturin publish`

use chrono::NaiveDate;
use ::mihrab_prayer::{
    calibrated_countries as core_countries, is_calibrated_country as core_is_calibrated,
    qibla as core_qibla, solar_position as core_solar, CalculationConfig, Location, PrayerEngine,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

fn py_err(e: impl ToString) -> PyErr {
    PyValueError::new_err(e.to_string())
}

fn parse_location(json_str: &str) -> PyResult<Location> {
    serde_json::from_str(json_str).map_err(py_err)
}

fn parse_config(config_json: Option<&str>) -> PyResult<CalculationConfig> {
    match config_json {
        Some(s) if !s.trim().is_empty() => serde_json::from_str(s).map_err(py_err),
        _ => Ok(CalculationConfig::default()),
    }
}

fn parse_date(s: &str) -> PyResult<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (location_json, date, config_json=None))]
fn calculate_day(location_json: &str, date: &str, config_json: Option<&str>) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_config(config_json)?;
    let day = PrayerEngine::new(cfg).day_str(&loc, date).map_err(py_err)?;
    serde_json::to_string(&day).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (location_json, year, month, config_json=None))]
fn calculate_month(
    location_json: &str,
    year: i32,
    month: u32,
    config_json: Option<&str>,
) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_config(config_json)?;
    let days = PrayerEngine::new(cfg).month(&loc, year, month).map_err(py_err)?;
    serde_json::to_string(&days).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (location_json, year, config_json=None))]
fn calculate_year(location_json: &str, year: i32, config_json: Option<&str>) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_config(config_json)?;
    let days = PrayerEngine::new(cfg).year(&loc, year).map_err(py_err)?;
    serde_json::to_string(&days).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (location_json, start, end, config_json=None))]
fn calculate_range(
    location_json: &str,
    start: &str,
    end: &str,
    config_json: Option<&str>,
) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_config(config_json)?;
    let days = PrayerEngine::new(cfg)
        .range(&loc, parse_date(start)?, parse_date(end)?)
        .map_err(py_err)?;
    serde_json::to_string(&days).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (locations_json, date, config_json=None))]
fn batch_day(locations_json: &str, date: &str, config_json: Option<&str>) -> PyResult<String> {
    let locs: Vec<Location> = serde_json::from_str(locations_json).map_err(py_err)?;
    let cfg = parse_config(config_json)?;
    let out: Vec<serde_json::Value> = PrayerEngine::new(cfg)
        .batch_day(&locs, parse_date(date)?)
        .into_iter()
        .map(|b| match b.result {
            Ok(day) => serde_json::json!({ "location": b.location, "ok": true, "day": day }),
            Err(e) => serde_json::json!({ "location": b.location, "ok": false, "error": e.to_string() }),
        })
        .collect();
    serde_json::to_string(&out).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (location_json, date, config_json=None))]
fn sunnah_times(location_json: &str, date: &str, config_json: Option<&str>) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_config(config_json)?;
    let s = PrayerEngine::new(cfg)
        .sunnah_times(&loc, parse_date(date)?)
        .map_err(py_err)?;
    serde_json::to_string(&s).map_err(py_err)
}

#[pyfunction]
fn qibla(latitude: f64, longitude: f64) -> PyResult<String> {
    let q = core_qibla(latitude, longitude).map_err(py_err)?;
    serde_json::to_string(&q).map_err(py_err)
}

#[pyfunction]
fn solar_position(timestamp_ms: f64, latitude: f64, longitude: f64) -> PyResult<String> {
    serde_json::to_string(&core_solar(timestamp_ms, latitude, longitude)).map_err(py_err)
}

#[pyfunction]
fn calibrated_countries() -> Vec<String> {
    core_countries()
}

#[pyfunction]
fn is_calibrated_country(code: &str) -> bool {
    core_is_calibrated(code)
}

#[pymodule]
fn mihrab_prayer(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(calculate_day, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_month, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_year, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_range, m)?)?;
    m.add_function(wrap_pyfunction!(batch_day, m)?)?;
    m.add_function(wrap_pyfunction!(sunnah_times, m)?)?;
    m.add_function(wrap_pyfunction!(qibla, m)?)?;
    m.add_function(wrap_pyfunction!(solar_position, m)?)?;
    m.add_function(wrap_pyfunction!(calibrated_countries, m)?)?;
    m.add_function(wrap_pyfunction!(is_calibrated_country, m)?)?;
    Ok(())
}
