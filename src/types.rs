// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Public data models, presets, and configuration builders for `mihrab-prayer`.

use serde::{Deserialize, Serialize};

use crate::error::PrayerError;

/// Observer location used across single-day, month, year, range, and multi-city batch calls.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Location {
    /// Latitude in decimal degrees (`-90.0..=90.0`, positive North).
    pub latitude: f64,
    /// Longitude in decimal degrees (`-180.0..=180.0`, positive East).
    pub longitude: f64,
    /// IANA time zone identifier (e.g. `"Africa/Casablanca"`, `"Asia/Riyadh"`, `"Europe/London"`).
    pub time_zone: String,
    /// Optional ISO-3166-1 alpha-2 country code (e.g. `"MA"`, `"SA"`, `"EG"`).
    #[serde(default)]
    pub country_code: Option<String>,
    /// Optional display or Arabic city name (used for city-specific calibrated exceptions & batch labels).
    #[serde(default)]
    pub city_name: Option<String>,
    /// Optional ASCII city name (used for calibrated exception matching).
    #[serde(default)]
    pub ascii_name: Option<String>,
    /// Optional stable city identifier (used for calibrated exception matching & batch keys).
    #[serde(default)]
    pub city_id: Option<String>,
    /// Observer elevation above sea level in meters (default `0.0`).
    #[serde(default)]
    pub elevation_m: f64,
}

impl Location {
    /// Creates a new observer location with sensible defaults (`elevation_m = 0.0`).
    pub fn new(latitude: f64, longitude: f64, time_zone: impl Into<String>) -> Self {
        Self {
            latitude,
            longitude,
            time_zone: time_zone.into(),
            country_code: None,
            city_name: None,
            ascii_name: None,
            city_id: None,
            elevation_m: 0.0,
        }
    }

    pub fn with_country(mut self, code: impl Into<String>) -> Self {
        let normalized = code.into().trim().to_ascii_uppercase();
        self.country_code = if normalized.is_empty() { None } else { Some(normalized) };
        self
    }

    pub fn with_city(mut self, name: impl Into<String>) -> Self {
        let s = name.into();
        self.city_name = if s.is_empty() { None } else { Some(s) };
        self
    }

    pub fn with_ascii_name(mut self, name: impl Into<String>) -> Self {
        let s = name.into();
        self.ascii_name = if s.is_empty() { None } else { Some(s) };
        self
    }

    pub fn with_city_id(mut self, id: impl Into<String>) -> Self {
        let s = id.into();
        self.city_id = if s.is_empty() { None } else { Some(s) };
        self
    }

    pub fn with_elevation(mut self, meters: f64) -> Self {
        self.elevation_m = meters.max(0.0);
        self
    }

    pub(crate) fn validate(&self) -> Result<(), PrayerError> {
        if !self.latitude.is_finite()
            || self.latitude.abs() > 90.0
            || !self.longitude.is_finite()
            || self.longitude.abs() > 180.0
        {
            return Err(PrayerError::InvalidCoordinates {
                lat: self.latitude.to_string(),
                lng: self.longitude.to_string(),
            });
        }
        Ok(())
    }
}

/// Juristic school for Asr shadow length.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum AsrMadhhab {
    /// Standard majority (Shafi'i, Maliki, Hanbali): shadow factor = 1.
    Shafii,
    /// Hanafi: shadow factor = 2.
    Hanafi,
}

/// Rounding rule applied after precaution and custom offsets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum RoundingMode {
    /// No rounding (preserve exact fractional local minutes).
    None,
    /// Round down to the whole minute.
    Floor,
    /// Round to the nearest whole minute (`>= 0.5` rounds up).
    Nearest,
    /// Round up to the next whole minute.
    Ceil,
}

/// High-latitude fallback rule when the sun does not reach the Fajr or Isha angle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum HighLatitudeRule {
    /// Return no time (`"--:--"`) if the solar angle is never crossed.
    None,
    /// Fajr / Isha at half the night duration before sunrise / after sunset.
    MiddleOfTheNight,
    /// Fajr / Isha at one-seventh of the night duration.
    OneSeventhOfTheNight,
    /// Angle-based portion of the night (`angle / 60` of night duration).
    AngleBased,
    /// Evaluate twilight using `48.5°` latitude (same hemisphere) when crossing fails.
    NearestLatitude,
}

