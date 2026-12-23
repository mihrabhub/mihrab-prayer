// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! UniFFI bindings for Kotlin (Android) and Swift (iOS / macOS): the Rust engine with typed records, no JSON.

#![cfg_attr(test, deny(missing_docs))]

use std::collections::HashMap;
use std::sync::Arc;

use chrono::NaiveDate;
use mihrab_prayer::{
    Applied, Asr, BatchScheduleResult, CalculationSource, Comparison, CountryRules, Each, HighLatitudeRule, Location, Method,
    MidnightRule, Night, PerPrayer, PrayerDay, PrayerEngine, PrayerError, PrayerInstant, PreparedLocation, RoundingMode, Rules,
    Settings, Shafaq,
};

uniffi::setup_scaffolding!();

/// Wrong input: a bad place, date or rule, or a place no method covers.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum MobilePrayerError {
    /// The reason, in English.
    #[error("{0}")]
    Message(String),
}

impl From<PrayerError> for MobilePrayerError {
    fn from(e: PrayerError) -> Self {
        Self::Message(e.to_string())
    }
}

type Res<T> = Result<T, MobilePrayerError>;

fn error(m: impl Into<String>) -> MobilePrayerError {
    MobilePrayerError::Message(m.into())
}

fn make_date(year: i32, month: u32, day: u32) -> Res<NaiveDate> {
    NaiveDate::from_ymd_opt(year, month, day).ok_or_else(|| error(format!("there is no such day: {year:04}-{month:02}-{day:02}")))
}

fn parse_date(s: &str) -> Res<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| error(format!("{s:?} is not a date: use YYYY-MM-DD")))
}

// Swift reads `.none` on an optional as nil, so no case here has that name.
/// An enum that goes to the core's and back by its name there.
macro_rules! names {
    ($t:ident, $core:ident, { $($v:ident => $name:literal),+ }) => {
        impl $t {
            fn name(self) -> &'static str {
                match self { $(Self::$v => $name),+ }
            }
            fn named(name: &str) -> Self {
                match name { $($name => Self::$v,)+ other => unreachable!("{other} is missing in the mobile binding") }
            }
        }
        impl From<$t> for $core {
            fn from(v: $t) -> Self {
                $core::parse(v.name()).expect("a name of the core")
            }
        }
        impl From<$core> for $t {
            fn from(v: $core) -> Self {
                Self::named(v.as_str())
            }
        }
    };
}

/// A method that computes prayer times.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MobileMethod {
    /// The official rule of the calibrated countries; covers those only.
    Calibrated,
    /// The official body of the place, where there is one.
    LocalAuthority,
    /// Diyanet, Turkey.
    Diyanet,
    /// Spiritual Administration of Muslims of Tatarstan.
    DumRt,
    /// Islamic Community in Bosnia and Herzegovina.
    TakvimIzbih,
    /// Muslim World League (18° / 17°).
    Mwl,
    /// Islamic Society of North America (15° / 15°).
    Isna,
    /// Egyptian General Authority of Survey (19.5° / 17.5°).
    Egypt,
    /// Umm Al-Qura University, Makkah (18.5° / 90 min, 120 in Ramadan).
    UmmAlQura,
    /// University of Islamic Sciences, Karachi (18° / 18°).
    Karachi,
    /// Dubai (18.2° / 18.2°).
    Dubai,
    /// Qatar (18° / 90 min).
    Qatar,
    /// Kuwait (18° / 17.5°).
    Kuwait,
    /// Singapore, MUIS (20° / 18°).
    Singapore,
    /// Diyanet's angles (18° / 17°) and temkin; its full model is `Diyanet`.
    TurkeyDiyanet,
    /// Moonsighting Committee Worldwide (seasonal twilight).
    Moonsighting,
    /// Gulf region (19.5° / 90 min).
    Gulf,
    /// Union des Organisations Islamiques de France (12° / 12°).
    France,
    /// Spiritual Administration of Muslims of Russia (16° / 15°).
    Russia,
    /// JAKIM, Malaysia (20° / 18°).
    Jakim,
    /// Kemenag, Indonesia (20° / 18°).
    Kemenag,
    /// Tunisia (18° / 18°).
    Tunisia,
    /// Algeria (18° / 17°).
    Algeria,
    /// Morocco (19° / 17°).
    Morocco,
    /// Comunidade Islâmica de Lisboa, Portugal (18° / 77 min).
    Portugal,
    /// Ministry of Awqaf, Jordan (18° / 18°).
    Jordan,
}
names!(MobileMethod, Method, { Calibrated => "calibrated", LocalAuthority => "local_authority", Diyanet => "diyanet", DumRt => "dum-rt", TakvimIzbih => "takvim-izbih", Mwl => "mwl", Isna => "isna", Egypt => "egypt", UmmAlQura => "umm_al_qura", Karachi => "karachi", Dubai => "dubai", Qatar => "qatar", Kuwait => "kuwait", Singapore => "singapore", TurkeyDiyanet => "turkey_diyanet", Moonsighting => "moonsighting", Gulf => "gulf", France => "france", Russia => "russia", Jakim => "jakim", Kemenag => "kemenag", Tunisia => "tunisia", Algeria => "algeria", Morocco => "morocco", Portugal => "portugal", Jordan => "jordan" });

/// Fajr and isha where the sun does not reach their angle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MobileHighLatitude {
    /// The angle divided by 60, as a part of the night.
    AngleBased,
    /// One seventh of the night.
    OneSeventh,
    /// Half of the night.
    MiddleOfTheNight,
    /// The twilight of latitude 48.5°.
    NearestLatitude,
    /// No time (`none` in the other languages).
    NoTime,
}
names!(MobileHighLatitude, HighLatitudeRule, { AngleBased => "angle_based", OneSeventh => "one_seventh", MiddleOfTheNight => "middle_of_the_night", NearestLatitude => "nearest_latitude", NoTime => "none" });

