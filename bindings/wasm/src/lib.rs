// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! WebAssembly / JavaScript / TypeScript bindings for `mihrab-prayer`.
//!
//! Build for npm with:
//! `wasm-pack build --target bundler`

use chrono::NaiveDate;
use mihrab_prayer::{Location, PrayerDay, PrayerError, Rules};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use wasm_bindgen::prelude::*;

// The types TypeScript and editors see; the functions below name them.
#[wasm_bindgen(typescript_custom_section)]
const TYPES: &str = r#"
/** The methods that `use` accepts. Each is its plain name, so `"isna"` works as well. */
export type MethodName =
  | "calibrated" | "local_authority" | "diyanet" | "dum-rt" | "takvim-izbih" | "mwl" | "isna" | "egypt" |
  "umm_al_qura" | "karachi" | "dubai" | "qatar" | "kuwait" | "singapore" | "turkey_diyanet" | "moonsighting" |
  "gulf" | "france" | "russia" | "jakim" | "kemenag" | "tunisia" | "algeria" | "morocco" | "portugal" | "jordan";
/** When asr begins. */
export type MadhhabName =
  | "shafii" | "maliki" | "hanbali" | "hanafi";
/** Fajr and isha where the sun does not reach their angle. */
export type HighLatitudeName =
  | "angle_based" | "one_seventh" | "middle_of_the_night" | "nearest_latitude" | "none";
/** How times are rounded to the minute. */
export type RoundingName =
  | "nearest" | "ceil" | "floor" | "none";
/** Twilight of isha in the `"moonsighting"` method. */
export type ShafaqName =
  | "general" | "ahmer" | "abyad";
/** Where the night ends. */
export type MidnightName =
  | "maghrib_to_fajr" | "maghrib_to_sunrise";

/** A place to compute prayer times for. */
export interface Location {
  /** Degrees, north positive. */
  latitude: number;
  /** Degrees, east positive. */
  longitude: number;
  /** IANA name, e.g. `"Africa/Casablanca"`. */
  time_zone: string;
  /** Two-letter ISO code, e.g. `"MA"`. The official rules need it. */
  country_code?: string | null;
  /** City name; a few official rules use it to recognise a city. */
  city_name?: string | null;
  /** The city name in Latin letters, used the same way. */
  ascii_name?: string | null;
  /** An identifier of the city, used the same way. */
  city_id?: string | null;
  /** Height above sea level in metres (0 by default). */
  elevation_m?: number;
}

/** A value for some prayers. */
export interface PerPrayer<T> {
  fajr?: T;
  sunrise?: T;
  dhuhr?: T;
  asr?: T;
  maghrib?: T;
  isha?: T;
}

/** Your own settings. Each is applied to whatever method computes the place, official rules included; each one left out comes from that method. */
export interface Settings {
  /** The methods to use, in order: the first one that covers the place computes it. Default `["calibrated", "mwl"]`. */
  use?: MethodName | readonly MethodName[];
  /** Degrees of the sun below the horizon at fajr (8 to 24). */
  fajr_angle?: number;
  /** Degrees of the sun below the horizon at isha (8 to 24), all year. */
  isha_angle?: number;
  /** Isha this many minutes after maghrib, all year, instead of an angle. Not together with `isha_angle`. */
  isha_interval?: number;
  /** The same in Ramadan only; the rest of the year keeps its angle or interval. */
  ramadan_isha_interval?: number;
  /** Degrees of the sun below the horizon at maghrib, instead of sunset. */
  maghrib_angle?: number;
  /** When asr begins: a madhhab, or a shadow length (0.5 to 3). */
  asr?: MadhhabName | number;
  /** Fajr and isha where the sun does not reach their angle. */
  high_latitude?: HighLatitudeName;
  /** Rounding to the minute, for all prayers or some. */
  rounding?: RoundingName | PerPrayer<RoundingName>;
  /** Your minutes, always added (negative: earlier), for all prayers or some. */
  offsets?: number | PerPrayer<number>;
  /** `false` leaves out the method's own minutes. */
  method_offsets?: boolean;
  /** Whether the place's elevation counts for sunrise and maghrib. */
  elevation?: boolean;
  /** Whether it also counts for fajr and isha. */
  elevation_on_twilight?: boolean;
  /** Horizon dip in degrees per square root of a metre. */
  elevation_coeff?: number;
  /** Degrees of the sun's centre below the horizon at sunrise, before elevation. */
  sunrise_dip?: number;
  /** The same at sunset. */
  sunset_dip?: number;
  /** Twilight of isha in the `"moonsighting"` method. */
  shafaq?: ShafaqName;
  /** Where the night ends for its middle and last third. */
  midnight_rule?: MidnightName;
}

/** What differs in one country or several. */
export interface CountryRules extends Settings {
  /** Two letters, or a list of them. */
  code: string | readonly string[];
}