/// Horizon depression, atmospheric refraction, and elevation dip settings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HorizonConfig {
    /// Sunrise solar center depression below mathematical horizon in degrees (standard: `0.8333°`).
    pub sunrise_dip_deg: f64,
    /// Sunset/Maghrib solar center depression below mathematical horizon in degrees (standard: `0.8333°`).
    pub sunset_dip_deg: f64,
    /// Whether elevation dip (`elevation_coeff * sqrt(elevation_m)`) is applied to sunrise/sunset.
    pub use_elevation: bool,
    /// Whether elevation dip is also applied to Fajr and Isha twilight angles (default: `false`).
    pub apply_elevation_to_twilight: bool,
    /// Elevation dip coefficient in degrees per `sqrt(meter)` (standard geometric+refraction: `0.0347`).
    pub elevation_coeff: f64,
}

impl Default for HorizonConfig {
    fn default() -> Self {
        Self::standard()
    }
}

impl HorizonConfig {
    /// Standard astronomical horizon (`0.8333°` = `0.2667°` semi-diameter + `0.5667°` refraction)
    /// with elevation enabled (`0.0347 * sqrt(h)`).
    pub fn standard() -> Self {
        Self {
            sunrise_dip_deg: 0.8333,
            sunset_dip_deg: 0.8333,
            use_elevation: true,
            apply_elevation_to_twilight: false,
            elevation_coeff: 0.0347,
        }
    }

    /// Sets separate sunrise and sunset horizon depression angles in degrees.
    pub fn with_horizon_dip(mut self, sunrise_deg: f64, sunset_deg: f64) -> Self {
        self.sunrise_dip_deg = sunrise_deg;
        self.sunset_dip_deg = sunset_deg;
        self
    }

    /// Enables or disables observer elevation adjustment.
    pub fn with_elevation_enabled(mut self, enabled: bool) -> Self {
        self.use_elevation = enabled;
        self
    }

    /// Controls whether elevation dip is also added to Fajr/Isha twilight depression angles.
    pub fn with_elevation_on_twilight(mut self, enabled: bool) -> Self {
        self.apply_elevation_to_twilight = enabled;
        self
    }

    /// Sets a custom elevation dip coefficient (`deg / sqrt(m)`).
    pub fn with_elevation_coeff(mut self, coeff: f64) -> Self {
        self.elevation_coeff = coeff;
        self
    }

    pub(crate) fn elevation_dip(&self, elevation_m: f64) -> f64 {
        if !self.use_elevation || elevation_m <= 0.0 {
            0.0
        } else {
            self.elevation_coeff * elevation_m.sqrt()
        }
    }
}

/// Per-prayer minute adjustments (used for both precaution/ihtiyat and user fine-tuning).
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct PrayerOffsets {
    pub fajr: f64,
    pub sunrise: f64,
    pub dhuhr: f64,
    pub asr: f64,
    pub maghrib: f64,
    pub isha: f64,
}

impl PrayerOffsets {
    pub const fn zero() -> Self {
        Self {
            fajr: 0.0,
            sunrise: 0.0,
            dhuhr: 0.0,
            asr: 0.0,
            maghrib: 0.0,
            isha: 0.0,
        }
    }

    pub const fn all(minutes: f64) -> Self {
        Self {
            fajr: minutes,
            sunrise: minutes,
            dhuhr: minutes,
            asr: minutes,
            maghrib: minutes,
            isha: minutes,
        }
    }

    pub const fn fajr(mut self, m: f64) -> Self { self.fajr = m; self }
    pub const fn sunrise(mut self, m: f64) -> Self { self.sunrise = m; self }
    pub const fn dhuhr(mut self, m: f64) -> Self { self.dhuhr = m; self }
    pub const fn asr(mut self, m: f64) -> Self { self.asr = m; self }
    pub const fn maghrib(mut self, m: f64) -> Self { self.maghrib = m; self }
    pub const fn isha(mut self, m: f64) -> Self { self.isha = m; self }

    pub fn add(self, other: Self) -> Self {
        Self {
            fajr: self.fajr + other.fajr,
            sunrise: self.sunrise + other.sunrise,
            dhuhr: self.dhuhr + other.dhuhr,
            asr: self.asr + other.asr,
            maghrib: self.maghrib + other.maghrib,
            isha: self.isha + other.isha,
        }
    }

    pub fn is_zero(&self) -> bool {
        self.fajr == 0.0
            && self.sunrise == 0.0
            && self.dhuhr == 0.0
            && self.asr == 0.0
            && self.maghrib == 0.0
            && self.isha == 0.0
    }
}

