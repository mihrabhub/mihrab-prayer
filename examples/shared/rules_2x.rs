//! The 2.x way of giving rules, translated into 3.0 [`Rules`], so the frozen 2.x reference keeps being run by the
//! new engine. It states, in one place, every difference in meaning between the two:
//!
//! - 2.x ignored the angles, isha interval, high-latitude rule and rounding in calibrated countries; 3.0 applies
//!   what is set. The translation leaves them out there.
//! - 2.x could not tell "Shafi'i asked for" from "nothing asked": left out in calibrated countries.
//! - 2.x added a preset's own precaution minutes to the official rule in mode `Auto`; here they become offsets.
//! - imsak and the night's thirds were settings; they are functions now.
#![allow(dead_code)]
use chrono::NaiveDate;
use mihrab_prayer as new;
use mihrab_prayer::{HighLatitudeRule, Location, MethodPreset, MidnightRule, PerPrayer, PrayerError, PrayerInstant, RoundingMode, Settings, Shafaq};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AsrMadhhab { Shafii, Hanafi }
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CalculationMode { Auto, CalibratedOnly, AstronomicalOnly }

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PrayerOffsets(pub [f64; 6]);
impl PrayerOffsets {
    pub fn zero() -> Self { Self([0.0; 6]) }
    pub fn fajr(mut self, v: f64) -> Self { self.0[0] = v; self }
    pub fn sunrise(mut self, v: f64) -> Self { self.0[1] = v; self }
    pub fn dhuhr(mut self, v: f64) -> Self { self.0[2] = v; self }
    pub fn asr(mut self, v: f64) -> Self { self.0[3] = v; self }
    pub fn maghrib(mut self, v: f64) -> Self { self.0[4] = v; self }
    pub fn isha(mut self, v: f64) -> Self { self.0[5] = v; self }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HorizonConfig { sunrise: f64, sunset: f64, elevation: bool, twilight: bool, coeff: f64 }
impl HorizonConfig {
    pub fn standard() -> Self { Self { sunrise: 0.8333, sunset: 0.8333, elevation: true, twilight: false, coeff: 0.0347 } }
    pub fn with_horizon_dip(mut self, a: f64, b: f64) -> Self { self.sunrise = a; self.sunset = b; self }
    pub fn with_elevation_enabled(mut self, v: bool) -> Self { self.elevation = v; self }
    pub fn with_elevation_on_twilight(mut self, v: bool) -> Self { self.twilight = v; self }
    pub fn with_elevation_coeff(mut self, v: f64) -> Self { self.coeff = v; self }
}

#[derive(Debug, Clone)]
pub struct Rules {
    preset: MethodPreset,
    mode: CalculationMode,
    fajr_angle: Option<f64>,
    isha_angle: Option<f64>,
    isha_interval: Option<f64>,
    ramadan_isha_interval: Option<f64>,
    asr: AsrMadhhab,
    horizon: HorizonConfig,
    high_latitude: HighLatitudeRule,
    rounding: RoundingMode,
    precaution: Option<PrayerOffsets>,
    offsets: PrayerOffsets,
    include_sunnah: bool,
    shafaq: Shafaq,
    midnight_rule: MidnightRule,
    imsak: Option<f64>,
}
impl Default for Rules {
    fn default() -> Self { Self::preset(MethodPreset::Mwl).with_mode(CalculationMode::Auto) }
}
impl Rules {
    pub fn preset(preset: MethodPreset) -> Self {
        Self {
            preset, mode: CalculationMode::AstronomicalOnly, fajr_angle: None, isha_angle: None, isha_interval: None,
            ramadan_isha_interval: None, asr: AsrMadhhab::Shafii, horizon: HorizonConfig::standard(),
            high_latitude: HighLatitudeRule::AngleBased, rounding: RoundingMode::Nearest, precaution: None,
            offsets: PrayerOffsets::zero(), include_sunnah: false, shafaq: Shafaq::General,
            midnight_rule: MidnightRule::MaghribToFajr, imsak: None,
        }
    }
    pub fn calibrated() -> Self { Self::default().with_mode(CalculationMode::CalibratedOnly) }
    pub fn accurate(self) -> Self { self.with_rounding(RoundingMode::None) }
    pub fn with_mode(mut self, v: CalculationMode) -> Self { self.mode = v; self }
    pub fn with_fajr_angle(mut self, v: f64) -> Self { self.fajr_angle = Some(v); self }
    pub fn with_isha_angle(mut self, v: f64) -> Self { self.isha_angle = Some(v); self }
    pub fn with_isha_interval(mut self, v: f64) -> Self { self.isha_interval = Some(v); self }
    pub fn with_ramadan_isha_interval(mut self, v: f64) -> Self { self.ramadan_isha_interval = Some(v); self }
    pub fn with_asr_madhhab(mut self, v: AsrMadhhab) -> Self { self.asr = v; self }
    pub fn with_horizon(mut self, v: HorizonConfig) -> Self { self.horizon = v; self }
    pub fn with_elevation_enabled(mut self, v: bool) -> Self { self.horizon.elevation = v; self }
    pub fn with_high_latitude(mut self, v: HighLatitudeRule) -> Self { self.high_latitude = v; self }
    pub fn with_rounding(mut self, v: RoundingMode) -> Self { self.rounding = v; self }
    pub fn with_precaution(mut self, v: PrayerOffsets) -> Self { self.precaution = Some(v); self }
    pub fn with_offsets(mut self, v: PrayerOffsets) -> Self { self.offsets = v; self }
    pub fn with_sunnah_times(mut self, v: bool) -> Self { self.include_sunnah = v; self }
    pub fn with_shafaq(mut self, v: Shafaq) -> Self { self.shafaq = v; self }
    pub fn with_midnight_rule(mut self, v: MidnightRule) -> Self { self.midnight_rule = v; self }
    pub fn with_imsak(mut self, v: Option<f64>) -> Self { self.imsak = v; self }

