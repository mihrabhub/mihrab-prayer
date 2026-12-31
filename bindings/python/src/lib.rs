// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Python (PyO3 / maturin) bindings for `mihrab-prayer`.
//!
//! Build & install locally with: `maturin develop --release`
//! Publish to PyPI with:        `maturin publish`

use ::mihrab_prayer::{
    authority, calibrated_countries as core_countries, is_calibrated_country as core_is_calibrated,
    qibla as core_qibla, solar_position as core_solar, utc_offset_seconds, Applied, CalculationSource, Comparison,
    Location, Night, PrayerDay, PrayerEngine, PrayerInstant, PreparedLocation, QiblaInfo, RegionRule, Rules,
    SolarPosition,
};
use chrono::NaiveDate;
use pyo3::basic::CompareOp;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyDict, PyList, PyString, PyTuple};
use serde_json::{Map, Value};

fn py_err(e: impl ToString) -> PyErr {
    PyValueError::new_err(e.to_string())
}

fn parse_date(s: &str) -> PyResult<NaiveDate> {
    let bad = || PyValueError::new_err(format!("Invalid date: {s:?}: write dates as YYYY-MM-DD, like \"2026-03-01\""));
    if s.len() != 10 {
        return Err(bad());
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| bad())
}

fn make_date(year: i32, month: u32, day: u32) -> PyResult<NaiveDate> {
    NaiveDate::from_ymd_opt(year, month, day)
        .ok_or_else(|| PyValueError::new_err(format!("Invalid date: {year:04}-{month:02}-{day:02}")))
}

/// A Python value as JSON.
fn to_json(v: &Bound<'_, PyAny>) -> PyResult<Value> {
    if v.is_none() {
        return Ok(Value::Null);
    }
    if let Ok(b) = v.downcast::<PyBool>() {
        return Ok(Value::Bool(b.is_true()));
    }
    if let Ok(s) = v.downcast::<PyString>() {
        return Ok(Value::String(s.extract()?));
    }
    if let Ok(d) = v.downcast::<PyDict>() {
        return Ok(Value::Object(dict_json(d)?));
    }
    if v.is_instance_of::<PyList>() || v.is_instance_of::<PyTuple>() {
        return Ok(Value::Array(v.iter()?.map(|x| to_json(&x?)).collect::<PyResult<_>>()?));
    }
    if let Ok(i) = v.extract::<i64>() {
        return Ok(i.into());
    }
    let n: f64 = v.extract().map_err(|_| PyValueError::new_err(format!("cannot use {v} here")))?;
    serde_json::Number::from_f64(n)
        .map(Value::Number)
        .ok_or_else(|| PyValueError::new_err(format!("{n} is not a usable number")))
}

fn dict_json(d: &Bound<'_, PyDict>) -> PyResult<Map<String, Value>> {
    d.iter()
        .map(|(k, v)| {
            let k: String = k.extract().map_err(|_| PyValueError::new_err(format!("keys must be text, got {k}")))?;
            let v = to_json(&v).map_err(|e| PyValueError::new_err(format!("{k}: {}", e.value_bound(d.py()))))?;
            Ok((k, v))
        })
        .collect()
}

/// JSON as a Python value.
fn to_py(py: Python<'_>, v: &Value) -> PyObject {
    match v {
        Value::Null => py.None(),
        Value::Bool(b) => b.into_py(py),
        Value::Number(n) => match n.as_i64() {
            Some(i) => i.into_py(py),
            None => n.as_f64().into_py(py),
        },
        Value::String(s) => s.into_py(py),
        Value::Array(a) => PyList::new_bound(py, a.iter().map(|x| to_py(py, x))).into_py(py),
        Value::Object(o) => {
            let d = PyDict::new_bound(py);
            for (k, v) in o {
                d.set_item(k, to_py(py, v)).expect("text keys");
            }
            d.into_py(py)
        }
    }
}

fn field(py: Python<'_>, v: &Value, name: &str) -> PyObject {
    to_py(py, &v[name])
}

fn text(v: &Value) -> PyResult<String> {
    serde_json::to_string(v).map_err(py_err)
}

/// Unix milliseconds from a `datetime` with a time zone, or from a number that is already that.
fn moment(v: &Bound<'_, PyAny>) -> PyResult<i64> {
    let py = v.py();
    if !v.is_instance(&py.import_bound("datetime")?.getattr("datetime")?)? {
        return v.extract::<f64>().ok().filter(|n| n.is_finite()).map(|n| n.floor() as i64).ok_or_else(|| {
            PyValueError::new_err("give a datetime with a time zone, or Unix time in milliseconds")
        });
    }
    if v.call_method0("utcoffset")?.is_none() {
        return Err(PyValueError::new_err(
            "the datetime has no time zone: use datetime.now(timezone.utc), or a datetime with tzinfo",
        ));
    }
    Ok((v.call_method0("timestamp")?.extract::<f64>()? * 1000.0).round() as i64)
}