/// Standard, well-documented global calculation method presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Dubai (`18.2° / 18.2°`, standard precaution offsets).
    Dubai,
    /// Qatar (`18° / 90m`).
    Qatar,
    /// Kuwait (`18° / 17.5°`).
    Kuwait,
    /// Singapore / MUIS (`20° / 18°`).
    Singapore,
    /// Turkey Diyanet (`18° / 17°`, with precaution/temkin margins).
    TurkeyDiyanet,
    /// Moonsighting Committee Worldwide: seasonal twilight by latitude and day of the year
    /// (see [`TwilightModel::MoonsightingCommittee`]), with the 18° times as the other bound.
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

/// The serde name of an enum field's variant written in any case, with or without `_` / `-` / spaces;
/// unknown names are returned as given, so deserializing reports them.
fn canonical_variant(field: &str, name: &str) -> String {
    let variants: &[&str] = match field {
        "mode" => &["Auto", "CalibratedOnly", "AstronomicalOnly"],
        "asr_madhhab" => &["Shafii", "Hanafi"],
        "high_latitude" => &["None", "MiddleOfTheNight", "OneSeventhOfTheNight", "AngleBased", "NearestLatitude"],
        "rounding" => &["None", "Floor", "Nearest", "Ceil"],
        "twilight" => &["Angles", "MoonsightingCommittee"],
        "shafaq" => &["General", "Ahmer", "Abyad"],
        "midnight_rule" => &["MaghribToFajr", "MaghribToSunrise"],
        _ => return name.to_string(),
    };
    let norm = |s: &str| s.chars().filter(|c| !matches!(c, '_' | '-' | ' ')).collect::<String>().to_ascii_lowercase();
    let want = norm(name);
    variants.iter().find(|v| norm(v) == want).map_or_else(|| name.to_string(), |v| v.to_string())
}

impl MethodPreset {
    /// Every preset.
    pub const ALL: [MethodPreset; 21] = [Self::Mwl, Self::Isna, Self::Egypt, Self::UmmAlQura, Self::Karachi, Self::Dubai, Self::Qatar, Self::Kuwait, Self::Singapore, Self::TurkeyDiyanet, Self::MoonsightingCommittee, Self::Gulf, Self::France, Self::Russia, Self::Jakim, Self::Kemenag, Self::Tunisia, Self::Algeria, Self::Morocco, Self::Portugal, Self::Jordan];

    /// Parses a preset name, ignoring case, `_`, `-` and spaces (`"umm_al_qura"`, `"UmmAlQura"`), plus the
    /// aliases `muslim_world_league`, `muis`, `turkey`, `diyanet`, `moonsighting` and `uoif`.
    pub fn parse(name: &str) -> Result<Self, PrayerError> {
        let key: String = name.chars().filter(|c| !matches!(c, '_' | '-' | ' ')).collect::<String>().to_ascii_lowercase();
        Ok(match key.as_str() {
            "mwl" => Self::Mwl,
            "isna" => Self::Isna,
            "egypt" => Self::Egypt,
            "ummalqura" => Self::UmmAlQura,
            "karachi" => Self::Karachi,
            "dubai" => Self::Dubai,
            "qatar" => Self::Qatar,
            "kuwait" => Self::Kuwait,
            "singapore" => Self::Singapore,
            "turkeydiyanet" => Self::TurkeyDiyanet,
            "moonsightingcommittee" => Self::MoonsightingCommittee,
            "gulf" => Self::Gulf,
            "france" => Self::France,
            "russia" => Self::Russia,
            "jakim" => Self::Jakim,
            "kemenag" => Self::Kemenag,
            "tunisia" => Self::Tunisia,
            "algeria" => Self::Algeria,
            "morocco" => Self::Morocco,
            "portugal" => Self::Portugal,
            "jordan" => Self::Jordan,
            "muslimworldleague" => Self::Mwl,
            "muis" => Self::Singapore,
            "turkey" | "diyanet" => Self::TurkeyDiyanet,
            "moonsighting" => Self::MoonsightingCommittee,
            "uoif" => Self::France,
            _ => return Err(PrayerError::InvalidParameter(format!("unknown preset {name:?}"))),
        })
    }
}

/// How Fajr and Isha are found.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[non_exhaustive]
pub enum TwilightModel {
    /// The sun at `fajr_angle` / `isha_angle` below the horizon (or the isha interval).
    #[default]
    Angles,
    /// Moonsighting Committee Worldwide: fajr and isha from seasonal curves (minutes before sunrise / after
    /// sunset by latitude and day of the year). Fajr is the later of the curve and the 18° time, isha the
    /// earlier; at 55°N and above the angle time is replaced by one seventh of the night.
    MoonsightingCommittee,
}

