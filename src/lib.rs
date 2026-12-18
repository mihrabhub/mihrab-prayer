// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! # mihrab-prayer
//!
//! Prayer-time calculation library by **MihrabHub** (<https://mihrabhub.com>): the calibrated engine used by
//! the Mihrab app, with an astronomical solver for places outside the calibrated countries.
//!
//! - [`PrayerEngine`] with a [`CalculationConfig`]: [`PrayerEngine::day`], [`PrayerEngine::month`],
//!   [`PrayerEngine::year`], [`PrayerEngine::range`], and the batch variants for several cities.
//! - Calibrated rules for 23 countries (fitted against their official calendars); other places use the
//!   astronomical solver with the method you choose.
//! - Options: elevation, horizon dip, precaution minutes, offsets, high-latitude rule, rounding, Ramadan isha,
//!   and the night thirds.
//! - [`solar_position`] and [`qibla`] (bearing and distance to the Kaaba).
//! - C ABI and WebAssembly entry points taking and returning JSON (`include/mihrab_prayer.h`).
//!
//! The calibrated results are checked against the app's own engine (`data/golden.json`).
//!
//! Licensed under the Mozilla Public License 2.0 (see `LICENSE`). The names and logo are covered by
//! `TRADEMARKS.md`. Showing "Powered by Mihrab Prayer - mihrabhub.com" with the times is not required, but we ask
//! for it (see `NOTICE`).

mod astronomy;
mod calibrated;
mod engine;
mod error;
pub mod ffi;
mod ramadan;
mod types;

pub use astronomy::{calculate_astronomical_day, qibla, solar_position};
pub use engine::{
    calculate_calibrated_json, calibrated_countries, is_calibrated_country, PrayerEngine,
    PreparedLocation,
};
pub use error::PrayerError;
pub use ramadan::{is_ramadan, is_ramadan_date};

/// Crate version of `mihrab-prayer` (e.g. `"1.0.8"`).
pub const ENGINE_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Returns the crate version of `mihrab-prayer` (e.g. `"1.0.8"`).
pub fn engine_version() -> &'static str {
    ENGINE_VERSION
}

/// Returns the generation timestamp/version of the bundled calibration rules
/// (`generatedAt` in `data/calibrated-rules.json`), so developers and CI pipelines
/// can compare against `https://mihrabhub.com/prayer/version.json`.
pub fn rules_version() -> &'static str {
    calibrated::rules_file()
        .get("generatedAt")
        .and_then(|v| v.as_str())
        .unwrap_or("unknown")
}

/// The bundled calibration rules, keyed by ISO-3166-1 alpha-2 country code: each country's `rule` (angles, horizon,
/// offsets, rounding), its `exceptions` (cities with their own adjustment) and the study metadata. Read-only.
pub fn calibrated_rules() -> &'static serde_json::Value {
    calibrated::rules()
}