/// A place to compute prayer times for.
///
/// Args:
///     latitude: degrees, north positive (-90 to 90).
///     longitude: degrees, east positive (-180 to 180).
///     time_zone: IANA name, e.g. `"Africa/Casablanca"`.
///     country_code: two-letter ISO code, e.g. `"MA"`. The official rules need it: without it only a method that
///         covers every place (`"mwl"`) can be used.
///     city_name: city name; a few official rules use it to recognise a city.
///     ascii_name: the city name in Latin letters, used the same way.
///     city_id: an identifier of your choice; not needed.
///     elevation_m: height above sea level in metres; makes sunrise earlier and maghrib later.
///
/// Raises:
///     ValueError: a coordinate is out of range, or the country code does not exist.
///
/// Example:
///     >>> rabat = Location(34.0209, -6.8416, "Africa/Casablanca", country_code="MA")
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
    ) -> PyResult<Self> {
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
        loc.validate().map_err(py_err)?;
        Ok(Self { inner: loc })
    }

    /// Degrees, north positive.
    #[getter]
    fn latitude(&self) -> f64 {
        self.inner.latitude
    }
    /// Degrees, east positive.
    #[getter]
    fn longitude(&self) -> f64 {
        self.inner.longitude
    }
    /// IANA time zone name.
    #[getter]
    fn time_zone(&self) -> &str {
        &self.inner.time_zone
    }
    /// Two-letter ISO country code, or `None`.
    #[getter]
    fn country_code(&self) -> Option<&str> {
        self.inner.country_code.as_deref()
    }
    /// City name, or `None`.
    #[getter]
    fn city_name(&self) -> Option<&str> {
        self.inner.city_name.as_deref()
    }
    /// Height above sea level in metres.
    #[getter]
    fn elevation_m(&self) -> f64 {
        self.inner.elevation_m
    }

    /// Direction of the Kaaba from here and the distance to it.
    fn qibla(&self) -> PyResult<PyQibla> {
        qibla(self.inner.latitude, self.inner.longitude)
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

/// How prayer times are computed: which methods to use, and your own settings. Everything is optional.
///
/// What you set is applied everywhere, on official rules too; what you leave out comes from the method that
/// computes the place. Every setting can be read back under its own name (`rules.fajr_angle`); `None` means you
/// did not set it. Rules never change: `change()` returns new ones.
///
/// Args:
///     use: a method's name, or a list in order: the first one that covers the place computes it. Names:
///         `"calibrated"` (the official rule in the calibrated countries), `"local_authority"` (the model of the
///         place's official body, where there is one), an authority (`"diyanet"`, `"dum-rt"`, `"takvim-izbih"`),
///         or a method that covers every place (`"mwl"`, `"isna"`, `"egypt"`...; `methods()` lists them with
///         their angles). Default: `["calibrated", "mwl"]`.
///     countries: what differs in some countries: a dict, or a list of dicts, each with `"code"` (two letters or a
///         list of them) and any of `use` and the settings below. What a country leaves out comes from the
///         general settings.
///     fajr_angle: degrees of the sun below the horizon at fajr (8 to 24).
///     isha_angle: degrees of the sun below the horizon at isha (8 to 24), all year.
///     isha_interval: isha this many minutes after maghrib, all year, instead of an angle. Not together with
///         `isha_angle`.
///     ramadan_isha_interval: the same in Ramadan only; the rest of the year keeps its angle or interval.
///     maghrib_angle: degrees of the sun below the horizon at maghrib, instead of sunset.
///     asr: `"shafii"`, `"maliki"`, `"hanbali"` (all three: a shadow of one length), `"hanafi"` (two), or a shadow
///         length (0.5 to 3).
///     high_latitude: what to do when the sun does not reach the fajr or isha angle: `"angle_based"`,
///         `"one_seventh"`, `"middle_of_the_night"`, `"nearest_latitude"`, or `"none"` (no time).
///     rounding: `"nearest"`, `"ceil"`, `"floor"` or `"none"` (keep the seconds), for all prayers or by prayer:
///         `{"fajr": "ceil"}`.
///     offsets: your minutes, always added to the result: a number for all six times, or by prayer:
///         `{"fajr": 2, "isha": -1}`.
///     method_offsets: `False` leaves out the minutes the method itself adds (precaution, temkin). They are used
///         by default; `resolve(...).method_offsets` shows them.
///     elevation: whether `Location.elevation_m` counts for sunrise and maghrib.
///     elevation_on_twilight: whether it also counts for fajr and isha.
///     elevation_coeff: horizon dip in degrees per square root of a metre.
///     sunrise_dip: degrees of the sun's centre below the horizon at sunrise.
///     sunset_dip: the same at sunset.
///     shafaq: twilight of the `"moonsighting"` method's isha: `"general"`, `"ahmer"` (red) or `"abyad"` (white).
///     midnight_rule: where the night ends, for its middle and last third: `"maghrib_to_fajr"` (default) or
///         `"maghrib_to_sunrise"`.
///
/// Raises:
///     ValueError: an unknown name (the message lists the accepted ones) or a value that means nothing.
///
/// Example:
///     >>> rules = Rules(
///     ...     use=["calibrated", "local_authority", "mwl"],
///     ...     asr="hanafi",
///     ...     offsets={"fajr": 2},
///     ...     countries=[{"code": "FR", "use": "france"}, {"code": ["US", "CA"], "use": "isna"}],
///     ... )
///     >>> engine = PrayerEngine(rules)
#[pyclass(name = "Rules")]
#[derive(Clone)]
struct PyRules {
    inner: Rules,
}

#[pymethods]
impl PyRules {
    #[new]
    #[pyo3(signature = (r#use=None, *, countries=None, fajr_angle=None, isha_angle=None, isha_interval=None, ramadan_isha_interval=None, maghrib_angle=None, asr=None, high_latitude=None, rounding=None, offsets=None, method_offsets=None, elevation=None, elevation_on_twilight=None, elevation_coeff=None, sunrise_dip=None, sunset_dip=None, shafaq=None, midnight_rule=None),
        text_signature = "(use=None, *, countries=None, fajr_angle=None, isha_angle=None, isha_interval=None, ramadan_isha_interval=None, maghrib_angle=None, asr=None, high_latitude=None, rounding=None, offsets=None, method_offsets=None, elevation=None, elevation_on_twilight=None, elevation_coeff=None, sunrise_dip=None, sunset_dip=None, shafaq=None, midnight_rule=None)")]
    #[allow(clippy::too_many_arguments)]
    fn new(
        r#use: Option<Bound<'_, PyAny>>,
        countries: Option<Bound<'_, PyAny>>,
        fajr_angle: Option<Bound<'_, PyAny>>,
        isha_angle: Option<Bound<'_, PyAny>>,
        isha_interval: Option<Bound<'_, PyAny>>,
        ramadan_isha_interval: Option<Bound<'_, PyAny>>,
        maghrib_angle: Option<Bound<'_, PyAny>>,
        asr: Option<Bound<'_, PyAny>>,
        high_latitude: Option<Bound<'_, PyAny>>,
        rounding: Option<Bound<'_, PyAny>>,
        offsets: Option<Bound<'_, PyAny>>,
        method_offsets: Option<Bound<'_, PyAny>>,
        elevation: Option<Bound<'_, PyAny>>,
        elevation_on_twilight: Option<Bound<'_, PyAny>>,
        elevation_coeff: Option<Bound<'_, PyAny>>,
        sunrise_dip: Option<Bound<'_, PyAny>>,
        sunset_dip: Option<Bound<'_, PyAny>>,
        shafaq: Option<Bound<'_, PyAny>>,
        midnight_rule: Option<Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let given = [
            ("use", r#use),
            ("countries", countries),
            ("fajr_angle", fajr_angle),
            ("isha_angle", isha_angle),
            ("isha_interval", isha_interval),
            ("ramadan_isha_interval", ramadan_isha_interval),
            ("maghrib_angle", maghrib_angle),
            ("asr", asr),
            ("high_latitude", high_latitude),
            ("rounding", rounding),
            ("offsets", offsets),
            ("method_offsets", method_offsets),
            ("elevation", elevation),
            ("elevation_on_twilight", elevation_on_twilight),
            ("elevation_coeff", elevation_coeff),
            ("sunrise_dip", sunrise_dip),
            ("sunset_dip", sunset_dip),
            ("shafaq", shafaq),
            ("midnight_rule", midnight_rule),
        ];
        let mut o = Map::new();
        for (k, v) in given {
            if let Some(v) = v {
                let v = to_json(&v).map_err(|e| PyValueError::new_err(format!("{k}: {}", e.value_bound(v.py()))))?;
                o.insert(k.to_owned(), v);
            }
        }
        Ok(Self { inner: Rules::from_json(&Value::Object(o)).map_err(py_err)? })
    }

    /// These rules with some settings changed, by the names `Rules(...)` takes. A setting given here replaces the
    /// earlier one whole; `None` unsets it. The others stay.
    ///
    /// Example:
    ///     >>> later = rules.change(fajr_angle=17, offsets=None)
    #[pyo3(signature = (**settings))]
    fn change(&self, settings: Option<&Bound<'_, PyDict>>) -> PyResult<Self> {
        let o = settings.map(dict_json).transpose()?.unwrap_or_default();
        Ok(Self { inner: self.inner.change_json(&Value::Object(o)).map_err(py_err)? })
    }

    /// The rule in effect at a place, or in a country, with your settings applied. No time is computed.
    ///
    /// Args:
    ///     where: a `Location`, or a two-letter country code. For a country, `exceptions` lists every region whose
    ///         rule differs; for a place, its exception is applied and is the only one listed.
    ///
    /// Raises:
    ///     ValueError: no method in `use` covers it, or the country code does not exist.
    #[pyo3(signature = (r#where))]
    fn resolve(&self, r#where: &Bound<'_, PyAny>) -> PyResult<PyApplied> {
        if let Ok(l) = r#where.extract::<PyRef<'_, PyLocation>>() {
            return self.inner.resolve(&l.inner).map(Into::into).map_err(py_err);
        }
        let code: String =
            r#where.extract().map_err(|_| PyValueError::new_err("give a Location, or a country code like \"MA\""))?;
        self.inner.resolve_country(&code).map(Into::into).map_err(py_err)
    }

    /// The methods to use, in order.
    #[getter]
    fn r#use(&self) -> Vec<&'static str> {
        self.inner.methods.iter().map(|m| m.as_str()).collect()
    }
    /// What differs by country, as a list of dicts.
    #[getter]
    fn countries(&self, py: Python<'_>) -> PyObject {
        match &self.inner.to_json()["countries"] {
            Value::Null => PyList::empty_bound(py).into_py(py),
            v => to_py(py, v),
        }
    }
    /// Degrees of the sun below the horizon at fajr, or `None` when not set.
    #[getter]
    fn fajr_angle(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "fajr_angle")
    }
    /// Degrees of the sun below the horizon at isha, or `None`.
    #[getter]
    fn isha_angle(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "isha_angle")
    }
    /// Isha this many minutes after maghrib, or `None`.
    #[getter]
    fn isha_interval(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "isha_interval")
    }
    /// The same in Ramadan only, or `None`.
    #[getter]
    fn ramadan_isha_interval(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "ramadan_isha_interval")
    }
    /// Degrees of the sun below the horizon at maghrib, or `None` (sunset).
    #[getter]
    fn maghrib_angle(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "maghrib_angle")
    }
    /// `"shafii"`, `"hanafi"`, a shadow length, or `None`.
    #[getter]
    fn asr(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "asr")
    }
    /// What is done when the sun does not reach the angle, or `None`.
    #[getter]
    fn high_latitude(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "high_latitude")
    }
    /// Rounding by prayer, for the prayers set, or `None`.
    #[getter]
    fn rounding(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "rounding")
    }
    /// Your minutes by prayer, for the prayers set, or `None`.
    #[getter]
    fn offsets(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "offsets")
    }
    /// `False` when the method's own minutes are left out, or `None`.
    #[getter]
    fn method_offsets(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "method_offsets")
    }
    /// Whether elevation counts, or `None`.
    #[getter]
    fn elevation(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "elevation")
    }
    /// Whether elevation counts for fajr and isha, or `None`.
    #[getter]
    fn elevation_on_twilight(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "elevation_on_twilight")
    }
    /// Horizon dip in degrees per square root of a metre, or `None`.
    #[getter]
    fn elevation_coeff(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "elevation_coeff")
    }
    /// Degrees of the sun's centre below the horizon at sunrise, or `None`.
    #[getter]
    fn sunrise_dip(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "sunrise_dip")
    }
    /// The same at sunset, or `None`.
    #[getter]
    fn sunset_dip(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "sunset_dip")
    }
    /// Twilight of the `"moonsighting"` method's isha, or `None`.
    #[getter]
    fn shafaq(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "shafaq")
    }
    /// Where the night ends, or `None`.
    #[getter]
    fn midnight_rule(&self, py: Python<'_>) -> PyObject {
        field(py, &self.inner.settings.to_json(), "midnight_rule")
    }

    /// What is set, as a dict; `Rules(**d)` makes the same rules.
    fn to_dict(&self, py: Python<'_>) -> PyObject {
        to_py(py, &self.inner.to_json())
    }
    /// The same as JSON text, to store it; `Rules.from_json` reads it back.
    fn to_json(&self) -> PyResult<String> {
        text(&self.inner.to_json())
    }
    /// Rules from the JSON text `to_json()` wrote.
    #[staticmethod]
    fn from_json(text: &str) -> PyResult<Self> {
        let v: Value = serde_json::from_str(text).map_err(|e| PyValueError::new_err(format!("not JSON: {e}")))?;
        if !v.is_object() {
            return Err(PyValueError::new_err("rules must be a JSON object"));
        }
        Ok(Self { inner: Rules::from_json(&v).map_err(py_err)? })
    }

    fn __eq__(&self, other: &Self) -> bool {
        self.inner == other.inner
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let Value::Object(o) = self.inner.to_json() else { unreachable!() };
        let items: Vec<String> = o
            .iter()
            .map(|(k, v)| Ok(format!("{k}={}", to_py(py, v).bind(py).repr()?)))
            .collect::<PyResult<_>>()?;
        Ok(format!("Rules({})", items.join(", ")))
    }
}

