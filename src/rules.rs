// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! [`Rules`]: which methods to use, in order, and your own settings on top; for every place or per country.
//!
//! What you set is applied everywhere, on official rules too. What you leave out comes from the method that
//! covers the place. Errors are for input that means nothing (an unknown name, a value out of range).

use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::authority;
use crate::error::PrayerError;

pub(crate) const PRAYERS: [&str; 6] = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];

fn bad(msg: impl Into<String>) -> PrayerError {
    PrayerError::InvalidParameter(msg.into())
}

/// A name in any case, with or without `_`, `-`, spaces and apostrophes.
fn norm(s: &str) -> String {
    s.chars().filter(|c| !matches!(c, '_' | '-' | ' ' | '\'' | '\u{2019}')).collect::<String>().to_lowercase()
}

/// Text names of an enum: `as_str`, `parse` (any case, `_`/`-` optional), `ALL` and serde.
macro_rules! named {
    ($ty:ident, $what:literal, $n:literal, { $($v:ident => $s:literal $(| $alias:literal)*),+ $(,)? }) => {
        impl $ty {
            /// Every value.
            pub const ALL: [Self; $n] = [$(Self::$v),+];
            /// The name used in JSON and in the other languages.
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$v => $s),+ }
            }
            /// Reads a name, in any case, with or without `_` and `-`.
            pub fn parse(name: &str) -> Result<Self, PrayerError> {
                let key = norm(name);
                $(if key == norm($s) $(|| key == norm($alias))* { return Ok(Self::$v); })+
                Err(bad(format!(concat!("unknown ", $what, " {:?}: use one of {}"), name, [$($s),+].join(", "))))
            }
        }
        impl Serialize for $ty {
            fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
                s.serialize_str(self.as_str())
            }
        }
    };
}

/// A known calculation method: angles, isha interval, its own minutes and rounding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MethodPreset {
    /// Muslim World League (`18° / 17°`).
    Mwl,
    /// Islamic Society of North America (`15° / 15°`).
    Isna,
    /// Egyptian General Authority of Survey (`19.5° / 17.5°`).
    Egypt,
    /// Umm Al-Qura University, Makkah (`18.5° / 90m`, `120m` in Ramadan).
    UmmAlQura,
    /// University of Islamic Sciences, Karachi (`18° / 18°`).
    Karachi,
    /// Dubai (`18.2° / 18.2°`, with its own minutes).
    Dubai,
    /// Qatar (`18° / 90m`).
    Qatar,
    /// Kuwait (`18° / 17.5°`).
    Kuwait,
    /// Singapore / MUIS (`20° / 18°`).
    Singapore,
    /// Turkey Diyanet's angles (`18° / 17°`) and temkin minutes. The authority's full model is `"diyanet"`.
    TurkeyDiyanet,
    /// Moonsighting Committee Worldwide: fajr and isha from seasonal curves by latitude and day of the year.
    /// Fajr is the later of the curve and the 18° time, isha the earlier; at 55°N and above the angle time is
    /// replaced by one seventh of the night.
    MoonsightingCommittee,
    /// Gulf Region (`19.5° / 90m`).
    Gulf,
    /// Union des Organisations Islamiques de France (`12° / 12°`).
    France,
    /// Spiritual Administration of Muslims of Russia (`16° / 15°`).
    Russia,
    /// JAKIM, Malaysia (`20° / 18°`).
    Jakim,
    /// Kemenag, Indonesia (`20° / 18°`).
    Kemenag,
    /// Tunisia (`18° / 18°`).
    Tunisia,
    /// Algeria (`18° / 17°`).
    Algeria,
    /// Morocco (`19° / 17°`).
    Morocco,
    /// Comunidade Islâmica de Lisboa, Portugal (`18°`, maghrib +3m, isha 77m).
    Portugal,
    /// Ministry of Awqaf, Jordan (`18° / 18°`, maghrib +5m).
    Jordan,
}
named!(MethodPreset, "method", 21, {
    Mwl => "mwl" | "muslim_world_league", Isna => "isna", Egypt => "egypt", UmmAlQura => "umm_al_qura",
    Karachi => "karachi", Dubai => "dubai", Qatar => "qatar", Kuwait => "kuwait", Singapore => "singapore" | "muis",
    TurkeyDiyanet => "turkey_diyanet", MoonsightingCommittee => "moonsighting" | "moonsighting_committee",
    Gulf => "gulf", France => "france" | "uoif", Russia => "russia", Jakim => "jakim", Kemenag => "kemenag",
    Tunisia => "tunisia", Algeria => "algeria", Morocco => "morocco", Portugal => "portugal", Jordan => "jordan",
});

/// How times are rounded to the minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RoundingMode {
    /// No rounding: times keep their seconds.
    None,
    /// Down to the whole minute.
    Floor,
    /// To the nearest whole minute (half a minute goes up).
    Nearest,
    /// Up to the next whole minute.
    Ceil,
}
named!(RoundingMode, "rounding", 4, { None => "none", Floor => "floor", Nearest => "nearest", Ceil => "ceil" });

/// Fajr and isha where the sun does not reach their angle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum HighLatitudeRule {
    /// No time (`"--:--"`).
    None,
    /// Half of the night before sunrise / after sunset.
    MiddleOfTheNight,
    /// One seventh of the night.
    OneSeventhOfTheNight,
    /// `angle / 60` of the night.
    AngleBased,
    /// The twilight of latitude `48.5°` (same hemisphere).
    NearestLatitude,
}
named!(HighLatitudeRule, "high_latitude", 5, {
    None => "none", MiddleOfTheNight => "middle_of_the_night" | "middle",
    OneSeventhOfTheNight => "one_seventh" | "one_seventh_of_the_night",
    AngleBased => "angle_based", NearestLatitude => "nearest_latitude",
});

/// Twilight used for isha by the Moonsighting Committee's method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Shafaq {
    /// Combination of the red and white twilight (the committee's default).
    #[default]
    General,
    /// Red twilight.
    Ahmer,
    /// White twilight.
    Abyad,
}
named!(Shafaq, "shafaq", 3, { General => "general", Ahmer => "ahmer", Abyad => "abyad" });

