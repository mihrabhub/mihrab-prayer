//! Compile-time API contract for 2.x. It builds only if the public Rust API is still source-compatible with
//! 2.0.0: every public item is named, every variant of every public enum is named, and every public struct
//! that users may build is built by a full struct literal. `#[non_exhaustive]` items (Rules and the
//! configuration enums) can grow in minor versions, so they are read field by field and matched with `_`.
//!
//! cargo build --example api_compat

#![allow(dead_code, unused_variables, unreachable_patterns)]
use chrono::NaiveDate;
use mihrab_prayer::*;

fn enums(
    a: AsrMadhhab, r: RoundingMode, h: HighLatitudeRule, p: MethodPreset, t: TwilightModel, s: Shafaq,
    m: MidnightRule, c: CalculationMode, src: CalculationSource, n: PrayerName, e: PrayerError,
) -> u32 {
    let mut k = 0;
    k += match a { AsrMadhhab::Shafii => 1, AsrMadhhab::Hanafi => 2, _ => 0 };
    k += match r { RoundingMode::None => 1, RoundingMode::Floor => 2, RoundingMode::Nearest => 3, RoundingMode::Ceil => 4, _ => 0 };
    k += match h {
        HighLatitudeRule::None => 1, HighLatitudeRule::MiddleOfTheNight => 2, HighLatitudeRule::OneSeventhOfTheNight => 3,
        HighLatitudeRule::AngleBased => 4, HighLatitudeRule::NearestLatitude => 5, _ => 0,
    };
    k += match p {
        MethodPreset::Mwl | MethodPreset::Isna | MethodPreset::Egypt | MethodPreset::UmmAlQura | MethodPreset::Karachi
        | MethodPreset::Dubai | MethodPreset::Qatar | MethodPreset::Kuwait | MethodPreset::Singapore
        | MethodPreset::TurkeyDiyanet | MethodPreset::MoonsightingCommittee | MethodPreset::Gulf | MethodPreset::France
        | MethodPreset::Russia | MethodPreset::Jakim | MethodPreset::Kemenag | MethodPreset::Tunisia
        | MethodPreset::Algeria | MethodPreset::Morocco | MethodPreset::Portugal | MethodPreset::Jordan => 1,
        _ => 0,
    };
    k += match t { TwilightModel::Angles => 1, TwilightModel::MoonsightingCommittee => 2, _ => 0 };
    k += match s { Shafaq::General => 1, Shafaq::Ahmer => 2, Shafaq::Abyad => 3, _ => 0 };
    k += match m { MidnightRule::MaghribToFajr => 1, MidnightRule::MaghribToSunrise => 2, _ => 0 };
    k += match c { CalculationMode::Auto => 1, CalculationMode::CalibratedOnly => 2, CalculationMode::AstronomicalOnly => 3, _ => 0 };
    k += match n {
        PrayerName::Fajr | PrayerName::Sunrise | PrayerName::Dhuhr | PrayerName::Asr | PrayerName::Maghrib
        | PrayerName::Isha => 1,
    };
    k += match e {
        PrayerError::InvalidCoordinates { lat, lng } => 1,
        PrayerError::InvalidDate(_) => 2,
        PrayerError::InvalidTimeZone(_) => 3,
        PrayerError::UnsupportedCountry(_) => 4,
        PrayerError::InvalidParameter(_) => 5,
        PrayerError::Internal(_) => 6,
    };
    k += src_variant(src);
    k
}

fn src_variant(s: CalculationSource) -> u32 {
    match s {
        CalculationSource::Calibrated { country_code } => 1,
        CalculationSource::Astronomical => 2,
        CalculationSource::Authority { id } => 3,
        _ => 0,
    }
}

fn structs() {
    let cfg = Rules::default();
    // Rules is non_exhaustive: every public field is read (a removed or renamed field breaks this).
    let _ = (cfg.mode, cfg.fajr_angle, cfg.isha_angle, cfg.isha_interval_min, cfg.ramadan_isha_interval_min,
             cfg.asr_madhhab, cfg.horizon, cfg.high_latitude, cfg.rounding, cfg.precaution, cfg.offsets,
             cfg.include_sunnah, cfg.twilight, cfg.shafaq, cfg.midnight_rule, cfg.imsak_minutes, &cfg.authorities);
    let l = Location::new(0.0, 0.0, "Etc/UTC");
    let _l: Location = Location { ..l.clone() };
    let _ = (l.latitude, l.longitude, &l.time_zone, &l.country_code, &l.city_id, l.elevation_m);
}