/// Twilight used for isha by [`TwilightModel::MoonsightingCommittee`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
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

/// Which span of the night is halved for the middle of the night.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[non_exhaustive]
pub enum MidnightRule {
    /// From maghrib to the next day's fajr.
    #[default]
    MaghribToFajr,
    /// From maghrib to the next day's sunrise.
    MaghribToSunrise,
}

/// Controls whether Mihrab's calibrated country rules or the pure astronomical engine are used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum CalculationMode {
    /// Use Mihrab's calibrated rule automatically when `location.country_code` is calibrated,
    /// otherwise use the configured astronomical parameters.
    Auto,
    /// Require a calibrated country rule; return `PrayerError::UnsupportedCountry` if unavailable.
    CalibratedOnly,
    /// Always run the pure astronomical engine with the configured parameters.
    AstronomicalOnly,
}

/// Whether a [`crate::PrayerEngine`] uses official authority models (see [`crate::authority`]).
///
/// Set with [`crate::PrayerEngine::with_authorities`]. The default is [`AuthorityPolicy::Off`], which keeps
/// every result exactly as before authorities existed.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum AuthorityPolicy {
    /// Never use an authority model.
    #[default]
    Off,
    /// The chain: a calibrated country rule if there is one; otherwise the official authority for the place
    /// (verified, `role: "official"`; regional before country-wide, then priority); otherwise the
    /// astronomical engine with the configured method. An authority's extended coverage (Diyanet's model
    /// for cities abroad) is never chosen here: ask for it with [`AuthorityPolicy::Only`].
    /// Only applies in [`CalculationMode::Auto`]; the other modes keep their meaning.
    Auto,
    /// Always this authority (by id, e.g. `"dum-rt"`, drafts included); an error where it does not cover
    /// the place.
    Only(String),
}

impl AuthorityPolicy {
    /// Parses the text form used by the JSON bindings: `"off"` (or empty), `"auto"`, or an authority id.
    pub fn parse(s: &str) -> Result<Self, crate::PrayerError> {
        let v = s.trim().to_ascii_lowercase();
        match v.as_str() {
            "" | "off" => Ok(Self::Off),
            "auto" => Ok(Self::Auto),
            id if crate::authority::ids().contains(&id) => Ok(Self::Only(v)),
            _ => Err(crate::PrayerError::InvalidParameter(format!(
                "unknown authorities value {s:?}: use \"off\", \"auto\" or one of {:?}",
                crate::authority::ids()
            ))),
        }
    }
}

impl AuthorityPolicy {
    /// The text form: `"off"`, `"auto"` or the authority id.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Off => "off",
            Self::Auto => "auto",
            Self::Only(id) => id,
        }
    }
}

impl Serialize for AuthorityPolicy {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for AuthorityPolicy {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Option::<String>::deserialize(d)?;
        Self::parse(v.as_deref().unwrap_or("off")).map_err(serde::de::Error::custom)
    }
}

/// The rules that decide how a place is computed: method angles, Asr madhhab, horizon, high-latitude
/// rule, rounding, offsets, extras, and which official authorities may be used. Defaults: `Auto` + MWL,
/// authorities off.
///
/// Rules are plain data: build them with [`Rules::preset`], [`Rules::calibrated`], [`Rules::authority`]
/// and the `with_*` builders (or from JSON with [`Rules::from_json`]), give them to one
/// [`crate::PrayerEngine`] as its defaults, or per place with `prepare_with` / `batch_*_with`.
/// Fields are public to read and change; new fields may be added in minor versions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Rules {
    pub mode: CalculationMode,
    pub fajr_angle: f64,
    pub isha_angle: f64,
    /// Fixed interval in minutes after Maghrib (e.g. `90.0` for Umm Al-Qura). Overrides `isha_angle` when `Some`.
    pub isha_interval_min: Option<f64>,
    /// Optional Ramadan-specific Isha interval after Maghrib (e.g. `120.0` for Umm Al-Qura).
    pub ramadan_isha_interval_min: Option<f64>,
    pub asr_madhhab: AsrMadhhab,
    pub horizon: HorizonConfig,
    pub high_latitude: HighLatitudeRule,
    pub rounding: RoundingMode,
    /// Safety / precaution minutes (دقائق الاحتياط / التمكين), applied before user `offsets`.
    pub precaution: PrayerOffsets,
    /// Additional user fine-tuning offsets (applied on top of calibrated or astronomical results).
    pub offsets: PrayerOffsets,
    /// Whether to compute `SunnahTimes` (middle of night & last third of night) on every day result.
    pub include_sunnah: bool,
    /// How fajr and isha are found (angles, or the Moonsighting Committee's seasonal curves).
    pub twilight: TwilightModel,
    /// Twilight used for isha by the Moonsighting Committee model.
    pub shafaq: Shafaq,
    /// Span of the night used for the middle of the night.
    pub midnight_rule: MidnightRule,
    /// Optional imsak, this many minutes before fajr. Off (`None`) by default: the fast begins at fajr, and
    /// this is only for products that want to show such a time.
    pub imsak_minutes: Option<f64>,
    /// Which official authority models may compute a place (see [`AuthorityPolicy`]). Off by default.
    /// In JSON: `"off"`, `"auto"` or an authority id.
    pub authorities: AuthorityPolicy,
}