/// Where the night ends when its middle and last third are computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum MidnightRule {
    /// From maghrib to the next day's fajr.
    #[default]
    MaghribToFajr,
    /// From maghrib to the next day's sunrise.
    MaghribToSunrise,
}
named!(MidnightRule, "midnight_rule", 2, { MaghribToFajr => "maghrib_to_fajr", MaghribToSunrise => "maghrib_to_sunrise" });

/// Shadow length at which asr begins.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Asr {
    /// Shafi'i, Maliki and Hanbali: a shadow of one length.
    Shafii,
    /// Hanafi: a shadow of two lengths.
    Hanafi,
    /// Your own shadow length (0.5 to 3).
    Shadow(f64),
}

impl Asr {
    /// Reads `"shafii"`, `"maliki"`, `"hanbali"` (all one length) or `"hanafi"`.
    pub fn parse(name: &str) -> Result<Self, PrayerError> {
        match norm(name).as_str() {
            "shafii" | "shafi" | "maliki" | "hanbali" => Ok(Self::Shafii),
            "hanafi" => Ok(Self::Hanafi),
            _ => Err(bad(format!("unknown asr {name:?}: use shafii, maliki, hanbali, hanafi or a shadow length"))),
        }
    }
    /// The shadow length.
    pub fn shadow(self) -> f64 {
        match self {
            Self::Shafii => 1.0,
            Self::Hanafi => 2.0,
            Self::Shadow(v) => v,
        }
    }
    pub(crate) fn from_shadow(v: f64) -> Self {
        if v == 1.0 { Self::Shafii } else if v == 2.0 { Self::Hanafi } else { Self::Shadow(v) }
    }
}

impl Serialize for Asr {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Shafii => s.serialize_str("shafii"),
            Self::Hanafi => s.serialize_str("hanafi"),
            Self::Shadow(v) => s.serialize_f64(*v),
        }
    }
}

/// One entry of [`Rules::methods`]: something that can compute a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Method {
    /// `"calibrated"`: the official rule of the calibrated countries. Covers those countries only.
    Calibrated,
    /// `"local_authority"`: the model of the official body of the place, where there is one.
    LocalAuthority,
    /// One authority's model by id (`"diyanet"`, `"dum-rt"`, `"takvim-izbih"`), wherever it covers the place.
    Authority(&'static str),
    /// A known method; covers every place.
    Preset(MethodPreset),
}

impl From<MethodPreset> for Method {
    fn from(p: MethodPreset) -> Self {
        Self::Preset(p)
    }
}

impl Method {
    /// The name used in JSON and in the other languages.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Calibrated => "calibrated",
            Self::LocalAuthority => "local_authority",
            Self::Authority(id) => id,
            Self::Preset(p) => p.as_str(),
        }
    }

    /// Every method: calibrated, local authority, each authority, each preset.
    pub fn all() -> Vec<Self> {
        let mut v = vec![Self::Calibrated, Self::LocalAuthority];
        v.extend(authority::ids().into_iter().map(Self::Authority));
        v.extend(MethodPreset::ALL.map(Self::Preset));
        v
    }

    /// Reads a method's name.
    pub fn parse(name: &str) -> Result<Self, PrayerError> {
        let key = norm(name);
        if let Some(m) = Self::all().into_iter().find(|m| norm(m.as_str()) == key) {
            return Ok(m);
        }
        MethodPreset::parse(name).map(Self::Preset).map_err(|_| {
            let names: Vec<_> = Self::all().iter().map(|m| m.as_str()).collect();
            bad(format!("unknown method {name:?}: use one of {}", names.join(", ")))
        })
    }
}