/** How prayer times are computed. Every field is optional; an unknown one is an error. */
export interface Rules extends Settings {
  countries?: CountryRules | readonly CountryRules[];
}

/** One prayer's time. */
export interface PrayerInstant {
  /** Local time `"HH:MM"`, or `"--:--"` when there is none (polar day or night). */
  time24: string;
  /** Local time `"HH:MM:SS"`. */
  time_hms: string;
  /** Minutes after the local midnight that begins the day (1440 or more: after the next midnight). */
  minutes: number | null;
  /** Unix time in milliseconds: `new Date(timestamp_ms)`. */
  timestamp_ms: number | null;
}

/** The prayer times of one day at one place. */
export interface PrayerDay {
  /** `"YYYY-MM-DD"`. */
  date: string;
  time_zone: string;
  /** What computed the day. */
  source: "calibrated" | "astronomical" | "authority";
  /** The authority that computed it, e.g. `"dum-rt"`. */
  authority?: string;
  /** The country of the calibrated rule. */
  country_code?: string;
  is_ramadan: boolean;
  fajr: PrayerInstant;
  sunrise: PrayerInstant;
  dhuhr: PrayerInstant;
  asr: PrayerInstant;
  maghrib: PrayerInstant;
  isha: PrayerInstant;
}

/** One night, from maghrib to the next day's fajr (or sunrise, by `midnight_rule`). */
export interface Night {
  /** The day whose maghrib begins the night. */
  date: string;
  time_zone: string;
  start: PrayerInstant;
  middle: PrayerInstant;
  last_third: PrayerInstant;
  end: PrayerInstant;
  duration_minutes: number;
}

/** A region whose rule differs from its country's. */
export interface RegionRule {
  name: string;
  /** Its official name in Arabic, when the source gives one. */
  name_ar: string | null;
  /** The method used there, when it is another one. */
  method: string | null;
  /** What differs there, with its value there. */
  changes: Record<string, unknown>;
}

/**
 * The rule in effect at a place or in a country: the method that covers it, with your settings applied. It is not a full
 * recipe: official rules also have details no parameter shows.
 */
export interface Applied {
  /** `"calibrated"`, an authority's id or a preset's name. */
  method: MethodName;
  country: string | null;
  fajr_angle: number;
  /** `null` when isha is an interval all year. */
  isha_angle: number | null;
  isha_interval: number | null;
  /** When it differs from the rest of the year. */
  ramadan_isha_interval: number | null;
  /** `null`: sunset. */
  maghrib_angle: number | null;
  asr: MadhhabName | number;
  high_latitude: HighLatitudeName;
  rounding: Required<PerPrayer<RoundingName>>;
  offsets: Required<PerPrayer<number>>;
  /** The method's own minutes. */
  method_offsets: Required<PerPrayer<number>>;
  ramadan_method_offset: number;
  elevation: boolean;
  sunrise_dip: number;
  sunset_dip: number;
  shafaq: ShafaqName | null;
  midnight_rule: MidnightName;
  /** Times that are the same all year. */
  fixed: PerPrayer<string>;
  /** The settings you set yourself. */
  custom: string[];
  /** For a country: every region whose rule differs. For a place: the one applied there, if any. */
  exceptions: RegionRule[];
}

/** How computed times compare with a table. */
export interface Comparison {
  days: number;
  times: number;
  /** Percent of all times equal to the minute. */
  exact: number;
  /** Percent of all times within one minute. */
  within_1: number;
  max_diff: number;
  not_computed: number;
  prayers: { prayer: string; times: number; exact: number; within_1: number; max_diff: number; mean_diff: number }[];
  /** The largest differences, up to ten. */
  worst: { date: string; prayer: string; table: string; computed: string; diff: number | null }[];
}

/** A method and its main parameters, for a list of choices. `null`: it depends on the place. */
export interface MethodInfo {
  name: MethodName;
  kind: "official" | "authority" | "preset";
  fajr_angle: number | null;
  isha_angle: number | null;
  isha_interval: number | null;
  ramadan_isha_interval: number | null;
}

/** A place in a batch: a location, or a location with its own rules. */
export type Place = Location | readonly [Location, Rules | null | undefined];

/** Direction of the Kaaba. */
export interface QiblaInfo {
  /** Degrees clockwise from true north. */
  bearing_deg: number;
  distance_km: number;
}

/** The sun at an instant. */
export interface SolarPosition {
  /** Degrees above the horizon (negative: below). */
  altitude_deg: number;
  declination_deg: number;
  /** 0 at solar noon, positive after it. */
  hour_angle_deg: number;
}
"#;

type Js = Result<JsValue, JsValue>;

fn error(message: impl AsRef<str>) -> JsValue {
    js_sys::Error::new(message.as_ref()).into()
}

fn err(e: PrayerError) -> JsValue {
    error(e.to_string())
}