impl Default for Rules {
    fn default() -> Self {
        Self::preset(MethodPreset::Mwl).with_mode(CalculationMode::Auto)
    }
}

impl Rules {
    /// Rules for a standard `MethodPreset` (astronomical, calibration not used).
    pub fn preset(preset: MethodPreset) -> Self {
        let mut cfg = Self {
            mode: CalculationMode::AstronomicalOnly,
            fajr_angle: 18.0,
            isha_angle: 17.0,
            isha_interval_min: None,
            ramadan_isha_interval_min: None,
            asr_madhhab: AsrMadhhab::Shafii,
            horizon: HorizonConfig::standard(),
            high_latitude: HighLatitudeRule::AngleBased,
            rounding: RoundingMode::Nearest,
            precaution: PrayerOffsets::zero(),
            offsets: PrayerOffsets::zero(),
            include_sunnah: false,
            twilight: TwilightModel::Angles,
            shafaq: Shafaq::General,
            midnight_rule: MidnightRule::MaghribToFajr,
            imsak_minutes: None,
            authorities: AuthorityPolicy::Off,
        };
        match preset {
            MethodPreset::Mwl => {}
            MethodPreset::Isna => {
                cfg.fajr_angle = 15.0;
                cfg.isha_angle = 15.0;
            }
            MethodPreset::Egypt => {
                cfg.fajr_angle = 19.5;
                cfg.isha_angle = 17.5;
            }
            MethodPreset::UmmAlQura => {
                cfg.fajr_angle = 18.5;
                cfg.isha_interval_min = Some(90.0);
                cfg.ramadan_isha_interval_min = Some(120.0);
            }
            MethodPreset::Karachi => {
                cfg.fajr_angle = 18.0;
                cfg.isha_angle = 18.0;
            }
            MethodPreset::Dubai => {
                cfg.fajr_angle = 18.2;
                cfg.isha_angle = 18.2;
                cfg.precaution = PrayerOffsets::zero().sunrise(-3.0).dhuhr(3.0).maghrib(3.0);
            }
            MethodPreset::Qatar => {
                cfg.fajr_angle = 18.0;
                cfg.isha_interval_min = Some(90.0);
            }
            MethodPreset::Kuwait => {
                cfg.fajr_angle = 18.0;
                cfg.isha_angle = 17.5;
            }
            MethodPreset::Singapore => {
                cfg.fajr_angle = 20.0;
                cfg.isha_angle = 18.0;
                cfg.precaution = PrayerOffsets::zero().dhuhr(1.0);
            }
            MethodPreset::TurkeyDiyanet => {
                cfg.fajr_angle = 18.0;
                cfg.isha_angle = 17.0;
                cfg.precaution = PrayerOffsets::zero()
                    .sunrise(-7.0)
                    .dhuhr(5.0)
                    .asr(4.0)
                    .maghrib(7.0);
            }
            MethodPreset::MoonsightingCommittee => {
                cfg.fajr_angle = 18.0;
                cfg.isha_angle = 18.0;
                cfg.twilight = TwilightModel::MoonsightingCommittee;
                cfg.precaution = PrayerOffsets::zero().dhuhr(5.0).maghrib(3.0);
            }
            MethodPreset::Gulf => {
                cfg.fajr_angle = 19.5;
                cfg.isha_interval_min = Some(90.0);
            }
            MethodPreset::France => {
                cfg.fajr_angle = 12.0;
                cfg.isha_angle = 12.0;
            }
            MethodPreset::Russia => {
                cfg.fajr_angle = 16.0;
                cfg.isha_angle = 15.0;
            }
            MethodPreset::Jakim | MethodPreset::Kemenag => {
                cfg.fajr_angle = 20.0;
                cfg.isha_angle = 18.0;
            }
            MethodPreset::Tunisia => {
                cfg.fajr_angle = 18.0;
                cfg.isha_angle = 18.0;
            }
            MethodPreset::Algeria => {
                cfg.fajr_angle = 18.0;
                cfg.isha_angle = 17.0;
            }
            MethodPreset::Morocco => {
                cfg.fajr_angle = 19.0;
                cfg.isha_angle = 17.0;
            }
            MethodPreset::Portugal => {
                cfg.fajr_angle = 18.0;
                cfg.isha_interval_min = Some(77.0);
                cfg.precaution = PrayerOffsets::zero().maghrib(3.0);
            }
            MethodPreset::Jordan => {
                cfg.fajr_angle = 18.0;
                cfg.isha_angle = 18.0;
                cfg.precaution = PrayerOffsets::zero().maghrib(5.0);
            }
        }
        cfg
    }