impl Serialize for Method {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

/// A method and its main parameters, for lists of choices. See [`methods`].
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct MethodInfo {
    /// The name to give in `use`.
    pub name: &'static str,
    /// `"official"` (depends on the place), `"authority"` or `"preset"`.
    pub kind: &'static str,
    /// Degrees at fajr; `None` when it depends on the place.
    pub fajr_angle: Option<f64>,
    /// Degrees at isha; `None` when it depends on the place or isha is an interval.
    pub isha_angle: Option<f64>,
    /// Minutes from maghrib to isha.
    pub isha_interval: Option<f64>,
    /// The same in Ramadan, when it differs.
    pub ramadan_isha_interval: Option<f64>,
}

/// Every method that `use` accepts, with its angles.
pub fn methods() -> Vec<MethodInfo> {
    let info = |m: Method| {
        let mut i = MethodInfo {
            name: m.as_str(), kind: "official", fajr_angle: None, isha_angle: None, isha_interval: None,
            ramadan_isha_interval: None,
        };
        match m {
            Method::Authority(id) => {
                i.kind = "authority";
                (i.fajr_angle, i.isha_angle) = authority::angles(id);
            }
            Method::Preset(p) => {
                let c = Config::preset(p);
                i.kind = "preset";
                i.fajr_angle = Some(c.fajr_angle);
                i.isha_angle = c.isha_interval.is_none().then_some(c.isha_angle);
                i.isha_interval = c.isha_interval;
                i.ramadan_isha_interval = c.ramadan_isha_interval;
            }
            _ => {}
        }
        i
    };
    Method::all().into_iter().map(info).collect()
}

/// A value for some or all of the six times; a time left out keeps the method's own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PerPrayer<T>(pub(crate) [Option<T>; 6]);

impl<T> Default for PerPrayer<T> {
    fn default() -> Self {
        Self([None, None, None, None, None, None])
    }
}

macro_rules! per_prayer_setters {
    ($($name:ident $i:literal $doc:literal),+) => { $(#[doc = $doc] pub fn $name(mut self, v: T) -> Self { self.0[$i] = Some(v); self })+ };
}

impl<T: Copy> PerPrayer<T> {
    /// The same value for all six times.
    pub fn all(v: T) -> Self {
        Self([Some(v); 6])
    }
    per_prayer_setters!(fajr 0 "Sets fajr.", sunrise 1 "Sets sunrise.", dhuhr 2 "Sets dhuhr.", asr 3 "Sets asr.",
                        maghrib 4 "Sets maghrib.", isha 5 "Sets isha.");
    /// The values in order: fajr, sunrise, dhuhr, asr, maghrib, isha.
    pub fn values(&self) -> [Option<T>; 6] {
        self.0
    }
    /// Whether no time is set.
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }
    fn over(self, base: Self) -> Self {
        let mut out = base;
        for i in 0..6 {
            if self.0[i].is_some() {
                out.0[i] = self.0[i];
            }
        }
        out
    }
}

/// Your own settings. Each one you set is applied to whatever method computes the place, official rules
/// included; each one you leave out comes from that method.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[non_exhaustive]
pub struct Settings {
    /// Degrees of the sun below the horizon at fajr (8 to 24).
    pub fajr_angle: Option<f64>,
    /// Degrees of the sun below the horizon at isha (8 to 24).
    pub isha_angle: Option<f64>,
    /// Isha this many minutes after maghrib, instead of an angle.
    pub isha_interval: Option<f64>,
    /// The same in Ramadan only.
    pub ramadan_isha_interval: Option<f64>,
    /// Degrees of the sun below the horizon at maghrib, instead of sunset (above 0, to 10).
    pub maghrib_angle: Option<f64>,
    /// Shadow length at which asr begins.
    pub asr: Option<Asr>,
    /// Fajr and isha where the sun does not reach their angle.
    pub high_latitude: Option<HighLatitudeRule>,
    /// Rounding to the minute, for all times or some.
    pub rounding: PerPrayer<RoundingMode>,
    /// Your minutes, always added on top of the result.
    pub offsets: PerPrayer<f64>,
    /// `false` leaves out the method's own minutes (precaution, temkin). They are used otherwise.
    pub method_offsets: Option<bool>,
    /// Whether the place's elevation makes sunrise earlier and maghrib later.
    pub elevation: Option<bool>,
    /// Whether elevation also counts for fajr and isha.
    pub elevation_on_twilight: Option<bool>,
    /// Horizon dip in degrees per square root of a metre of elevation.
    pub elevation_coeff: Option<f64>,
    /// Degrees of the sun's centre below the horizon at sunrise, before elevation.
    pub sunrise_dip: Option<f64>,
    /// The same at sunset.
    pub sunset_dip: Option<f64>,
    /// Twilight of the Moonsighting Committee's isha.
    pub shafaq: Option<Shafaq>,
    /// Where the night ends for its middle and last third.
    pub midnight_rule: Option<MidnightRule>,
}

macro_rules! setters {
    ($($name:ident: $t:ty, $doc:literal);+ $(;)?) => { $(#[doc = $doc] pub fn $name(mut self, v: $t) -> Self { self.$name = Some(v); self })+ };
}

/// The names of the settings, as in JSON.
pub const SETTING_NAMES: [&str; 17] = [
    "fajr_angle", "isha_angle", "isha_interval", "ramadan_isha_interval", "maghrib_angle", "asr", "high_latitude",
    "rounding", "offsets", "method_offsets", "elevation", "elevation_on_twilight", "elevation_coeff", "sunrise_dip",
    "sunset_dip", "shafaq", "midnight_rule",
];

fn number(key: &str, v: &Value) -> Result<f64, PrayerError> {
    v.as_f64().ok_or_else(|| bad(format!("{key} must be a number, got {v}")))
}
fn string<'a>(key: &str, v: &'a Value) -> Result<&'a str, PrayerError> {
    v.as_str().ok_or_else(|| bad(format!("{key} must be text, got {v}")))
}
fn boolean(key: &str, v: &Value) -> Result<bool, PrayerError> {
    v.as_bool().ok_or_else(|| bad(format!("{key} must be true or false, got {v}")))
}
fn per_prayer<T: Copy>(key: &str, v: &Value, read: impl Fn(&str, &Value) -> Result<T, PrayerError>) -> Result<PerPrayer<T>, PrayerError> {
    let Value::Object(o) = v else { return Ok(PerPrayer::all(read(key, v)?)) };
    if o.is_empty() {
        return Err(bad(format!("{key} is empty")));
    }
    let mut out = PerPrayer::default();
    for (k, v) in o {
        let i = PRAYERS.iter().position(|p| p == k)
            .ok_or_else(|| bad(format!("unknown prayer {k:?} in {key}: use {}", PRAYERS.join(", "))))?;
        out.0[i] = Some(read(&format!("{key}.{k}"), v)?);
    }
    Ok(out)
}
fn per_prayer_json<T: Copy + Serialize>(p: &PerPrayer<T>) -> Value {
    let mut m = Map::new();
    for (i, v) in p.0.iter().enumerate() {
        if let Some(v) = v {
            m.insert(PRAYERS[i].into(), json!(v));
        }
    }
    Value::Object(m)
}

impl Settings {
    /// Nothing set.
    pub fn new() -> Self {
        Self::default()
    }

    setters! {
        fajr_angle: f64, "Sets the sun's degrees below the horizon at fajr.";
        maghrib_angle: f64, "Sets the sun's degrees below the horizon at maghrib, instead of sunset.";
        asr: Asr, "Sets the shadow length at which asr begins.";
        high_latitude: HighLatitudeRule, "Sets fajr and isha where the sun does not reach their angle.";
        method_offsets: bool, "`false` leaves out the method's own minutes.";
        elevation: bool, "Sets whether elevation counts.";
        elevation_on_twilight: bool, "Sets whether elevation counts for fajr and isha.";
        elevation_coeff: f64, "Sets the horizon dip per square root of a metre.";
        sunrise_dip: f64, "Sets the sun's degrees below the horizon at sunrise.";
        sunset_dip: f64, "Sets the sun's degrees below the horizon at sunset.";
        shafaq: Shafaq, "Sets the twilight of the Moonsighting Committee's isha.";
        midnight_rule: MidnightRule, "Sets where the night ends.";
        ramadan_isha_interval: f64, "Sets isha this many minutes after maghrib in Ramadan.";
    }
    /// Sets the sun's degrees below the horizon at isha, all year; replaces an interval.
    pub fn isha_angle(mut self, v: f64) -> Self {
        self.isha_angle = Some(v);
        self.isha_interval = None;
        self
    }
    /// Sets isha this many minutes after maghrib, all year; replaces an angle, and the method's own Ramadan interval.
    pub fn isha_interval(mut self, v: f64) -> Self {
        self.isha_interval = Some(v);
        self.isha_angle = None;
        self
    }
    /// Sets one rounding for all times.
    pub fn rounding(mut self, v: RoundingMode) -> Self {
        self.rounding = PerPrayer::all(v);
        self
    }
    /// Sets the rounding of some times.
    pub fn rounding_each(mut self, v: PerPrayer<RoundingMode>) -> Self {
        self.rounding = v;
        self
    }
    /// Sets your minutes.
    pub fn offsets(mut self, v: PerPrayer<f64>) -> Self {
        self.offsets = v;
        self
    }

    /// Applies one JSON setting; `null` unsets it. `Ok(false)`: no such setting.
    fn set(&mut self, key: &str, v: &Value) -> Result<bool, PrayerError> {
        let null = v.is_null();
        macro_rules! opt {
            ($f:ident, $read:expr) => {
                self.$f = if null { None } else { Some($read) }
            };
        }
        match key {
            "fajr_angle" => opt!(fajr_angle, number(key, v)?),
            "isha_angle" => opt!(isha_angle, number(key, v)?),
            "isha_interval" => opt!(isha_interval, number(key, v)?),
            "ramadan_isha_interval" => opt!(ramadan_isha_interval, number(key, v)?),
            "maghrib_angle" => opt!(maghrib_angle, number(key, v)?),
            "asr" => opt!(asr, match v.as_f64() {
                Some(n) => Asr::from_shadow(n),
                None => Asr::parse(string(key, v)?)?,
            }),
            "high_latitude" => opt!(high_latitude, HighLatitudeRule::parse(string(key, v)?)?),
            "rounding" => {
                self.rounding = if null { PerPrayer::default() } else {
                    per_prayer(key, v, |k, v| RoundingMode::parse(string(k, v)?))?
                }
            }
            "offsets" => self.offsets = if null { PerPrayer::default() } else { per_prayer(key, v, number)? },
            "method_offsets" => opt!(method_offsets, match v {
                Value::Bool(b) => *b,
                _ => return Err(bad(format!("method_offsets must be true or false, got {v}; your own minutes go in offsets"))),
            }),
            "elevation" => opt!(elevation, boolean(key, v)?),
            "elevation_on_twilight" => opt!(elevation_on_twilight, boolean(key, v)?),
            "elevation_coeff" => opt!(elevation_coeff, number(key, v)?),
            "sunrise_dip" => opt!(sunrise_dip, number(key, v)?),
            "sunset_dip" => opt!(sunset_dip, number(key, v)?),
            "shafaq" => opt!(shafaq, Shafaq::parse(string(key, v)?)?),
            "midnight_rule" => opt!(midnight_rule, MidnightRule::parse(string(key, v)?)?),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// The settings of a JSON object laid over these. Setting an isha angle drops an isha interval already
    /// there, and the reverse; both in one object are an error.
    fn set_all(&mut self, o: &Map<String, Value>, other_keys: &[&str]) -> Result<(), PrayerError> {
        let given = |k: &str| o.get(k).is_some_and(|v| !v.is_null());
        if given("isha_angle") && given("isha_interval") {
            return Err(bad("give isha_angle or isha_interval, not both"));
        }
        if given("isha_angle") {
            self.isha_interval = None;
            self.ramadan_isha_interval = None;
        }
        if given("isha_interval") {
            self.isha_angle = None;
        }
        for (k, v) in o {
            if !other_keys.contains(&k.as_str()) && !self.set(k, v)? {
                return Err(bad(format!("unknown setting {k:?}: use {}, {}", other_keys.join(", "), SETTING_NAMES.join(", "))));
            }
        }
        Ok(())
    }

    /// These settings, and `base`'s where they leave something out.
    pub(crate) fn over(&self, base: &Self) -> Self {
        let mut b = *base;
        if self.isha_angle.is_some() {
            b.isha_interval = None;
            b.ramadan_isha_interval = None;
        }
        if self.isha_interval.is_some() {
            b.isha_angle = None;
        }
        Self {
            fajr_angle: self.fajr_angle.or(b.fajr_angle),
            isha_angle: self.isha_angle.or(b.isha_angle),
            isha_interval: self.isha_interval.or(b.isha_interval),
            ramadan_isha_interval: self.ramadan_isha_interval.or(b.ramadan_isha_interval),
            maghrib_angle: self.maghrib_angle.or(b.maghrib_angle),
            asr: self.asr.or(b.asr),
            high_latitude: self.high_latitude.or(b.high_latitude),
            rounding: self.rounding.over(b.rounding),
            offsets: self.offsets.over(b.offsets),
            method_offsets: self.method_offsets.or(b.method_offsets),
            elevation: self.elevation.or(b.elevation),
            elevation_on_twilight: self.elevation_on_twilight.or(b.elevation_on_twilight),
            elevation_coeff: self.elevation_coeff.or(b.elevation_coeff),
            sunrise_dip: self.sunrise_dip.or(b.sunrise_dip),
            sunset_dip: self.sunset_dip.or(b.sunset_dip),
            shafaq: self.shafaq.or(b.shafaq),
            midnight_rule: self.midnight_rule.or(b.midnight_rule),
        }
    }

    /// What is set, as a JSON object.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        let mut put = |k: &str, v: Value| {
            if !v.is_null() {
                m.insert(k.into(), v);
            }
        };
        put("fajr_angle", json!(self.fajr_angle));
        put("isha_angle", json!(self.isha_angle));
        put("isha_interval", json!(self.isha_interval));
        put("ramadan_isha_interval", json!(self.ramadan_isha_interval));
        put("maghrib_angle", json!(self.maghrib_angle));
        put("asr", json!(self.asr));
        put("high_latitude", json!(self.high_latitude));
        if !self.rounding.is_empty() {
            put("rounding", per_prayer_json(&self.rounding));
        }
        if !self.offsets.is_empty() {
            put("offsets", per_prayer_json(&self.offsets));
        }
        put("method_offsets", json!(self.method_offsets));
        put("elevation", json!(self.elevation));
        put("elevation_on_twilight", json!(self.elevation_on_twilight));
        put("elevation_coeff", json!(self.elevation_coeff));
        put("sunrise_dip", json!(self.sunrise_dip));
        put("sunset_dip", json!(self.sunset_dip));
        put("shafaq", json!(self.shafaq));
        put("midnight_rule", json!(self.midnight_rule));
        Value::Object(m)
    }

    fn validate(&self) -> Result<(), PrayerError> {
        let check = |name: &str, v: Option<f64>, lo: f64, hi: f64, unit: &str| match v {
            Some(x) if !(lo..=hi).contains(&x) => Err(bad(format!("{name} must be from {lo} to {hi} {unit}, got {x}"))),
            _ => Ok(()),
        };
        check("fajr_angle", self.fajr_angle, 8.0, 24.0, "degrees")?;
        check("isha_angle", self.isha_angle, 8.0, 24.0, "degrees")?;
        check("isha_interval", self.isha_interval, 1.0, 300.0, "minutes")?;
        check("ramadan_isha_interval", self.ramadan_isha_interval, 1.0, 300.0, "minutes")?;
        check("maghrib_angle", self.maghrib_angle, 0.5, 10.0, "degrees")?;
        check("asr", self.asr.map(Asr::shadow), 0.5, 3.0, "shadow lengths")?;
        check("elevation_coeff", self.elevation_coeff, 0.0, 1.0, "degrees")?;
        check("sunrise_dip", self.sunrise_dip, 0.0, 10.0, "degrees")?;
        check("sunset_dip", self.sunset_dip, 0.0, 10.0, "degrees")?;
        for (i, v) in self.offsets.0.iter().enumerate() {
            check(&format!("offsets.{}", PRAYERS[i]), *v, -720.0, 720.0, "minutes")?;
        }
        if self.isha_angle.is_some() && self.isha_interval.is_some() {
            return Err(bad("give isha_angle or isha_interval, not both"));
        }
        Ok(())
    }
}

/// Rules for one country or several: only what differs from the general rules.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CountryRules {
    /// Two-letter country codes these rules are for.
    pub codes: Vec<String>,
    /// The methods to use there, in order; empty: the general ones.
    pub methods: Vec<Method>,
    /// Settings that differ there. Offsets and rounding are laid over the general ones prayer by prayer.
    pub settings: Settings,
}

impl CountryRules {
    /// Rules for one country.
    pub fn new(code: &str) -> Self {
        Self { codes: vec![code.trim().to_uppercase()], ..Self::default() }
    }
    /// The methods to use there, in order.
    pub fn using(mut self, methods: impl IntoIterator<Item = Method>) -> Self {
        self.methods = methods.into_iter().collect();
        self
    }
    /// The settings there.
    pub fn with(mut self, settings: Settings) -> Self {
        self.settings = settings;
        self
    }
    fn from_json(v: &Value) -> Result<Self, PrayerError> {
        let Value::Object(o) = v else { return Err(bad(format!("each country must be an object, got {v}"))) };
        let codes = match o.get("code") {
            Some(Value::String(s)) => vec![s.trim().to_uppercase()],
            Some(Value::Array(a)) if !a.is_empty() => {
                a.iter().map(|c| string("code", c).map(|s| s.trim().to_uppercase())).collect::<Result<_, _>>()?
            }
            _ => return Err(bad("each country needs a \"code\": two letters, or a list of them")),
        };
        let mut out = Self { codes, ..Self::default() };
        if let Some(u) = o.get("use").filter(|u| !u.is_null()) {
            out.methods = methods_from_json(u)?;
        }
        out.settings.set_all(o, &["code", "use"])?;
        Ok(out)
    }
    fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("code".into(), if self.codes.len() == 1 { json!(self.codes[0]) } else { json!(self.codes) });
        if !self.methods.is_empty() {
            m.insert("use".into(), json!(self.methods));
        }
        if let Value::Object(s) = self.settings.to_json() {
            m.extend(s);
        }
        Value::Object(m)
    }
}