    /// The 2.x table of the presets' own minutes.
    fn preset_precaution(&self) -> [f64; 6] {
        match self.preset {
            MethodPreset::Dubai => [0.0, -3.0, 3.0, 0.0, 3.0, 0.0],
            MethodPreset::Singapore => [0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            MethodPreset::TurkeyDiyanet => [0.0, -7.0, 5.0, 4.0, 7.0, 0.0],
            MethodPreset::MoonsightingCommittee => [0.0, 0.0, 5.0, 0.0, 3.0, 0.0],
            MethodPreset::Portugal => [0.0, 0.0, 0.0, 0.0, 3.0, 0.0],
            MethodPreset::Jordan => [0.0, 0.0, 0.0, 0.0, 5.0, 0.0],
            _ => [0.0; 6],
        }
    }

    /// The 3.0 rules that say the same for this place: for its days, and for its night.
    pub fn translate(&self, loc: &Location) -> (new::Rules, new::Rules) {
        let calibrated = self.mode != CalculationMode::AstronomicalOnly
            && loc.country_code.as_deref().is_some_and(new::is_calibrated_country);
        let mut s = Settings::new();
        let mut minutes = self.offsets.0;
        let mut add = |p: [f64; 6]| for i in 0..6 { minutes[i] += p[i]; };
        if calibrated {
            add(self.precaution.map_or(self.preset_precaution(), |p| p.0));
        } else if let Some(p) = self.precaution {
            s = s.method_offsets(false);
            add(p.0);
        }
        if minutes != [0.0; 6] {
            let m = minutes;
            s = s.offsets(PerPrayer::default().fajr(m[0]).sunrise(m[1]).dhuhr(m[2]).asr(m[3]).maghrib(m[4]).isha(m[5]));
        }
        if self.asr == AsrMadhhab::Hanafi { s = s.asr(new::Asr::Hanafi); }
        if !self.horizon.elevation { s = s.elevation(false); }
        if self.midnight_rule != MidnightRule::MaghribToFajr { s = s.midnight_rule(self.midnight_rule); }
        let mut night = s;
        if calibrated {
            if self.rounding != RoundingMode::Nearest { night = night.rounding_each(PerPrayer::default().isha(self.rounding)); }
        } else {
            if let Some(v) = self.fajr_angle { s = s.fajr_angle(v); }
            if let Some(v) = self.isha_angle { s = s.isha_angle(v); }
            if let Some(v) = self.isha_interval { s = s.isha_interval(v); }
            if let Some(v) = self.ramadan_isha_interval { s = s.ramadan_isha_interval(v); }
            if self.high_latitude != HighLatitudeRule::AngleBased { s = s.high_latitude(self.high_latitude); }
            if self.rounding != RoundingMode::Nearest { s = s.rounding(self.rounding); }
            if self.shafaq != Shafaq::General { s = s.shafaq(self.shafaq); }
            let (h, d) = (self.horizon, HorizonConfig::standard());
            if h.sunrise != d.sunrise { s = s.sunrise_dip(h.sunrise); }
            if h.sunset != d.sunset { s = s.sunset_dip(h.sunset); }
            if h.twilight { s = s.elevation_on_twilight(true); }
            if h.coeff != d.coeff { s = s.elevation_coeff(h.coeff); }
            night = s;
        }
        let methods = match self.mode {
            CalculationMode::CalibratedOnly => vec![new::Method::Calibrated],
            CalculationMode::AstronomicalOnly => vec![self.preset.into()],
            CalculationMode::Auto => vec![new::Method::Calibrated, self.preset.into()],
        };
        let rules = |s| new::Rules::using(methods.clone()).with(s);
        (rules(s), rules(night))
    }
}

/// The source as 2.x wrote it in JSON.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub enum Source { Calibrated { country_code: String }, Astronomical, Authority { id: String } }
impl From<new::CalculationSource> for Source {
    fn from(s: new::CalculationSource) -> Self {
        match s {
            new::CalculationSource::Calibrated { country_code } => Self::Calibrated { country_code },
            new::CalculationSource::Authority { id } => Self::Authority { id },
            _ => Self::Astronomical,
        }
    }
}

/// A day and a night in the 2.x shape.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SunnahTimes { middle_of_night: PrayerInstant, last_third_of_night: PrayerInstant, night_duration_minutes: f64 }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Day {
    pub date: String, time_zone: String, source: Source, is_ramadan: bool, imsak: Option<PrayerInstant>,
    fajr: PrayerInstant, sunrise: PrayerInstant, dhuhr: PrayerInstant, asr: PrayerInstant, maghrib: PrayerInstant,
    isha: PrayerInstant, sunnah: Option<SunnahTimes>,
}

/// 3.0 names every method tried; 2.x named the country only.
fn old_err(e: PrayerError) -> PrayerError {
    match e {
        PrayerError::NotCovered { country, .. } => PrayerError::UnsupportedCountry(country),
        e => e,
    }
}

pub struct Prepared { days: new::PreparedLocation, nights: new::PreparedLocation, rules: Rules }
impl Prepared {
    fn shape(&self, d: new::PrayerDay) -> Day {
        let date = NaiveDate::parse_from_str(&d.date, "%Y-%m-%d").unwrap();
        Day {
            imsak: self.rules.imsak.map(|n| d.imsak(n).unwrap()).filter(|i| i.minutes.is_some()),
            sunnah: if self.rules.include_sunnah { self.sunnah_times(date).ok() } else { None },
            date: d.date, time_zone: d.time_zone, source: d.source.into(), is_ramadan: d.is_ramadan, fajr: d.fajr,
            sunrise: d.sunrise, dhuhr: d.dhuhr, asr: d.asr, maghrib: d.maghrib, isha: d.isha,
        }
    }
    pub fn day(&self, d: NaiveDate) -> Result<Day, PrayerError> { self.days.day(d).map(|x| self.shape(x)).map_err(old_err) }
    pub fn year(&self, y: i32) -> Result<Vec<Day>, PrayerError> { self.list(self.days.year(y)) }
    fn list(&self, r: Result<Vec<new::PrayerDay>, PrayerError>) -> Result<Vec<Day>, PrayerError> {
        Ok(r.map_err(old_err)?.into_iter().map(|x| self.shape(x)).collect())
    }
    pub fn sunnah_times(&self, d: NaiveDate) -> Result<SunnahTimes, PrayerError> {
        let n = self.nights.night(d).map_err(old_err)?;
        Ok(SunnahTimes { middle_of_night: n.middle, last_third_of_night: n.last_third, night_duration_minutes: n.duration_minutes })
    }
}

pub struct BatchResult<T> { pub result: Result<T, PrayerError> }
pub struct PrayerEngine { rules: Rules, engine: new::PrayerEngine }
impl PrayerEngine {
    pub fn new(rules: Rules) -> Self { Self { rules, engine: new::PrayerEngine::default() } }
    pub fn calibrated() -> Self { Self::new(Rules::calibrated()) }
    pub fn prepare(&self, l: &Location) -> Result<Prepared, PrayerError> {
        let (days, nights) = self.rules.translate(l);
        Ok(Prepared {
            days: self.engine.prepare((l, &days)).map_err(old_err)?,
            nights: self.engine.prepare((l, &nights)).map_err(old_err)?,
            rules: self.rules.clone(),
        })
    }
    pub fn day(&self, l: &Location, d: NaiveDate) -> Result<Day, PrayerError> { self.prepare(l)?.day(d) }
    pub fn day_str(&self, l: &Location, d: &str) -> Result<Day, PrayerError> {
        let p = self.prepare(l)?;
        p.days.day_str(d).map(|x| p.shape(x)).map_err(old_err)
    }
    pub fn month(&self, l: &Location, y: i32, m: u32) -> Result<Vec<Day>, PrayerError> { let p = self.prepare(l)?; p.list(p.days.month(y, m)) }
    pub fn range(&self, l: &Location, a: NaiveDate, b: NaiveDate) -> Result<Vec<Day>, PrayerError> { let p = self.prepare(l)?; p.list(p.days.range(a, b)) }
    pub fn midnight(&self, l: &Location, d: NaiveDate) -> Result<PrayerInstant, PrayerError> { Ok(self.prepare(l)?.sunnah_times(d)?.middle_of_night) }