/// The rule in effect at a place or in a country: the method that covers it, with your settings applied. Made by
/// `Rules.resolve` and `PreparedLocation.applied`.
///
/// It describes the rule and is not a full recipe: official rules also have details no parameter shows, such as
/// the reference points of Malaysia's zones.
#[pyclass(name = "Applied")]
struct PyApplied {
    inner: Applied,
    json: Value,
}

impl From<Applied> for PyApplied {
    fn from(inner: Applied) -> Self {
        Self { json: inner.to_json(), inner }
    }
}

#[pymethods]
impl PyApplied {
    /// What computes the place: `"calibrated"`, an authority (`"diyanet"`) or a method (`"mwl"`).
    #[getter]
    fn method(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "method")
    }
    /// Two-letter country code, or `None`.
    #[getter]
    fn country(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "country")
    }
    /// Degrees of the sun below the horizon at fajr.
    #[getter]
    fn fajr_angle(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "fajr_angle")
    }
    /// The same at isha; `None` when isha is an interval.
    #[getter]
    fn isha_angle(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "isha_angle")
    }
    /// Minutes from maghrib to isha, or `None`.
    #[getter]
    fn isha_interval(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "isha_interval")
    }
    /// The same in Ramadan when it differs, or `None`.
    #[getter]
    fn ramadan_isha_interval(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "ramadan_isha_interval")
    }
    /// Degrees of the sun below the horizon at maghrib; `None`: sunset.
    #[getter]
    fn maghrib_angle(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "maghrib_angle")
    }
    /// `"shafii"` (a shadow of one length), `"hanafi"` (two), or a shadow length.
    #[getter]
    fn asr(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "asr")
    }
    /// What is done when the sun does not reach the angle.
    #[getter]
    fn high_latitude(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "high_latitude")
    }
    /// Rounding of each prayer.
    #[getter]
    fn rounding(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "rounding")
    }
    /// Your minutes for each prayer.
    #[getter]
    fn offsets(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "offsets")
    }
    /// The method's own minutes for each prayer.
    #[getter]
    fn method_offsets(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "method_offsets")
    }
    /// Minutes the method adds in Ramadan to maghrib, and to an isha counted from it.
    #[getter]
    fn ramadan_method_offset(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "ramadan_method_offset")
    }
    /// Whether the place's elevation counts.
    #[getter]
    fn elevation(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "elevation")
    }
    /// Degrees of the sun's centre below the horizon at sunrise, before elevation.
    #[getter]
    fn sunrise_dip(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "sunrise_dip")
    }
    /// The same at sunset.
    #[getter]
    fn sunset_dip(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "sunset_dip")
    }
    /// Twilight of the `"moonsighting"` method's isha; `None` for other methods.
    #[getter]
    fn shafaq(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "shafaq")
    }
    /// Where the night ends.
    #[getter]
    fn midnight_rule(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "midnight_rule")
    }
    /// Times that are the same all year, by prayer.
    #[getter]
    fn fixed(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "fixed")
    }
    /// The names of the settings you set yourself.
    #[getter]
    fn custom(&self, py: Python<'_>) -> PyObject {
        field(py, &self.json, "custom")
    }
    /// For a country: every region whose rule differs. For a place: the one applied there, if any.
    #[getter]
    fn exceptions(&self) -> Vec<PyRegionRule> {
        self.inner.exceptions.iter().cloned().map(|inner| PyRegionRule { inner }).collect()
    }

    /// Everything, as a dict.
    fn to_dict(&self, py: Python<'_>) -> PyObject {
        to_py(py, &self.json)
    }
    /// Everything, as JSON text.
    fn to_json(&self) -> PyResult<String> {
        text(&self.json)
    }

    fn __eq__(&self, other: &Self) -> bool {
        self.inner == other.inner
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let mut lines = vec!["Applied:".to_owned()];
        for (k, v) in self.json.as_object().into_iter().flatten() {
            if k != "exceptions" {
                lines.push(format!("  {k}: {}", to_py(py, v).bind(py).str()?));
            }
        }
        lines.push(format!("  exceptions: {}", self.inner.exceptions.len()));
        for e in &self.inner.exceptions {
            lines.push(format!("    {}: {}", e.name, to_py(py, &Value::Object(e.changes.clone())).bind(py).str()?));
        }
        Ok(lines.join("\n"))
    }
}