fn to_js<T: Serialize>(v: &T) -> Js {
    // Plain objects, not `Map`s, and `null` for what is missing.
    v.serialize(&serde_wasm_bindgen::Serializer::new().serialize_maps_as_objects(true).serialize_missing_as_null(true))
        .map_err(|e| error(e.to_string()))
}

fn read<T: DeserializeOwned>(what: &str, v: JsValue) -> Result<T, JsValue> {
    serde_wasm_bindgen::from_value(v).map_err(|e| error(format!("invalid {what}: {e}")))
}

fn location(v: JsValue) -> Result<Location, JsValue> {
    read("location", v)
}

/// A rules object without the fields that are `undefined`.
fn rules_value(v: JsValue) -> Result<Value, JsValue> {
    let mut v: Value = if v.is_undefined() { Value::Null } else { read("rules", v)? };
    if let Value::Object(o) = &mut v {
        o.retain(|_, x| !x.is_null());
    }
    Ok(v)
}

fn rules(v: JsValue) -> Result<Rules, JsValue> {
    Rules::from_json(&rules_value(v)?).map_err(err)
}

fn some_rules(v: JsValue) -> Result<Option<Rules>, JsValue> {
    if v.is_null() || v.is_undefined() { Ok(None) } else { rules(v).map(Some) }
}

fn date(s: &str) -> Result<NaiveDate, JsValue> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| error(format!("{s:?} is not a date: use YYYY-MM-DD")))
}

/// Milliseconds from a `Date` or a number.
fn millis(v: &JsValue) -> Result<f64, JsValue> {
    let ms = v.dyn_ref::<js_sys::Date>().map(js_sys::Date::get_time).or_else(|| v.as_f64()).unwrap_or(f64::NAN);
    if ms.is_finite() { Ok(ms) } else { Err(error("the moment must be a valid Date or Unix milliseconds")) }
}

fn places(list: JsValue) -> Result<Vec<(Location, Option<Rules>)>, JsValue> {
    if !js_sys::Array::is_array(&list) {
        return Err(error("places must be an array"));
    }
    let list = js_sys::Array::from(&list);
    if list.length() == 0 {
        return Err(error("the list of places is empty"));
    }
    list.iter()
        .map(|p| match p.dyn_ref::<js_sys::Array>() {
            Some(pair) => Ok((location(pair.get(0))?, some_rules(pair.get(1))?)),
            None => Ok((location(p)?, None)),
        })
        .collect()
}

fn all<T: Serialize>(results: impl Iterator<Item = Result<T, PrayerError>>) -> Js {
    to_js(&results.collect::<Result<Vec<_>, _>>().map_err(err)?)
}