fn methods_from_json(v: &Value) -> Result<Vec<Method>, PrayerError> {
    match v {
        Value::String(s) => Ok(vec![Method::parse(s)?]),
        Value::Array(a) if a.is_empty() => Err(bad("use is empty: name at least one method")),
        Value::Array(a) => a.iter().map(|m| Method::parse(string("use", m)?)).collect(),
        _ => Err(bad(format!("use must be a method's name or a list of names, got {v}"))),
    }
}

/// How prayer times are computed.
///
/// - [`methods`](Self::methods) (`use` in JSON): the first one that covers the place computes it. The default is
///   the official rule in the calibrated countries, then the Muslim World League's method.
/// - [`settings`](Self::settings): your own choices, applied on top of that method everywhere.
/// - [`countries`](Self::countries): what differs in some countries.
///
/// ```
/// use mihrab_prayer::{Asr, CountryRules, Method, MethodPreset, Rules, Settings};
/// let rules = Rules::using([Method::Calibrated, Method::LocalAuthority, MethodPreset::Mwl.into()])
///     .with(Settings::new().asr(Asr::Hanafi))
///     .country(CountryRules::new("FR").using([MethodPreset::France.into()]));
/// assert_eq!(rules.resolve_country("FR").unwrap().method, "france");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    /// The methods to use, in order.
    pub methods: Vec<Method>,
    /// Your own settings.
    pub settings: Settings,
    /// Rules that differ by country.
    pub countries: Vec<CountryRules>,
}