/// A region whose rule differs from its country's.
#[pyclass(name = "RegionRule")]
#[derive(Clone)]
struct PyRegionRule {
    inner: RegionRule,
}

#[pymethods]
impl PyRegionRule {
    /// The region's or city's name in English.
    #[getter]
    fn name(&self) -> &str {
        &self.inner.name
    }
    /// Its official name in Arabic, or `None`.
    #[getter]
    fn name_ar(&self) -> Option<&str> {
        self.inner.name_ar.as_deref()
    }
    /// The method used there when it is another one, or `None`.
    #[getter]
    fn method(&self) -> Option<&str> {
        self.inner.method.as_deref()
    }
    /// What differs there, with its value there, by the names of `Applied`. Official rules may also give
    /// `reference` (the point the authority computes from), `solar_year` (the year whose sun it uses; `None`: the
    /// day's own), `elevation_m` and `seasonal_minutes`.
    #[getter]
    fn changes(&self, py: Python<'_>) -> PyObject {
        to_py(py, &Value::Object(self.inner.changes.clone()))
    }

    fn __repr__(&self, py: Python<'_>) -> PyResult<String> {
        let name = PyString::new_bound(py, &self.inner.name);
        Ok(format!("RegionRule({}, {})", name.repr()?, self.changes(py).bind(py).repr()?))
    }
}

/// One prayer's time. `str(day.fajr)` is `day.fajr.time24`. `a - b` is a `timedelta`; `a < b` and `a == b` compare the
/// moments. Without a time (`"--:--"`), `-` and `<` raise `ValueError`.
#[pyclass(name = "PrayerInstant")]
#[derive(Clone)]
struct PyPrayerInstant {
    inner: PrayerInstant,
    time_zone: String,
}

fn instant(t: &PrayerInstant, time_zone: &str) -> PyPrayerInstant {
    PyPrayerInstant { inner: t.clone(), time_zone: time_zone.to_owned() }
}

impl PyPrayerInstant {
    fn ms(&self) -> PyResult<i64> {
        self.inner.timestamp_ms.ok_or_else(|| PyValueError::new_err("PrayerInstant has no time (\"--:--\")"))
    }
}