fn functions() -> Result<(), PrayerError> {
    let d = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
    let loc = Location::new(34.02, -6.84, "Africa/Casablanca")
        .with_country("MA").with_city("x").with_ascii_name("x").with_city_id("x").with_elevation(10.0);
    let cfg = Rules::preset(MethodPreset::Mwl)
        .accurate().with_twilight(TwilightModel::Angles).with_shafaq(Shafaq::General)
        .with_midnight_rule(MidnightRule::MaghribToFajr).with_imsak(Some(10.0)).with_mode(CalculationMode::Auto)
        .with_fajr_angle(18.0).with_isha_angle(17.0).with_isha_interval(90.0).with_ramadan_isha_interval(120.0)
        .with_asr_madhhab(AsrMadhhab::Shafii).with_horizon(HorizonConfig::standard()).with_elevation_enabled(false)
        .with_high_latitude(HighLatitudeRule::AngleBased).with_rounding(RoundingMode::Nearest)
        .with_precaution(PrayerOffsets::zero()).with_offsets(PrayerOffsets::zero()).with_sunnah_times(true);
    let _ = Rules::calibrated();
    let _h = HorizonConfig::standard().with_horizon_dip(0.0, 0.0).with_elevation_enabled(true)
        .with_elevation_on_twilight(false).with_elevation_coeff(0.0347);
    let o = PrayerOffsets::zero().add(PrayerOffsets::zero());
    let _: bool = o.is_zero();
    let e1: PrayerEngine = PrayerEngine::new(cfg.clone());
    let _e2 = PrayerEngine::calibrated();
    let _e3 = PrayerEngine::preset(MethodPreset::Isna);
    let _e4 = PrayerEngine::default();
    let _: std::sync::Arc<Rules> = e1.rules();
    e1.set_rules(cfg.clone());
    let _: Rules = Rules::authority("dum-rt").with_authorities(AuthorityPolicy::Auto);
    let _: Rules = Rules::from_json(&serde_json::json!({ "preset": "isna" }))?;
    let _: MethodPreset = MethodPreset::parse("isna")?;
    let _: [MethodPreset; 21] = MethodPreset::ALL;
    let _: AuthorityPolicy = AuthorityPolicy::parse("auto")?;
    let _: &str = AuthorityPolicy::Off.as_str();
    let _ = match AuthorityPolicy::Auto { AuthorityPolicy::Off => 0, AuthorityPolicy::Auto => 1, AuthorityPolicy::Only(id) => 2, _ => 3 };
    let p: PreparedLocation = e1.prepare(&loc)?;
    let _: &Rules = p.rules();
    let _: bool = e1.is_current(&p);
    let _: PreparedLocation = e1.prepare_with(&loc, &cfg)?;
    let day: PrayerDay = p.day(d)?;
    let _: PrayerDay = p.day_str("2026-06-21")?;
    let _: Vec<PrayerDay> = p.month(2026, 6)?;
    let _: Vec<PrayerDay> = p.year(2026)?;
    let _: Vec<PrayerDay> = p.range(d, d)?;
    let _: SunnahTimes = p.sunnah_times(d)?;
    let _: PrayerDay = e1.day(&loc, d)?;
    let _: PrayerDay = e1.day_str(&loc, "2026-06-21")?;
    let _: Vec<PrayerDay> = e1.month(&loc, 2026, 6)?;
    let _: Vec<PrayerDay> = e1.year(&loc, 2026)?;
    let _: Vec<PrayerDay> = e1.range(&loc, d, d)?;
    let _: SunnahTimes = e1.sunnah_times(&loc, d)?;
    let _: PrayerInstant = e1.midnight(&loc, d)?;
    let locs = vec![loc.clone()];
    let _: Vec<BatchDayResult> = e1.batch_day(&locs, d);
    let _: Vec<BatchScheduleResult> = e1.batch_month(&locs, 2026, 6);
    let _: Vec<BatchScheduleResult> = e1.batch_year(&locs, 2026);
    let _: Vec<BatchScheduleResult> = e1.batch_range(&locs, d, d);
    let places: Vec<(&Location, Option<&Rules>)> = vec![(&loc, None), (&loc, Some(&cfg))];
    let _: Vec<BatchDayResult> = e1.batch_day_with(&places, d);
    let _: Vec<BatchScheduleResult> = e1.batch_month_with(&places, 2026, 6);
    let _: Vec<BatchScheduleResult> = e1.batch_year_with(&places, 2026);
    let _: Vec<BatchScheduleResult> = e1.batch_range_with(&places, d, d);
    let _: &PrayerInstant = day.get(PrayerName::Fajr);
    let _: PrayerProgress = day.progress_at(0);
    let _ = (&day.date, &day.time_zone, &day.source, day.is_ramadan, &day.imsak, &day.fajr, &day.sunrise,
             &day.dhuhr, &day.asr, &day.maghrib, &day.isha, &day.sunnah);
    let i = PrayerInstant::none();
    let _ = (&i.time24, &i.time_hms, i.minutes, i.timestamp_ms);
    let _: serde_json::Value = calculate_calibrated_json(&serde_json::json!({}))
        .unwrap_or(serde_json::Value::Null);
    let _: bool = is_calibrated_country("MA");
    let _: Vec<String> = calibrated_countries();
    let _: SolarPosition = solar_position(0.0, 0.0, 0.0);
    let _: QiblaInfo = qibla(0.0, 0.0)?;
    let _: PrayerDay = calculate_astronomical_day(&loc, d, &cfg)?;
    let _: Option<bool> = is_ramadan("2026-03-01");
    let _: Option<bool> = is_ramadan_date(d);
    let _: &str = ENGINE_VERSION;
    let _: &str = engine_version();
    let _: &str = rules_version();
    let _: &serde_json::Value = calibrated_rules();
    let _: (f64, f64, f64) = sun_horizontal(0.0, 0.0, 0.0);
    Ok(())
}

fn main() {
    structs();
    functions().unwrap();
    println!("api_compat ok");
}