    /// Unrounded output: times keep their seconds (`time_hms`, `minutes`, `timestamp_ms`) instead of being
    /// rounded to the minute. Applies to the astronomical solver; calibrated countries keep their own
    /// rounding, because matching the official calendar includes it.
    pub fn accurate(mut self) -> Self {
        self.rounding = RoundingMode::None;
        self
    }

    pub fn with_twilight(mut self, model: TwilightModel) -> Self {
        self.twilight = model;
        self
    }

    pub fn with_shafaq(mut self, shafaq: Shafaq) -> Self {
        self.shafaq = shafaq;
        self
    }

    pub fn with_midnight_rule(mut self, rule: MidnightRule) -> Self {
        self.midnight_rule = rule;
        self
    }

    /// Shows an imsak time this many minutes before fajr (off by default).
    pub fn with_imsak(mut self, minutes_before_fajr: Option<f64>) -> Self {
        self.imsak_minutes = minutes_before_fajr;
        self
    }

    /// Strict calibrated mode (uses Mihrab's calibrated country rules only).
    pub fn calibrated() -> Self {
        Self::default().with_mode(CalculationMode::CalibratedOnly)
    }

    /// Default rules computed by one authority model (e.g. `"diyanet"`, `"dum-rt"`), wherever it covers
    /// the place; an error at `prepare` where it does not. The id is matched case-insensitively.
    pub fn authority(id: impl Into<String>) -> Self {
        Self::default().with_authorities(AuthorityPolicy::Only(id.into().trim().to_ascii_lowercase()))
    }

    /// Which official authority models may be used (see [`AuthorityPolicy`]).
    pub fn with_authorities(mut self, policy: AuthorityPolicy) -> Self {
        self.authorities = match policy {
            AuthorityPolicy::Only(id) => AuthorityPolicy::Only(id.trim().to_ascii_lowercase()),
            p => p,
        };
        self
    }

    /// Rules from a JSON object, as the JSON bindings (C FFI, WASM, Dart) receive them: any [`Rules`]
    /// field, missing ones from the defaults. An optional `"preset"` (e.g. `"isna"`, `"umm_al_qura"`)
    /// is the base instead of the defaults, and the object's other keys override it. `null` gives the
    /// defaults.
    pub fn from_json(value: &serde_json::Value) -> Result<Self, PrayerError> {
        use serde_json::Value;
        let obj = match value {
            Value::Null => return Ok(Self::default()),
            Value::Object(o) => o,
            v => return Err(PrayerError::InvalidParameter(format!("rules must be an object, got {v}"))),
        };
        let base = match obj.get("preset") {
            None | Some(Value::Null) => Self::default(),
            Some(Value::String(name)) => Self::preset(MethodPreset::parse(name)?),
            Some(v) => return Err(PrayerError::InvalidParameter(format!("preset must be a string, got {v}"))),
        };
        let mut merged = match serde_json::to_value(&base) {
            Ok(Value::Object(m)) => m,
            _ => return Err(PrayerError::Internal("rules did not serialize to an object".into())),
        };
        for (k, v) in obj {
            if k == "preset" {
                continue;
            }
            match (merged.get_mut(k), v) {
                // a partial nested object (offsets, precaution, horizon) changes only the fields it names
                (Some(Value::Object(base)), Value::Object(part)) => {
                    for (pk, pv) in part {
                        base.insert(pk.clone(), pv.clone());
                    }
                }
                // enum names in any case and with `_` / `-` (`"hanafi"`, `"one_seventh_of_the_night"`)
                (Some(Value::String(_)), Value::String(name)) => {
                    merged.insert(k.clone(), Value::String(canonical_variant(k, name)));
                }
                _ => {
                    merged.insert(k.clone(), v.clone());
                }
            }
        }
        serde_json::from_value(Value::Object(merged))
            .map_err(|e| PrayerError::InvalidParameter(format!("invalid rules: {e}")))
    }

