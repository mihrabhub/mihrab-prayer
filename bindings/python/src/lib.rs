// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Python (PyO3 / maturin) bindings for `mihrab-prayer`.
//!
//! Build & install locally with: `maturin develop --release`
//! Publish to PyPI with:        `maturin publish`

use chrono::NaiveDate;
use ::mihrab_prayer::{
    calibrated_countries as core_countries, is_calibrated_country as core_is_calibrated,
    qibla as core_qibla, solar_position as core_solar, AsrMadhhab, CalculationConfig,
    CalculationMode, HighLatitudeRule, Location, MethodPreset, PrayerDay, PrayerEngine,
    PrayerInstant, PreparedLocation, RoundingMode,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;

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

fn make_date(year: i32, month: u32, day: u32) -> PyResult<NaiveDate> {
    NaiveDate::from_ymd_opt(year, month, day)
        .ok_or_else(|| PyValueError::new_err(format!("Invalid date: {year:04}-{month:02}-{day:02}")))
}

fn parse_preset(name: &str) -> PyResult<MethodPreset> {
    match name.trim().to_ascii_lowercase().replace('-', "_").as_str() {
        "mwl" | "muslim_world_league" => Ok(MethodPreset::Mwl),
        "isna" => Ok(MethodPreset::Isna),
        "egypt" => Ok(MethodPreset::Egypt),
        "umm_al_qura" | "ummalqura" => Ok(MethodPreset::UmmAlQura),
        "karachi" => Ok(MethodPreset::Karachi),
        "dubai" => Ok(MethodPreset::Dubai),
        "qatar" => Ok(MethodPreset::Qatar),
        "kuwait" => Ok(MethodPreset::Kuwait),
        "singapore" | "muis" => Ok(MethodPreset::Singapore),
        "turkey" | "turkey_diyanet" | "diyanet" => Ok(MethodPreset::TurkeyDiyanet),
        "moonsighting" | "moonsighting_committee" => Ok(MethodPreset::MoonsightingCommittee),
        "gulf" => Ok(MethodPreset::Gulf),
        "france" | "uoif" => Ok(MethodPreset::France),
        "russia" => Ok(MethodPreset::Russia),
        _ => Err(PyValueError::new_err(format!("Unknown preset: {name}"))),
    }
}

// ---------------------------------------------------------------------------
// Native zero-JSON Python classes
// ---------------------------------------------------------------------------

#[pyclass(name = "Location")]
#[derive(Clone)]
struct PyLocation {
    inner: Location,
}

#[pymethods]
impl PyLocation {
    #[new]
    #[pyo3(signature = (latitude, longitude, time_zone, country_code=None, city_name=None, ascii_name=None, city_id=None, elevation_m=0.0))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        latitude: f64,
        longitude: f64,
        time_zone: String,
        country_code: Option<String>,
        city_name: Option<String>,
        ascii_name: Option<String>,
        city_id: Option<String>,
        elevation_m: f64,
    ) -> Self {
        let mut loc = Location::new(latitude, longitude, time_zone).with_elevation(elevation_m);
        if let Some(c) = country_code {
            loc = loc.with_country(c);
        }
        if let Some(c) = city_name {
            loc = loc.with_city(c);
        }
        if let Some(a) = ascii_name {
            loc = loc.with_ascii_name(a);
        }
        if let Some(id) = city_id {
            loc = loc.with_city_id(id);
        }
        Self { inner: loc }
    }

    #[getter]
    fn latitude(&self) -> f64 {
        self.inner.latitude
    }
    #[getter]
    fn longitude(&self) -> f64 {
        self.inner.longitude
    }
    #[getter]
    fn time_zone(&self) -> &str {
        &self.inner.time_zone
    }
    #[getter]
    fn country_code(&self) -> Option<&str> {
        self.inner.country_code.as_deref()
    }
    #[getter]
    fn city_name(&self) -> Option<&str> {
        self.inner.city_name.as_deref()
    }
    #[getter]
    fn elevation_m(&self) -> f64 {
        self.inner.elevation_m
    }

    fn __repr__(&self) -> String {
        format!(
            "Location(lat={}, lng={}, tz='{}', country={:?}, city={:?})",
            self.inner.latitude,
            self.inner.longitude,
            self.inner.time_zone,
            self.inner.country_code,
            self.inner.city_name
        )
    }
}