/// The methods that `use` accepts. Each is its plain name, so `"isna"` works as well.
#[wasm_bindgen(js_name = Method)]
pub struct JsMethod;
#[wasm_bindgen(js_class = Method)]
impl JsMethod {
    /// The official rule of the calibrated countries; covers those only.
    #[wasm_bindgen(getter = CALIBRATED, unchecked_return_type = "\"calibrated\"")]
    pub fn calibrated() -> String { "calibrated".into() }
    /// The official body of the place, where there is one.
    #[wasm_bindgen(getter = LOCAL_AUTHORITY, unchecked_return_type = "\"local_authority\"")]
    pub fn local_authority() -> String { "local_authority".into() }
    /// Diyanet, Turkey.
    #[wasm_bindgen(getter = DIYANET, unchecked_return_type = "\"diyanet\"")]
    pub fn diyanet() -> String { "diyanet".into() }
    /// Spiritual Administration of Muslims of Tatarstan.
    #[wasm_bindgen(getter = DUM_RT, unchecked_return_type = "\"dum-rt\"")]
    pub fn dum_rt() -> String { "dum-rt".into() }
    /// Islamic Community in Bosnia and Herzegovina.
    #[wasm_bindgen(getter = TAKVIM_IZBIH, unchecked_return_type = "\"takvim-izbih\"")]
    pub fn takvim_izbih() -> String { "takvim-izbih".into() }
    /// Muslim World League (18° / 17°).
    #[wasm_bindgen(getter = MWL, unchecked_return_type = "\"mwl\"")]
    pub fn mwl() -> String { "mwl".into() }
    /// Islamic Society of North America (15° / 15°).
    #[wasm_bindgen(getter = ISNA, unchecked_return_type = "\"isna\"")]
    pub fn isna() -> String { "isna".into() }
    /// Egyptian General Authority of Survey (19.5° / 17.5°).
    #[wasm_bindgen(getter = EGYPT, unchecked_return_type = "\"egypt\"")]
    pub fn egypt() -> String { "egypt".into() }
    /// Umm Al-Qura University, Makkah (18.5° / 90 min, 120 in Ramadan).
    #[wasm_bindgen(getter = UMM_AL_QURA, unchecked_return_type = "\"umm_al_qura\"")]
    pub fn umm_al_qura() -> String { "umm_al_qura".into() }
    /// University of Islamic Sciences, Karachi (18° / 18°).
    #[wasm_bindgen(getter = KARACHI, unchecked_return_type = "\"karachi\"")]
    pub fn karachi() -> String { "karachi".into() }
    /// Dubai (18.2° / 18.2°).
    #[wasm_bindgen(getter = DUBAI, unchecked_return_type = "\"dubai\"")]
    pub fn dubai() -> String { "dubai".into() }
    /// Qatar (18° / 90 min).
    #[wasm_bindgen(getter = QATAR, unchecked_return_type = "\"qatar\"")]
    pub fn qatar() -> String { "qatar".into() }
    /// Kuwait (18° / 17.5°).
    #[wasm_bindgen(getter = KUWAIT, unchecked_return_type = "\"kuwait\"")]
    pub fn kuwait() -> String { "kuwait".into() }
    /// Singapore, MUIS (20° / 18°).
    #[wasm_bindgen(getter = SINGAPORE, unchecked_return_type = "\"singapore\"")]
    pub fn singapore() -> String { "singapore".into() }
    /// Diyanet's angles (18° / 17°) and temkin; its full model is `DIYANET`.
    #[wasm_bindgen(getter = TURKEY_DIYANET, unchecked_return_type = "\"turkey_diyanet\"")]
    pub fn turkey_diyanet() -> String { "turkey_diyanet".into() }
    /// Moonsighting Committee Worldwide (seasonal twilight).
    #[wasm_bindgen(getter = MOONSIGHTING, unchecked_return_type = "\"moonsighting\"")]
    pub fn moonsighting() -> String { "moonsighting".into() }
    /// Gulf region (19.5° / 90 min).
    #[wasm_bindgen(getter = GULF, unchecked_return_type = "\"gulf\"")]
    pub fn gulf() -> String { "gulf".into() }
    /// Union des Organisations Islamiques de France (12° / 12°).
    #[wasm_bindgen(getter = FRANCE, unchecked_return_type = "\"france\"")]
    pub fn france() -> String { "france".into() }
    /// Spiritual Administration of Muslims of Russia (16° / 15°).
    #[wasm_bindgen(getter = RUSSIA, unchecked_return_type = "\"russia\"")]
    pub fn russia() -> String { "russia".into() }
    /// JAKIM, Malaysia (20° / 18°).
    #[wasm_bindgen(getter = JAKIM, unchecked_return_type = "\"jakim\"")]
    pub fn jakim() -> String { "jakim".into() }
    /// Kemenag, Indonesia (20° / 18°).
    #[wasm_bindgen(getter = KEMENAG, unchecked_return_type = "\"kemenag\"")]
    pub fn kemenag() -> String { "kemenag".into() }
    /// Tunisia (18° / 18°).
    #[wasm_bindgen(getter = TUNISIA, unchecked_return_type = "\"tunisia\"")]
    pub fn tunisia() -> String { "tunisia".into() }
    /// Algeria (18° / 17°).
    #[wasm_bindgen(getter = ALGERIA, unchecked_return_type = "\"algeria\"")]
    pub fn algeria() -> String { "algeria".into() }
    /// Morocco (19° / 17°).
    #[wasm_bindgen(getter = MOROCCO, unchecked_return_type = "\"morocco\"")]
    pub fn morocco() -> String { "morocco".into() }
    /// Comunidade Islâmica de Lisboa, Portugal (18° / 77 min).
    #[wasm_bindgen(getter = PORTUGAL, unchecked_return_type = "\"portugal\"")]
    pub fn portugal() -> String { "portugal".into() }
    /// Ministry of Awqaf, Jordan (18° / 18°).
    #[wasm_bindgen(getter = JORDAN, unchecked_return_type = "\"jordan\"")]
    pub fn jordan() -> String { "jordan".into() }
    /// All of them.
    #[wasm_bindgen(getter = ALL, unchecked_return_type = "MethodName[]")]
    pub fn all() -> Vec<String> { mihrab_prayer::Method::all().iter().map(|m| m.as_str().to_owned()).collect() }
}

/// When asr begins.
#[wasm_bindgen(js_name = Madhhab)]
pub struct JsMadhhab;
#[wasm_bindgen(js_class = Madhhab)]
impl JsMadhhab {
    /// A shadow of one length.
    #[wasm_bindgen(getter = SHAFII, unchecked_return_type = "\"shafii\"")]
    pub fn shafii() -> String { "shafii".into() }
    /// The same as `SHAFII`.
    #[wasm_bindgen(getter = MALIKI, unchecked_return_type = "\"maliki\"")]
    pub fn maliki() -> String { "maliki".into() }
    /// The same as `SHAFII`.
    #[wasm_bindgen(getter = HANBALI, unchecked_return_type = "\"hanbali\"")]
    pub fn hanbali() -> String { "hanbali".into() }
    /// A shadow of two lengths: a later asr.
    #[wasm_bindgen(getter = HANAFI, unchecked_return_type = "\"hanafi\"")]
    pub fn hanafi() -> String { "hanafi".into() }
}