    pub fn with_mode(mut self, mode: CalculationMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn with_fajr_angle(mut self, deg: f64) -> Self {
        self.fajr_angle = deg;
        self
    }

    pub fn with_isha_angle(mut self, deg: f64) -> Self {
        self.isha_angle = deg;
        self.isha_interval_min = None;
        self
    }

    pub fn with_isha_interval(mut self, minutes: f64) -> Self {
        self.isha_interval_min = Some(minutes);
        self
    }

    pub fn with_ramadan_isha_interval(mut self, minutes: f64) -> Self {
        self.ramadan_isha_interval_min = Some(minutes);
        self
    }

    pub fn with_asr_madhhab(mut self, madhhab: AsrMadhhab) -> Self {
        self.asr_madhhab = madhhab;
        self
    }

    pub fn with_horizon(mut self, horizon: HorizonConfig) -> Self {
        self.horizon = horizon;
        self
    }

    /// Convenience toggle to enable or disable elevation dip adjustment.
    pub fn with_elevation_enabled(mut self, enabled: bool) -> Self {
        self.horizon.use_elevation = enabled;
        self
    }

    pub fn with_high_latitude(mut self, rule: HighLatitudeRule) -> Self {
        self.high_latitude = rule;
        self
    }

    pub fn with_rounding(mut self, mode: RoundingMode) -> Self {
        self.rounding = mode;
        self
    }

    /// Sets precaution / safety margin minutes (دقائق الاحتياط).
    pub fn with_precaution(mut self, precaution: PrayerOffsets) -> Self {
        self.precaution = precaution;
        self
    }

    /// Sets additional user fine-tuning offsets in minutes.
    pub fn with_offsets(mut self, offsets: PrayerOffsets) -> Self {
        self.offsets = offsets;
        self
    }

    /// Includes Sunnah night divisions (`middle_of_night` & `last_third_of_night`) in each `PrayerDay`.
    pub fn with_sunnah_times(mut self, enabled: bool) -> Self {
        self.include_sunnah = enabled;
        self
    }

    pub(crate) fn validate(&self) -> Result<(), PrayerError> {
        if !self.fajr_angle.is_finite() || self.fajr_angle <= 0.0 || self.fajr_angle >= 45.0 {
            return Err(PrayerError::InvalidParameter(format!(
                "fajr_angle out of range: {}",
                self.fajr_angle
            )));
        }
        if !self.isha_angle.is_finite() || self.isha_angle <= 0.0 || self.isha_angle >= 45.0 {
            return Err(PrayerError::InvalidParameter(format!(
                "isha_angle out of range: {}",
                self.isha_angle
            )));
        }
        if !self.horizon.elevation_coeff.is_finite() || self.horizon.elevation_coeff < 0.0 {
            return Err(PrayerError::InvalidParameter(
                "elevation_coeff must be finite and >= 0".into(),
            ));
        }
        Ok(())
    }
}

/// Identifies which engine produced a `PrayerDay`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum CalculationSource {
    Calibrated { country_code: String },
    Astronomical,
    /// An official authority model (see [`crate::authority`]), e.g. `"dum-rt"`.
    Authority { id: String },
}

/// Named prayer slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PrayerName {
    Fajr,
    Sunrise,
    Dhuhr,
    Asr,
    Maghrib,
    Isha,
}

impl PrayerName {
    pub const ALL: [Self; 6] = [
        Self::Fajr,
        Self::Sunrise,
        Self::Dhuhr,
        Self::Asr,
        Self::Maghrib,
        Self::Isha,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Fajr => "fajr",
            Self::Sunrise => "sunrise",
            Self::Dhuhr => "dhuhr",
            Self::Asr => "asr",
            Self::Maghrib => "maghrib",
            Self::Isha => "isha",
        }
    }
}

/// A single computed prayer instant with formatted 24h time, fractional local minutes, and UTC timestamp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrayerInstant {
    /// Local time `HH:MM`.
    pub time24: String,
    /// Local time with seconds `HH:MM:SS` (seconds are `00` when the time was rounded to the minute).
    pub time_hms: String,
    /// Local minutes since midnight (fractional when unrounded).
    pub minutes: Option<f64>,
    pub timestamp_ms: Option<i64>,
}

