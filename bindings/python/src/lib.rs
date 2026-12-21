// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Python (PyO3 / maturin) bindings for `mihrab-prayer`.
//!
//! Build & install locally with: `maturin develop --release`
//! Publish to PyPI with:        `maturin publish`

use chrono::NaiveDate;
use ::mihrab_prayer::{
    authority, AuthorityPolicy,
    calibrated_countries as core_countries, is_calibrated_country as core_is_calibrated,
    qibla as core_qibla, solar_position as core_solar, AsrMadhhab, CalculationMode, CalculationSource,
    HighLatitudeRule, HorizonConfig, Location, MethodPreset, MidnightRule, PrayerDay, PrayerEngine,
    PrayerInstant, PrayerOffsets, PreparedLocation, RoundingMode, Rules, Shafaq, TwilightModel,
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

fn parse_rules(rules_json: Option<&str>) -> PyResult<Rules> {
    match rules_json {
        Some(s) if !s.trim().is_empty() => {
            let v: serde_json::Value = serde_json::from_str(s).map_err(py_err)?;
            Rules::from_json(&v).map_err(py_err)
        }
        _ => Ok(Rules::default()),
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
    MethodPreset::parse(name).map_err(py_err)
}

fn key(s: &str) -> String {
    s.trim().to_ascii_lowercase().replace('-', "_")
}

fn parse_mode(v: &str) -> PyResult<CalculationMode> {
    Ok(match key(v).as_str() {
        "auto" => CalculationMode::Auto,
        "calibrated" | "calibrated_only" => CalculationMode::CalibratedOnly,
        "astronomical" | "astronomical_only" => CalculationMode::AstronomicalOnly,
        other => return Err(PyValueError::new_err(format!("Unknown mode: {other}"))),
    })
}

fn parse_madhhab(v: &str) -> PyResult<AsrMadhhab> {
    Ok(match key(v).as_str() {
        "shafii" | "shafi" | "standard" => AsrMadhhab::Shafii,
        "hanafi" => AsrMadhhab::Hanafi,
        other => return Err(PyValueError::new_err(format!("Unknown asr_madhhab: {other}"))),
    })
}

fn parse_high_latitude(v: &str) -> PyResult<HighLatitudeRule> {
    Ok(match key(v).as_str() {
        "none" => HighLatitudeRule::None,
        "middle_of_the_night" | "middle" => HighLatitudeRule::MiddleOfTheNight,
        "one_seventh" | "one_seventh_of_the_night" => HighLatitudeRule::OneSeventhOfTheNight,
        "angle_based" => HighLatitudeRule::AngleBased,
        "nearest_latitude" => HighLatitudeRule::NearestLatitude,
        other => return Err(PyValueError::new_err(format!("Unknown high_latitude: {other}"))),
    })
}

fn parse_rounding(v: &str) -> PyResult<RoundingMode> {
    Ok(match key(v).as_str() {
        "none" => RoundingMode::None,
        "floor" => RoundingMode::Floor,
        "nearest" => RoundingMode::Nearest,
        "ceil" => RoundingMode::Ceil,
        other => return Err(PyValueError::new_err(format!("Unknown rounding: {other}"))),
    })
}

fn parse_twilight(v: &str) -> PyResult<TwilightModel> {
    Ok(match key(v).as_str() {
        "angles" => TwilightModel::Angles,
        "moonsighting" | "moonsighting_committee" => TwilightModel::MoonsightingCommittee,
        other => return Err(PyValueError::new_err(format!("Unknown twilight: {other}"))),
    })
}

fn parse_shafaq(v: &str) -> PyResult<Shafaq> {
    Ok(match key(v).as_str() {
        "general" => Shafaq::General,
        "ahmer" => Shafaq::Ahmer,
        "abyad" => Shafaq::Abyad,
        other => return Err(PyValueError::new_err(format!("Unknown shafaq: {other}"))),
    })
}

fn parse_midnight(v: &str) -> PyResult<MidnightRule> {
    Ok(match key(v).as_str() {
        "maghrib_to_fajr" => MidnightRule::MaghribToFajr,
        "maghrib_to_sunrise" => MidnightRule::MaghribToSunrise,
        other => return Err(PyValueError::new_err(format!("Unknown midnight_rule: {other}"))),
    })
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

/// The rules that decide how a place is computed. Create them with the constructor (or `Rules.preset`,
/// `Rules.calibrated`, `Rules.authority`, `Rules.from_json`); change them with the `with_*` methods,
/// which return a new `Rules`.
#[pyclass(name = "Rules")]
#[derive(Clone)]
struct PyRules {
    inner: Rules,
}

fn offsets(fajr: f64, sunrise: f64, dhuhr: f64, asr: f64, maghrib: f64, isha: f64) -> PrayerOffsets {
    PrayerOffsets::zero().fajr(fajr).sunrise(sunrise).dhuhr(dhuhr).asr(asr).maghrib(maghrib).isha(isha)
}

#[pymethods]
impl PyRules {
    #[new]
    #[pyo3(signature = (mode=None, preset=None, fajr_angle=None, isha_angle=None, isha_interval_min=None, asr_madhhab=None, high_latitude=None, rounding=None, imsak_minutes=None, include_sunnah=None, authorities=None))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        mode: Option<&str>,
        preset: Option<&str>,
        fajr_angle: Option<f64>,
        isha_angle: Option<f64>,
        isha_interval_min: Option<f64>,
        asr_madhhab: Option<&str>,
        high_latitude: Option<&str>,
        rounding: Option<&str>,
        imsak_minutes: Option<f64>,
        include_sunnah: Option<bool>,
        authorities: Option<&str>,
    ) -> PyResult<Self> {
        let mut cfg = match preset {
            Some(p) => Rules::preset(parse_preset(p)?),
            None => Rules::default(),
        };
        // Unset arguments keep the base's value: `Rules()` equals the engine's default rules, and
        // `Rules(preset="isna")` keeps the preset's own settings.
        cfg.mode = parse_mode(mode.unwrap_or("auto"))?;
        if let Some(a) = fajr_angle {
            cfg.fajr_angle = a;
        }
        if let Some(a) = isha_angle {
            cfg.isha_angle = a;
        }
        if let Some(m) = isha_interval_min {
            cfg.isha_interval_min = Some(m);
        }
        if let Some(v) = asr_madhhab {
            cfg.asr_madhhab = parse_madhhab(v)?;
        }
        if let Some(v) = high_latitude {
            cfg.high_latitude = parse_high_latitude(v)?;
        }
        if let Some(v) = rounding {
            cfg.rounding = parse_rounding(v)?;
        }
        if imsak_minutes.is_some() {
            cfg.imsak_minutes = imsak_minutes;
        }
        if let Some(v) = include_sunnah {
            cfg.include_sunnah = v;
        }
        cfg.authorities = parse_authority_policy(authorities)?;
        Ok(Self { inner: cfg })
    }

    #[staticmethod]
    fn calibrated() -> Self {
        Self { inner: Rules::calibrated() }
    }

    #[staticmethod]
    fn preset(name: &str) -> PyResult<Self> {
        Ok(Self { inner: Rules::preset(parse_preset(name)?) })
    }

    /// Default rules computed by one authority model (e.g. `"diyanet"`, `"dum-rt"`).
    #[staticmethod]
    fn authority(id: &str) -> PyResult<Self> {
        let r = Rules::authority(id);
        AuthorityPolicy::parse(r.authorities.as_str()).map_err(py_err)?;
        Ok(Self { inner: r })
    }

    /// Rules from JSON: any field, missing ones from the defaults; an optional `"preset"` is the base.
    #[staticmethod]
    fn from_json(rules_json: &str) -> PyResult<Self> {
        Ok(Self { inner: parse_rules(Some(rules_json))? })
    }

    /// Serialize these rules to JSON; round-trips through `from_json`.
    fn to_json(&self) -> PyResult<String> {
        serde_json::to_string(&self.inner).map_err(py_err)
    }

    /// `"off"`, `"auto"` or an authority id.
    #[getter]
    fn authorities(&self) -> &str {
        self.inner.authorities.as_str()
    }

    #[pyo3(signature = (policy=None))]
    fn with_authorities(&self, policy: Option<&str>) -> PyResult<Self> {
        Ok(Self { inner: self.inner.clone().with_authorities(parse_authority_policy(policy)?) })
    }
    fn with_mode(&self, mode: &str) -> PyResult<Self> {
        Ok(Self { inner: self.inner.clone().with_mode(parse_mode(mode)?) })
    }
    fn with_fajr_angle(&self, deg: f64) -> Self {
        Self { inner: self.inner.clone().with_fajr_angle(deg) }
    }
    fn with_isha_angle(&self, deg: f64) -> Self {
        Self { inner: self.inner.clone().with_isha_angle(deg) }
    }
    fn with_isha_interval(&self, minutes: f64) -> Self {
        Self { inner: self.inner.clone().with_isha_interval(minutes) }
    }
    fn with_ramadan_isha_interval(&self, minutes: f64) -> Self {
        Self { inner: self.inner.clone().with_ramadan_isha_interval(minutes) }
    }
    fn with_asr_madhhab(&self, madhhab: &str) -> PyResult<Self> {
        Ok(Self { inner: self.inner.clone().with_asr_madhhab(parse_madhhab(madhhab)?) })
    }
    fn with_high_latitude(&self, rule: &str) -> PyResult<Self> {
        Ok(Self { inner: self.inner.clone().with_high_latitude(parse_high_latitude(rule)?) })
    }
    fn with_rounding(&self, mode: &str) -> PyResult<Self> {
        Ok(Self { inner: self.inner.clone().with_rounding(parse_rounding(mode)?) })
    }
    /// Unrounded output (times keep their seconds).
    fn accurate(&self) -> Self {
        Self { inner: self.inner.clone().accurate() }
    }
    /// User fine-tuning minutes per prayer.
    #[pyo3(signature = (fajr=0.0, sunrise=0.0, dhuhr=0.0, asr=0.0, maghrib=0.0, isha=0.0))]
    fn with_offsets(&self, fajr: f64, sunrise: f64, dhuhr: f64, asr: f64, maghrib: f64, isha: f64) -> Self {
        Self { inner: self.inner.clone().with_offsets(offsets(fajr, sunrise, dhuhr, asr, maghrib, isha)) }
    }
    /// Precaution (ihtiyat) minutes per prayer, applied before the user offsets.
    #[pyo3(signature = (fajr=0.0, sunrise=0.0, dhuhr=0.0, asr=0.0, maghrib=0.0, isha=0.0))]
    fn with_precaution(&self, fajr: f64, sunrise: f64, dhuhr: f64, asr: f64, maghrib: f64, isha: f64) -> Self {
        Self { inner: self.inner.clone().with_precaution(offsets(fajr, sunrise, dhuhr, asr, maghrib, isha)) }
    }
    /// Horizon dip and elevation settings.
    #[pyo3(signature = (sunrise_dip_deg=None, sunset_dip_deg=None, use_elevation=None, apply_elevation_to_twilight=None, elevation_coeff=None))]
    fn with_horizon(
        &self,
        sunrise_dip_deg: Option<f64>,
        sunset_dip_deg: Option<f64>,
        use_elevation: Option<bool>,
        apply_elevation_to_twilight: Option<bool>,
        elevation_coeff: Option<f64>,
    ) -> Self {
        let mut h: HorizonConfig = self.inner.horizon;
        if sunrise_dip_deg.is_some() || sunset_dip_deg.is_some() {
            h = h.with_horizon_dip(
                sunrise_dip_deg.unwrap_or(h.sunrise_dip_deg),
                sunset_dip_deg.unwrap_or(h.sunset_dip_deg),
            );
        }
        if let Some(v) = use_elevation {
            h = h.with_elevation_enabled(v);
        }
        if let Some(v) = apply_elevation_to_twilight {
            h = h.with_elevation_on_twilight(v);
        }
        if let Some(v) = elevation_coeff {
            h = h.with_elevation_coeff(v);
        }
        Self { inner: self.inner.clone().with_horizon(h) }
    }
    fn with_elevation_enabled(&self, enabled: bool) -> Self {
        Self { inner: self.inner.clone().with_elevation_enabled(enabled) }
    }
    #[pyo3(signature = (model, shafaq=None))]
    fn with_twilight(&self, model: &str, shafaq: Option<&str>) -> PyResult<Self> {
        let mut r = self.inner.clone().with_twilight(parse_twilight(model)?);
        if let Some(s) = shafaq {
            r = r.with_shafaq(parse_shafaq(s)?);
        }
        Ok(Self { inner: r })
    }
    fn with_midnight_rule(&self, rule: &str) -> PyResult<Self> {
        Ok(Self { inner: self.inner.clone().with_midnight_rule(parse_midnight(rule)?) })
    }
    #[pyo3(signature = (minutes_before_fajr=None))]
    fn with_imsak(&self, minutes_before_fajr: Option<f64>) -> Self {
        Self { inner: self.inner.clone().with_imsak(minutes_before_fajr) }
    }
    fn with_sunnah_times(&self, enabled: bool) -> Self {
        Self { inner: self.inner.clone().with_sunnah_times(enabled) }
    }

    fn __eq__(&self, other: &Self) -> bool {
        self.inner == other.inner
    }

    fn __repr__(&self) -> String {
        format!("Rules({})", serde_json::to_string(&self.inner).unwrap_or_default())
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
    /// `"calibrated"`, `"astronomical"` or `"authority"`.
    #[getter]
    fn source(&self) -> &'static str {
        match &self.inner.source {
            CalculationSource::Calibrated { .. } => "calibrated",
            CalculationSource::Authority { .. } => "authority",
            _ => "astronomical",
        }
    }
    /// The authority that computed this day (e.g. `"dum-rt"`), or `None`.
    #[getter]
    fn authority(&self) -> Option<&str> {
        match &self.inner.source {
            CalculationSource::Authority { id } => Some(id),
            _ => None,
        }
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
    /// The rules this place was prepared with.
    #[getter]
    fn rules(&self) -> PyRules {
        PyRules { inner: self.inner.rules().clone() }
    }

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

fn parse_authority_policy(v: Option<&str>) -> PyResult<AuthorityPolicy> {
    AuthorityPolicy::parse(v.unwrap_or("off")).map_err(py_err)
}

/// Ids of the registered official authorities (e.g. `"diyanet"`, `"dum-rt"`, `"takvim-izbih"`).
#[pyfunction]
fn authority_ids() -> Vec<&'static str> {
    authority::ids()
}

/// The official authority `authorities="auto"` would use at a place, or `None`.
#[pyfunction]
#[pyo3(signature = (country_code, latitude, longitude))]
fn default_authority(country_code: &str, latitude: f64, longitude: f64) -> Option<&'static str> {
    authority::default_for_location(country_code, latitude, longitude)
}

#[pyclass(name = "PrayerEngine")]
struct PyPrayerEngine {
    inner: PrayerEngine,
}

#[pymethods]
impl PyPrayerEngine {
    #[new]
    #[pyo3(signature = (rules=None))]
    fn new(rules: Option<PyRules>) -> Self {
        Self { inner: PrayerEngine::new(rules.map(|r| r.inner).unwrap_or_default()) }
    }

    /// The engine's current default rules.
    #[getter]
    fn rules(&self) -> PyRules {
        PyRules { inner: (*self.inner.rules()).clone() }
    }

    /// Replaces the default rules (safe while other threads compute). Places prepared before keep theirs.
    fn set_rules(&self, rules: PyRules) {
        self.inner.set_rules(rules.inner);
    }

    /// Whether `prepared` was prepared with rules equal to the current default rules.
    fn is_current(&self, prepared: &PyPreparedLocation) -> bool {
        self.inner.is_current(&prepared.inner)
    }

    /// Like `prepare`, with `rules` for this place instead of the defaults.
    fn prepare_with(&self, location: &PyLocation, rules: &PyRules) -> PyResult<PyPreparedLocation> {
        let prepared = self.inner.prepare_with(&location.inner, &rules.inner).map_err(py_err)?;
        Ok(PyPreparedLocation { inner: prepared })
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

    /// Like `batch_day`, each item a `Location` (default rules) or `(Location, Rules | None)`.
    fn batch_day_with(&self, py: Python<'_>, items: &Bound<'_, pyo3::types::PyList>, year: i32, month: u32, day: u32) -> PyResult<Vec<PyPrayerDay>> {
        let d = make_date(year, month, day)?;
        let owned = places(items)?;
        let results = py.allow_threads(|| self.inner.batch_day_with(&refs(&owned), d));
        results.into_iter().map(|r| r.result.map(Into::into).map_err(py_err)).collect()
    }

    /// Like `batch_month`, each item a `Location` or `(Location, Rules | None)`.
    fn batch_month_with(&self, py: Python<'_>, items: &Bound<'_, pyo3::types::PyList>, year: i32, month: u32) -> PyResult<Vec<Vec<PyPrayerDay>>> {
        let owned = places(items)?;
        let results = py.allow_threads(|| self.inner.batch_month_with(&refs(&owned), year, month));
        results.into_iter().map(|r| r.result.map(|d| d.into_iter().map(Into::into).collect()).map_err(py_err)).collect()
    }

    /// Like `batch_year`, each item a `Location` or `(Location, Rules | None)`.
    fn batch_year_with(&self, py: Python<'_>, items: &Bound<'_, pyo3::types::PyList>, year: i32) -> PyResult<Vec<Vec<PyPrayerDay>>> {
        let owned = places(items)?;
        let results = py.allow_threads(|| self.inner.batch_year_with(&refs(&owned), year));
        results.into_iter().map(|r| r.result.map(|d| d.into_iter().map(Into::into).collect()).map_err(py_err)).collect()
    }

    /// Like `batch_range`, each item a `Location` or `(Location, Rules | None)`.
    fn batch_range_with(&self, py: Python<'_>, items: &Bound<'_, pyo3::types::PyList>, start: &str, end: &str) -> PyResult<Vec<Vec<PyPrayerDay>>> {
        let (s, e) = (parse_date(start)?, parse_date(end)?);
        let owned = places(items)?;
        let results = py.allow_threads(|| self.inner.batch_range_with(&refs(&owned), s, e));
        results.into_iter().map(|r| r.result.map(|d| d.into_iter().map(Into::into).collect()).map_err(py_err)).collect()
    }
}

/// A batch item: a `Location`, or a `(Location, Rules | None)` pair.
fn places(items: &Bound<'_, pyo3::types::PyList>) -> PyResult<Vec<(Location, Option<Rules>)>> {
    items
        .iter()
        .map(|it| {
            if let Ok(l) = it.extract::<PyRef<'_, PyLocation>>() {
                return Ok((l.inner.clone(), None));
            }
            let (l, r): (PyRef<'_, PyLocation>, Option<PyRules>) = it.extract().map_err(|_| {
                PyValueError::new_err("batch items must be Location or (Location, Rules | None)")
            })?;
            Ok((l.inner.clone(), r.map(|r| r.inner)))
        })
        .collect()
}

fn refs(v: &[(Location, Option<Rules>)]) -> Vec<(&Location, Option<&Rules>)> {
    v.iter().map(|(l, r)| (l, r.as_ref())).collect()
}


// ---------------------------------------------------------------------------
// Legacy JSON functions (kept 100% compatible + batch_month / batch_year / batch_range)
// ---------------------------------------------------------------------------

#[pyfunction]
#[pyo3(signature = (location_json, date, rules_json=None))]
fn calculate_day(location_json: &str, date: &str, rules_json: Option<&str>) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_rules(rules_json)?;
    let day = PrayerEngine::new(cfg).day_str(&loc, date).map_err(py_err)?;
    serde_json::to_string(&day).map_err(py_err)
}