/// Fajr and isha where the sun does not reach their angle.
#[wasm_bindgen(js_name = HighLatitude)]
pub struct JsHighLatitude;
#[wasm_bindgen(js_class = HighLatitude)]
impl JsHighLatitude {
    /// The angle divided by 60, as a part of the night.
    #[wasm_bindgen(getter = ANGLE_BASED, unchecked_return_type = "\"angle_based\"")]
    pub fn angle_based() -> String { "angle_based".into() }
    /// One seventh of the night.
    #[wasm_bindgen(getter = ONE_SEVENTH, unchecked_return_type = "\"one_seventh\"")]
    pub fn one_seventh() -> String { "one_seventh".into() }
    /// Half of the night.
    #[wasm_bindgen(getter = MIDDLE_OF_THE_NIGHT, unchecked_return_type = "\"middle_of_the_night\"")]
    pub fn middle_of_the_night() -> String { "middle_of_the_night".into() }
    /// The twilight of latitude 48.5°.
    #[wasm_bindgen(getter = NEAREST_LATITUDE, unchecked_return_type = "\"nearest_latitude\"")]
    pub fn nearest_latitude() -> String { "nearest_latitude".into() }
    /// No time.
    #[wasm_bindgen(getter = NONE, unchecked_return_type = "\"none\"")]
    pub fn none() -> String { "none".into() }
}

/// How times are rounded to the minute.
#[wasm_bindgen(js_name = Rounding)]
pub struct JsRounding;
#[wasm_bindgen(js_class = Rounding)]
impl JsRounding {
    /// To the nearest minute.
    #[wasm_bindgen(getter = NEAREST, unchecked_return_type = "\"nearest\"")]
    pub fn nearest() -> String { "nearest".into() }
    /// Up.
    #[wasm_bindgen(getter = CEIL, unchecked_return_type = "\"ceil\"")]
    pub fn ceil() -> String { "ceil".into() }
    /// Down.
    #[wasm_bindgen(getter = FLOOR, unchecked_return_type = "\"floor\"")]
    pub fn floor() -> String { "floor".into() }
    /// Not rounded: times keep their seconds.
    #[wasm_bindgen(getter = NONE, unchecked_return_type = "\"none\"")]
    pub fn none() -> String { "none".into() }
}

/// Twilight of isha in the `"moonsighting"` method.
#[wasm_bindgen(js_name = Shafaq)]
pub struct JsShafaq;
#[wasm_bindgen(js_class = Shafaq)]
impl JsShafaq {
    /// Between the red and the white.
    #[wasm_bindgen(getter = GENERAL, unchecked_return_type = "\"general\"")]
    pub fn general() -> String { "general".into() }
    /// Red.
    #[wasm_bindgen(getter = AHMER, unchecked_return_type = "\"ahmer\"")]
    pub fn ahmer() -> String { "ahmer".into() }
    /// White.
    #[wasm_bindgen(getter = ABYAD, unchecked_return_type = "\"abyad\"")]
    pub fn abyad() -> String { "abyad".into() }
}

/// Where the night ends.
#[wasm_bindgen(js_name = Midnight)]
pub struct JsMidnight;
#[wasm_bindgen(js_class = Midnight)]
impl JsMidnight {
    /// At the next day's fajr.
    #[wasm_bindgen(getter = MAGHRIB_TO_FAJR, unchecked_return_type = "\"maghrib_to_fajr\"")]
    pub fn maghrib_to_fajr() -> String { "maghrib_to_fajr".into() }
    /// At the next day's sunrise.
    #[wasm_bindgen(getter = MAGHRIB_TO_SUNRISE, unchecked_return_type = "\"maghrib_to_sunrise\"")]
    pub fn maghrib_to_sunrise() -> String { "maghrib_to_sunrise".into() }
}

/// Computes prayer times. Make one and keep it. Dates are `"YYYY-MM-DD"`; wrong input throws an `Error`.
#[wasm_bindgen]
pub struct PrayerEngine {
    inner: mihrab_prayer::PrayerEngine,
}

#[wasm_bindgen]
impl PrayerEngine {
    /// An engine with these default rules. Without any, the calibrated countries use their official rule and the rest of
    /// the world the Muslim World League's method.
    #[wasm_bindgen(constructor)]
    pub fn new(#[wasm_bindgen(unchecked_optional_param_type = "Rules | null")] rules: JsValue) -> Result<PrayerEngine, JsValue> {
        Ok(Self { inner: mihrab_prayer::PrayerEngine::new(self::rules(rules)?) })
    }

