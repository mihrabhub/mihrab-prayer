// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! UniFFI bindings for Kotlin (Android) and Swift (iOS / macOS).
//!
//! Exposes Mihrab's zero-JSON, typed Rust engine (`PrayerEngine`, `PreparedLocation`,
//! multi-core `batch_*`, `qibla`, `solar_position`) directly to mobile runtimes
//! without any serialization bottleneck.

use std::sync::Arc;

use chrono::NaiveDate;
use mihrab_prayer::{
    calibrated_countries as core_countries, is_calibrated_country as core_is_calibrated,
    qibla as core_qibla, solar_position as core_solar, AsrMadhhab, AuthorityPolicy, CalculationMode,
    CalculationSource, Rules, HighLatitudeRule, Location, MethodPreset, PrayerDay, PrayerEngine,
    PrayerInstant, PreparedLocation, RoundingMode,
};

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum MobilePrayerError {
    #[error("{0}")]
    Message(String),
}

impl From<mihrab_prayer::PrayerError> for MobilePrayerError {
    fn from(e: mihrab_prayer::PrayerError) -> Self {
        Self::Message(e.to_string())
    }
}

fn make_date(year: i32, month: u32, day: u32) -> Result<NaiveDate, MobilePrayerError> {
    NaiveDate::from_ymd_opt(year, month, day)
        .ok_or_else(|| MobilePrayerError::Message(format!("Invalid date: {year:04}-{month:02}-{day:02}")))
}