#[pyfunction]
#[pyo3(signature = (location_json, year, month, rules_json=None))]
fn calculate_month(
    py: Python<'_>,
    location_json: &str,
    year: i32,
    month: u32,
    rules_json: Option<&str>,
) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_rules(rules_json)?;
    py.allow_threads(|| {
        let days = PrayerEngine::new(cfg).month(&loc, year, month).map_err(py_err)?;
        serde_json::to_string(&days).map_err(py_err)
    })
}

#[pyfunction]
#[pyo3(signature = (location_json, year, rules_json=None))]
fn calculate_year(
    py: Python<'_>,
    location_json: &str,
    year: i32,
    rules_json: Option<&str>,
) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_rules(rules_json)?;
    py.allow_threads(|| {
        let days = PrayerEngine::new(cfg).year(&loc, year).map_err(py_err)?;
        serde_json::to_string(&days).map_err(py_err)
    })
}

#[pyfunction]
#[pyo3(signature = (location_json, start, end, rules_json=None))]
fn calculate_range(
    py: Python<'_>,
    location_json: &str,
    start: &str,
    end: &str,
    rules_json: Option<&str>,
) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_rules(rules_json)?;
    let s = parse_date(start)?;
    let e = parse_date(end)?;
    py.allow_threads(|| {
        let days = PrayerEngine::new(cfg).range(&loc, s, e).map_err(py_err)?;
        serde_json::to_string(&days).map_err(py_err)
    })
}