/// The sun at instant `ms` (Unix milliseconds) seen from (`lat`, `lng`): altitude above the horizon, declination and
/// hour angle, all in degrees. The same function the calibrated engine solves on.
pub fn sun_horizontal(ms: f64, lat: f64, lng: f64) -> (f64, f64, f64) {
    calibrated::horizontal(ms, lat, lng)
}
pub use types::{
    AsrMadhhab, BatchDayResult, MidnightRule, Shafaq, TwilightModel, BatchScheduleResult, CalculationConfig, CalculationMode,
    CalculationSource, HighLatitudeRule, HorizonConfig, Location, MethodPreset, PrayerDay,
    PrayerInstant, PrayerName, PrayerOffsets, PrayerProgress, QiblaInfo, RoundingMode,
    SolarPosition, SunnahTimes,
};

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;
    use serde_json::Value;

    #[test]
    fn golden_parity_across_all_calibrated_countries() {
        let raw = include_str!("../data/golden.json");
        let vectors: Vec<Value> = serde_json::from_str(raw).expect("valid golden.json");
        assert!(vectors.len() >= 100, "expected substantial golden suite");

        let engine = PrayerEngine::calibrated();
        for (i, case) in vectors.iter().enumerate() {
            let inp = &case["input"];
            let exp = &case["expected"];

            let mut loc = Location::new(
                inp["lat"].as_f64().unwrap(),
                inp["lng"].as_f64().unwrap(),
                inp["timeZone"].as_str().unwrap(),
            )
            .with_country(inp["countryCode"].as_str().unwrap())
            .with_elevation(inp["elevationM"].as_f64().unwrap_or(0.0));

            if let Some(c) = inp["city"].as_str() {
                loc = loc.with_city(c);
            }
            if let Some(a) = inp["asciiName"].as_str() {
                loc = loc.with_ascii_name(a);
            }
            if let Some(id) = inp["cityId"].as_str() {
                loc = loc.with_city_id(id);
            }

            let date_str = inp["dateStr"].as_str().unwrap();
            let day = engine
                .day_str(&loc, date_str)
                .unwrap_or_else(|e| panic!("golden vector #{i} ({date_str}) failed: {e}"));

            for name in PrayerName::ALL {
                let k = name.as_str();
                let expected_t24 = exp[k]["time24"].as_str().unwrap();
                let got = day.get(name);
                assert_eq!(
                    got.time24, expected_t24,
                    "vector #{i} ({} {}) {k} mismatch",
                    loc.country_code.as_deref().unwrap_or(""),
                    date_str
                );
            }
        }
    }

    #[test]
    fn unified_day_month_year_range_and_sunnah() {
        let loc = Location::new(33.5731, -7.5898, "Africa/Casablanca")
            .with_country("MA")
            .with_city("Casablanca");

        let engine = PrayerEngine::new(CalculationConfig::default().with_sunnah_times(true));
        let d = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();

        let day = engine.day(&loc, d).expect("day failed");
        assert_eq!(
            day.source,
            CalculationSource::Calibrated {
                country_code: "MA".into()
            }
        );
        let sunnah = day.sunnah.as_ref().expect("sunnah should be computed");
        assert!(sunnah.night_duration_minutes > 600.0 && sunnah.night_duration_minutes < 900.0);

        let month = engine.month(&loc, 2026, 12).expect("month failed");
        assert_eq!(month.len(), 31);

        let year = engine.year(&loc, 2026).expect("year failed");
        assert_eq!(year.len(), 365);

        let noon_ms = day.dhuhr.timestamp_ms.unwrap() - 600_000;
        let prog = day.progress_at(noon_ms);
        assert_eq!(prog.next, Some(PrayerName::Dhuhr));
        assert_eq!(prog.remaining_seconds, Some(600));
    }

    #[test]
    fn multi_city_batch_calculation() {
        let cities = vec![
            Location::new(33.5731, -7.5898, "Africa/Casablanca")
                .with_country("MA")
                .with_city("Casablanca"),
            Location::new(21.4225, 39.8262, "Asia/Riyadh")
                .with_country("SA")
                .with_city("Makkah"),
            Location::new(51.5074, -0.1278, "Europe/London")
                .with_country("GB")
                .with_city("London"),
        ];

        let engine = PrayerEngine::default();
        let d = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let batch = engine.batch_day(&cities, d);
        assert_eq!(batch.len(), 3);
        assert!(batch[0].result.as_ref().unwrap().source != CalculationSource::Astronomical);
        assert!(batch[1].result.as_ref().unwrap().source != CalculationSource::Astronomical);
        assert_eq!(
            batch[2].result.as_ref().unwrap().source,
            CalculationSource::Astronomical
        );
    }

    #[test]
    fn elevation_toggle_horizon_precaution_and_high_latitude() {
        let mountain = Location::new(31.2, -7.9, "Africa/Casablanca").with_elevation(2500.0);
        let d = NaiveDate::from_ymd_opt(2026, 3, 21).unwrap();

        let with_elev = PrayerEngine::new(
            CalculationConfig::preset(MethodPreset::Mwl)
                .with_elevation_enabled(true)
                .with_rounding(RoundingMode::None),
        )
        .day(&mountain, d)
        .unwrap();

        let without_elev = PrayerEngine::new(
            CalculationConfig::preset(MethodPreset::Mwl)
                .with_elevation_enabled(false)
                .with_rounding(RoundingMode::None),
        )
        .day(&mountain, d)
        .unwrap();

        // At 2500m, sunrise must be noticeably earlier and maghrib noticeably later when elevation is enabled.
        assert!(with_elev.sunrise.minutes.unwrap() < without_elev.sunrise.minutes.unwrap() - 4.0);
        assert!(with_elev.maghrib.minutes.unwrap() > without_elev.maghrib.minutes.unwrap() + 4.0);

        // Precaution + custom horizon dip
        let custom = PrayerEngine::new(
            CalculationConfig::preset(MethodPreset::Egypt)
                .with_asr_madhhab(AsrMadhhab::Hanafi)
                .with_horizon(HorizonConfig::standard().with_horizon_dip(0.90, 0.85))
                .with_precaution(PrayerOffsets::zero().dhuhr(5.0).maghrib(3.0)),
        )
        .day(&mountain, d)
        .unwrap();
        assert_ne!(custom.maghrib.time24, "--:--");

        // High-latitude summer (Stockholm 59.33° N, June 21) — AngleBased guarantees valid Fajr/Isha.
        let stockholm = Location::new(59.3293, 18.0686, "Europe/Stockholm");
        let summer = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let hl = PrayerEngine::new(
            CalculationConfig::preset(MethodPreset::Mwl)
                .with_high_latitude(HighLatitudeRule::AngleBased),
        )
        .day(&stockholm, summer)
        .unwrap();
        assert_ne!(hl.fajr.time24, "--:--");
        assert_ne!(hl.isha.time24, "--:--");
    }

    #[test]
    fn qibla_and_solar_position() {
        let q = qibla(33.5731, -7.5898).expect("valid Qibla");
        assert!(q.bearing_deg > 90.0 && q.bearing_deg < 100.0);
        assert!(q.distance_km > 4700.0 && q.distance_km < 5000.0);

        let pos = solar_position(1_797_163_200_000.0, 33.5731, -7.5898);
        assert!(pos.altitude_deg.is_finite());
    }
}