/// How a time is rounded to the minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MobileRounding {
    /// To the nearest minute.
    Nearest,
    /// Up.
    Ceil,
    /// Down.
    Floor,
    /// Not rounded: it keeps its seconds (`none` in the other languages).
    KeepSeconds,
}
names!(MobileRounding, RoundingMode, { Nearest => "nearest", Ceil => "ceil", Floor => "floor", KeepSeconds => "none" });

/// Twilight of isha in the `Moonsighting` method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MobileShafaq {
    /// Between the red and the white.
    General,
    /// Red.
    Ahmer,
    /// White.
    Abyad,
}
names!(MobileShafaq, Shafaq, { General => "general", Ahmer => "ahmer", Abyad => "abyad" });

/// Where the night ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum MobileMidnight {
    /// At the next day's fajr.
    MaghribToFajr,
    /// At the next day's sunrise.
    MaghribToSunrise,
}
names!(MobileMidnight, MidnightRule, { MaghribToFajr => "maghrib_to_fajr", MaghribToSunrise => "maghrib_to_sunrise" });

/// When asr begins, by the length of a shadow.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum MobileAsr {
    /// One length.
    Shafii,
    /// One length, as Shafii.
    Maliki,
    /// One length, as Shafii.
    Hanbali,
    /// Two lengths: a later asr.
    Hanafi,
    /// Your own length.
    Shadow {
        /// 0.5 to 3.
        length: f64,
    },
}

impl From<MobileAsr> for Asr {
    fn from(a: MobileAsr) -> Self {
        match a {
            MobileAsr::Shafii | MobileAsr::Maliki | MobileAsr::Hanbali => Asr::Shafii,
            MobileAsr::Hanafi => Asr::Hanafi,
            MobileAsr::Shadow { length } => Asr::Shadow(length),
        }
    }
}

impl From<Asr> for MobileAsr {
    fn from(a: Asr) -> Self {
        match a {
            Asr::Shafii => Self::Shafii,
            Asr::Hanafi => Self::Hanafi,
            other => Self::Shadow { length: other.shadow() },
        }
    }
}

macro_rules! by_prayer {
    ($(#[doc = $doc:literal])+ $name:ident, $t:ty, $core:ty) => {
        $(#[doc = $doc])+
        #[derive(Debug, Clone, PartialEq, uniffi::Record)]
        pub struct $name {
            /// For the prayers that have no value of their own here.
            #[uniffi(default = None)]
            pub all: Option<$t>,
            /// Fajr.
            #[uniffi(default = None)]
            pub fajr: Option<$t>,
            /// Sunrise.
            #[uniffi(default = None)]
            pub sunrise: Option<$t>,
            /// Dhuhr.
            #[uniffi(default = None)]
            pub dhuhr: Option<$t>,
            /// Asr.
            #[uniffi(default = None)]
            pub asr: Option<$t>,
            /// Maghrib.
            #[uniffi(default = None)]
            pub maghrib: Option<$t>,
            /// Isha.
            #[uniffi(default = None)]
            pub isha: Option<$t>,
        }

        impl $name {
            fn to_core(&self) -> PerPrayer<$core> {
                let set: [fn(PerPrayer<$core>, $core) -> PerPrayer<$core>; 6] =
                    [PerPrayer::fajr, PerPrayer::sunrise, PerPrayer::dhuhr, PerPrayer::asr, PerPrayer::maghrib, PerPrayer::isha];
                let own = [self.fajr, self.sunrise, self.dhuhr, self.asr, self.maghrib, self.isha];
                own.iter().zip(set).fold(PerPrayer::default(), |p, (v, set)| match v.or(self.all) {
                    Some(v) => set(p, v.into()),
                    None => p,
                })
            }

            fn from_core(v: [Option<$core>; 6]) -> Self {
                let [fajr, sunrise, dhuhr, asr, maghrib, isha] = v.map(|x| x.map(Into::into));
                Self { all: None, fajr, sunrise, dhuhr, asr, maghrib, isha }
            }
        }
    };
}
by_prayer!(
    /// Minutes for some prayers, or for `all`.
    MobileMinutes, f64, f64
);
by_prayer!(
    /// Rounding for some prayers, or for `all`; the others keep the method's.
    MobileRoundingByPrayer, MobileRounding, RoundingMode
);

/// A place to compute prayer times for.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobileLocation {
    /// Degrees, north positive.
    pub latitude: f64,
    /// Degrees, east positive.
    pub longitude: f64,
    /// IANA name, e.g. "Africa/Casablanca".
    pub time_zone: String,
    /// Two-letter ISO code, e.g. "MA". The official rules need it.
    #[uniffi(default = None)]
    pub country_code: Option<String>,
    /// City name; a few official rules use it to recognise a city.
    #[uniffi(default = None)]
    pub city_name: Option<String>,
    /// The city name in Latin letters, used the same way.
    #[uniffi(default = None)]
    pub ascii_name: Option<String>,
    /// An identifier of the city, used the same way.
    #[uniffi(default = None)]
    pub city_id: Option<String>,
    /// Height above sea level in metres.
    #[uniffi(default = 0.0)]
    pub elevation_m: f64,
}

impl MobileLocation {
    fn to_core(&self) -> Location {
        let mut loc = Location::new(self.latitude, self.longitude, self.time_zone.clone()).with_elevation(self.elevation_m);
        if let Some(c) = &self.country_code {
            loc = loc.with_country(c.clone());
        }
        if let Some(c) = &self.city_name {
            loc = loc.with_city(c.clone());
        }
        if let Some(a) = &self.ascii_name {
            loc = loc.with_ascii_name(a.clone());
        }
        if let Some(id) = &self.city_id {
            loc = loc.with_city_id(id.clone());
        }
        loc
    }
}

/// What differs in one country or several. Minutes and rounding are laid over the general ones prayer by prayer.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobileCountryRules {
    /// Two-letter country codes.
    pub codes: Vec<String>,
    /// The methods to use there, in order; none: the general ones.
    #[uniffi(default = None)]
    pub methods: Option<Vec<MobileMethod>>,
    /// Degrees of the sun below the horizon at fajr (8 to 24).
    #[uniffi(default = None)]
    pub fajr_angle: Option<f64>,
    /// Degrees of the sun below the horizon at isha (8 to 24), all year.
    #[uniffi(default = None)]
    pub isha_angle: Option<f64>,
    /// Isha this many minutes after maghrib, all year, instead of an angle. Not together with an isha angle.
    #[uniffi(default = None)]
    pub isha_interval: Option<f64>,
    /// The same in Ramadan only; the rest of the year keeps its angle or interval.
    #[uniffi(default = None)]
    pub ramadan_isha_interval: Option<f64>,
    /// Degrees of the sun below the horizon at maghrib, instead of sunset.
    #[uniffi(default = None)]
    pub maghrib_angle: Option<f64>,
    /// When asr begins.
    #[uniffi(default = None)]
    pub asr: Option<MobileAsr>,
    /// Fajr and isha where the sun does not reach their angle.
    #[uniffi(default = None)]
    pub high_latitude: Option<MobileHighLatitude>,
    /// How times are rounded to the minute.
    #[uniffi(default = None)]
    pub rounding: Option<MobileRoundingByPrayer>,
    /// Your minutes, always added (negative: earlier).
    #[uniffi(default = None)]
    pub offsets: Option<MobileMinutes>,
    /// `false` leaves out the method's own minutes.
    #[uniffi(default = None)]
    pub method_offsets: Option<bool>,
    /// Whether the place's elevation counts for sunrise and maghrib.
    #[uniffi(default = None)]
    pub elevation: Option<bool>,
    /// Whether it also counts for fajr and isha.
    #[uniffi(default = None)]
    pub elevation_on_twilight: Option<bool>,
    /// Horizon dip in degrees per square root of a metre.
    #[uniffi(default = None)]
    pub elevation_coeff: Option<f64>,
    /// Degrees of the sun's centre below the horizon at sunrise, before elevation.
    #[uniffi(default = None)]
    pub sunrise_dip: Option<f64>,
    /// The same at sunset.
    #[uniffi(default = None)]
    pub sunset_dip: Option<f64>,
    /// Twilight of isha in the `Moonsighting` method.
    #[uniffi(default = None)]
    pub shafaq: Option<MobileShafaq>,
    /// Where the night ends for its middle and last third.
    #[uniffi(default = None)]
    pub midnight_rule: Option<MobileMidnight>,
}