#[pyfunction]
#[pyo3(signature = (locations_json, date, rules_json=None))]
fn batch_day(
    py: Python<'_>,
    locations_json: &str,
    date: &str,
    rules_json: Option<&str>,
) -> PyResult<String> {
    let locs: Vec<Location> = serde_json::from_str(locations_json).map_err(py_err)?;
    let cfg = parse_rules(rules_json)?;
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
#[pyo3(signature = (locations_json, year, month, rules_json=None))]
fn batch_month(
    py: Python<'_>,
    locations_json: &str,
    year: i32,
    month: u32,
    rules_json: Option<&str>,
) -> PyResult<String> {
    let locs: Vec<Location> = serde_json::from_str(locations_json).map_err(py_err)?;
    let cfg = parse_rules(rules_json)?;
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
#[pyo3(signature = (locations_json, year, rules_json=None))]
fn batch_year(
    py: Python<'_>,
    locations_json: &str,
    year: i32,
    rules_json: Option<&str>,
) -> PyResult<String> {
    let locs: Vec<Location> = serde_json::from_str(locations_json).map_err(py_err)?;
    let cfg = parse_rules(rules_json)?;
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
#[pyo3(signature = (locations_json, start, end, rules_json=None))]
fn batch_range(
    py: Python<'_>,
    locations_json: &str,
    start: &str,
    end: &str,
    rules_json: Option<&str>,
) -> PyResult<String> {
    let locs: Vec<Location> = serde_json::from_str(locations_json).map_err(py_err)?;
    let cfg = parse_rules(rules_json)?;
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
#[pyo3(signature = (location_json, date, rules_json=None))]
fn sunnah_times(location_json: &str, date: &str, rules_json: Option<&str>) -> PyResult<String> {
    let loc = parse_location(location_json)?;
    let cfg = parse_rules(rules_json)?;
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
    m.add_class::<PyRules>()?;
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
    m.add_function(wrap_pyfunction!(authority_ids, m)?)?;
    m.add_function(wrap_pyfunction!(default_authority, m)?)?;
    m.add_function(wrap_pyfunction!(is_calibrated_country, m)?)?;
    m.add_function(wrap_pyfunction!(engine_version, m)?)?;
    m.add_function(wrap_pyfunction!(rules_version, m)?)?;
    Ok(())
}