#[cfg(test)]
mod tests_additions {
    use super::*;
    use chrono::NaiveDate;

    fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    #[test]
    fn moonsighting_committee_seasonal_fajr_isha() {
        // Expected fajr/isha from api.aladhan.com method 15 (Moonsighting Committee), checked 2026-12-13.
        let e = PrayerEngine::preset(MethodPreset::MoonsightingCommittee);
        let london = Location::new(51.5074, -0.1278, "Europe/London");
        let d = e.day(&london, ymd(2026, 6, 21)).unwrap();
        assert_eq!((d.fajr.time24.as_str(), d.isha.time24.as_str()), ("02:43", "22:42"));
        let d = e.day(&london, ymd(2026, 12, 13)).unwrap();
        assert_eq!((d.fajr.time24.as_str(), d.isha.time24.as_str()), ("06:17", "17:28"));
        let toronto = Location::new(43.6532, -79.3832, "America/Toronto");
        let d = e.day(&toronto, ymd(2026, 3, 21)).unwrap();
        assert_eq!((d.fajr.time24.as_str(), d.isha.time24.as_str()), ("05:48", "20:48"));
    }

    #[test]
    fn imsak_is_off_by_default_and_optional() {
        let loc = Location::new(30.0444, 31.2357, "Africa/Cairo");
        let e = PrayerEngine::preset(MethodPreset::Egypt);
        assert!(e.day(&loc, ymd(2026, 3, 1)).unwrap().imsak.is_none());
        let e = PrayerEngine::new(CalculationConfig::preset(MethodPreset::Egypt).with_imsak(Some(10.0)));
        let d = e.day(&loc, ymd(2026, 3, 1)).unwrap();
        let imsak = d.imsak.unwrap();
        assert_eq!(d.fajr.timestamp_ms.unwrap() - imsak.timestamp_ms.unwrap(), 600_000);
    }

    #[test]
    fn midnight_and_accurate_seconds() {
        let loc = Location::new(21.4225, 39.8262, "Asia/Riyadh");
        let e = PrayerEngine::new(CalculationConfig::preset(MethodPreset::UmmAlQura).accurate());
        let d = e.day(&loc, ymd(2026, 9, 1)).unwrap();
        let m = d.maghrib.minutes.unwrap();
        assert!(m.fract() != 0.0, "accurate mode keeps fractions");
        assert_eq!(d.maghrib.time_hms.len(), 8);
        let mid = e.midnight(&loc, ymd(2026, 9, 1)).unwrap();
        let next_fajr = e.day(&loc, ymd(2026, 9, 2)).unwrap().fajr.timestamp_ms.unwrap();
        let half = (next_fajr - d.maghrib.timestamp_ms.unwrap()) / 2;
        assert!((mid.timestamp_ms.unwrap() - d.maghrib.timestamp_ms.unwrap() - half).abs() <= 1);
        let e2 = PrayerEngine::new(
            CalculationConfig::preset(MethodPreset::UmmAlQura).with_midnight_rule(MidnightRule::MaghribToSunrise),
        );
        assert!(e2.midnight(&loc, ymd(2026, 9, 1)).unwrap().timestamp_ms > mid.timestamp_ms);
    }