/// How prayer times are computed. Each setting you give is applied to whatever method computes the place, official rules
/// included; each one you leave out comes from that method.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobileRules {
    /// The methods to use, in order: the first one that covers the place computes it (`use` in the other languages).
    /// None: the official rule in the calibrated countries, the Muslim World League's method elsewhere.
    #[uniffi(default = None)]
    pub methods: Option<Vec<MobileMethod>>,
    /// What differs in some countries.
    #[uniffi(default = None)]
    pub countries: Option<Vec<MobileCountryRules>>,
    /// Degrees of the sun below the horizon at fajr (8 to 24).
    #[uniffi(default = None)]
    pub fajr_angle: Option<f64>,
    /// Degrees of the sun below the horizon at isha (8 to 24), all year.
    #[uniffi(default = None)]
    pub isha_angle: Option<f64>,
    /// Isha this many minutes after maghrib, all year, instead of an angle. Not together with an isha angle.
    #[uniffi(default = None)]
    pub isha_interval: Option<f64>,
    /// The same in Ramadan only; the rest of the year keeps its angle or interval.
    #[uniffi(default = None)]
    pub ramadan_isha_interval: Option<f64>,
    /// Degrees of the sun below the horizon at maghrib, instead of sunset.
    #[uniffi(default = None)]
    pub maghrib_angle: Option<f64>,
    /// When asr begins.
    #[uniffi(default = None)]
    pub asr: Option<MobileAsr>,
    /// Fajr and isha where the sun does not reach their angle.
    #[uniffi(default = None)]
    pub high_latitude: Option<MobileHighLatitude>,
    /// How times are rounded to the minute.
    #[uniffi(default = None)]
    pub rounding: Option<MobileRoundingByPrayer>,
    /// Your minutes, always added (negative: earlier).
    #[uniffi(default = None)]
    pub offsets: Option<MobileMinutes>,
    /// `false` leaves out the method's own minutes.
    #[uniffi(default = None)]
    pub method_offsets: Option<bool>,
    /// Whether the place's elevation counts for sunrise and maghrib.
    #[uniffi(default = None)]
    pub elevation: Option<bool>,
    /// Whether it also counts for fajr and isha.
    #[uniffi(default = None)]
    pub elevation_on_twilight: Option<bool>,
    /// Horizon dip in degrees per square root of a metre.
    #[uniffi(default = None)]
    pub elevation_coeff: Option<f64>,
    /// Degrees of the sun's centre below the horizon at sunrise, before elevation.
    #[uniffi(default = None)]
    pub sunrise_dip: Option<f64>,
    /// The same at sunset.
    #[uniffi(default = None)]
    pub sunset_dip: Option<f64>,
    /// Twilight of isha in the `Moonsighting` method.
    #[uniffi(default = None)]
    pub shafaq: Option<MobileShafaq>,
    /// Where the night ends for its middle and last third.
    #[uniffi(default = None)]
    pub midnight_rule: Option<MobileMidnight>,
}