impl Default for Rules {
    fn default() -> Self {
        Self::using([Method::Calibrated, Method::Preset(MethodPreset::Mwl)])
    }
}

impl From<MethodPreset> for Rules {
    fn from(p: MethodPreset) -> Self {
        Self::using([p.into()])
    }
}

impl Rules {
    /// Rules using these methods, in order.
    pub fn using(methods: impl IntoIterator<Item = Method>) -> Self {
        Self { methods: methods.into_iter().collect(), settings: Settings::default(), countries: Vec::new() }
    }
    /// The same rules with these settings instead of the present ones.
    pub fn with(mut self, settings: Settings) -> Self {
        self.settings = settings;
        self
    }
    /// The same rules with one more country entry.
    pub fn country(mut self, c: CountryRules) -> Self {
        self.countries.push(c);
        self
    }

    /// Rules from JSON: `{"use": …, "countries": …, <settings>}`, every key optional. `null` is the default.
    /// An unknown key is an error.
    pub fn from_json(v: &Value) -> Result<Self, PrayerError> {
        Self::default().change_json(v)
    }

    /// These rules with the keys of a JSON object changed; `null` puts a key back to its default.
    pub fn change_json(&self, v: &Value) -> Result<Self, PrayerError> {
        let o = match v {
            Value::Null => return Ok(self.clone()),
            Value::Object(o) => o,
            v => return Err(bad(format!("rules must be an object, got {v}"))),
        };
        let mut r = self.clone();
        match o.get("use") {
            None => {}
            Some(Value::Null) => r.methods = Self::default().methods,
            Some(u) => r.methods = methods_from_json(u)?,
        }
        match o.get("countries") {
            None => {}
            Some(Value::Null) => r.countries.clear(),
            Some(Value::Array(a)) => r.countries = a.iter().map(CountryRules::from_json).collect::<Result<_, _>>()?,
            Some(one) => r.countries = vec![CountryRules::from_json(one)?],
        }
        r.settings.set_all(o, &["use", "countries"])?;
        r.validate()?;
        Ok(r)
    }