#[pymethods]
impl PyPrayerInstant {
    /// Local time `"HH:MM"`, or `"--:--"` when there is none (polar day or night).
    #[getter]
    fn time24(&self) -> &str {
        &self.inner.time24
    }
    /// Local time `"HH:MM:SS"`, or `"--:--:--"` when there is none.
    #[getter]
    fn time_hms(&self) -> &str {
        &self.inner.time_hms
    }
    /// Minutes after the local midnight that begins `day.date` (1440 or more: after the next midnight), or `None`.
    #[getter]
    fn minutes(&self) -> Option<f64> {
        self.inner.minutes
    }
    /// Unix time in milliseconds (UTC), or `None`.
    #[getter]
    fn timestamp_ms(&self) -> Option<i64> {
        self.inner.timestamp_ms
    }
    /// A `datetime` in the place's local time, with its offset from UTC; `None` when there is no time.
    #[getter]
    fn datetime(&self, py: Python<'_>) -> PyResult<Option<PyObject>> {
        let Some(ms) = self.inner.timestamp_ms else { return Ok(None) };
        let m = py.import_bound("datetime")?;
        let (delta, zone) = (m.getattr("timedelta")?, m.getattr("timezone")?);
        let offset = utc_offset_seconds(&self.time_zone, ms).map_err(py_err)?;
        let local = zone.call1((delta.call1((0, offset))?,))?;
        let epoch = m.getattr("datetime")?.call1((1970, 1, 1, 0, 0, 0, 0, zone.getattr("utc")?))?;
        let at = epoch.call_method1("__add__", (delta.call1((0, 0, 0, ms))?,))?;
        Ok(Some(at.call_method1("astimezone", (local,))?.into_py(py)))
    }

    fn __repr__(&self) -> String {
        format!("PrayerInstant('{}')", self.inner.time24)
    }

    /// The time from `other` to this one.
    fn __sub__<'py>(&self, other: &Bound<'py, PyAny>) -> PyResult<PyObject> {
        let py = other.py();
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else { return Ok(py.NotImplemented()) };
        let ms = self.ms()? - other.ms()?;
        Ok(py.import_bound("datetime")?.getattr("timedelta")?.call1((0, 0, 0, ms))?.unbind())
    }

    fn __richcmp__(&self, other: &Bound<'_, PyAny>, op: CompareOp) -> PyResult<PyObject> {
        let py = other.py();
        let Ok(other) = other.extract::<PyRef<'_, Self>>() else { return Ok(py.NotImplemented()) };
        let same = self.inner.timestamp_ms == other.inner.timestamp_ms;
        Ok(match op {
            CompareOp::Eq => same,
            CompareOp::Ne => !same,
            _ => op.matches(self.ms()?.cmp(&other.ms()?)),
        }
        .into_py(py))
    }

    fn __hash__(&self) -> u64 {
        self.inner.timestamp_ms.map_or(0, |ms| ms as u64)
    }

    fn __str__(&self) -> &str {
        &self.inner.time24
    }
}

/// The prayer times of one day at one place.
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

type Six<T> = (T, T, T, T, T, T);

impl PyPrayerDay {
    fn at(&self, t: &PrayerInstant) -> PyPrayerInstant {
        instant(t, &self.inner.time_zone)
    }
    fn six<T>(&self, f: impl Fn(&PrayerInstant) -> T) -> Six<T> {
        let [a, b, c, d, e, g] = self.inner.times().map(f);
        (a, b, c, d, e, g)
    }
}

#[pymethods]
impl PyPrayerDay {
    /// `"YYYY-MM-DD"`.
    #[getter]
    fn date(&self) -> &str {
        &self.inner.date
    }
    /// IANA time zone name of the times.
    #[getter]
    fn time_zone(&self) -> &str {
        &self.inner.time_zone
    }
    /// Whether the day is in Ramadan.
    #[getter]
    fn is_ramadan(&self) -> bool {
        self.inner.is_ramadan
    }
    /// Fajr.
    #[getter]
    fn fajr(&self) -> PyPrayerInstant {
        self.at(&self.inner.fajr)
    }
    /// Sunrise (the end of fajr's time).
    #[getter]
    fn sunrise(&self) -> PyPrayerInstant {
        self.at(&self.inner.sunrise)
    }
    /// Dhuhr.
    #[getter]
    fn dhuhr(&self) -> PyPrayerInstant {
        self.at(&self.inner.dhuhr)
    }
    /// Asr.
    #[getter]
    fn asr(&self) -> PyPrayerInstant {
        self.at(&self.inner.asr)
    }
    /// Maghrib.
    #[getter]
    fn maghrib(&self) -> PyPrayerInstant {
        self.at(&self.inner.maghrib)
    }
    /// Isha.
    #[getter]
    fn isha(&self) -> PyPrayerInstant {
        self.at(&self.inner.isha)
    }
    /// The six times in order: fajr, sunrise, dhuhr, asr, maghrib, isha.
    #[getter]
    fn times(&self) -> Six<PyPrayerInstant> {
        self.six(|t| self.at(t))
    }
    /// The six times in the same order, as `"HH:MM"`: `fajr, sunrise, dhuhr, asr, maghrib, isha = day.time24`.
    #[getter]
    fn time24(&self) -> Six<String> {
        self.six(|t| t.time24.clone())
    }
    /// The six times in the same order, as `"HH:MM:SS"`.
    #[getter]
    fn time_hms(&self) -> Six<String> {
        self.six(|t| t.time_hms.clone())
    }
    /// What computed the day: `"calibrated"` (a country's official rule), `"astronomical"` (a method such as
    /// `"mwl"`) or `"authority"`. `PreparedLocation.applied` tells more.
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

    /// An imsak time, `minutes` before fajr: from 0 to 20, and the sign does not matter (`-10` is `10`). It is for
    /// products that show such a time; the fast begins at fajr.
    fn imsak(&self, minutes: f64) -> PyResult<PyPrayerInstant> {
        self.inner.imsak(minutes).map(|t| self.at(&t)).map_err(py_err)
    }

    /// A dict with `date`, `time_zone`, `is_ramadan` and the six times as `"HH:MM"`.
    fn to_dict<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyDict>> {
        let d = PyDict::new_bound(py);
        d.set_item("date", &self.inner.date)?;
        d.set_item("time_zone", &self.inner.time_zone)?;
        d.set_item("is_ramadan", self.inner.is_ramadan)?;
        for (name, t) in ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"].iter().zip(self.inner.times()) {
            d.set_item(name, &t.time24)?;
        }
        Ok(d)
    }

    fn __repr__(&self) -> String {
        let [f, s, d, a, m, i] = self.inner.times().map(|t| t.time24.as_str());
        format!(
            "PrayerDay(date='{}', fajr='{f}', sunrise='{s}', dhuhr='{d}', asr='{a}', maghrib='{m}', isha='{i}')",
            self.inner.date
        )
    }
}