    fn batch<R, T>(&self, ls: &[Location], run: impl Fn(&[(&Location, Option<&new::Rules>)]) -> Vec<R>,
        shape: impl Fn(&Prepared, R) -> Result<T, PrayerError>) -> Vec<BatchResult<T>> {
        let rules: Vec<_> = ls.iter().map(|l| self.rules.translate(l).0).collect();
        let places: Vec<_> = ls.iter().zip(&rules).map(|(l, r)| (l, Some(r))).collect();
        run(&places).into_iter().zip(ls)
            .map(|(r, l)| BatchResult { result: self.prepare(l).and_then(|p| shape(&p, r)) }).collect()
    }
    pub fn batch_day(&self, ls: &[Location], d: NaiveDate) -> Vec<BatchResult<Day>> {
        self.batch(ls, |p| self.engine.batch_day(p, d), |p, r| r.result.map(|x| p.shape(x)).map_err(old_err))
    }
    pub fn batch_month(&self, ls: &[Location], y: i32, m: u32) -> Vec<BatchResult<Vec<Day>>> {
        self.batch(ls, |p| self.engine.batch_month(p, y, m), |p, r| p.list(r.result))
    }
    pub fn batch_year(&self, ls: &[Location], y: i32) -> Vec<BatchResult<Vec<Day>>> {
        self.batch(ls, |p| self.engine.batch_year(p, y), |p, r| p.list(r.result))
    }
    pub fn batch_range(&self, ls: &[Location], a: NaiveDate, b: NaiveDate) -> Vec<BatchResult<Vec<Day>>> {
        self.batch(ls, |p| self.engine.batch_range(p, a, b), |p, r| p.list(r.result))
    }
}