    /// The default rules, in their standard form.
    #[wasm_bindgen(getter, unchecked_return_type = "Rules")]
    pub fn rules(&self) -> Js {
        to_js(&self.inner.rules().to_json())
    }

    /// Replaces the default rules. Places prepared before keep theirs.
    #[wasm_bindgen(js_name = setRules)]
    pub fn set_rules(&self, #[wasm_bindgen(unchecked_param_type = "Rules")] rules: JsValue) -> Result<(), JsValue> {
        self.inner.set_rules(self::rules(rules)?);
        Ok(())
    }

    /// Whether `prepared` has rules equal to the current default rules.
    #[wasm_bindgen(js_name = isCurrent)]
    pub fn is_current(&self, prepared: &PreparedLocation) -> bool {
        self.inner.is_current(&prepared.inner)
    }

    /// Makes a place ready once, to compute many days faster. `rules` are for this place, instead of the defaults.
    pub fn prepare(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Location")] location: JsValue,
        #[wasm_bindgen(unchecked_optional_param_type = "Rules | null")] rules: JsValue,
    ) -> Result<PreparedLocation, JsValue> {
        let inner = self.inner.prepare((self::location(location)?, some_rules(rules)?)).map_err(err)?;
        Ok(PreparedLocation { inner })
    }

    /// The times of one day at a place.
    #[wasm_bindgen(unchecked_return_type = "PrayerDay")]
    pub fn day(&self, #[wasm_bindgen(unchecked_param_type = "Location")] location: JsValue, date: &str) -> Js {
        self.prepare(location, JsValue::NULL)?.day(date)
    }

    /// Every day of a month (1 to 12) at a place.
    #[wasm_bindgen(unchecked_return_type = "PrayerDay[]")]
    pub fn month(&self, #[wasm_bindgen(unchecked_param_type = "Location")] location: JsValue, year: i32, month: u32) -> Js {
        self.prepare(location, JsValue::NULL)?.month(year, month)
    }

    /// Every day of a year at a place.
    #[wasm_bindgen(unchecked_return_type = "PrayerDay[]")]
    pub fn year(&self, #[wasm_bindgen(unchecked_param_type = "Location")] location: JsValue, year: i32) -> Js {
        self.prepare(location, JsValue::NULL)?.year(year)
    }

    /// Every day from `start` to `end`, both included.
    #[wasm_bindgen(unchecked_return_type = "PrayerDay[]")]
    pub fn range(&self, #[wasm_bindgen(unchecked_param_type = "Location")] location: JsValue, start: &str, end: &str) -> Js {
        self.prepare(location, JsValue::NULL)?.range(start, end)
    }

    /// One day for many places, in their order. A place may come with its own rules: `[location, rules]`.
    #[wasm_bindgen(js_name = batchDay, unchecked_return_type = "PrayerDay[]")]
    pub fn batch_day(&self, #[wasm_bindgen(unchecked_param_type = "readonly Place[]")] places: JsValue, date: &str) -> Js {
        all(self.inner.batch_day(&self::places(places)?, self::date(date)?).into_iter().map(|r| r.result))
    }

    /// A month for many places: one array of days per place.
    #[wasm_bindgen(js_name = batchMonth, unchecked_return_type = "PrayerDay[][]")]
    pub fn batch_month(&self, #[wasm_bindgen(unchecked_param_type = "readonly Place[]")] places: JsValue, year: i32, month: u32) -> Js {
        all(self.inner.batch_month(&self::places(places)?, year, month).into_iter().map(|r| r.result))
    }

    /// A year for many places: one array of days per place.
    #[wasm_bindgen(js_name = batchYear, unchecked_return_type = "PrayerDay[][]")]
    pub fn batch_year(&self, #[wasm_bindgen(unchecked_param_type = "readonly Place[]")] places: JsValue, year: i32) -> Js {
        all(self.inner.batch_year(&self::places(places)?, year).into_iter().map(|r| r.result))
    }

    /// Every day from `start` to `end` for many places: one array of days per place.
    #[wasm_bindgen(js_name = batchRange, unchecked_return_type = "PrayerDay[][]")]
    pub fn batch_range(&self, #[wasm_bindgen(unchecked_param_type = "readonly Place[]")] places: JsValue, start: &str, end: &str) -> Js {
        all(self.inner.batch_range(&self::places(places)?, date(start)?, date(end)?).into_iter().map(|r| r.result))
    }
}

/// A place made ready once, for computing many days fast. Made by `PrayerEngine.prepare`. It never changes: `withRules`
/// returns another one.
#[wasm_bindgen]
pub struct PreparedLocation {
    inner: mihrab_prayer::PreparedLocation,
}

#[wasm_bindgen]
impl PreparedLocation {
    /// The place.
    #[wasm_bindgen(getter, unchecked_return_type = "Location")]
    pub fn location(&self) -> Js {
        to_js(self.inner.location())
    }