    /// These rules as JSON, what is set only; [`from_json`](Self::from_json) reads it back.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        m.insert("use".into(), json!(self.methods));
        if let Value::Object(s) = self.settings.to_json() {
            m.extend(s);
        }
        if !self.countries.is_empty() {
            m.insert("countries".into(), Value::Array(self.countries.iter().map(CountryRules::to_json).collect()));
        }
        Value::Object(m)
    }

    /// Checks names and ranges. Done by every entry point; call it to check early.
    pub fn validate(&self) -> Result<(), PrayerError> {
        check_order(&self.methods)?;
        self.settings.validate()?;
        let mut seen: Vec<&str> = Vec::new();
        for c in &self.countries {
            if c.codes.is_empty() {
                return Err(bad("a country entry has no code"));
            }
            for code in &c.codes {
                check_country_code(code)?;
                if seen.contains(&code.as_str()) {
                    return Err(bad(format!("country {code} is given twice in countries")));
                }
                seen.push(code);
            }
            if !c.methods.is_empty() {
                check_order(&c.methods)?;
            }
            c.settings.validate()?;
            c.settings.over(&self.settings).validate()?;
        }
        let moonsighting = Method::Preset(MethodPreset::MoonsightingCommittee);
        let used = |own: &[Method]| own.contains(&moonsighting);
        let general = used(&self.methods);
        if self.settings.shafaq.is_some() && !general && !self.countries.iter().any(|c| used(&c.methods)) {
            return Err(bad("shafaq belongs to the \"moonsighting\" method, and use does not name it"));
        }
        for c in &self.countries {
            let here = if c.methods.is_empty() { general } else { used(&c.methods) };
            if c.settings.shafaq.is_some() && !here {
                return Err(bad(format!("shafaq belongs to the \"moonsighting\" method, not used in {}", c.codes.join(", "))));
            }
        }
        Ok(())
    }

    /// The methods and settings for a country (upper-case code).
    pub(crate) fn for_country(&self, cc: Option<&str>) -> (&[Method], Settings) {
        let entry = cc.and_then(|cc| self.countries.iter().find(|c| c.codes.iter().any(|x| x == cc)));
        match entry {
            None => (&self.methods, self.settings),
            Some(c) => (
                if c.methods.is_empty() { &self.methods } else { &c.methods },
                c.settings.over(&self.settings),
            ),
        }
    }
}

/// A method after one that covers every place, or named twice, can never be used.
fn check_order(methods: &[Method]) -> Result<(), PrayerError> {
    if methods.is_empty() {
        return Err(bad("use is empty: name at least one method"));
    }
    for (i, m) in methods.iter().enumerate() {
        if let Method::Authority(id) = m {
            if !authority::ids().contains(id) {
                return Err(bad(format!("unknown authority {id:?}")));
            }
        }
        if methods[..i].contains(m) {
            return Err(bad(format!("{:?} is named twice in use", m.as_str())));
        }
        if i > 0 && matches!(methods[i - 1], Method::Preset(_)) {
            return Err(bad(format!(
                "{:?} would never be used: {:?} before it covers every place", m.as_str(), methods[i - 1].as_str()
            )));
        }
    }
    Ok(())
}

/// ISO 3166-1 alpha-2, and XK (Kosovo, user-assigned).
const COUNTRY_CODES: &str = "AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT \
BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CU CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR \
GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IR IS IT JE JM JO JP KE KG KH \
KI KM KN KP KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ \
NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ \
SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF \
WS XK YE YT ZA ZM ZW";

/// Whether `code` (upper case) is a country code.
pub(crate) fn check_country_code(code: &str) -> Result<(), PrayerError> {
    // Sorted, three bytes each with the space.
    let (mut lo, mut hi) = (0, (COUNTRY_CODES.len() + 1) / 3);
    while lo < hi && code.len() == 2 {
        let mid = (lo + hi) / 2;
        match COUNTRY_CODES.as_bytes()[mid * 3..mid * 3 + 2].cmp(code.as_bytes()) {
            std::cmp::Ordering::Equal => return Ok(()),
            std::cmp::Ordering::Less => lo = mid + 1,
            std::cmp::Ordering::Greater => hi = mid,
        }
    }
    let hint = if code == "UK" { " (the United Kingdom is \"GB\")" } else { "" };
    Err(bad(format!("{code:?} is not a country code: use two letters of ISO 3166-1, like \"MA\"{hint}")))
}