macro_rules! settings {
    ($t:ident) => {
        impl $t {
            fn settings(&self) -> Settings {
            let mut s = Settings::new();
            s.fajr_angle = self.fajr_angle;
            s.isha_angle = self.isha_angle;
            s.isha_interval = self.isha_interval;
            s.ramadan_isha_interval = self.ramadan_isha_interval;
            s.maghrib_angle = self.maghrib_angle;
            s.asr = self.asr.map(Into::into);
            s.high_latitude = self.high_latitude.map(Into::into);
            if let Some(v) = &self.rounding { s.rounding = v.to_core(); }
            if let Some(v) = &self.offsets { s.offsets = v.to_core(); }
            s.method_offsets = self.method_offsets;
            s.elevation = self.elevation;
            s.elevation_on_twilight = self.elevation_on_twilight;
            s.elevation_coeff = self.elevation_coeff;
            s.sunrise_dip = self.sunrise_dip;
            s.sunset_dip = self.sunset_dip;
            s.shafaq = self.shafaq.map(Into::into);
            s.midnight_rule = self.midnight_rule.map(Into::into);
            s
            }
        }
    };
}
settings!(MobileRules);
settings!(MobileCountryRules);

macro_rules! from_settings {
    ($t:ident { $($k:ident: $v:expr),+ }, $s:expr) => {
        $t {
            $($k: $v,)+
            fajr_angle: $s.fajr_angle,
            isha_angle: $s.isha_angle,
            isha_interval: $s.isha_interval,
            ramadan_isha_interval: $s.ramadan_isha_interval,
            maghrib_angle: $s.maghrib_angle,
            asr: $s.asr.map(Into::into),
            high_latitude: $s.high_latitude.map(Into::into),
            rounding: $s.rounding.values().iter().any(Option::is_some).then(|| MobileRoundingByPrayer::from_core($s.rounding.values())),
            offsets: $s.offsets.values().iter().any(Option::is_some).then(|| MobileMinutes::from_core($s.offsets.values())),
            method_offsets: $s.method_offsets,
            elevation: $s.elevation,
            elevation_on_twilight: $s.elevation_on_twilight,
            elevation_coeff: $s.elevation_coeff,
            sunrise_dip: $s.sunrise_dip,
            sunset_dip: $s.sunset_dip,
            shafaq: $s.shafaq.map(Into::into),
            midnight_rule: $s.midnight_rule.map(Into::into),
        }
    };
}

fn core_methods(m: &[MobileMethod]) -> Res<Vec<Method>> {
    if m.is_empty() {
        return Err(error("methods is empty: name at least one, or leave it out"));
    }
    Ok(m.iter().map(|m| (*m).into()).collect())
}

fn mobile_methods_of(m: &[Method]) -> Vec<MobileMethod> {
    m.iter().map(|m| (*m).into()).collect()
}

impl MobileRules {
    fn to_core(&self) -> Res<Rules> {
        let mut r = Rules::default().with(self.settings());
        if let Some(m) = &self.methods {
            r.methods = core_methods(m)?;
        }
        for c in self.countries.iter().flatten() {
            r.countries.push(CountryRules {
                codes: c.codes.iter().map(|x| x.trim().to_uppercase()).collect(),
                methods: c.methods.as_deref().map(core_methods).transpose()?.unwrap_or_default(),
                settings: c.settings(),
            });
        }
        r.validate()?;
        Ok(r)
    }

    fn from_core(r: &Rules) -> Self {
        let country = |c: &CountryRules| {
            from_settings!(MobileCountryRules {
                codes: c.codes.clone(),
                methods: (!c.methods.is_empty()).then(|| mobile_methods_of(&c.methods))
            }, c.settings)
        };
        from_settings!(MobileRules {
            methods: (r.methods != Rules::default().methods).then(|| mobile_methods_of(&r.methods)),
            countries: (!r.countries.is_empty()).then(|| r.countries.iter().map(country).collect())
        }, r.settings)
    }
}

/// These rules as JSON text, to store them. It is the same in every language.
#[uniffi::export]
pub fn mobile_rules_to_json(rules: MobileRules) -> Res<String> {
    Ok(rules.to_core()?.to_json().to_string())
}

/// Rules from the JSON text `mobile_rules_to_json` wrote.
#[uniffi::export]
pub fn mobile_rules_from_json(text: String) -> Res<MobileRules> {
    let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| error(format!("not JSON: {e}")))?;
    if !v.is_object() {
        return Err(error("rules must be a JSON object"));
    }
    Ok(MobileRules::from_core(&Rules::from_json(&v)?))
}

/// One prayer's time.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobilePrayerInstant {
    /// Local time "HH:MM", or "--:--" when there is none (polar day or night).
    pub time24: String,
    /// Local time "HH:MM:SS", or "--:--:--" when there is none.
    pub time_hms: String,
    /// Minutes after the local midnight that begins the day (1440 or more: after the next midnight).
    pub minutes: Option<f64>,
    /// Unix time in milliseconds (UTC).
    pub timestamp_ms: Option<i64>,
}

impl From<PrayerInstant> for MobilePrayerInstant {
    fn from(i: PrayerInstant) -> Self {
        Self { time24: i.time24, time_hms: i.time_hms, minutes: i.minutes, timestamp_ms: i.timestamp_ms }
    }
}

impl From<MobilePrayerInstant> for PrayerInstant {
    fn from(i: MobilePrayerInstant) -> Self {
        Self { time24: i.time24, time_hms: i.time_hms, minutes: i.minutes, timestamp_ms: i.timestamp_ms }
    }
}

/// The prayer times of one day at one place.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobilePrayerDay {
    /// "YYYY-MM-DD".
    pub date: String,
    /// IANA time zone of the times.
    pub time_zone: String,
    /// What computed the day: "calibrated", "astronomical" or "authority".
    pub source: String,
    /// The authority that computed this day (e.g. "dum-rt"), if any.
    pub authority: Option<String>,
    /// Whether the day is in Ramadan.
    pub is_ramadan: bool,
    /// Fajr.
    pub fajr: MobilePrayerInstant,
    /// Sunrise (the end of fajr's time).
    pub sunrise: MobilePrayerInstant,
    /// Dhuhr.
    pub dhuhr: MobilePrayerInstant,
    /// Asr.
    pub asr: MobilePrayerInstant,
    /// Maghrib.
    pub maghrib: MobilePrayerInstant,
    /// Isha.
    pub isha: MobilePrayerInstant,
}