    /// The rules this place was prepared with.
    #[wasm_bindgen(getter, unchecked_return_type = "Rules")]
    pub fn rules(&self) -> Js {
        to_js(&self.inner.rules().to_json())
    }

    /// The rule in effect here: the method used, with your settings applied.
    #[wasm_bindgen(getter, unchecked_return_type = "Applied")]
    pub fn applied(&self) -> Js {
        to_js(&self.inner.applied())
    }

    /// The same place prepared with other rules.
    #[wasm_bindgen(js_name = withRules)]
    pub fn with_rules(&self, #[wasm_bindgen(unchecked_param_type = "Rules")] rules: JsValue) -> Result<PreparedLocation, JsValue> {
        Ok(Self { inner: self.inner.with_rules(&self::rules(rules)?).map_err(err)? })
    }

    /// The times of one day.
    #[wasm_bindgen(unchecked_return_type = "PrayerDay")]
    pub fn day(&self, date: &str) -> Js {
        to_js(&self.inner.day(self::date(date)?).map_err(err)?)
    }

    /// Every day of a month (1 to 12).
    #[wasm_bindgen(unchecked_return_type = "PrayerDay[]")]
    pub fn month(&self, year: i32, month: u32) -> Js {
        to_js(&self.inner.month(year, month).map_err(err)?)
    }

    /// Every day of a year.
    #[wasm_bindgen(unchecked_return_type = "PrayerDay[]")]
    pub fn year(&self, year: i32) -> Js {
        to_js(&self.inner.year(year).map_err(err)?)
    }

    /// Every day from `start` to `end`, both included.
    #[wasm_bindgen(unchecked_return_type = "PrayerDay[]")]
    pub fn range(&self, start: &str, end: &str) -> Js {
        to_js(&self.inner.range(date(start)?, date(end)?).map_err(err)?)
    }

    /// The night that begins at this day's maghrib: its middle and its last third.
    #[wasm_bindgen(unchecked_return_type = "Night")]
    pub fn night(&self, date: &str) -> Js {
        to_js(&self.inner.night(self::date(date)?).map_err(err)?)
    }

    /// The night in progress at a moment (a `Date` or Unix milliseconds), or the coming one during the day. After
    /// midnight it is the night that began the evening before.
    #[wasm_bindgen(js_name = nightAt, unchecked_return_type = "Night")]
    pub fn night_at(&self, #[wasm_bindgen(unchecked_param_type = "Date | number")] moment: JsValue) -> Js {
        to_js(&self.inner.night_at(millis(&moment)? as i64).map_err(err)?)
    }

    /// Compares these times with a published table: CSV text whose first line names the columns,
    /// `date,fajr,sunrise,dhuhr,asr,maghrib,isha` (dates `YYYY-MM-DD`, times 24-hour `HH:MM`).
    #[wasm_bindgen(unchecked_return_type = "Comparison")]
    pub fn compare(&self, table: &str) -> Js {
        to_js(&self.inner.compare_csv(table).map_err(err)?)
    }
}

/// The rule in effect at a place or in a country (`"MA"`), without computing any time. A country's regions that differ
/// are in `exceptions`.
#[wasm_bindgen(js_name = resolveRules, unchecked_return_type = "Applied")]
pub fn resolve_rules(
    #[wasm_bindgen(unchecked_param_type = "Rules | null")] rules: JsValue,
    #[wasm_bindgen(js_name = "where", unchecked_param_type = "Location | string")] place: JsValue,
) -> Js {
    let rules = self::rules(rules)?;
    let applied = match place.as_string() {
        Some(code) => rules.resolve_country(&code),
        None => rules.resolve(&location(place)?),
    };
    to_js(&applied.map_err(err)?)
}

/// `rules` with some settings changed, checked; `null` takes a setting out. An isha angle takes the place of an interval,
/// and the reverse.
#[wasm_bindgen(js_name = changeRules, unchecked_return_type = "Rules")]
pub fn change_rules(
    #[wasm_bindgen(unchecked_param_type = "Rules | null")] rules: JsValue,
    #[wasm_bindgen(unchecked_param_type = "{ [K in keyof Rules]: Rules[K] | null }")] changes: JsValue,
) -> Js {
    let changes: Value = read("changes", changes)?;
    to_js(&self::rules(rules)?.change_json(&changes).map_err(err)?.to_json())
}

/// An imsak time, `minutes` before fajr: from 0 to 20, and the sign does not matter. It is for products that show such a
/// time; the fast begins at fajr.
#[wasm_bindgen(unchecked_return_type = "PrayerInstant")]
pub fn imsak(#[wasm_bindgen(unchecked_param_type = "PrayerDay")] day: JsValue, minutes: f64) -> Js {
    let day: PrayerDay = serde_json::from_value(read("day", day)?).map_err(|e| error(format!("invalid day: {e}")))?;
    to_js(&day.imsak(minutes).map_err(err)?)
}