/// A full set of parameters: a preset's, with the settings applied. What the astronomical solver runs on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Config {
    pub fajr_angle: f64,
    pub isha_angle: f64,
    pub isha_interval: Option<f64>,
    pub ramadan_isha_interval: Option<f64>,
    pub maghrib_angle: Option<f64>,
    pub shadow: f64,
    pub sunrise_dip: f64,
    pub sunset_dip: f64,
    pub elevation: bool,
    pub elevation_on_twilight: bool,
    pub elevation_coeff: f64,
    pub high_latitude: HighLatitudeRule,
    pub rounding: [RoundingMode; 6],
    pub method_offsets: [f64; 6],
    /// Added to isha in Ramadan, when its interval there is the user's own.
    pub ramadan_isha_shift: f64,
    pub offsets: [f64; 6],
    pub moonsighting: bool,
    pub shafaq: Shafaq,
}

impl Config {
    pub(crate) fn preset(p: MethodPreset) -> Self {
        let mut c = Self {
            fajr_angle: 18.0,
            isha_angle: 17.0,
            isha_interval: None,
            ramadan_isha_interval: None,
            maghrib_angle: None,
            shadow: 1.0,
            sunrise_dip: 0.8333,
            sunset_dip: 0.8333,
            elevation: true,
            elevation_on_twilight: false,
            elevation_coeff: 0.0347,
            high_latitude: HighLatitudeRule::AngleBased,
            rounding: [RoundingMode::Nearest; 6],
            method_offsets: [0.0; 6],
            ramadan_isha_shift: 0.0,
            offsets: [0.0; 6],
            moonsighting: false,
            shafaq: Shafaq::General,
        };
        let mut angles = |f: f64, i: f64| {
            c.fajr_angle = f;
            c.isha_angle = i;
        };
        match p {
            MethodPreset::Mwl | MethodPreset::Algeria => {}
            MethodPreset::Isna => angles(15.0, 15.0),
            MethodPreset::Egypt => angles(19.5, 17.5),
            MethodPreset::Karachi | MethodPreset::Tunisia => angles(18.0, 18.0),
            MethodPreset::Kuwait => angles(18.0, 17.5),
            MethodPreset::France => angles(12.0, 12.0),
            MethodPreset::Russia => angles(16.0, 15.0),
            MethodPreset::Jakim | MethodPreset::Kemenag => angles(20.0, 18.0),
            MethodPreset::Morocco => angles(19.0, 17.0),
            MethodPreset::UmmAlQura => {
                c.fajr_angle = 18.5;
                c.isha_interval = Some(90.0);
                c.ramadan_isha_interval = Some(120.0);
            }
            MethodPreset::Qatar => c.isha_interval = Some(90.0),
            MethodPreset::Gulf => {
                c.fajr_angle = 19.5;
                c.isha_interval = Some(90.0);
            }
            MethodPreset::Dubai => {
                angles(18.2, 18.2);
                c.method_offsets = [0.0, -3.0, 3.0, 0.0, 3.0, 0.0];
            }
            MethodPreset::Singapore => {
                angles(20.0, 18.0);
                c.method_offsets = [0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
            }
            MethodPreset::TurkeyDiyanet => c.method_offsets = [0.0, -7.0, 5.0, 4.0, 7.0, 0.0],
            MethodPreset::MoonsightingCommittee => {
                angles(18.0, 18.0);
                c.moonsighting = true;
                c.method_offsets = [0.0, 0.0, 5.0, 0.0, 3.0, 0.0];
            }
            MethodPreset::Portugal => {
                c.isha_interval = Some(77.0);
                c.method_offsets = [0.0, 0.0, 0.0, 0.0, 3.0, 0.0];
            }
            MethodPreset::Jordan => {
                angles(18.0, 18.0);
                c.method_offsets = [0.0, 0.0, 0.0, 0.0, 5.0, 0.0];
            }
        }
        c
    }

    pub(crate) fn apply(mut self, s: &Settings) -> Self {
        macro_rules! take { ($($f:ident),+) => { $(if let Some(v) = s.$f { self.$f = v; })+ } }
        take!(fajr_angle, high_latitude, elevation, elevation_on_twilight, elevation_coeff, sunrise_dip, sunset_dip, shafaq);
        if let Some(a) = s.isha_angle {
            self.isha_angle = a;
            self.isha_interval = None;
            self.ramadan_isha_interval = None;
        }
        if s.isha_interval.is_some() {
            self.isha_interval = s.isha_interval;
            self.ramadan_isha_interval = None; // yours holds all year, unless you set Ramadan's too
        }
        if s.ramadan_isha_interval.is_some() {
            self.ramadan_isha_interval = s.ramadan_isha_interval;
        }
        if s.maghrib_angle.is_some() {
            self.maghrib_angle = s.maghrib_angle;
        }
        if let Some(a) = s.asr {
            self.shadow = a.shadow();
        }
        if s.method_offsets == Some(false) {
            self.method_offsets = [0.0; 6];
        }
        // An interval you set is counted from the maghrib shown, so the minutes the method adds to maghrib count
        // for isha too; those it adds to isha belong to its own way of finding it.
        if s.isha_interval.is_some() {
            self.method_offsets[5] = self.method_offsets[4];
        }
        if s.ramadan_isha_interval.is_some() {
            self.ramadan_isha_shift = self.method_offsets[4] - self.method_offsets[5];
        }
        for i in 0..6 {
            if let Some(r) = s.rounding.0[i] {
                self.rounding[i] = r;
            }
            self.offsets[i] = s.offsets.0[i].unwrap_or(0.0);
        }
        self
    }

    pub(crate) fn elevation_dip(&self, elevation_m: f64) -> f64 {
        if !self.elevation || elevation_m <= 0.0 { 0.0 } else { self.elevation_coeff * elevation_m.sqrt() }
    }
}

/// A region whose rule differs from its country's.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RegionRule {
    /// The region's or city's name in English.
    pub name: String,
    /// Its official name in Arabic, when the source gives one.
    pub name_ar: Option<String>,
    /// The method used there, when it is another one.
    pub method: Option<String>,
    /// What differs there, with its value there: the names of [`Applied`]'s fields, and for official rules also
    /// `reference` (the point the authority computes from), `solar_year` (the year whose sun it uses; `null`: the
    /// day's own) and `fixed` (a time that is the same all year).
    pub changes: Map<String, Value>,
}