impl From<PrayerDay> for MobilePrayerDay {
    fn from(d: PrayerDay) -> Self {
        let (source, authority) = match d.source {
            CalculationSource::Calibrated { .. } => ("calibrated", None),
            CalculationSource::Authority { id } => ("authority", Some(id)),
            _ => ("astronomical", None),
        };
        Self {
            date: d.date,
            time_zone: d.time_zone,
            source: source.into(),
            authority,
            is_ramadan: d.is_ramadan,
            fajr: d.fajr.into(),
            sunrise: d.sunrise.into(),
            dhuhr: d.dhuhr.into(),
            asr: d.asr.into(),
            maghrib: d.maghrib.into(),
            isha: d.isha.into(),
        }
    }
}

fn days(v: Vec<PrayerDay>) -> Vec<MobilePrayerDay> {
    v.into_iter().map(Into::into).collect()
}

/// The six times of a day in order: fajr, sunrise, dhuhr, asr, maghrib, isha.
#[uniffi::export]
pub fn mobile_times(day: MobilePrayerDay) -> Vec<MobilePrayerInstant> {
    vec![day.fajr, day.sunrise, day.dhuhr, day.asr, day.maghrib, day.isha]
}

/// An imsak time, `minutes` before fajr: from 0 to 20, and the sign does not matter. It is for products that show such a
/// time; the fast begins at fajr.
#[uniffi::export]
pub fn mobile_imsak(day: MobilePrayerDay, minutes: f64) -> Res<MobilePrayerInstant> {
    let d = PrayerDay {
        date: day.date,
        time_zone: day.time_zone,
        source: CalculationSource::Astronomical,
        is_ramadan: day.is_ramadan,
        fajr: day.fajr.into(),
        sunrise: day.sunrise.into(),
        dhuhr: day.dhuhr.into(),
        asr: day.asr.into(),
        maghrib: day.maghrib.into(),
        isha: day.isha.into(),
    };
    Ok(d.imsak(minutes)?.into())
}

/// One night, from maghrib to the next day's fajr (or sunrise, by `midnight_rule`).
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobileNight {
    /// "YYYY-MM-DD": the day whose maghrib begins the night.
    pub date: String,
    /// Maghrib of that day.
    pub start: MobilePrayerInstant,
    /// The middle of the night.
    pub middle: MobilePrayerInstant,
    /// The start of the last third.
    pub last_third: MobilePrayerInstant,
    /// The next day's fajr (or sunrise).
    pub end: MobilePrayerInstant,
    /// Length in minutes.
    pub duration_minutes: f64,
}

impl From<Night> for MobileNight {
    fn from(n: Night) -> Self {
        Self {
            date: n.date,
            start: n.start.into(),
            middle: n.middle.into(),
            last_third: n.last_third.into(),
            end: n.end.into(),
            duration_minutes: n.duration_minutes,
        }
    }
}

/// A region whose rule differs from its country's.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobileRegionRule {
    /// The region's or city's name in English.
    pub name: String,
    /// Its official name in Arabic, when the source gives one.
    pub name_ar: Option<String>,
    /// The method used there, when it is another one.
    pub method: Option<String>,
    /// What differs there, by the setting's name, with its value there as JSON text.
    pub changes: HashMap<String, String>,
}

/// The rule in effect at a place or in a country: the method that covers it, with your settings applied.
///
/// It describes the rule and is not a full recipe: official rules also have details no parameter shows.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobileApplied {
    /// The method used.
    pub method: MobileMethod,
    /// The country code, when known.
    pub country: Option<String>,
    /// Degrees at fajr.
    pub fajr_angle: f64,
    /// Degrees at isha; none when isha is an interval all year.
    pub isha_angle: Option<f64>,
    /// Minutes from maghrib to isha, when isha is an interval.
    pub isha_interval: Option<f64>,
    /// The same in Ramadan, when it differs.
    pub ramadan_isha_interval: Option<f64>,
    /// Degrees at maghrib; none: sunset.
    pub maghrib_angle: Option<f64>,
    /// When asr begins.
    pub asr: MobileAsr,
    /// Fajr and isha where the sun does not reach their angle.
    pub high_latitude: MobileHighLatitude,
    /// Rounding of each prayer.
    pub rounding: MobileRoundingByPrayer,
    /// Your minutes.
    pub offsets: MobileMinutes,
    /// The method's own minutes.
    pub method_offsets: MobileMinutes,
    /// Minutes the method adds to maghrib in Ramadan.
    pub ramadan_method_offset: f64,
    /// Whether the place's elevation counts.
    pub elevation: bool,
    /// Degrees of the sun's centre below the horizon at sunrise.
    pub sunrise_dip: f64,
    /// The same at sunset.
    pub sunset_dip: f64,
    /// Twilight of isha, in the `Moonsighting` method.
    pub shafaq: Option<MobileShafaq>,
    /// Where the night ends.
    pub midnight_rule: MobileMidnight,
    /// Times that are the same all year ("HH:MM"), by prayer.
    pub fixed: HashMap<String, String>,
    /// The names of the settings you set yourself.
    pub custom: Vec<String>,
    /// For a country: every region whose rule differs. For a place: the one applied there, if any.
    pub exceptions: Vec<MobileRegionRule>,
    /// Everything, as JSON text.
    pub json: String,
}

fn six<T>(e: Each<T>) -> [Option<T>; 6] {
    [e.fajr, e.sunrise, e.dhuhr, e.asr, e.maghrib, e.isha].map(Some)
}