/// One night, from maghrib to the next day's fajr (or sunrise, by `midnight_rule`).
#[pyclass(name = "Night")]
struct PyNight {
    inner: Night,
}

#[pymethods]
impl PyNight {
    /// `"YYYY-MM-DD"`: the day whose maghrib begins the night.
    #[getter]
    fn date(&self) -> &str {
        &self.inner.date
    }
    /// Maghrib of that day.
    #[getter]
    fn start(&self) -> PyPrayerInstant {
        instant(&self.inner.start, &self.inner.time_zone)
    }
    /// The middle of the night.
    #[getter]
    fn middle(&self) -> PyPrayerInstant {
        instant(&self.inner.middle, &self.inner.time_zone)
    }
    /// The start of the last third of the night.
    #[getter]
    fn last_third(&self) -> PyPrayerInstant {
        instant(&self.inner.last_third, &self.inner.time_zone)
    }
    /// The next day's fajr (or sunrise).
    #[getter]
    fn end(&self) -> PyPrayerInstant {
        instant(&self.inner.end, &self.inner.time_zone)
    }
    /// Length of the night in minutes.
    #[getter]
    fn duration_minutes(&self) -> f64 {
        self.inner.duration_minutes
    }

    fn __repr__(&self) -> String {
        let n = &self.inner;
        format!(
            "Night(date='{}', start='{}', middle='{}', last_third='{}', end='{}')",
            n.date, n.start.time24, n.middle.time24, n.last_third.time24, n.end.time24
        )
    }
}

/// How computed times compare with a published table. `print(report)` shows it as text.
#[pyclass(name = "Comparison")]
struct PyComparison {
    inner: Comparison,
}

fn json_of(v: &impl serde::Serialize) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

#[pymethods]
impl PyComparison {
    /// Days in the table.
    #[getter]
    fn days(&self) -> usize {
        self.inner.days
    }
    /// Times compared.
    #[getter]
    fn times(&self) -> usize {
        self.inner.times
    }
    /// Percent of the times equal to the minute.
    #[getter]
    fn exact(&self) -> f64 {
        self.inner.exact
    }
    /// Percent of the times within one minute.
    #[getter]
    fn within_1(&self) -> f64 {
        self.inner.within_1
    }
    /// Largest difference in minutes, either way.
    #[getter]
    fn max_diff(&self) -> i32 {
        self.inner.max_diff
    }
    /// Times in the table for which nothing was computed (polar day or night). They count as not equal.
    #[getter]
    fn not_computed(&self) -> usize {
        self.inner.not_computed
    }
    /// Each prayer of the table: a list of dicts with `prayer`, `times`, `exact`, `within_1`, `max_diff` and
    /// `mean_diff` (positive: the computed times are later).
    #[getter]
    fn prayers(&self, py: Python<'_>) -> PyObject {
        to_py(py, &json_of(&self.inner.prayers))
    }
    /// The ten largest differences, largest first: a list of dicts with `date`, `prayer`, `table`, `computed` and
    /// `diff` (computed minus table, in minutes).
    #[getter]
    fn worst(&self, py: Python<'_>) -> PyObject {
        to_py(py, &json_of(&self.inner.worst))
    }

    /// Everything, as a dict.
    fn to_dict(&self, py: Python<'_>) -> PyObject {
        to_py(py, &json_of(&self.inner))
    }

    fn __repr__(&self) -> String {
        self.inner.to_string().trim_end().to_owned()
    }
}

/// A place made ready once, for computing many days fast. Made by `PrayerEngine.prepare`. It never changes:
/// `with_rules` returns another one.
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
    /// The place.
    #[getter]
    fn location(&self) -> PyLocation {
        PyLocation { inner: self.inner.location().clone() }
    }
    /// The rule in effect here: the method used, with your settings applied.
    #[getter]
    fn applied(&self) -> PyApplied {
        self.inner.applied().into()
    }

    /// The same place prepared with other rules. This one does not change.
    fn with_rules(&self, rules: &PyRules) -> PyResult<Self> {
        Ok(Self { inner: self.inner.with_rules(&rules.inner).map_err(py_err)? })
    }

    /// The times of one day.
    fn day(&self, year: i32, month: u32, day: u32) -> PyResult<PyPrayerDay> {
        let d = make_date(year, month, day)?;
        self.inner.day(d).map(Into::into).map_err(py_err)
    }

    /// The times of one day, from `"YYYY-MM-DD"`.
    fn day_str(&self, date: &str) -> PyResult<PyPrayerDay> {
        self.inner.day_str(date).map(Into::into).map_err(py_err)
    }

    /// Every day of a month.
    fn month(&self, py: Python<'_>, year: i32, month: u32) -> PyResult<Vec<PyPrayerDay>> {
        let days = py
            .allow_threads(|| self.inner.month(year, month))
            .map_err(py_err)?;
        Ok(days.into_iter().map(Into::into).collect())
    }

    /// Every day of a year.
    fn year(&self, py: Python<'_>, year: i32) -> PyResult<Vec<PyPrayerDay>> {
        let days = py
            .allow_threads(|| self.inner.year(year))
            .map_err(py_err)?;
        Ok(days.into_iter().map(Into::into).collect())
    }

    /// Every day from `start` to `end`, both `"YYYY-MM-DD"` and both included.
    fn range(&self, py: Python<'_>, start: &str, end: &str) -> PyResult<Vec<PyPrayerDay>> {
        let s = parse_date(start)?;
        let e = parse_date(end)?;
        let days = py
            .allow_threads(|| self.inner.range(s, e))
            .map_err(py_err)?;
        Ok(days.into_iter().map(Into::into).collect())
    }

    /// The night that begins at this day's maghrib: its middle and its last third.
    fn night(&self, year: i32, month: u32, day: u32) -> PyResult<PyNight> {
        let d = make_date(year, month, day)?;
        self.inner.night(d).map(|inner| PyNight { inner }).map_err(py_err)
    }

    /// The night in progress at a moment, or the coming one during the day. After midnight it is the night that
    /// began the evening before.
    ///
    /// Args:
    ///     moment: a `datetime` with a time zone, e.g. `datetime.now(timezone.utc)`, or Unix time in milliseconds.
    fn night_at(&self, moment: &Bound<'_, PyAny>) -> PyResult<PyNight> {
        let ms = crate::moment(moment)?;
        self.inner.night_at(ms).map(|inner| PyNight { inner }).map_err(py_err)
    }

    /// Compares these times with a published table and returns a report. Nothing is changed by it.
    ///
    /// Args:
    ///     table: path of a CSV file, or an open one. The first line names the columns:
    ///         `date,fajr,sunrise,dhuhr,asr,maghrib,isha` (in any order; prayers may be missing). Dates are
    ///         `YYYY-MM-DD`, times are 24-hour `HH:MM`.
    ///
    /// Raises:
    ///     ValueError: the table cannot be read; the message names the line.
    fn compare(&self, table: &Bound<'_, PyAny>) -> PyResult<PyComparison> {
        let py = table.py();
        let content = if table.hasattr("read")? {
            table.call_method0("read")?
        } else {
            let how = PyDict::new_bound(py);
            how.set_item("encoding", "utf-8-sig")?;
            let f = py.import_bound("io")?.getattr("open")?.call((table,), Some(&how))?;
            let content = f.call_method0("read");
            f.call_method0("close")?;
            content?
        };
        let csv: String = content.extract().map_err(|_| PyValueError::new_err("open the table in text mode"))?;
        self.inner.compare_csv(&csv).map(|inner| PyComparison { inner }).map_err(py_err)
    }

    fn __repr__(&self) -> PyResult<String> {
        Ok(format!("PreparedLocation({}, method='{}')", self.location().__repr__(), self.inner.applied().method))
    }
}