impl PrayerInstant {
    pub fn none() -> Self {
        Self {
            time24: "--:--".to_owned(),
            time_hms: "--:--:--".to_owned(),
            minutes: None,
            timestamp_ms: None,
        }
    }

    /// Builds an instant from local minutes since midnight and its UTC timestamp.
    pub(crate) fn at(minutes: f64, timestamp_ms: i64) -> Self {
        let shown = ((minutes + 0.5).floor() as i64).rem_euclid(1440);
        let secs = ((minutes * 60.0).round() as i64).rem_euclid(86_400);
        Self {
            time24: format!("{:02}:{:02}", shown / 60, shown % 60),
            time_hms: format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60),
            minutes: Some(minutes),
            timestamp_ms: Some(timestamp_ms),
        }
    }
}

/// Sunnah divisions of the night between Maghrib and the next day's Fajr.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SunnahTimes {
    pub middle_of_night: PrayerInstant,
    pub last_third_of_night: PrayerInstant,
    pub night_duration_minutes: f64,
}

/// Current and next prayer relative to a given UTC timestamp.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrayerProgress {
    pub current: Option<PrayerName>,
    pub next: Option<PrayerName>,
    pub next_time24: Option<String>,
    pub remaining_seconds: Option<i64>,
    /// Normalized progress `0.0..=1.0` between `current` and `next` (when both are known).
    pub progress: Option<f64>,
}

/// Full prayer schedule for a single Gregorian day.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrayerDay {
    pub date: String,
    pub time_zone: String,
    pub source: CalculationSource,
    pub is_ramadan: bool,
    /// Only when [`Rules::imsak_minutes`] is set.
    pub imsak: Option<PrayerInstant>,
    pub fajr: PrayerInstant,
    pub sunrise: PrayerInstant,
    pub dhuhr: PrayerInstant,
    pub asr: PrayerInstant,
    pub maghrib: PrayerInstant,
    pub isha: PrayerInstant,
    pub sunnah: Option<SunnahTimes>,
}

impl PrayerDay {
    pub fn get(&self, name: PrayerName) -> &PrayerInstant {
        match name {
            PrayerName::Fajr => &self.fajr,
            PrayerName::Sunrise => &self.sunrise,
            PrayerName::Dhuhr => &self.dhuhr,
            PrayerName::Asr => &self.asr,
            PrayerName::Maghrib => &self.maghrib,
            PrayerName::Isha => &self.isha,
        }
    }

    /// Computes the current prayer, next prayer, remaining seconds, and interval progress for `now_ms` (UTC epoch ms).
    pub fn progress_at(&self, now_ms: i64) -> PrayerProgress {
        let mut current = None;
        let mut current_ts = None;
        let mut next = None;
        let mut next_ts = None;
        let mut next_time24 = None;

        for name in PrayerName::ALL {
            let inst = self.get(name);
            if let Some(ts) = inst.timestamp_ms {
                if ts <= now_ms {
                    current = Some(name);
                    current_ts = Some(ts);
                } else if next.is_none() {
                    next = Some(name);
                    next_ts = Some(ts);
                    next_time24 = Some(inst.time24.clone());
                }
            }
        }

        let remaining_seconds = next_ts.map(|ts| ((ts - now_ms) / 1000).max(0));
        let progress = match (current_ts, next_ts) {
            (Some(c), Some(n)) if n > c => {
                Some(((now_ms - c) as f64 / (n - c) as f64).clamp(0.0, 1.0))
            }
            _ => None,
        };

        PrayerProgress {
            current,
            next,
            next_time24,
            remaining_seconds,
            progress,
        }
    }
}

/// Topocentric solar coordinates at a given UTC instant and observer location.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SolarPosition {
    pub altitude_deg: f64,
    pub declination_deg: f64,
    pub hour_angle_deg: f64,
}

/// Qibla direction and geodesic distance from an observer to the Kaaba.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct QiblaInfo {
    /// Clockwise bearing from true North in degrees (`0.0..360.0`).
    pub bearing_deg: f64,
    /// Great-circle distance to the Kaaba in kilometers.
    pub distance_km: f64,
}

/// Result of calculating a single day for one city in a multi-city batch call.
#[derive(Debug, Clone)]
pub struct BatchDayResult {
    pub location: Location,
    pub result: Result<PrayerDay, PrayerError>,
}

/// Result of calculating a multi-day schedule (month/year/range) for one city in a batch call.
#[derive(Debug, Clone)]
pub struct BatchScheduleResult {
    pub location: Location,
    pub result: Result<Vec<PrayerDay>, PrayerError>,
}