impl From<Applied> for MobileApplied {
    fn from(a: Applied) -> Self {
        Self {
            json: a.to_json().to_string(),
            method: MobileMethod::named(&a.method),
            country: a.country,
            fajr_angle: a.fajr_angle,
            isha_angle: a.isha_angle,
            isha_interval: a.isha_interval,
            ramadan_isha_interval: a.ramadan_isha_interval,
            maghrib_angle: a.maghrib_angle,
            asr: a.asr.into(),
            high_latitude: a.high_latitude.into(),
            rounding: MobileRoundingByPrayer::from_core(six(a.rounding)),
            offsets: MobileMinutes::from_core(six(a.offsets)),
            method_offsets: MobileMinutes::from_core(six(a.method_offsets)),
            ramadan_method_offset: a.ramadan_method_offset,
            elevation: a.elevation,
            sunrise_dip: a.sunrise_dip,
            sunset_dip: a.sunset_dip,
            shafaq: a.shafaq.map(Into::into),
            midnight_rule: a.midnight_rule.into(),
            fixed: a.fixed.into_iter().map(|(k, v)| (k, v.as_str().unwrap_or_default().to_owned())).collect(),
            custom: a.custom,
            exceptions: a
                .exceptions
                .into_iter()
                .map(|e| MobileRegionRule {
                    name: e.name,
                    name_ar: e.name_ar,
                    method: e.method,
                    changes: e.changes.into_iter().map(|(k, v)| (k, v.to_string())).collect(),
                })
                .collect(),
        }
    }
}

/// The rule that `rules` put in effect at a place, without computing any time.
#[uniffi::export]
pub fn mobile_resolve(rules: MobileRules, location: MobileLocation) -> Res<MobileApplied> {
    Ok(rules.to_core()?.resolve(&location.to_core())?.into())
}

/// The same for a country, e.g. "MA"; its regions that differ are in `exceptions`.
#[uniffi::export]
pub fn mobile_resolve_country(rules: MobileRules, country_code: String) -> Res<MobileApplied> {
    Ok(rules.to_core()?.resolve_country(&country_code)?.into())
}

/// How one prayer compares with a table.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobilePrayerComparison {
    /// "fajr" to "isha".
    pub prayer: String,
    /// Times compared.
    pub times: u32,
    /// Percent equal to the minute.
    pub exact: f64,
    /// Percent within one minute.
    pub within1: f64,
    /// Largest difference in minutes.
    pub max_diff: i32,
    /// Mean of computed minus table, in minutes.
    pub mean_diff: f64,
}

/// One time that differs from a table.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobileDifference {
    /// "YYYY-MM-DD".
    pub date: String,
    /// "fajr" to "isha".
    pub prayer: String,
    /// The table's time.
    pub table: String,
    /// The computed time.
    pub computed: String,
    /// Computed minus table in minutes; none when nothing was computed.
    pub diff: Option<i32>,
}

/// How computed times compare with a table.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobileComparison {
    /// Days in the table.
    pub days: u32,
    /// Times compared.
    pub times: u32,
    /// Percent of all times equal to the minute.
    pub exact: f64,
    /// Percent of all times within one minute.
    pub within1: f64,
    /// Largest difference in minutes.
    pub max_diff: i32,
    /// Times in the table for which nothing was computed.
    pub not_computed: u32,
    /// Each prayer in the table.
    pub prayers: Vec<MobilePrayerComparison>,
    /// The largest differences, up to ten.
    pub worst: Vec<MobileDifference>,
}

impl From<Comparison> for MobileComparison {
    fn from(c: Comparison) -> Self {
        Self {
            days: c.days as u32,
            times: c.times as u32,
            exact: c.exact,
            within1: c.within_1,
            max_diff: c.max_diff,
            not_computed: c.not_computed as u32,
            prayers: c
                .prayers
                .into_iter()
                .map(|p| MobilePrayerComparison {
                    prayer: p.prayer,
                    times: p.times as u32,
                    exact: p.exact,
                    within1: p.within_1,
                    max_diff: p.max_diff,
                    mean_diff: p.mean_diff,
                })
                .collect(),
            worst: c
                .worst
                .into_iter()
                .map(|d| MobileDifference { date: d.date, prayer: d.prayer, table: d.table, computed: d.computed, diff: d.diff })
                .collect(),
        }
    }
}

/// A place made ready once, for computing many days fast. It never changes: `with_rules` returns another one.
#[derive(uniffi::Object)]
pub struct MobilePreparedLocation {
    inner: PreparedLocation,
}

#[uniffi::export]
impl MobilePreparedLocation {
    /// The rules this place was prepared with.
    pub fn rules(&self) -> MobileRules {
        MobileRules::from_core(self.inner.rules())
    }

    /// The rule in effect here: the method used, with your settings applied.
    pub fn applied(&self) -> MobileApplied {
        self.inner.applied().into()
    }

    /// The same place prepared with other rules.
    pub fn with_rules(&self, rules: MobileRules) -> Res<Arc<MobilePreparedLocation>> {
        Ok(Arc::new(Self { inner: self.inner.with_rules(&rules.to_core()?)? }))
    }

    /// The times of one day.
    pub fn day(&self, year: i32, month: u32, day: u32) -> Res<MobilePrayerDay> {
        Ok(self.inner.day(make_date(year, month, day)?)?.into())
    }

    /// The times of one day, from "YYYY-MM-DD".
    pub fn day_str(&self, date: String) -> Res<MobilePrayerDay> {
        Ok(self.inner.day(parse_date(&date)?)?.into())
    }

    /// Every day of a month.
    pub fn month(&self, year: i32, month: u32) -> Res<Vec<MobilePrayerDay>> {
        Ok(days(self.inner.month(year, month)?))
    }

    /// Every day of a year.
    pub fn year(&self, year: i32) -> Res<Vec<MobilePrayerDay>> {
        Ok(days(self.inner.year(year)?))
    }