/// The rule in effect at a place or in a country: the method, with your settings applied.
///
/// It describes the rule; it is not a full recipe. Official rules also have details no parameter shows (the
/// reference points of Malaysia's zones, the altitudes of Moroccan cities, Diyanet's rules above 44.5°N).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[non_exhaustive]
pub struct Applied {
    /// `"calibrated"`, an authority's id or a preset's name.
    pub method: String,
    /// The country code, when known.
    pub country: Option<String>,
    /// Degrees of the sun below the horizon at fajr.
    pub fajr_angle: f64,
    /// The same at isha; `None` when isha is an interval all year.
    pub isha_angle: Option<f64>,
    /// Minutes from maghrib to isha, when isha is an interval.
    pub isha_interval: Option<f64>,
    /// The same in Ramadan, when it differs.
    pub ramadan_isha_interval: Option<f64>,
    /// Degrees of the sun below the horizon at maghrib; `None`: sunset.
    pub maghrib_angle: Option<f64>,
    /// Shadow length at which asr begins.
    pub asr: Asr,
    /// Fajr and isha where the sun does not reach their angle.
    pub high_latitude: HighLatitudeRule,
    /// Rounding of each time.
    pub rounding: Each<RoundingMode>,
    /// Your minutes.
    pub offsets: Each<f64>,
    /// The method's own minutes (0 when `method_offsets` is off).
    pub method_offsets: Each<f64>,
    /// Minutes the method adds in Ramadan to maghrib, and to an isha counted from it.
    pub ramadan_method_offset: f64,
    /// Whether the place's elevation counts.
    pub elevation: bool,
    /// Degrees of the sun's centre below the horizon at sunrise, before elevation.
    pub sunrise_dip: f64,
    /// The same at sunset.
    pub sunset_dip: f64,
    /// Twilight of the Moonsighting Committee's isha; `None` for other methods.
    pub shafaq: Option<Shafaq>,
    /// Where the night ends.
    pub midnight_rule: MidnightRule,
    /// Times that are the same all year (`"HH:MM"` by prayer), if any.
    pub fixed: Map<String, Value>,
    /// The settings you set yourself.
    pub custom: Vec<String>,
    /// For a country: every region whose rule differs. For a place: the one applied there, if any.
    pub exceptions: Vec<RegionRule>,
}

/// A value for each of the six times.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Each<T> {
    /// Fajr.
    pub fajr: T,
    /// Sunrise.
    pub sunrise: T,
    /// Dhuhr.
    pub dhuhr: T,
    /// Asr.
    pub asr: T,
    /// Maghrib.
    pub maghrib: T,
    /// Isha.
    pub isha: T,
}

impl<T: Copy> From<[T; 6]> for Each<T> {
    fn from(v: [T; 6]) -> Self {
        Self { fajr: v[0], sunrise: v[1], dhuhr: v[2], asr: v[3], maghrib: v[4], isha: v[5] }
    }
}

impl Applied {
    pub(crate) fn from_config(method: &str, country: Option<&str>, c: &Config, s: &Settings) -> Self {
        let custom = match s.to_json() {
            Value::Object(m) => m.keys().cloned().collect(),
            _ => Vec::new(),
        };
        Self {
            method: method.into(),
            country: country.map(Into::into),
            fajr_angle: c.fajr_angle,
            isha_angle: c.isha_interval.is_none().then_some(c.isha_angle),
            isha_interval: c.isha_interval,
            ramadan_isha_interval: c.ramadan_isha_interval.filter(|_| c.ramadan_isha_interval != c.isha_interval),
            maghrib_angle: c.maghrib_angle,
            asr: Asr::from_shadow(c.shadow),
            high_latitude: c.high_latitude,
            rounding: c.rounding.into(),
            offsets: c.offsets.into(),
            method_offsets: c.method_offsets.into(),
            ramadan_method_offset: 0.0,
            elevation: c.elevation,
            sunrise_dip: c.sunrise_dip,
            sunset_dip: c.sunset_dip,
            shafaq: c.moonsighting.then_some(c.shafaq),
            midnight_rule: s.midnight_rule.unwrap_or_default(),
            fixed: Map::new(),
            custom,
            exceptions: Vec::new(),
        }
    }

    /// Everything, as a JSON object.
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }

    /// What differs in `other`, with its values.
    pub(crate) fn changes_to(&self, other: &Self) -> Map<String, Value> {
        let (Value::Object(a), Value::Object(b)) = (self.to_json(), other.to_json()) else { return Map::new() };
        let mut out = Map::new();
        for (k, v) in b {
            if matches!(k.as_str(), "exceptions" | "custom" | "method" | "country") || a.get(&k) == Some(&v) {
                continue;
            }
            let v = match (a.get(&k), v) {
                (Some(Value::Object(x)), Value::Object(y)) => {
                    Value::Object(y.into_iter().filter(|(p, v)| x.get(p) != Some(v)).collect())
                }
                (_, v) => v,
            };
            out.insert(k, v);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn country_codes_are_sorted_and_found() {
        let all: Vec<_> = COUNTRY_CODES.split(' ').collect();
        assert!(all.windows(2).all(|w| w[0] < w[1]) && all.iter().all(|c| c.len() == 2));
        assert_eq!(all.len(), 250); // 249 of ISO 3166-1, and XK
        assert!(all.iter().all(|c| check_country_code(c).is_ok()));
        for c in ["", "A", "AA", "ZZ", "UK", "MAR", "ma", "é"] {
            assert!(check_country_code(c).is_err(), "{c}");
        }
    }
}
