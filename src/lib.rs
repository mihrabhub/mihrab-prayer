// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! # mihrab-prayer
//!
//! Prayer-time calculation library by **MihrabHub** (<https://mihrabhub.com>): the calibrated engine used by
//! the Mihrab app, with an astronomical solver for places outside the calibrated countries.
//!
//! - [`PrayerEngine`] with a [`Rules`]: [`PrayerEngine::day`], [`PrayerEngine::month`],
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
pub mod authority;
mod engine;
mod error;
pub mod ffi;
mod ramadan;
mod tz;
mod types;

pub use astronomy::{calculate_astronomical_day, qibla, solar_position};
pub use engine::{
    calculate_calibrated_json, calibrated_countries, is_calibrated_country, PrayerEngine,
    PreparedLocation,
};
pub use error::PrayerError;
pub use tz::tzdb_version;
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
    AuthorityPolicy,
    AsrMadhhab, BatchDayResult, MidnightRule, Shafaq, TwilightModel, BatchScheduleResult, Rules, CalculationMode,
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

        let engine = PrayerEngine::new(Rules::default().with_sunnah_times(true));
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
            Rules::preset(MethodPreset::Mwl)
                .with_elevation_enabled(true)
                .with_rounding(RoundingMode::None),
        )
        .day(&mountain, d)
        .unwrap();

        let without_elev = PrayerEngine::new(
            Rules::preset(MethodPreset::Mwl)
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
            Rules::preset(MethodPreset::Egypt)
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
            Rules::preset(MethodPreset::Mwl)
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
        let e = PrayerEngine::new(Rules::preset(MethodPreset::Egypt).with_imsak(Some(10.0)));
        let d = e.day(&loc, ymd(2026, 3, 1)).unwrap();
        let imsak = d.imsak.unwrap();
        assert_eq!(d.fajr.timestamp_ms.unwrap() - imsak.timestamp_ms.unwrap(), 600_000);
    }

    #[test]
    fn midnight_and_accurate_seconds() {
        let loc = Location::new(21.4225, 39.8262, "Asia/Riyadh");
        let e = PrayerEngine::new(Rules::preset(MethodPreset::UmmAlQura).accurate());
        let d = e.day(&loc, ymd(2026, 9, 1)).unwrap();
        let m = d.maghrib.minutes.unwrap();
        assert!(m.fract() != 0.0, "accurate mode keeps fractions");
        assert_eq!(d.maghrib.time_hms.len(), 8);
        let mid = e.midnight(&loc, ymd(2026, 9, 1)).unwrap();
        let next_fajr = e.day(&loc, ymd(2026, 9, 2)).unwrap().fajr.timestamp_ms.unwrap();
        let half = (next_fajr - d.maghrib.timestamp_ms.unwrap()) / 2;
        assert!((mid.timestamp_ms.unwrap() - d.maghrib.timestamp_ms.unwrap() - half).abs() <= 1);
        let e2 = PrayerEngine::new(
            Rules::preset(MethodPreset::UmmAlQura).with_midnight_rule(MidnightRule::MaghribToSunrise),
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
        let v = call(ffi::mihrab_prayer_day, r#"{"location":{"latitude":21.4225,"longitude":39.8262,"time_zone":"Asia/Riyadh"},"date":"2026-09-01","rules":{"preset":"UmmAlQura","imsak_minutes":10}}"#);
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
            let engine = PrayerEngine::new(Rules::preset(MethodPreset::Mwl).with_high_latitude(rule));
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

    // Around the solstice the sun sets after local midnight in Reykjavik and Nuuk: maghrib and isha belong to the
    // day that is ending, with their instants on the next calendar day.
    #[test]
    fn sunset_after_local_midnight_is_found() {
        for (name, loc) in [
            ("Reykjavik", Location::new(64.1355, -21.8954, "Atlantic/Reykjavik")),
            ("Nuuk", Location::new(64.1835, -51.7216, "America/Nuuk")),
        ] {
            let engine = PrayerEngine::new(Rules::default().with_high_latitude(HighLatitudeRule::AngleBased));
            let (mut after_midnight, mut prev) = (0, None::<f64>);
            let mut d = NaiveDate::from_ymd_opt(2026, 5, 1).unwrap();
            while d <= NaiveDate::from_ymd_opt(2026, 8, 31).unwrap() {
                let day = engine.day(&loc, d).unwrap();
                let v = [&day.fajr, &day.sunrise, &day.dhuhr, &day.asr, &day.maghrib, &day.isha]
                    .map(|p| p.timestamp_ms.unwrap_or_else(|| panic!("{name} {d}: missing time")));
                assert!(v.windows(2).all(|w| w[0] < w[1]), "{name} {d}: out of order {v:?}");
                let m = day.maghrib.minutes.unwrap();
                after_midnight += (m >= 1440.0) as i32;
                if let Some(p) = prev {
                    assert!((m - p).abs() <= 5.0, "{name} {d}: maghrib jumps {p} -> {m}");
                }
                prev = Some(m);
                d = d.succ_opt().unwrap();
            }
            assert!(after_midnight > 0, "{name}: no sunset after midnight");
        }
    }

    // The mirror case: a zone far behind the sun, where the sun rises before local midnight.
    #[test]
    fn sunrise_before_local_midnight_is_found() {
        let loc = Location::new(65.0, 30.0, "Etc/UTC");
        let day = PrayerEngine::new(Rules::default()).day(&loc, NaiveDate::from_ymd_opt(2026, 6, 21).unwrap()).unwrap();
        let (sr, noon) = (day.sunrise.minutes.unwrap(), day.dhuhr.minutes.unwrap());
        assert!(sr < 0.0 && noon - sr < 720.0, "sunrise {sr}, noon {noon}");
        assert!(day.maghrib.minutes.unwrap() > noon);
    }

    // Where the angle is reached well inside the portion (Makkah), the rules change nothing.
    #[test]
    fn rules_leave_normal_latitudes_untouched() {
        let makkah = Location::new(21.4225, 39.8262, "Asia/Riyadh");
        let d = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let plain = PrayerEngine::new(Rules::preset(MethodPreset::Mwl)).day(&makkah, d).unwrap();
        for rule in [HighLatitudeRule::AngleBased, HighLatitudeRule::OneSeventhOfTheNight, HighLatitudeRule::MiddleOfTheNight] {
            let r = PrayerEngine::new(Rules::preset(MethodPreset::Mwl).with_high_latitude(rule)).day(&makkah, d).unwrap();
            assert_eq!(r.fajr.time24, plain.fajr.time24);
            assert_eq!(r.isha.time24, plain.isha.time24);
        }
    }
}

#[cfg(test)]
mod tests_dst {
    use super::*;
    use chrono::{Datelike, NaiveDate};

    // The shown time (time24) must be the wall-clock time of the instant (timestamp_ms) every day of the
    // year, including the days the clock changes; checked for every prayer, imsak and the sunnah times.
    #[test]
    fn shown_time_matches_instant_on_clock_change_days() {
        let places = [
            (48.8566, 2.3522, "Europe/Paris"),
            (40.7128, -74.006, "America/New_York"),
            (-33.8688, 151.2093, "Australia/Sydney"),
            (-31.5553, 159.0821, "Australia/Lord_Howe"),
            (-33.4489, -70.6693, "America/Santiago"),
            (47.0105, 28.8638, "Europe/Chisinau"),
            (59.9139, 10.7522, "Europe/Oslo"),
            (31.7683, 35.2137, "Asia/Jerusalem"),
        ];
        let mut cfg = Rules::preset(MethodPreset::Mwl);
        cfg.mode = CalculationMode::AstronomicalOnly;
        cfg.high_latitude = HighLatitudeRule::OneSeventhOfTheNight;
        cfg.imsak_minutes = Some(10.0);
        cfg.include_sunnah = true;
        let engine = PrayerEngine::new(cfg);
        let mut checked = 0;
        for (lat, lng, tz_name) in places {
            let tz = crate::tz::Zone::parse(tz_name).unwrap();
            let p = engine.prepare(&Location::new(lat, lng, tz_name)).unwrap();
            let mut d = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
            while d.year() == 2026 {
                let day = p.day(d).unwrap();
                let mut all = vec![&day.fajr, &day.sunrise, &day.dhuhr, &day.asr, &day.maghrib, &day.isha];
                if let Some(i) = &day.imsak {
                    all.push(i);
                }
                if let Some(s) = &day.sunnah {
                    all.push(&s.middle_of_night);
                    all.push(&s.last_third_of_night);
                }
                for i in all {
                    let Some(ts) = i.timestamp_ms else { continue };
                    let local_s = (ts as f64 / 1000.0).round() as i64 + tz.offset_secs_at(ts);
                    let wall = ((local_s as f64 / 60.0 + 0.5).floor() as i64).rem_euclid(1440);
                    let shown = format!("{:02}:{:02}", wall / 60, wall % 60);
                    assert_eq!(i.time24, shown, "{tz_name} {d}");
                    checked += 1;
                }
                d = d.succ_opt().unwrap();
            }
        }
        assert!(checked > 20_000);
    }

    #[test]
    fn calibrated_shown_time_matches_instant_on_clock_change_days() {
        let places = [
            (33.8938, 35.5018, "Asia/Beirut", "LB"),
            (30.0444, 31.2357, "Africa/Cairo", "EG"),
            (31.5017, 34.4668, "Asia/Gaza", "PS"),
            (34.0209, -6.8416, "Africa/Casablanca", "MA"),
        ];
        let mut cfg = Rules::calibrated();
        cfg.include_sunnah = true;
        let engine = PrayerEngine::new(cfg);
        for (lat, lng, tz_name, cc) in places {
            let tz = crate::tz::Zone::parse(tz_name).unwrap();
            let p = engine.prepare(&Location::new(lat, lng, tz_name).with_country(cc)).unwrap();
            let mut d = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
            while d.year() == 2026 {
                let day = p.day(d).unwrap();
                let s = day.sunnah.as_ref().unwrap();
                for i in [&day.fajr, &day.sunrise, &day.dhuhr, &day.asr, &day.maghrib, &day.isha,
                          &s.middle_of_night, &s.last_third_of_night] {
                    let ts = i.timestamp_ms.unwrap();
                    let local_s = (ts as f64 / 1000.0).round() as i64 + tz.offset_secs_at(ts);
                    let wall = ((local_s as f64 / 60.0 + 0.5).floor() as i64).rem_euclid(1440);
                    assert_eq!(i.time24, format!("{:02}:{:02}", wall / 60, wall % 60), "{tz_name} {d}");
                }
                d = d.succ_opt().unwrap();
            }
        }
    }
}

#[cfg(test)]
mod tests_authority_chain {
    use crate::{authority, AsrMadhhab, AuthorityPolicy, CalculationMode, CalculationSource, Location, MethodPreset, PrayerEngine, PreparedLocation, Rules};
    use chrono::{Datelike, NaiveDate};

    fn loc(lat: f64, lng: f64, tz: &str, cc: &str) -> Location {
        let mut l = Location::new(lat, lng, tz);
        l.country_code = Some(cc.into());
        l
    }

    fn auth(p: &PreparedLocation) -> Option<String> {
        match p.day(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()).unwrap().source {
            CalculationSource::Authority { id } => Some(id),
            _ => None,
        }
    }

    #[test]
    fn off_by_default_and_chain_when_enabled() {
        let kazan = loc(55.7963, 49.1088, "Europe/Moscow", "RU");
        let berlin = loc(52.52, 13.405, "Europe/Berlin", "DE");
        let rabat = loc(34.0209, -6.8416, "Africa/Casablanca", "MA");
        let nyc = loc(40.7128, -74.006, "America/New_York", "US");
        let base = loc(-77.85, 166.67, "Antarctica/McMurdo", "AQ");
        let off = PrayerEngine::default();
        assert_eq!(off.rules().authorities, AuthorityPolicy::Off);
        assert_eq!(auth(&off.prepare(&kazan).unwrap()), None);
        let on = PrayerEngine::new(Rules::default().with_authorities(AuthorityPolicy::Auto));
        assert_eq!(auth(&on.prepare(&kazan).unwrap()), Some("dum-rt".into()));
        assert_eq!(auth(&on.prepare(&berlin).unwrap()), None); // Diyanet is extended in DE: only on request
        assert_eq!(auth(&on.prepare(&rabat).unwrap()), None); // calibrated first
        assert_eq!(auth(&on.prepare(&nyc).unwrap()), None);
        let follow = PrayerEngine::new(Rules::authority("diyanet"));
        assert_eq!(auth(&follow.prepare(&berlin).unwrap()), Some("diyanet".into())); // a Diyanet follower abroad
        assert_eq!(auth(&on.prepare(&base).unwrap()), None); // no authority: astronomical
        let astro = PrayerEngine::new(Rules::default().with_mode(CalculationMode::AstronomicalOnly).with_authorities(AuthorityPolicy::Auto));
        assert_eq!(auth(&astro.prepare(&kazan).unwrap()), None); // explicit mode wins
        // Off gives the same days as before authorities existed.
        let d = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        assert_eq!(off.day(&berlin, d).unwrap(), PrayerEngine::default().day(&berlin, d).unwrap());
    }

    #[test]
    fn days_match_the_model_and_instants_match_the_clock() {
        for (l, id, cc) in [
            (loc(55.7963, 49.1088, "Europe/Moscow", "RU"), "dum-rt", "RU"),
            (loc(52.52, 13.405, "Europe/Berlin", "DE"), "diyanet", "DE"),
            (loc(43.8486, 18.3564, "Europe/Sarajevo", "BA"), "takvim-izbih", "BA"),
        ] {
            let p = PrayerEngine::new(Rules::authority(id)).prepare(&l).unwrap();
            let model = authority::year_minutes(id, cc, l.latitude, l.longitude, &l.time_zone, 2026).unwrap();
            let tz = crate::tz::Zone::parse(&l.time_zone).unwrap();
            for day in p.year(2026).unwrap() {
                let date = NaiveDate::parse_from_str(&day.date, "%Y-%m-%d").unwrap();
                let want = model[date.ordinal0() as usize];
                for (k, inst) in [&day.fajr, &day.sunrise, &day.dhuhr, &day.asr, &day.maghrib, &day.isha].iter().enumerate() {
                    assert_eq!(inst.minutes.map(|m| m as i32), want[k], "{id} {date} {k}");
                    if let (Some(m), Some(ts)) = (inst.minutes, inst.timestamp_ms) {
                        // the instant, read on the local clock, is the published minute
                        let local = (ts / 1000 + tz.offset_secs_at(ts)).rem_euclid(86_400) / 60;
                        assert_eq!(local, m as i64, "{id} {date} {k}");
                    }
                }
            }
        }
    }

    #[test]
    fn only_imsak_and_sunnah() {
        let only = PrayerEngine::new(Rules::authority("Takvim-IZBiH").with_imsak(Some(10.0)).with_sunnah_times(true));
        let sa = loc(43.8486, 18.3564, "Europe/Sarajevo", "BA");
        let p = only.prepare(&sa).unwrap();
        assert_eq!(auth(&p), Some("takvim-izbih".into()));
        let d = p.day(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()).unwrap(); // sunnah reads 2027-01-01
        let f = d.fajr.minutes.unwrap();
        assert_eq!(d.imsak.as_ref().unwrap().minutes, Some(f - 10.0));
        assert!(d.sunnah.is_some());
        assert!(only.prepare(&loc(44.7866, 20.4489, "Europe/Belgrade", "RS")).is_err()); // Belgrade: not covered
        let bad = PrayerEngine::new(Rules::authority("nope"));
        assert!(bad.prepare(&sa).is_err());
    }

    #[test]
    fn one_engine_rules_per_place_and_changes() {
        let d = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let kazan = loc(55.7963, 49.1088, "Europe/Moscow", "RU");
        let berlin = loc(52.52, 13.405, "Europe/Berlin", "DE");
        let isna = Rules::preset(MethodPreset::Isna).with_asr_madhhab(AsrMadhhab::Hanafi);
        let diyanet = Rules::authority("diyanet");
        let engine = PrayerEngine::default();
        // prepare_with is exactly an engine with those rules
        assert_eq!(engine.prepare_with(&berlin, &isna).unwrap().day(d).unwrap(), PrayerEngine::new(isna.clone()).day(&berlin, d).unwrap());
        // batches: per place rules, None = defaults, same as one call each
        let out = engine.batch_day_with(&[(&kazan, None), (&berlin, Some(&diyanet)), (&berlin, Some(&isna))], d);
        assert_eq!(out[0].result.as_ref().unwrap(), &engine.day(&kazan, d).unwrap());
        assert_eq!(out[1].result.as_ref().unwrap(), &engine.prepare_with(&berlin, &diyanet).unwrap().day(d).unwrap());
        assert_eq!(out[2].result.as_ref().unwrap(), &PrayerEngine::new(isna.clone()).day(&berlin, d).unwrap());
        assert_eq!(engine.batch_day(&[kazan.clone()], d)[0].result.as_ref().unwrap(), &engine.day(&kazan, d).unwrap());
        // changing rules after setup: prepared places are snapshots
        let p = engine.prepare(&berlin).unwrap();
        assert!(engine.is_current(&p));
        engine.set_rules(Rules::default()); // equal rules: still current
        assert!(engine.is_current(&p));
        engine.set_rules(isna.clone());
        assert!(!engine.is_current(&p));
        assert_eq!(p.rules(), &Rules::default());
        assert_eq!(engine.day(&berlin, d).unwrap(), PrayerEngine::new(isna.clone()).day(&berlin, d).unwrap());
        // a clone keeps its own rules
        let twin = engine.clone();
        engine.set_rules(Rules::default());
        assert_eq!(*twin.rules(), isna);
        // set_rules while other threads compute
        let shared = std::sync::Arc::new(PrayerEngine::default());
        std::thread::scope(|sc| {
            for _ in 0..4 {
                let e = shared.clone();
                let b = berlin.clone();
                sc.spawn(move || for _ in 0..50 { e.day(&b, d).unwrap(); });
            }
            for i in 0..50 {
                shared.set_rules(if i % 2 == 0 { isna.clone() } else { Rules::default() });
            }
        });
    }

    #[test]
    fn rules_json_preset_base_and_round_trip() {
        let r = Rules::from_json(&serde_json::json!({ "preset": "umm_al_qura", "fajr_angle": 19.0, "authorities": "Auto" })).unwrap();
        assert_eq!(r, Rules::preset(MethodPreset::UmmAlQura).with_fajr_angle(19.0).with_authorities(AuthorityPolicy::Auto));
        assert_eq!(Rules::from_json(&serde_json::Value::Null).unwrap(), Rules::default());
        assert_eq!(Rules::from_json(&serde_json::json!({})).unwrap(), Rules::default());
        let back = Rules::from_json(&serde_json::to_value(&r).unwrap()).unwrap();
        assert_eq!(back, r);
        assert!(Rules::from_json(&serde_json::json!({ "preset": "nope" })).is_err());
        assert!(Rules::from_json(&serde_json::json!({ "authorities": "nope" })).is_err());
        for p in MethodPreset::ALL {
            assert_eq!(MethodPreset::parse(&format!("{p:?}")).unwrap(), p);
        }
    }

    #[test]
    fn every_batch_with_matches_single_calls() {
        let d = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        let e2 = NaiveDate::from_ymd_opt(2026, 3, 9).unwrap();
        let kazan = loc(55.7963, 49.1088, "Europe/Moscow", "RU");
        let rabat = loc(34.0209, -6.8416, "Africa/Casablanca", "MA");
        let isna = Rules::preset(MethodPreset::Isna).with_offsets(crate::PrayerOffsets::zero().fajr(2.0));
        let dum = Rules::authority("dum-rt");
        let engine = PrayerEngine::new(Rules::default().with_authorities(AuthorityPolicy::Auto));
        let places = [(&kazan, None), (&rabat, Some(&isna)), (&kazan, Some(&dum)), (&rabat, None)];
        let single = |l: &Location, r: Option<&Rules>| match r {
            Some(r) => engine.prepare_with(l, r).unwrap(),
            None => engine.prepare(l).unwrap(),
        };
        let m = engine.batch_month_with(&places, 2026, 2);
        let y = engine.batch_year_with(&places, 2026);
        let g = engine.batch_range_with(&places, d, e2);
        let bd = engine.batch_day_with(&places, d);
        for (i, (l, r)) in places.iter().enumerate() {
            let p = single(l, *r);
            assert_eq!(m[i].result.as_ref().unwrap(), &p.month(2026, 2).unwrap(), "month {i}");
            assert_eq!(y[i].result.as_ref().unwrap(), &p.year(2026).unwrap(), "year {i}");
            assert_eq!(g[i].result.as_ref().unwrap(), &p.range(d, e2).unwrap(), "range {i}");
            assert_eq!(bd[i].result.as_ref().unwrap(), &p.day(d).unwrap(), "day {i}");
            assert_eq!(&bd[i].location, *l);
        }
        // the plain batches are the _with batches with no rules
        let locs = [kazan.clone(), rabat.clone()];
        let none = [(&kazan, None), (&rabat, None)];
        assert_eq!(format!("{:?}", engine.batch_year(&locs, 2026)), format!("{:?}", engine.batch_year_with(&none, 2026)));
        // an error stays with its place
        let bad = Rules::authority("dum-rt");
        let out = engine.batch_day_with(&[(&rabat, Some(&bad)), (&kazan, None)], d);
        assert!(out[0].result.is_err() && out[1].result.is_ok());
    }

    #[test]
    fn set_rules_snapshots_are_never_mixed() {
        let d = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let berlin = loc(52.52, 13.405, "Europe/Berlin", "DE");
        let a = Rules::preset(MethodPreset::Isna).with_asr_madhhab(AsrMadhhab::Hanafi);
        let b = Rules::default();
        let (want_a, want_b) = (PrayerEngine::new(a.clone()).day(&berlin, d).unwrap(), PrayerEngine::new(b.clone()).day(&berlin, d).unwrap());
        let shared = std::sync::Arc::new(PrayerEngine::new(b.clone()));
        std::thread::scope(|sc| {
            for _ in 0..4 {
                let (e, l, wa, wb) = (shared.clone(), berlin.clone(), want_a.clone(), want_b.clone());
                sc.spawn(move || for _ in 0..200 {
                    let got = e.day(&l, d).unwrap();
                    assert!(got == wa || got == wb, "a day from half-changed rules");
                    let batch = e.batch_day(&[l.clone(), l.clone()], d);
                    assert_eq!(batch[0].result.as_ref().unwrap(), batch[1].result.as_ref().unwrap(), "one batch, one snapshot");
                });
            }
            for i in 0..400 {
                shared.set_rules(if i % 2 == 0 { a.clone() } else { b.clone() });
            }
        });
    }

    #[test]
    fn rules_json_partial_objects_and_names() {
        let r = Rules::from_json(&serde_json::json!({ "preset": "dubai", "offsets": { "fajr": 2 }, "precaution": { "isha": 1 },
            "horizon": { "use_elevation": false }, "asr_madhhab": "hanafi", "high_latitude": "one_seventh_of_the_night",
            "rounding": "CEIL", "midnight_rule": "maghrib-to-sunrise" })).unwrap();
        let dubai = Rules::preset(MethodPreset::Dubai);
        assert_eq!(r.offsets, crate::PrayerOffsets::zero().fajr(2.0));
        assert_eq!(r.precaution, dubai.precaution.isha(1.0)); // the preset's other precaution minutes stay
        assert_eq!(r.horizon, dubai.horizon.with_elevation_enabled(false));
        assert_eq!(r.asr_madhhab, AsrMadhhab::Hanafi);
        assert_eq!(r.high_latitude, crate::HighLatitudeRule::OneSeventhOfTheNight);
        assert_eq!(r.rounding, crate::RoundingMode::Ceil);
        assert_eq!(r.midnight_rule, crate::MidnightRule::MaghribToSunrise);
        assert!(Rules::from_json(&serde_json::json!({ "asr_madhhab": "maliki" })).is_err());
        assert!(Rules::from_json(&serde_json::json!({ "offsets": { "fajr": "x" } })).is_err());
        assert!(Rules::from_json(&serde_json::json!([1])).is_err());
        // full objects (what 1.x required) give exactly what they did
        let full = serde_json::to_value(Rules::preset(MethodPreset::Egypt)).unwrap();
        assert_eq!(Rules::from_json(&full).unwrap(), Rules::preset(MethodPreset::Egypt));
    }
}