    /// Every day from `start` to `end`, both "YYYY-MM-DD" and both included.
    pub fn range(&self, start: String, end: String) -> Res<Vec<MobilePrayerDay>> {
        Ok(days(self.inner.range(parse_date(&start)?, parse_date(&end)?)?))
    }

    /// The night that begins at this day's maghrib: its middle and its last third.
    pub fn night(&self, year: i32, month: u32, day: u32) -> Res<MobileNight> {
        Ok(self.inner.night(make_date(year, month, day)?)?.into())
    }

    /// The night in progress at a moment (Unix milliseconds), or the coming one during the day. After midnight it is the
    /// night that began the evening before.
    pub fn night_at(&self, timestamp_ms: i64) -> Res<MobileNight> {
        Ok(self.inner.night_at(timestamp_ms)?.into())
    }

    /// Compares these times with a published table: CSV text whose first line names the columns,
    /// "date,fajr,sunrise,dhuhr,asr,maghrib,isha" (dates YYYY-MM-DD, times 24-hour HH:MM).
    pub fn compare(&self, table: String) -> Res<MobileComparison> {
        Ok(self.inner.compare_csv(&table)?.into())
    }
}

/// A place in a batch, with rules for it alone if it has any.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MobilePlace {
    /// The place.
    pub location: MobileLocation,
    /// Its own rules; none: the engine's.
    #[uniffi(default = None)]
    pub rules: Option<MobileRules>,
}

fn core_places(places: &[MobilePlace]) -> Res<Vec<(Location, Option<Rules>)>> {
    if places.is_empty() {
        return Err(error("the list of places is empty"));
    }
    places.iter().map(|p| Ok((p.location.to_core(), p.rules.as_ref().map(MobileRules::to_core).transpose()?))).collect()
}

fn schedules(results: Vec<BatchScheduleResult>) -> Res<Vec<Vec<MobilePrayerDay>>> {
    results.into_iter().map(|r| Ok(days(r.result?))).collect()
}

/// Computes prayer times. Make one and keep it: it is safe to use from several threads.
#[derive(uniffi::Object)]
pub struct MobilePrayerEngine {
    inner: PrayerEngine,
}

#[uniffi::export]
impl MobilePrayerEngine {
    /// An engine with these default rules. None: the calibrated countries by their official rule, the Muslim World
    /// League's method elsewhere.
    #[uniffi::constructor(default(rules = None))]
    pub fn new(rules: Option<MobileRules>) -> Res<Arc<Self>> {
        let r = rules.map(|r| r.to_core()).transpose()?.unwrap_or_default();
        Ok(Arc::new(Self { inner: PrayerEngine::new(r) }))
    }

    /// The current default rules.
    pub fn rules(&self) -> MobileRules {
        MobileRules::from_core(&self.inner.rules())
    }

    /// Replaces the default rules (safe while other threads compute). Places prepared before keep theirs.
    pub fn set_rules(&self, rules: MobileRules) -> Res<()> {
        self.inner.set_rules(rules.to_core()?);
        Ok(())
    }

    /// Whether `prepared` was prepared with rules equal to the current default rules.
    pub fn is_current(&self, prepared: Arc<MobilePreparedLocation>) -> bool {
        self.inner.is_current(&prepared.inner)
    }

    /// Makes a place ready once, to compute many days faster. `rules` are for this place, instead of the defaults.
    #[uniffi::method(default(rules = None))]
    pub fn prepare(&self, location: MobileLocation, rules: Option<MobileRules>) -> Res<Arc<MobilePreparedLocation>> {
        let rules = rules.map(|r| r.to_core()).transpose()?;
        Ok(Arc::new(MobilePreparedLocation { inner: self.inner.prepare((location.to_core(), rules))? }))
    }

    /// The times of one day at a place.
    pub fn day(&self, location: MobileLocation, year: i32, month: u32, day: u32) -> Res<MobilePrayerDay> {
        Ok(self.inner.day(&location.to_core(), make_date(year, month, day)?)?.into())
    }

    /// Every day of a month at a place.
    pub fn month(&self, location: MobileLocation, year: i32, month: u32) -> Res<Vec<MobilePrayerDay>> {
        Ok(days(self.inner.month(&location.to_core(), year, month)?))
    }

    /// Every day of a year at a place.
    pub fn year(&self, location: MobileLocation, year: i32) -> Res<Vec<MobilePrayerDay>> {
        Ok(days(self.inner.year(&location.to_core(), year)?))
    }

    /// Every day from `start` to `end`, both "YYYY-MM-DD" and both included.
    pub fn range(&self, location: MobileLocation, start: String, end: String) -> Res<Vec<MobilePrayerDay>> {
        Ok(days(self.inner.range(&location.to_core(), parse_date(&start)?, parse_date(&end)?)?))
    }

    /// One day for many places, on all CPU cores; results in the order of `places`.
    pub fn batch_day(&self, places: Vec<MobilePlace>, year: i32, month: u32, day: u32) -> Res<Vec<MobilePrayerDay>> {
        let d = make_date(year, month, day)?;
        self.inner.batch_day(&core_places(&places)?, d).into_iter().map(|r| Ok(r.result?.into())).collect()
    }

    /// A month for many places, on all CPU cores: one list of days per place.
    pub fn batch_month(&self, places: Vec<MobilePlace>, year: i32, month: u32) -> Res<Vec<Vec<MobilePrayerDay>>> {
        schedules(self.inner.batch_month(&core_places(&places)?, year, month))
    }

    /// A year for many places, on all CPU cores: one list of days per place.
    pub fn batch_year(&self, places: Vec<MobilePlace>, year: i32) -> Res<Vec<Vec<MobilePrayerDay>>> {
        schedules(self.inner.batch_year(&core_places(&places)?, year))
    }