fn parse_date(s: &str) -> Result<NaiveDate, MobilePrayerError> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d")
        .map_err(|e| MobilePrayerError::Message(format!("Invalid date '{s}': {e}")))
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum MobileCalculationMode {
    Auto,
    CalibratedOnly,
    AstronomicalOnly,
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum MobileMethodPreset {
    Mwl,
    Isna,
    Egypt,
    UmmAlQura,
    Karachi,
    Dubai,
    Qatar,
    Kuwait,
    Singapore,
    TurkeyDiyanet,
    MoonsightingCommittee,
    Gulf,
    France,
    Russia,
    Jakim,
    Kemenag,
    Tunisia,
    Algeria,
    Morocco,
    Portugal,
    Jordan,
}

impl From<MobileMethodPreset> for MethodPreset {
    fn from(p: MobileMethodPreset) -> Self {
        match p {
            MobileMethodPreset::Mwl => MethodPreset::Mwl,
            MobileMethodPreset::Isna => MethodPreset::Isna,
            MobileMethodPreset::Egypt => MethodPreset::Egypt,
            MobileMethodPreset::UmmAlQura => MethodPreset::UmmAlQura,
            MobileMethodPreset::Karachi => MethodPreset::Karachi,
            MobileMethodPreset::Dubai => MethodPreset::Dubai,
            MobileMethodPreset::Qatar => MethodPreset::Qatar,
            MobileMethodPreset::Kuwait => MethodPreset::Kuwait,
            MobileMethodPreset::Singapore => MethodPreset::Singapore,
            MobileMethodPreset::TurkeyDiyanet => MethodPreset::TurkeyDiyanet,
            MobileMethodPreset::MoonsightingCommittee => MethodPreset::MoonsightingCommittee,
            MobileMethodPreset::Gulf => MethodPreset::Gulf,
            MobileMethodPreset::France => MethodPreset::France,
            MobileMethodPreset::Russia => MethodPreset::Russia,
            MobileMethodPreset::Jakim => MethodPreset::Jakim,
            MobileMethodPreset::Kemenag => MethodPreset::Kemenag,
            MobileMethodPreset::Tunisia => MethodPreset::Tunisia,
            MobileMethodPreset::Algeria => MethodPreset::Algeria,
            MobileMethodPreset::Morocco => MethodPreset::Morocco,
            MobileMethodPreset::Portugal => MethodPreset::Portugal,
            MobileMethodPreset::Jordan => MethodPreset::Jordan,
        }
    }
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum MobileAsrMadhhab {
    Shafii,
    Hanafi,
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum MobileHighLatitudeRule {
    None,
    MiddleOfTheNight,
    OneSeventhOfTheNight,
    AngleBased,
    NearestLatitude,
}

#[derive(Debug, Clone, Copy, uniffi::Enum)]
pub enum MobileRoundingMode {
    None,
    Floor,
    Nearest,
    Ceil,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileLocation {
    pub latitude: f64,
    pub longitude: f64,
    pub time_zone: String,
    pub country_code: Option<String>,
    pub city_name: Option<String>,
    pub ascii_name: Option<String>,
    pub city_id: Option<String>,
    pub elevation_m: f64,
}

impl MobileLocation {
    fn to_core(&self) -> Location {
        let mut loc = Location::new(self.latitude, self.longitude, self.time_zone.clone())
            .with_elevation(self.elevation_m);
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

#[derive(Debug, Clone, uniffi::Record)]
/// The rules that decide how a place is computed (see the core `Rules`).
pub struct MobileRules {
    pub mode: MobileCalculationMode,
    pub preset: Option<MobileMethodPreset>,
    pub fajr_angle: Option<f64>,
    pub isha_angle: Option<f64>,
    pub isha_interval_min: Option<f64>,
    pub asr_madhhab: MobileAsrMadhhab,
    pub high_latitude: MobileHighLatitudeRule,
    pub rounding: MobileRoundingMode,
    pub imsak_minutes: Option<f64>,
    pub include_sunnah: bool,
    pub fajr_offset_min: f64,
    pub sunrise_offset_min: f64,
    pub dhuhr_offset_min: f64,
    pub asr_offset_min: f64,
    pub maghrib_offset_min: f64,
    pub isha_offset_min: f64,
    /// `None`/`"off"`, `"auto"` (official authority models where they exist) or an authority id.
    pub authorities: Option<String>,
}

impl MobileRules {
    fn to_core(&self) -> Result<Rules, MobilePrayerError> {
        let mut cfg = match self.preset {
            Some(p) => Rules::preset(p.into()),
            None => Rules::default(),
        };
        cfg.mode = match self.mode {
            MobileCalculationMode::Auto => CalculationMode::Auto,
            MobileCalculationMode::CalibratedOnly => CalculationMode::CalibratedOnly,
            MobileCalculationMode::AstronomicalOnly => CalculationMode::AstronomicalOnly,
        };
        if let Some(a) = self.fajr_angle {
            cfg.fajr_angle = a;
        }
        if let Some(a) = self.isha_angle {
            cfg.isha_angle = a;
        }
        if let Some(m) = self.isha_interval_min {
            cfg.isha_interval_min = Some(m);
        }
        cfg.asr_madhhab = match self.asr_madhhab {
            MobileAsrMadhhab::Shafii => AsrMadhhab::Shafii,
            MobileAsrMadhhab::Hanafi => AsrMadhhab::Hanafi,
        };
        cfg.high_latitude = match self.high_latitude {
            MobileHighLatitudeRule::None => HighLatitudeRule::None,
            MobileHighLatitudeRule::MiddleOfTheNight => HighLatitudeRule::MiddleOfTheNight,
            MobileHighLatitudeRule::OneSeventhOfTheNight => HighLatitudeRule::OneSeventhOfTheNight,
            MobileHighLatitudeRule::AngleBased => HighLatitudeRule::AngleBased,
            MobileHighLatitudeRule::NearestLatitude => HighLatitudeRule::NearestLatitude,
        };
        cfg.rounding = match self.rounding {
            MobileRoundingMode::None => RoundingMode::None,
            MobileRoundingMode::Floor => RoundingMode::Floor,
            MobileRoundingMode::Nearest => RoundingMode::Nearest,
            MobileRoundingMode::Ceil => RoundingMode::Ceil,
        };
        cfg.imsak_minutes = self.imsak_minutes;
        cfg.include_sunnah = self.include_sunnah;
        cfg.offsets.fajr += self.fajr_offset_min;
        cfg.offsets.sunrise += self.sunrise_offset_min;
        cfg.offsets.dhuhr += self.dhuhr_offset_min;
        cfg.offsets.asr += self.asr_offset_min;
        cfg.offsets.maghrib += self.maghrib_offset_min;
        cfg.offsets.isha += self.isha_offset_min;
        cfg.authorities = AuthorityPolicy::parse(self.authorities.as_deref().unwrap_or("off"))?;
        Ok(cfg)
    }
}

/// Rules to start from: the engine's defaults (`None`) or a preset's own settings. Change the fields you need
/// (Kotlin `copy(...)`, Swift `var`), then give them to the engine. Offsets are added to the preset's own.
#[uniffi::export]
pub fn mobile_rules(preset: Option<MobileMethodPreset>) -> MobileRules {
    let r = match preset {
        Some(p) => Rules::preset(p.into()),
        None => Rules::default(),
    };
    MobileRules {
        mode: match r.mode {
            CalculationMode::CalibratedOnly => MobileCalculationMode::CalibratedOnly,
            CalculationMode::AstronomicalOnly => MobileCalculationMode::AstronomicalOnly,
            _ => MobileCalculationMode::Auto,
        },
        preset,
        fajr_angle: None,
        isha_angle: None,
        isha_interval_min: None,
        asr_madhhab: match r.asr_madhhab {
            AsrMadhhab::Hanafi => MobileAsrMadhhab::Hanafi,
            _ => MobileAsrMadhhab::Shafii,
        },
        high_latitude: match r.high_latitude {
            HighLatitudeRule::None => MobileHighLatitudeRule::None,
            HighLatitudeRule::MiddleOfTheNight => MobileHighLatitudeRule::MiddleOfTheNight,
            HighLatitudeRule::OneSeventhOfTheNight => MobileHighLatitudeRule::OneSeventhOfTheNight,
            HighLatitudeRule::NearestLatitude => MobileHighLatitudeRule::NearestLatitude,
            _ => MobileHighLatitudeRule::AngleBased,
        },
        rounding: match r.rounding {
            RoundingMode::None => MobileRoundingMode::None,
            RoundingMode::Floor => MobileRoundingMode::Floor,
            RoundingMode::Ceil => MobileRoundingMode::Ceil,
            _ => MobileRoundingMode::Nearest,
        },
        imsak_minutes: r.imsak_minutes,
        include_sunnah: r.include_sunnah,
        fajr_offset_min: 0.0,
        sunrise_offset_min: 0.0,
        dhuhr_offset_min: 0.0,
        asr_offset_min: 0.0,
        maghrib_offset_min: 0.0,
        isha_offset_min: 0.0,
        authorities: None,
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobilePrayerInstant {
    pub time24: String,
    pub time_hms: String,
    pub minutes: Option<f64>,
    pub timestamp_ms: Option<i64>,
}

impl From<PrayerInstant> for MobilePrayerInstant {
    fn from(i: PrayerInstant) -> Self {
        Self {
            time24: i.time24,
            time_hms: i.time_hms,
            minutes: i.minutes,
            timestamp_ms: i.timestamp_ms,
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobilePrayerDay {
    pub date: String,
    pub time_zone: String,
    /// `"calibrated"`, `"astronomical"` or `"authority"`.
    pub source: String,
    /// The authority that computed this day (e.g. `"dum-rt"`), if any.
    pub authority: Option<String>,
    pub is_ramadan: bool,
    pub fajr: MobilePrayerInstant,
    pub sunrise: MobilePrayerInstant,
    pub dhuhr: MobilePrayerInstant,
    pub asr: MobilePrayerInstant,
    pub maghrib: MobilePrayerInstant,
    pub isha: MobilePrayerInstant,
    pub imsak: Option<MobilePrayerInstant>,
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
            imsak: d.imsak.map(Into::into),
        }
    }
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileQiblaInfo {
    pub bearing_deg: f64,
    pub distance_km: f64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileSolarPosition {
    pub altitude_deg: f64,
    pub declination_deg: f64,
    pub hour_angle_deg: f64,
}

/// Pre-resolved calculator bound to one location + config (zero repeated setup).
#[derive(uniffi::Object)]
pub struct MobilePreparedLocation {
    inner: PreparedLocation,
}

#[uniffi::export]
impl MobilePreparedLocation {
    pub fn day(&self, year: i32, month: u32, day: u32) -> Result<MobilePrayerDay, MobilePrayerError> {
        Ok(self.inner.day(make_date(year, month, day)?)?.into())
    }

    pub fn day_str(&self, date: String) -> Result<MobilePrayerDay, MobilePrayerError> {
        Ok(self.inner.day_str(&date)?.into())
    }

    pub fn month(&self, year: i32, month: u32) -> Result<Vec<MobilePrayerDay>, MobilePrayerError> {
        Ok(self.inner.month(year, month)?.into_iter().map(Into::into).collect())
    }

    pub fn year(&self, year: i32) -> Result<Vec<MobilePrayerDay>, MobilePrayerError> {
        Ok(self.inner.year(year)?.into_iter().map(Into::into).collect())
    }

    pub fn range(&self, start: String, end: String) -> Result<Vec<MobilePrayerDay>, MobilePrayerError> {
        let s = parse_date(&start)?;
        let e = parse_date(&end)?;
        Ok(self.inner.range(s, e)?.into_iter().map(Into::into).collect())
    }
}

/// A batch place: a location and, optionally, rules for it alone.
#[derive(Debug, Clone, uniffi::Record)]
pub struct MobilePlace {
    pub location: MobileLocation,
    pub rules: Option<MobileRules>,
}

fn core_places(places: &[MobilePlace]) -> Result<Vec<(Location, Option<Rules>)>, MobilePrayerError> {
    places
        .iter()
        .map(|p| Ok((p.location.to_core(), p.rules.as_ref().map(MobileRules::to_core).transpose()?)))
        .collect()
}

fn refs(v: &[(Location, Option<Rules>)]) -> Vec<(&Location, Option<&Rules>)> {
    v.iter().map(|(l, r)| (l, r.as_ref())).collect()
}

/// High-speed native Rust prayer engine for Kotlin (Android) and Swift (iOS / macOS).
#[derive(uniffi::Object)]
pub struct MobilePrayerEngine {
    inner: PrayerEngine,
}

#[uniffi::export]
impl MobilePrayerEngine {
    #[uniffi::constructor]
    pub fn new(rules: Option<MobileRules>) -> Result<Arc<Self>, MobilePrayerError> {
        let r = match rules {
            Some(r) => r.to_core()?,
            None => Rules::default(),
        };
        Ok(Arc::new(Self { inner: PrayerEngine::new(r) }))
    }

    /// Replaces the default rules (safe while other threads compute). Places prepared before keep theirs.
    pub fn set_rules(&self, rules: MobileRules) -> Result<(), MobilePrayerError> {
        self.inner.set_rules(rules.to_core()?);
        Ok(())
    }

    /// Whether `prepared` was prepared with rules equal to the current default rules.
    pub fn is_current(&self, prepared: Arc<MobilePreparedLocation>) -> bool {
        self.inner.is_current(&prepared.inner)
    }

    /// Like `prepare`, with `rules` for this place instead of the defaults.
    pub fn prepare_with(
        &self,
        location: MobileLocation,
        rules: MobileRules,
    ) -> Result<Arc<MobilePreparedLocation>, MobilePrayerError> {
        let prepared = self.inner.prepare_with(&location.to_core(), &rules.to_core()?)?;
        Ok(Arc::new(MobilePreparedLocation { inner: prepared }))
    }

    /// Like `batch_day`, each place with its own rules (`None`: the engine's defaults).
    pub fn batch_day_with(&self, places: Vec<MobilePlace>, year: i32, month: u32, day: u32) -> Result<Vec<MobilePrayerDay>, MobilePrayerError> {
        let d = make_date(year, month, day)?;
        let owned = core_places(&places)?;
        self.inner.batch_day_with(&refs(&owned), d).into_iter().map(|r| r.result.map(Into::into).map_err(Into::into)).collect()
    }

    /// Like `batch_month`, each place with its own rules.
    pub fn batch_month_with(&self, places: Vec<MobilePlace>, year: i32, month: u32) -> Result<Vec<Vec<MobilePrayerDay>>, MobilePrayerError> {
        let owned = core_places(&places)?;
        self.inner.batch_month_with(&refs(&owned), year, month).into_iter().map(|r| r.result.map(|d| d.into_iter().map(Into::into).collect()).map_err(Into::into)).collect()
    }

    /// Like `batch_year`, each place with its own rules.
    pub fn batch_year_with(&self, places: Vec<MobilePlace>, year: i32) -> Result<Vec<Vec<MobilePrayerDay>>, MobilePrayerError> {
        let owned = core_places(&places)?;
        self.inner.batch_year_with(&refs(&owned), year).into_iter().map(|r| r.result.map(|d| d.into_iter().map(Into::into).collect()).map_err(Into::into)).collect()
    }

    /// Like `batch_range`, each place with its own rules.
    pub fn batch_range_with(&self, places: Vec<MobilePlace>, start: String, end: String) -> Result<Vec<Vec<MobilePrayerDay>>, MobilePrayerError> {
        let (s, e) = (parse_date(&start)?, parse_date(&end)?);
        let owned = core_places(&places)?;
        self.inner.batch_range_with(&refs(&owned), s, e).into_iter().map(|r| r.result.map(|d| d.into_iter().map(Into::into).collect()).map_err(Into::into)).collect()
    }

    #[uniffi::constructor]
    pub fn calibrated() -> Arc<Self> {
        Arc::new(Self {
            inner: PrayerEngine::calibrated(),
        })
    }

    pub fn prepare(
        &self,
        location: MobileLocation,
    ) -> Result<Arc<MobilePreparedLocation>, MobilePrayerError> {
        let prepared = self.inner.prepare(&location.to_core())?;
        Ok(Arc::new(MobilePreparedLocation { inner: prepared }))
    }

    pub fn day(
        &self,
        location: MobileLocation,
        year: i32,
        month: u32,
        day: u32,
    ) -> Result<MobilePrayerDay, MobilePrayerError> {
        Ok(self.inner.day(&location.to_core(), make_date(year, month, day)?)?.into())
    }

    pub fn month(
        &self,
        location: MobileLocation,
        year: i32,
        month: u32,
    ) -> Result<Vec<MobilePrayerDay>, MobilePrayerError> {
        Ok(self.inner.month(&location.to_core(), year, month)?.into_iter().map(Into::into).collect())
    }

    pub fn year(
        &self,
        location: MobileLocation,
        year: i32,
    ) -> Result<Vec<MobilePrayerDay>, MobilePrayerError> {
        Ok(self.inner.year(&location.to_core(), year)?.into_iter().map(Into::into).collect())
    }

    pub fn range(
        &self,
        location: MobileLocation,
        start: String,
        end: String,
    ) -> Result<Vec<MobilePrayerDay>, MobilePrayerError> {
        let s = parse_date(&start)?;
        let e = parse_date(&end)?;
        Ok(self.inner.range(&location.to_core(), s, e)?.into_iter().map(Into::into).collect())
    }

    pub fn batch_day(
        &self,
        locations: Vec<MobileLocation>,
        year: i32,
        month: u32,
        day: u32,
    ) -> Result<Vec<MobilePrayerDay>, MobilePrayerError> {
        let d = make_date(year, month, day)?;
        let locs: Vec<Location> = locations.iter().map(MobileLocation::to_core).collect();
        self.inner
            .batch_day(&locs, d)
            .into_iter()
            .map(|r| r.result.map(Into::into).map_err(Into::into))
            .collect()
    }

    pub fn batch_month(
        &self,
        locations: Vec<MobileLocation>,
        year: i32,
        month: u32,
    ) -> Result<Vec<Vec<MobilePrayerDay>>, MobilePrayerError> {
        let locs: Vec<Location> = locations.iter().map(MobileLocation::to_core).collect();
        self.inner
            .batch_month(&locs, year, month)
            .into_iter()
            .map(|r| {
                r.result
                    .map(|days| days.into_iter().map(Into::into).collect())
                    .map_err(Into::into)
            })
            .collect()
    }

    pub fn batch_year(
        &self,
        locations: Vec<MobileLocation>,
        year: i32,
    ) -> Result<Vec<Vec<MobilePrayerDay>>, MobilePrayerError> {
        let locs: Vec<Location> = locations.iter().map(MobileLocation::to_core).collect();
        self.inner
            .batch_year(&locs, year)
            .into_iter()
            .map(|r| {
                r.result
                    .map(|days| days.into_iter().map(Into::into).collect())
                    .map_err(Into::into)
            })
            .collect()
    }

    pub fn batch_range(
        &self,
        locations: Vec<MobileLocation>,
        start: String,
        end: String,
    ) -> Result<Vec<Vec<MobilePrayerDay>>, MobilePrayerError> {
        let s = parse_date(&start)?;
        let e = parse_date(&end)?;
        let locs: Vec<Location> = locations.iter().map(MobileLocation::to_core).collect();
        self.inner
            .batch_range(&locs, s, e)
            .into_iter()
            .map(|r| {
                r.result
                    .map(|days| days.into_iter().map(Into::into).collect())
                    .map_err(Into::into)
            })
            .collect()
    }
}

#[uniffi::export]
pub fn mobile_qibla(latitude: f64, longitude: f64) -> Result<MobileQiblaInfo, MobilePrayerError> {
    let q = core_qibla(latitude, longitude)?;
    Ok(MobileQiblaInfo {
        bearing_deg: q.bearing_deg,
        distance_km: q.distance_km,
    })
}

#[uniffi::export]
pub fn mobile_solar_position(
    timestamp_ms: f64,
    latitude: f64,
    longitude: f64,
) -> MobileSolarPosition {
    let s = core_solar(timestamp_ms, latitude, longitude);
    MobileSolarPosition {
        altitude_deg: s.altitude_deg,
        declination_deg: s.declination_deg,
        hour_angle_deg: s.hour_angle_deg,
    }
}

#[uniffi::export]
pub fn mobile_calibrated_countries() -> Vec<String> {
    core_countries()
}

#[uniffi::export]
pub fn mobile_is_calibrated_country(code: String) -> bool {
    core_is_calibrated(&code)
}

#[uniffi::export]
pub fn mobile_engine_version() -> String {
    mihrab_prayer::engine_version().to_string()
}

#[uniffi::export]
pub fn mobile_rules_version() -> String {
    mihrab_prayer::rules_version().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_rules_are_the_core_rules() {
        assert_eq!(mobile_rules(None).to_core().unwrap(), Rules::default());
        let all = [
            MobileMethodPreset::Mwl, MobileMethodPreset::Isna, MobileMethodPreset::Egypt, MobileMethodPreset::UmmAlQura,
            MobileMethodPreset::Karachi, MobileMethodPreset::Dubai, MobileMethodPreset::Qatar, MobileMethodPreset::Kuwait,
            MobileMethodPreset::Singapore, MobileMethodPreset::TurkeyDiyanet, MobileMethodPreset::MoonsightingCommittee,
            MobileMethodPreset::Gulf, MobileMethodPreset::France, MobileMethodPreset::Russia, MobileMethodPreset::Jakim,
            MobileMethodPreset::Kemenag, MobileMethodPreset::Tunisia, MobileMethodPreset::Algeria, MobileMethodPreset::Morocco,
            MobileMethodPreset::Portugal, MobileMethodPreset::Jordan,
        ];
        assert_eq!(all.len(), MethodPreset::ALL.len());
        for p in all {
            assert_eq!(mobile_rules(Some(p)).to_core().unwrap(), Rules::preset(p.into()), "{p:?}");
        }
        let mut r = mobile_rules(Some(MobileMethodPreset::Isna));
        r.fajr_offset_min = 2.0;
        r.authorities = Some("auto".into());
        assert_eq!(r.to_core().unwrap(), Rules::preset(MethodPreset::Isna).with_offsets(mihrab_prayer::PrayerOffsets::zero().fajr(2.0)).with_authorities(AuthorityPolicy::Auto));
    }
}