#[pyclass(name = "CalculationConfig")]
#[derive(Clone)]
struct PyCalculationConfig {
    inner: CalculationConfig,
}

#[pymethods]
impl PyCalculationConfig {
    #[new]
    #[pyo3(signature = (mode="auto", preset=None, fajr_angle=None, isha_angle=None, isha_interval_min=None, asr_madhhab="shafii", high_latitude="none", rounding="nearest", imsak_minutes=None, include_sunnah=false))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        mode: &str,
        preset: Option<&str>,
        fajr_angle: Option<f64>,
        isha_angle: Option<f64>,
        isha_interval_min: Option<f64>,
        asr_madhhab: &str,
        high_latitude: &str,
        rounding: &str,
        imsak_minutes: Option<f64>,
        include_sunnah: bool,
    ) -> PyResult<Self> {
        let mut cfg = match preset {
            Some(p) => CalculationConfig::preset(parse_preset(p)?),
            None => CalculationConfig::default(),
        };
        cfg.mode = match mode.trim().to_ascii_lowercase().as_str() {
            "auto" => CalculationMode::Auto,
            "calibrated" | "calibrated_only" => CalculationMode::CalibratedOnly,
            "astronomical" | "astronomical_only" => CalculationMode::AstronomicalOnly,
            other => return Err(PyValueError::new_err(format!("Unknown mode: {other}"))),
        };
        if let Some(a) = fajr_angle {
            cfg.fajr_angle = a;
        }
        if let Some(a) = isha_angle {
            cfg.isha_angle = a;
        }
        if let Some(m) = isha_interval_min {
            cfg.isha_interval_min = Some(m);
        }
        cfg.asr_madhhab = match asr_madhhab.trim().to_ascii_lowercase().as_str() {
            "shafii" | "shafi" | "standard" => AsrMadhhab::Shafii,
            "hanafi" => AsrMadhhab::Hanafi,
            other => return Err(PyValueError::new_err(format!("Unknown asr_madhhab: {other}"))),
        };
        cfg.high_latitude = match high_latitude.trim().to_ascii_lowercase().as_str() {
            "none" => HighLatitudeRule::None,
            "middle_of_the_night" | "middle" => HighLatitudeRule::MiddleOfTheNight,
            "one_seventh" | "one_seventh_of_the_night" => HighLatitudeRule::OneSeventhOfTheNight,
            "angle_based" => HighLatitudeRule::AngleBased,
            "nearest_latitude" => HighLatitudeRule::NearestLatitude,
            other => return Err(PyValueError::new_err(format!("Unknown high_latitude: {other}"))),
        };
        cfg.rounding = match rounding.trim().to_ascii_lowercase().as_str() {
            "none" => RoundingMode::None,
            "floor" => RoundingMode::Floor,
            "nearest" => RoundingMode::Nearest,
            "ceil" => RoundingMode::Ceil,
            other => return Err(PyValueError::new_err(format!("Unknown rounding: {other}"))),
        };
        cfg.imsak_minutes = imsak_minutes;
        cfg.include_sunnah = include_sunnah;
        Ok(Self { inner: cfg })
    }

    #[staticmethod]
    fn calibrated() -> Self {
        Self {
            inner: CalculationConfig::calibrated(),
        }
    }

    #[staticmethod]
    fn preset(name: &str) -> PyResult<Self> {
        Ok(Self {
            inner: CalculationConfig::preset(parse_preset(name)?),
        })
    }

    #[staticmethod]
    fn from_json(config_json: &str) -> PyResult<Self> {
        Ok(Self {
            inner: serde_json::from_str(config_json).map_err(py_err)?,
        })
    }
}

#[pyclass(name = "PrayerInstant")]
#[derive(Clone)]
struct PyPrayerInstant {
    inner: PrayerInstant,
}