/// Computes prayer times. Make one and keep it: it is safe to use from several threads.
///
/// Args:
///     rules: the default rules (`Rules()` when left out).
///
/// Example:
///     >>> engine = PrayerEngine()
///     >>> rabat = Location(34.0209, -6.8416, "Africa/Casablanca", country_code="MA")
///     >>> day = engine.day(rabat, 2026, 12, 15)
///     >>> fajr, sunrise, dhuhr, asr, maghrib, isha = day.time24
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

    /// Makes a place ready once, to compute many days faster. It keeps the rules it was made with; for others use
    /// its `with_rules`.
    ///
    /// Args:
    ///     location: the place.
    ///     rules: rules for this place, instead of the engine's defaults.
    #[pyo3(signature = (location, rules=None))]
    fn prepare(&self, location: &PyLocation, rules: Option<&PyRules>) -> PyResult<PyPreparedLocation> {
        let prepared = self.inner.prepare((&location.inner, rules.map(|r| &r.inner))).map_err(py_err)?;
        Ok(PyPreparedLocation { inner: prepared })
    }

    /// The times of one day at a place.
    fn day(&self, location: &PyLocation, year: i32, month: u32, day: u32) -> PyResult<PyPrayerDay> {
        let d = make_date(year, month, day)?;
        self.inner
            .day(&location.inner, d)
            .map(Into::into)
            .map_err(py_err)
    }

    /// The times of one day at a place, from `"YYYY-MM-DD"`.
    fn day_str(&self, location: &PyLocation, date: &str) -> PyResult<PyPrayerDay> {
        self.inner
            .day_str(&location.inner, date)
            .map(Into::into)
            .map_err(py_err)
    }

    /// Every day of a month at a place.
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

    /// Every day of a year at a place.
    fn year(&self, py: Python<'_>, location: &PyLocation, year: i32) -> PyResult<Vec<PyPrayerDay>> {
        let loc = location.inner.clone();
        let days = py
            .allow_threads(|| self.inner.year(&loc, year))
            .map_err(py_err)?;
        Ok(days.into_iter().map(Into::into).collect())
    }

    /// Every day from `start` to `end`, both `"YYYY-MM-DD"` and both included.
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

    /// One day for many places, on all CPU cores; results in the order of `locations`.
    ///
    /// Args:
    ///     locations: each item is a `Location`, or `(Location, Rules)` to give a place its own rules instead of
    ///         the engine's defaults.
    fn batch_day(&self, py: Python<'_>, locations: Vec<Bound<'_, PyAny>>, year: i32, month: u32, day: u32) -> PyResult<Vec<PyPrayerDay>> {
        let d = make_date(year, month, day)?;
        let places = places(&locations)?;
        let results = py.allow_threads(|| self.inner.batch_day(&places, d));
        results.into_iter().map(|r| r.result.map(Into::into).map_err(py_err)).collect()
    }

    /// A month for many places, on all CPU cores: one list of days per place. Takes the same `locations` as
    /// `batch_day`.
    fn batch_month(&self, py: Python<'_>, locations: Vec<Bound<'_, PyAny>>, year: i32, month: u32) -> PyResult<Vec<Vec<PyPrayerDay>>> {
        let places = places(&locations)?;
        schedules(py.allow_threads(|| self.inner.batch_month(&places, year, month)))
    }

    /// A year for many places, on all CPU cores: one list of days per place. Takes the same `locations` as
    /// `batch_day`.
    fn batch_year(&self, py: Python<'_>, locations: Vec<Bound<'_, PyAny>>, year: i32) -> PyResult<Vec<Vec<PyPrayerDay>>> {
        let places = places(&locations)?;
        schedules(py.allow_threads(|| self.inner.batch_year(&places, year)))
    }

    /// Every day from `start` to `end` (`"YYYY-MM-DD"`, included) for many places, on all CPU cores. Takes the same
    /// `locations` as `batch_day`.
    fn batch_range(&self, py: Python<'_>, locations: Vec<Bound<'_, PyAny>>, start: &str, end: &str) -> PyResult<Vec<Vec<PyPrayerDay>>> {
        let (s, e) = (parse_date(start)?, parse_date(end)?);
        let places = places(&locations)?;
        schedules(py.allow_threads(|| self.inner.batch_range(&places, s, e)))
    }
}

fn schedules(results: Vec<::mihrab_prayer::BatchScheduleResult>) -> PyResult<Vec<Vec<PyPrayerDay>>> {
    results.into_iter().map(|r| r.result.map(|d| d.into_iter().map(Into::into).collect()).map_err(py_err)).collect()
}

/// A batch item: a `Location`, or a `(Location, Rules | None)` pair.
fn places(items: &[Bound<'_, PyAny>]) -> PyResult<Vec<(Location, Option<Rules>)>> {
    not_empty(items.len())?;
    items
        .iter()
        .map(|it| {
            if let Ok(l) = it.extract::<PyRef<'_, PyLocation>>() {
                return Ok((l.inner.clone(), None));
            }
            let (l, r): (PyRef<'_, PyLocation>, Option<PyRules>) = it.extract().map_err(|_| {
                PyValueError::new_err("each place must be a Location or (Location, Rules)")
            })?;
            Ok((l.inner.clone(), r.map(|r| r.inner)))
        })
        .collect()
}