    #[test]
    fn ffi_json_roundtrip() {
        use std::ffi::{CStr, CString};
        let call = |f: unsafe extern "C" fn(*const std::ffi::c_char) -> *mut std::ffi::c_char, req: &str| {
            let c = CString::new(req).unwrap();
            let p = unsafe { f(c.as_ptr()) };
            let s = unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_owned();
            unsafe { ffi::mihrab_prayer_free_string(p); }
            serde_json::from_str::<serde_json::Value>(&s).unwrap()
        };
        let v = call(ffi::mihrab_prayer_day, r#"{"location":{"latitude":21.4225,"longitude":39.8262,"time_zone":"Asia/Riyadh"},"date":"2026-09-01","preset":"UmmAlQura","config":{"imsak_minutes":10}}"#);
        assert!(v["ok"] == true && v["data"]["fajr"]["time24"].is_string() && v["data"]["imsak"]["time24"].is_string(), "{v}");
        let v = call(ffi::mihrab_prayer_month, r#"{"location":{"latitude":0,"longitude":0,"time_zone":"UTC"},"year":2026,"month":2}"#);
        assert_eq!(v["data"].as_array().unwrap().len(), 28);
    }
}


#[cfg(test)]
mod tests_high_latitude {
    use super::*;
    use chrono::NaiveDate;

    fn mins(t: &str) -> i32 {
        let (h, m) = t.split_once(':').unwrap();
        h.parse::<i32>().unwrap() * 60 + m.parse::<i32>().unwrap()
    }

    // Stockholm through the season the angle stops being reached: the angle-based and one-seventh rules must
    // give a time every day and move without jumps. (Middle of the night is only a cap: the time keeps the
    // angle until the sun stops reaching it, then drops to the middle of the night, by definition.)
    #[test]
    fn night_portion_rules_hold_and_move_smoothly() {
        let stockholm = Location::new(59.3293, 18.0686, "Europe/Stockholm");
        for rule in [HighLatitudeRule::AngleBased, HighLatitudeRule::OneSeventhOfTheNight] {
            let engine = PrayerEngine::new(CalculationConfig::preset(MethodPreset::Mwl).with_high_latitude(rule));
            let mut prev: Option<(i32, i32)> = None;
            let mut d = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
            while d <= NaiveDate::from_ymd_opt(2026, 10, 31).unwrap() {
                let day = engine.day(&stockholm, d).unwrap();
                assert_ne!(day.fajr.time24, "--:--", "{rule:?} {d}");
                assert_ne!(day.isha.time24, "--:--", "{rule:?} {d}");
                let (f, i) = (mins(&day.fajr.time24), mins(&day.isha.time24));
                let i = if i < 600 { i + 1440 } else { i };
                if let Some((pf, pi)) = prev {
                    // DST days shift every clock time by 60 minutes.
                    let dst = |x: i32| x.abs() > 50 && x.abs() < 70;
                    assert!((f - pf).abs() <= 6 || dst(f - pf), "{rule:?} fajr jump on {d}: {pf} -> {f}");
                    assert!((i - pi).abs() <= 6 || dst(i - pi), "{rule:?} isha jump on {d}: {pi} -> {i}");
                }
                prev = Some((f, i));
                d = d.succ_opt().unwrap();
            }
        }
    }

    // Where the angle is reached well inside the portion (Makkah), the rules change nothing.
    #[test]
    fn rules_leave_normal_latitudes_untouched() {
        let makkah = Location::new(21.4225, 39.8262, "Asia/Riyadh");
        let d = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let plain = PrayerEngine::new(CalculationConfig::preset(MethodPreset::Mwl)).day(&makkah, d).unwrap();
        for rule in [HighLatitudeRule::AngleBased, HighLatitudeRule::OneSeventhOfTheNight, HighLatitudeRule::MiddleOfTheNight] {
            let r = PrayerEngine::new(CalculationConfig::preset(MethodPreset::Mwl).with_high_latitude(rule)).day(&makkah, d).unwrap();
            assert_eq!(r.fajr.time24, plain.fajr.time24);
            assert_eq!(r.isha.time24, plain.isha.time24);
        }
    }
}