impl From<PrayerInstant> for PyPrayerInstant {
    fn from(inner: PrayerInstant) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyPrayerInstant {
    #[getter]
    fn time24(&self) -> &str {
        &self.inner.time24
    }
    #[getter]
    fn time_hms(&self) -> &str {
        &self.inner.time_hms
    }
    #[getter]
    fn minutes(&self) -> Option<f64> {
        self.inner.minutes
    }
    #[getter]
    fn timestamp_ms(&self) -> Option<i64> {
        self.inner.timestamp_ms
    }

    fn __repr__(&self) -> String {
        format!("PrayerInstant('{}')", self.inner.time24)
    }

    fn __str__(&self) -> &str {
        &self.inner.time24
    }
}

#[pyclass(name = "PrayerDay")]
#[derive(Clone)]
struct PyPrayerDay {
    inner: PrayerDay,
}

impl From<PrayerDay> for PyPrayerDay {
    fn from(inner: PrayerDay) -> Self {
        Self { inner }
    }
}

#[pymethods]
impl PyPrayerDay {
    #[getter]
    fn date(&self) -> &str {
        &self.inner.date
    }
    #[getter]
    fn time_zone(&self) -> &str {
        &self.inner.time_zone
    }
    #[getter]
    fn is_ramadan(&self) -> bool {
        self.inner.is_ramadan
    }
    #[getter]
    fn fajr(&self) -> PyPrayerInstant {
        self.inner.fajr.clone().into()
    }
    #[getter]
    fn sunrise(&self) -> PyPrayerInstant {
        self.inner.sunrise.clone().into()
    }
    #[getter]
    fn dhuhr(&self) -> PyPrayerInstant {
        self.inner.dhuhr.clone().into()
    }
    #[getter]
    fn asr(&self) -> PyPrayerInstant {
        self.inner.asr.clone().into()
    }
    #[getter]
    fn maghrib(&self) -> PyPrayerInstant {
        self.inner.maghrib.clone().into()
    }
    #[getter]
    fn isha(&self) -> PyPrayerInstant {
        self.inner.isha.clone().into()
    }
    #[getter]
    fn imsak(&self) -> Option<PyPrayerInstant> {
        self.inner.imsak.clone().map(Into::into)
    }

    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new_bound(py);
        d.set_item("date", &self.inner.date)?;
        d.set_item("time_zone", &self.inner.time_zone)?;
        d.set_item("is_ramadan", self.inner.is_ramadan)?;
        d.set_item("fajr", &self.inner.fajr.time24)?;
        d.set_item("sunrise", &self.inner.sunrise.time24)?;
        d.set_item("dhuhr", &self.inner.dhuhr.time24)?;
        d.set_item("asr", &self.inner.asr.time24)?;
        d.set_item("maghrib", &self.inner.maghrib.time24)?;
        d.set_item("isha", &self.inner.isha.time24)?;
        Ok(d)
    }

    fn __repr__(&self) -> String {
        format!(
            "PrayerDay(date='{}', fajr='{}', sunrise='{}', dhuhr='{}', asr='{}', maghrib='{}', isha='{}')",
            self.inner.date,
            self.inner.fajr.time24,
            self.inner.sunrise.time24,
            self.inner.dhuhr.time24,
            self.inner.asr.time24,
            self.inner.maghrib.time24,
            self.inner.isha.time24
        )
    }
}

#[pyclass(name = "PreparedLocation")]
struct PyPreparedLocation {
    inner: PreparedLocation,
}

#[pymethods]
impl PyPreparedLocation {
    fn day(&self, year: i32, month: u32, day: u32) -> PyResult<PyPrayerDay> {
        let d = make_date(year, month, day)?;
        self.inner.day(d).map(Into::into).map_err(py_err)
    }

    fn day_str(&self, date: &str) -> PyResult<PyPrayerDay> {
        self.inner.day_str(date).map(Into::into).map_err(py_err)
    }

    fn month(&self, py: Python<'_>, year: i32, month: u32) -> PyResult<Vec<PyPrayerDay>> {
        let days = py
            .allow_threads(|| self.inner.month(year, month))
            .map_err(py_err)?;
        Ok(days.into_iter().map(Into::into).collect())
    }