    /// Every day from `start` to `end` ("YYYY-MM-DD", included) for many places, on all CPU cores.
    pub fn batch_range(&self, places: Vec<MobilePlace>, start: String, end: String) -> Res<Vec<Vec<MobilePrayerDay>>> {
        schedules(self.inner.batch_range(&core_places(&places)?, parse_date(&start)?, parse_date(&end)?))
    }
}

/// A method and its main parameters, for a list of choices. None: it depends on the place.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct MobileMethodInfo {
    /// The method.
    pub method: MobileMethod,
    /// Its name in JSON and in the other languages.
    pub name: String,
    /// "official" (depends on the place), "authority" or "preset".
    pub kind: String,
    /// Degrees at fajr.
    pub fajr_angle: Option<f64>,
    /// Degrees at isha.
    pub isha_angle: Option<f64>,
    /// Minutes from maghrib to isha.
    pub isha_interval: Option<f64>,
    /// The same in Ramadan, when it differs.
    pub ramadan_isha_interval: Option<f64>,
}

/// Every method, with its angles.
#[uniffi::export]
pub fn mobile_methods() -> Vec<MobileMethodInfo> {
    mihrab_prayer::methods()
        .into_iter()
        .map(|m| MobileMethodInfo {
            method: MobileMethod::named(m.name),
            name: m.name.into(),
            kind: m.kind.into(),
            fajr_angle: m.fajr_angle,
            isha_angle: m.isha_angle,
            isha_interval: m.isha_interval,
            ramadan_isha_interval: m.ramadan_isha_interval,
        })
        .collect()
}

/// Direction of the Kaaba.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileQiblaInfo {
    /// Degrees clockwise from true north.
    pub bearing_deg: f64,
    /// Distance in kilometres.
    pub distance_km: f64,
}

/// The sun at an instant.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileSolarPosition {
    /// Degrees above the horizon (negative: below).
    pub altitude_deg: f64,
    /// Declination in degrees.
    pub declination_deg: f64,
    /// Hour angle in degrees (0 at solar noon, positive after it).
    pub hour_angle_deg: f64,
}

/// Direction of the Kaaba and the distance to it.
#[uniffi::export]
pub fn mobile_qibla(latitude: f64, longitude: f64) -> Res<MobileQiblaInfo> {
    let q = mihrab_prayer::qibla(latitude, longitude)?;
    Ok(MobileQiblaInfo { bearing_deg: q.bearing_deg, distance_km: q.distance_km })
}

/// The sun at an instant (Unix milliseconds).
#[uniffi::export]
pub fn mobile_solar_position(timestamp_ms: f64, latitude: f64, longitude: f64) -> MobileSolarPosition {
    let s = mihrab_prayer::solar_position(timestamp_ms, latitude, longitude);
    MobileSolarPosition { altitude_deg: s.altitude_deg, declination_deg: s.declination_deg, hour_angle_deg: s.hour_angle_deg }
}

/// ISO codes of the countries with a calibrated official rule.
#[uniffi::export]
pub fn mobile_calibrated_countries() -> Vec<String> {
    mihrab_prayer::calibrated_countries()
}

/// Whether a country has a calibrated official rule, e.g. "MA".
#[uniffi::export]
pub fn mobile_is_calibrated_country(code: String) -> bool {
    mihrab_prayer::is_calibrated_country(&code)
}

/// Version of the engine.
#[uniffi::export]
pub fn mobile_engine_version() -> String {
    mihrab_prayer::engine_version().to_string()
}

/// Date of the calibrated country rules, ISO 8601.
#[uniffi::export]
pub fn mobile_rules_version() -> String {
    mihrab_prayer::rules_version().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn every_name_of_the_core_is_here() {
        for m in Method::all() {
            assert_eq!(Method::from(MobileMethod::from(m)), m);
        }
        for v in HighLatitudeRule::ALL { assert_eq!(HighLatitudeRule::from(MobileHighLatitude::from(v)), v); }
        for v in RoundingMode::ALL { assert_eq!(RoundingMode::from(MobileRounding::from(v)), v); }
        for v in Shafaq::ALL { assert_eq!(Shafaq::from(MobileShafaq::from(v)), v); }
        for v in MidnightRule::ALL { assert_eq!(MidnightRule::from(MobileMidnight::from(v)), v); }
        assert_eq!(mobile_methods().len(), Method::all().len());
    }

    #[test]
    fn rules_are_the_core_rules() {
        let all = json!({
            "use": ["calibrated", "moonsighting"], "fajr_angle": 16.0, "isha_interval": 80.0, "ramadan_isha_interval": 100.0,
            "maghrib_angle": 4.0, "asr": 1.5, "high_latitude": "one_seventh", "rounding": { "fajr": "floor" },
            "offsets": { "fajr": 2.0, "isha": -1.0 }, "method_offsets": false, "elevation": true, "elevation_on_twilight": true,
            "elevation_coeff": 0.03, "sunrise_dip": 0.8, "sunset_dip": 0.9, "shafaq": "ahmer", "midnight_rule": "maghrib_to_sunrise",
            "countries": [{ "code": ["FR", "BE"], "use": ["france"], "isha_angle": 13.0, "asr": "hanafi" }]
        });
        assert_eq!(all.as_object().unwrap().len(), mihrab_prayer::SETTING_NAMES.len() + 2 - 1); // no isha_angle at the top
        for v in [json!({}), all, json!({ "use": ["isna"], "isha_angle": 14.0 })] {
            let core = Rules::from_json(&v).unwrap();
            let mobile = mobile_rules_from_json(v.to_string()).unwrap();
            assert_eq!(mobile.to_core().unwrap(), core);
            assert_eq!(mobile_rules_to_json(mobile).unwrap(), core.to_json().to_string());
        }
        let every = MobileMinutes { all: Some(1.0), isha: Some(5.0), fajr: None, sunrise: None, dhuhr: None, asr: None, maghrib: None };
        assert_eq!(every.to_core().values(), [1.0, 1.0, 1.0, 1.0, 1.0, 5.0].map(Some));
    }
}