fn instant_ms(v: &JsValue) -> Result<Option<f64>, JsValue> {
    let ms = if v.is_object() { js_sys::Reflect::get(v, &"timestamp_ms".into())? } else { JsValue::UNDEFINED };
    if ms.is_null() { Ok(None) } else { ms.as_f64().map(Some).ok_or_else(|| error("a time of a day is expected, like day.fajr")) }
}

fn two_moments(a: &JsValue, b: &JsValue) -> Result<(f64, f64), JsValue> {
    instant_ms(a)?.zip(instant_ms(b)?).ok_or_else(|| error("PrayerInstant has no time (\"--:--\")"))
}

/// `later - earlier` in milliseconds, like two `Date`s. Throws when one of them has no time.
#[wasm_bindgen(js_name = differenceMs)]
pub fn difference_ms(
    #[wasm_bindgen(unchecked_param_type = "PrayerInstant")] later: JsValue,
    #[wasm_bindgen(unchecked_param_type = "PrayerInstant")] earlier: JsValue,
) -> Result<f64, JsValue> {
    two_moments(&later, &earlier).map(|(a, b)| a - b)
}

/// Negative when `a` is before `b`, positive when it is after, 0 for the same moment: `times.sort(compareTimes)`.
/// Throws when one of them has no time.
#[wasm_bindgen(js_name = compareTimes)]
pub fn compare_times(
    #[wasm_bindgen(unchecked_param_type = "PrayerInstant")] a: JsValue,
    #[wasm_bindgen(unchecked_param_type = "PrayerInstant")] b: JsValue,
) -> Result<f64, JsValue> {
    two_moments(&a, &b).map(|(a, b)| if a == b { 0. } else { (a - b).signum() })
}

/// Whether both are the same moment, or both have no time.
#[wasm_bindgen(js_name = isSameTime)]
pub fn is_same_time(
    #[wasm_bindgen(unchecked_param_type = "PrayerInstant")] a: JsValue,
    #[wasm_bindgen(unchecked_param_type = "PrayerInstant")] b: JsValue,
) -> Result<bool, JsValue> {
    Ok(instant_ms(&a)? == instant_ms(&b)?)
}

/// Splits days into months: an array with one array of days per month, in order. The days are the same objects.
#[wasm_bindgen(js_name = byMonth, unchecked_return_type = "PrayerDay[][]")]
pub fn by_month(#[wasm_bindgen(unchecked_param_type = "readonly PrayerDay[]")] days: JsValue) -> Js {
    let (months, mut last) = (js_sys::Array::new(), (String::new(), js_sys::Array::new()));
    for day in js_sys::Array::from(&days).iter() {
        let date = js_sys::Reflect::get(&day, &"date".into())?.as_string().unwrap_or_default();
        let key = date.get(..7).ok_or_else(|| error("byMonth takes an array of days"))?;
        if last.0 != key {
            last = (key.to_owned(), js_sys::Array::new());
            months.push(&last.1);
        }
        last.1.push(&day);
    }
    Ok(months.into())
}

/// Every method that `use` accepts, with its angles.
#[wasm_bindgen(unchecked_return_type = "MethodInfo[]")]
pub fn methods() -> Js {
    to_js(&mihrab_prayer::methods())
}

/// Direction of the Kaaba and the distance to it.
#[wasm_bindgen(unchecked_return_type = "QiblaInfo")]
pub fn qibla(latitude: f64, longitude: f64) -> Js {
    to_js(&mihrab_prayer::qibla(latitude, longitude).map_err(err)?)
}

/// The sun at a moment (a `Date` or Unix milliseconds).
#[wasm_bindgen(js_name = solarPosition, unchecked_return_type = "SolarPosition")]
pub fn solar_position(#[wasm_bindgen(unchecked_param_type = "Date | number")] moment: JsValue, latitude: f64, longitude: f64) -> Js {
    to_js(&mihrab_prayer::solar_position(millis(&moment)?, latitude, longitude))
}

/// ISO codes of the countries with a calibrated official rule.
#[wasm_bindgen(js_name = calibratedCountries)]
pub fn calibrated_countries() -> Vec<String> {
    mihrab_prayer::calibrated_countries()
}

/// Whether a country has a calibrated official rule, e.g. `"MA"`.
#[wasm_bindgen(js_name = isCalibratedCountry)]
pub fn is_calibrated_country(code: &str) -> bool {
    mihrab_prayer::is_calibrated_country(code)
}

/// Version of the engine.
#[wasm_bindgen(js_name = engineVersion)]
pub fn engine_version() -> String {
    mihrab_prayer::engine_version().to_owned()
}

/// Date of the calibrated country rules, ISO 8601.
#[wasm_bindgen(js_name = rulesVersion)]
pub fn rules_version() -> String {
    mihrab_prayer::rules_version().to_owned()
}