    fn year(&self, py: Python<'_>, year: i32) -> PyResult<Vec<PyPrayerDay>> {
        let days = py
            .allow_threads(|| self.inner.year(year))
            .map_err(py_err)?;
        Ok(days.into_iter().map(Into::into).collect())
    }

    fn range(&self, py: Python<'_>, start: &str, end: &str) -> PyResult<Vec<PyPrayerDay>> {
        let s = parse_date(start)?;
        let e = parse_date(end)?;
        let days = py
            .allow_threads(|| self.inner.range(s, e))
            .map_err(py_err)?;
        Ok(days.into_iter().map(Into::into).collect())
    }
}

#[pyclass(name = "PrayerEngine")]
struct PyPrayerEngine {
    inner: PrayerEngine,
}

#[pymethods]
impl PyPrayerEngine {
    #[new]
    #[pyo3(signature = (config=None))]
    fn new(config: Option<PyCalculationConfig>) -> Self {
        Self {
            inner: PrayerEngine::new(config.map(|c| c.inner).unwrap_or_default()),
        }
    }

    #[staticmethod]
    fn calibrated() -> Self {
        Self {
            inner: PrayerEngine::calibrated(),
        }
    }

    #[staticmethod]
    fn preset(name: &str) -> PyResult<Self> {
        Ok(Self {
            inner: PrayerEngine::preset(parse_preset(name)?),
        })
    }

    fn prepare(&self, location: &PyLocation) -> PyResult<PyPreparedLocation> {
        let prepared = self.inner.prepare(&location.inner).map_err(py_err)?;
        Ok(PyPreparedLocation { inner: prepared })
    }

    fn day(&self, location: &PyLocation, year: i32, month: u32, day: u32) -> PyResult<PyPrayerDay> {
        let d = make_date(year, month, day)?;
        self.inner
            .day(&location.inner, d)
            .map(Into::into)
            .map_err(py_err)
    }

    fn day_str(&self, location: &PyLocation, date: &str) -> PyResult<PyPrayerDay> {
        self.inner
            .day_str(&location.inner, date)
            .map(Into::into)
            .map_err(py_err)
    }

    fn month(
        &self,
        py: Python<'_>,
        location: &PyLocation,
        year: i32,
        month: u32,
    ) -> PyResult<Vec<PyPrayerDay>> {
        let loc = location.inner.clone();
        let days = py
            .allow_threads(|| self.inner.month(&loc, year, month))
            .map_err(py_err)?;
        Ok(days.into_iter().map(Into::into).collect())
    }

    fn year(&self, py: Python<'_>, location: &PyLocation, year: i32) -> PyResult<Vec<PyPrayerDay>> {
        let loc = location.inner.clone();
        let days = py
            .allow_threads(|| self.inner.year(&loc, year))
            .map_err(py_err)?;
        Ok(days.into_iter().map(Into::into).collect())
    }

    fn range(
        &self,
        py: Python<'_>,
        location: &PyLocation,
        start: &str,
        end: &str,
    ) -> PyResult<Vec<PyPrayerDay>> {
        let loc = location.inner.clone();
        let s = parse_date(start)?;
        let e = parse_date(end)?;
        let days = py
            .allow_threads(|| self.inner.range(&loc, s, e))
            .map_err(py_err)?;
        Ok(days.into_iter().map(Into::into).collect())
    }

    fn batch_day(
        &self,
        py: Python<'_>,
        locations: Vec<PyRef<'_, PyLocation>>,
        year: i32,
        month: u32,
        day: u32,
    ) -> PyResult<Vec<PyPrayerDay>> {
        let d = make_date(year, month, day)?;
        let locs: Vec<Location> = locations.iter().map(|l| l.inner.clone()).collect();
        let results = py.allow_threads(|| self.inner.batch_day(&locs, d));
        results
            .into_iter()
            .map(|r| r.result.map(Into::into).map_err(py_err))
            .collect()
    }

    fn batch_month(
        &self,
        py: Python<'_>,
        locations: Vec<PyRef<'_, PyLocation>>,
        year: i32,
        month: u32,
    ) -> PyResult<Vec<Vec<PyPrayerDay>>> {
        let locs: Vec<Location> = locations.iter().map(|l| l.inner.clone()).collect();
        let results = py.allow_threads(|| self.inner.batch_month(&locs, year, month));
        results
            .into_iter()
            .map(|r| {
                r.result
                    .map(|days| days.into_iter().map(Into::into).collect())
                    .map_err(py_err)
            })
            .collect()
    }