fn not_empty(n: usize) -> PyResult<()> {
    if n == 0 { Err(PyValueError::new_err("the list of places is empty")) } else { Ok(()) }
}

/// Splits days into months: a list with one list of days per month, in order. The days are the same objects.
///
/// Args:
///     days: what `year()`, `month()` or `range()` returned.
///
/// Raises:
///     ValueError: the list is empty.
///
/// Example:
///     >>> for month in by_month(calc.year(2026)):
///     ...     print(month[0].date, len(month))
#[pyfunction]
fn by_month(py: Python<'_>, days: Vec<Py<PyPrayerDay>>) -> PyResult<Vec<Vec<Py<PyPrayerDay>>>> {
    if days.is_empty() {
        return Err(PyValueError::new_err("the list of days is empty"));
    }
    let mut out: Vec<(String, Vec<Py<PyPrayerDay>>)> = Vec::new();
    for d in days {
        let month = d.borrow(py).inner.date[..7].to_owned();
        match out.iter_mut().find(|(m, _)| *m == month) {
            Some((_, v)) => v.push(d),
            None => out.push((month, vec![d])),
        }
    }
    Ok(out.into_iter().map(|(_, v)| v).collect())
}

/// Every method `use` accepts, with its angles: a list of dicts with `name`, `kind` (`"official"`, `"authority"` or
/// `"preset"`), `fajr_angle`, `isha_angle`, `isha_interval` and `ramadan_isha_interval`. `None`: it depends on the
/// place, or does not apply.
#[pyfunction]
fn methods(py: Python<'_>) -> PyObject {
    to_py(py, &json_of(&::mihrab_prayer::methods()))
}

/// Ids of the authorities with a model of their own (e.g. `"diyanet"`, `"dum-rt"`, `"takvim-izbih"`).
#[pyfunction]
fn authority_ids() -> Vec<&'static str> {
    authority::ids()
}

/// The authority `"local_authority"` means at a place, or `None`.
#[pyfunction]
fn default_authority(country_code: &str, latitude: f64, longitude: f64) -> Option<&'static str> {
    authority::default_for_location(country_code, latitude, longitude)
}

/// Direction of the Kaaba and the distance to it.
#[pyclass(name = "Qibla")]
struct PyQibla {
    inner: QiblaInfo,
}

#[pymethods]
impl PyQibla {
    /// Degrees clockwise from true north.
    #[getter]
    fn bearing_deg(&self) -> f64 {
        self.inner.bearing_deg
    }
    /// Kilometres along the great circle.
    #[getter]
    fn distance_km(&self) -> f64 {
        self.inner.distance_km
    }
    fn __repr__(&self) -> String {
        format!("Qibla(bearing_deg={:.4}, distance_km={:.3})", self.inner.bearing_deg, self.inner.distance_km)
    }
}

/// Where the sun is, seen from a place.
#[pyclass(name = "SolarPosition")]
struct PySolarPosition {
    inner: SolarPosition,
}

#[pymethods]
impl PySolarPosition {
    /// Degrees above the horizon (negative: below).
    #[getter]
    fn altitude_deg(&self) -> f64 {
        self.inner.altitude_deg
    }
    /// Declination in degrees.
    #[getter]
    fn declination_deg(&self) -> f64 {
        self.inner.declination_deg
    }
    /// Hour angle in degrees.
    #[getter]
    fn hour_angle_deg(&self) -> f64 {
        self.inner.hour_angle_deg
    }
    fn __repr__(&self) -> String {
        let s = &self.inner;
        format!(
            "SolarPosition(altitude_deg={:.4}, declination_deg={:.4}, hour_angle_deg={:.4})",
            s.altitude_deg, s.declination_deg, s.hour_angle_deg
        )
    }
}

/// Direction of the Kaaba from a point and the distance to it. `Location.qibla()` does the same for a place.
#[pyfunction]
fn qibla(latitude: f64, longitude: f64) -> PyResult<PyQibla> {
    core_qibla(latitude, longitude).map(|inner| PyQibla { inner }).map_err(py_err)
}

/// Where the sun is at a moment: a `datetime` with a time zone, or Unix time in milliseconds.
#[pyfunction]
fn solar_position(moment: &Bound<'_, PyAny>, latitude: f64, longitude: f64) -> PyResult<PySolarPosition> {
    let ms = crate::moment(moment)?;
    Ok(PySolarPosition { inner: core_solar(ms as f64, latitude, longitude) })
}

/// ISO codes of the countries with a calibrated official rule.
#[pyfunction]
fn calibrated_countries() -> Vec<String> {
    core_countries()
}

/// Whether a country has a calibrated official rule, e.g. `"MA"`.
#[pyfunction]
fn is_calibrated_country(code: &str) -> bool {
    core_is_calibrated(code)
}

/// Version of the engine, e.g. `"3.0.0"`.
#[pyfunction]
fn engine_version() -> &'static str {
    ::mihrab_prayer::engine_version()
}

/// Date of the calibrated country rules, ISO 8601.
#[pyfunction]
fn rules_version() -> &'static str {
    ::mihrab_prayer::rules_version()
}

#[pymodule]
fn mihrab_prayer(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<PyLocation>()?;
    m.add_class::<PyRules>()?;
    m.add_class::<PyApplied>()?;
    m.add_class::<PyRegionRule>()?;
    m.add_class::<PyPrayerInstant>()?;
    m.add_class::<PyPrayerDay>()?;
    m.add_class::<PyNight>()?;
    m.add_class::<PyComparison>()?;
    m.add_class::<PyPreparedLocation>()?;
    m.add_class::<PyPrayerEngine>()?;
    m.add_class::<PyQibla>()?;
    m.add_class::<PySolarPosition>()?;
    m.add_function(wrap_pyfunction!(by_month, m)?)?;
    m.add_function(wrap_pyfunction!(methods, m)?)?;
    m.add_function(wrap_pyfunction!(authority_ids, m)?)?;
    m.add_function(wrap_pyfunction!(default_authority, m)?)?;
    m.add_function(wrap_pyfunction!(qibla, m)?)?;
    m.add_function(wrap_pyfunction!(solar_position, m)?)?;
    m.add_function(wrap_pyfunction!(calibrated_countries, m)?)?;
    m.add_function(wrap_pyfunction!(is_calibrated_country, m)?)?;
    m.add_function(wrap_pyfunction!(engine_version, m)?)?;
    m.add_function(wrap_pyfunction!(rules_version, m)?)?;
    Ok(())
}