    fn batch_year(
        &self,
        py: Python<'_>,
        locations: Vec<PyRef<'_, PyLocation>>,
        year: i32,
    ) -> PyResult<Vec<Vec<PyPrayerDay>>> {
        let locs: Vec<Location> = locations.iter().map(|l| l.inner.clone()).collect();
        let results = py.allow_threads(|| self.inner.batch_year(&locs, year));
        results
            .into_iter()
            .map(|r| {
                r.result
                    .map(|days| days.into_iter().map(Into::into).collect())
                    .map_err(py_err)
            })
            .collect()
    }

    fn batch_range(
        &self,
        py: Python<'_>,
        locations: Vec<PyRef<'_, PyLocation>>,
        start: &str,
        end: &str,
    ) -> PyResult<Vec<Vec<PyPrayerDay>>> {
        let s = parse_date(start)?;
        let e = parse_date(end)?;
        let locs: Vec<Location> = locations.iter().map(|l| l.inner.clone()).collect();
        let results = py.allow_threads(|| self.inner.batch_range(&locs, s, e));
        results
            .into_iter()
            .map(|r| {
                r.result
                    .map(|days| days.into_iter().map(Into::into).collect())
                    .map_err(py_err)
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Legacy JSON functions (kept 100% compatible + batch_month / batch_year / batch_range)
// ---------------------------------------------------------------------------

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
    py: Python<'_>,
    location_json: &str,
    year: i32,
    month: u32,
    config_json: Option<&str>,
) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_config(config_json)?;
    py.allow_threads(|| {
        let days = PrayerEngine::new(cfg).month(&loc, year, month).map_err(py_err)?;
        serde_json::to_string(&days).map_err(py_err)
    })
}

#[pyfunction]
#[pyo3(signature = (location_json, year, config_json=None))]
fn calculate_year(
    py: Python<'_>,
    location_json: &str,
    year: i32,
    config_json: Option<&str>,
) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_config(config_json)?;
    py.allow_threads(|| {
        let days = PrayerEngine::new(cfg).year(&loc, year).map_err(py_err)?;
        serde_json::to_string(&days).map_err(py_err)
    })
}

#[pyfunction]
#[pyo3(signature = (location_json, start, end, config_json=None))]
fn calculate_range(
    py: Python<'_>,
    location_json: &str,
    start: &str,
    end: &str,
    config_json: Option<&str>,
) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_config(config_json)?;
    let s = parse_date(start)?;
    let e = parse_date(end)?;
    py.allow_threads(|| {
        let days = PrayerEngine::new(cfg).range(&loc, s, e).map_err(py_err)?;
        serde_json::to_string(&days).map_err(py_err)
    })
}

#[pyfunction]
#[pyo3(signature = (locations_json, date, config_json=None))]
fn batch_day(
    py: Python<'_>,
    locations_json: &str,
    date: &str,
    config_json: Option<&str>,
) -> PyResult<String> {
    let locs: Vec<Location> = serde_json::from_str(locations_json).map_err(py_err)?;
    let cfg = parse_config(config_json)?;
    let d = parse_date(date)?;
    py.allow_threads(|| {
        let out: Vec<serde_json::Value> = PrayerEngine::new(cfg)
            .batch_day(&locs, d)
            .into_iter()
            .map(|b| match b.result {
                Ok(day) => serde_json::json!({ "location": b.location, "ok": true, "day": day }),
                Err(e) => {
                    serde_json::json!({ "location": b.location, "ok": false, "error": e.to_string() })
                }
            })
            .collect();
        serde_json::to_string(&out).map_err(py_err)
    })
}

#[pyfunction]
#[pyo3(signature = (locations_json, year, month, config_json=None))]
fn batch_month(
    py: Python<'_>,
    locations_json: &str,
    year: i32,
    month: u32,
    config_json: Option<&str>,
) -> PyResult<String> {
    let locs: Vec<Location> = serde_json::from_str(locations_json).map_err(py_err)?;
    let cfg = parse_config(config_json)?;
    py.allow_threads(|| {
        let out: Vec<serde_json::Value> = PrayerEngine::new(cfg)
            .batch_month(&locs, year, month)
            .into_iter()
            .map(|b| match b.result {
                Ok(days) => serde_json::json!({ "location": b.location, "ok": true, "days": days }),
                Err(e) => {
                    serde_json::json!({ "location": b.location, "ok": false, "error": e.to_string() })
                }
            })
            .collect();
        serde_json::to_string(&out).map_err(py_err)
    })
}

#[pyfunction]
#[pyo3(signature = (locations_json, year, config_json=None))]
fn batch_year(
    py: Python<'_>,
    locations_json: &str,
    year: i32,
    config_json: Option<&str>,
) -> PyResult<String> {
    let locs: Vec<Location> = serde_json::from_str(locations_json).map_err(py_err)?;
    let cfg = parse_config(config_json)?;
    py.allow_threads(|| {
        let out: Vec<serde_json::Value> = PrayerEngine::new(cfg)
            .batch_year(&locs, year)
            .into_iter()
            .map(|b| match b.result {
                Ok(days) => serde_json::json!({ "location": b.location, "ok": true, "days": days }),
                Err(e) => {
                    serde_json::json!({ "location": b.location, "ok": false, "error": e.to_string() })
                }
            })
            .collect();
        serde_json::to_string(&out).map_err(py_err)
    })
}

#[pyfunction]
#[pyo3(signature = (locations_json, start, end, config_json=None))]
fn batch_range(
    py: Python<'_>,
    locations_json: &str,
    start: &str,
    end: &str,
    config_json: Option<&str>,
) -> PyResult<String> {
    let locs: Vec<Location> = serde_json::from_str(locations_json).map_err(py_err)?;
    let cfg = parse_config(config_json)?;
    let s = parse_date(start)?;
    let e = parse_date(end)?;
    py.allow_threads(|| {
        let out: Vec<serde_json::Value> = PrayerEngine::new(cfg)
            .batch_range(&locs, s, e)
            .into_iter()
            .map(|b| match b.result {
                Ok(days) => serde_json::json!({ "location": b.location, "ok": true, "days": days }),
                Err(e) => {
                    serde_json::json!({ "location": b.location, "ok": false, "error": e.to_string() })
                }
            })
            .collect();
        serde_json::to_string(&out).map_err(py_err)
    })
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

#[pyfunction]
fn engine_version() -> &'static str {
    ::mihrab_prayer::engine_version()
}

#[pyfunction]
fn rules_version() -> &'static str {
    ::mihrab_prayer::rules_version()
}

#[pymodule]
fn mihrab_prayer(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyLocation>()?;
    m.add_class::<PyCalculationConfig>()?;
    m.add_class::<PyPrayerInstant>()?;
    m.add_class::<PyPrayerDay>()?;
    m.add_class::<PyPreparedLocation>()?;
    m.add_class::<PyPrayerEngine>()?;

    m.add_function(wrap_pyfunction!(calculate_day, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_month, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_year, m)?)?;
    m.add_function(wrap_pyfunction!(calculate_range, m)?)?;
    m.add_function(wrap_pyfunction!(batch_day, m)?)?;
    m.add_function(wrap_pyfunction!(batch_month, m)?)?;
    m.add_function(wrap_pyfunction!(batch_year, m)?)?;
    m.add_function(wrap_pyfunction!(batch_range, m)?)?;
    m.add_function(wrap_pyfunction!(sunnah_times, m)?)?;
    m.add_function(wrap_pyfunction!(qibla, m)?)?;
    m.add_function(wrap_pyfunction!(solar_position, m)?)?;
    m.add_function(wrap_pyfunction!(calibrated_countries, m)?)?;
    m.add_function(wrap_pyfunction!(is_calibrated_country, m)?)?;
    m.add_function(wrap_pyfunction!(engine_version, m)?)?;
    m.add_function(wrap_pyfunction!(rules_version, m)?)?;
    Ok(())
}
