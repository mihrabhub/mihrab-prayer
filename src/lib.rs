// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! # mihrab-prayer
//!
//! Prayer-time calculation library by **MihrabHub** (<https://mihrabhub.com>): the calibrated engine used by
//! the Mihrab app, with an astronomical solver for places outside the calibrated countries.
//!
//! - [`Rules`]: the methods to use, in order, and your own settings, everywhere or per country.
//! - [`PrayerEngine`]: [`PrayerEngine::day`], [`PrayerEngine::month`],
//!   [`PrayerEngine::year`], [`PrayerEngine::range`], and the batch variants for several cities.
//! - Calibrated rules for 23 countries (fitted against their official calendars); other places use the
//!   astronomical solver with the method you choose.
//! - [`Rules::resolve`] and [`PreparedLocation::applied`] tell which rule is in effect;
//!   [`PreparedLocation::compare_csv`] measures it against a published table.
//! - The night's middle and last third ([`PreparedLocation::night`]) and an imsak time ([`PrayerDay::imsak`]).
//! - [`solar_position`] and [`qibla`] (bearing and distance to the Kaaba).
//! - C ABI and WebAssembly entry points taking and returning JSON (`include/mihrab_prayer.h`).
//!
//! The calibrated results are checked against the app's own engine (`data/golden.json`).
//!
//! Licensed under the Mozilla Public License 2.0 (see `LICENSE`). The names and logo are covered by
//! `TRADEMARKS.md`. Showing "Powered by Mihrab Prayer - mihrabhub.com" with the times is not required, but we ask
//! for it (see `NOTICE`).

// Every public item is documented: `cargo test` does not compile otherwise.
#![cfg_attr(test, deny(missing_docs))]

mod astronomy;
mod calibrated;
mod compare;
pub mod authority;
mod engine;
mod error;
pub mod ffi;
mod ramadan;
mod rules;
mod tz;
mod types;

pub use astronomy::{qibla, solar_position};
pub use engine::{
    calculate_calibrated_json, calibrated_countries, is_calibrated_country, Place, PrayerEngine,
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
/// Seconds that local time is ahead of UTC in an IANA time zone at an instant (Unix milliseconds): what a
/// language's own date type needs besides `timestamp_ms`.
pub fn utc_offset_seconds(time_zone: &str, timestamp_ms: i64) -> Result<i64, PrayerError> {
    let zone = tz::Zone::parse(time_zone).ok_or_else(|| PrayerError::InvalidTimeZone(time_zone.to_owned()))?;
    Ok(zone.offset_secs_at(timestamp_ms) as i64)
}

pub use compare::{Comparison, Difference, PrayerComparison};
pub use rules::{
    methods, Applied, Asr, CountryRules, Each, HighLatitudeRule, Method, MethodInfo, MethodPreset, MidnightRule, PerPrayer,
    RoundingMode, RegionRule, Rules, Settings, Shafaq, SETTING_NAMES,
};
pub use types::{
    BatchDayResult, BatchScheduleResult, CalculationSource, Location, Night, PrayerDay, PrayerInstant, PrayerName,
    PrayerProgress, QiblaInfo, SolarPosition,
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

        let engine = PrayerEngine::new(Rules::using([Method::Calibrated]));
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

        let engine = PrayerEngine::default();
        let d = NaiveDate::from_ymd_opt(2026, 12, 13).unwrap();

        let day = engine.day(&loc, d).expect("day failed");
        assert_eq!(
            day.source,
            CalculationSource::Calibrated {
                country_code: "MA".into()
            }
        );
        let night = engine.night(&loc, d).unwrap();
        assert!(night.duration_minutes > 600.0 && night.duration_minutes < 900.0);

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

        let engine = |s: Settings| PrayerEngine::new(Rules::using([MethodPreset::Mwl.into()]).with(s));
        let exact = Settings::new().rounding(RoundingMode::None);
        let with_elev = engine(exact.elevation(true)).day(&mountain, d).unwrap();
        let without_elev = engine(exact.elevation(false)).day(&mountain, d).unwrap();

        // At 2500m, sunrise must be noticeably earlier and maghrib noticeably later when elevation is enabled.
        assert!(with_elev.sunrise.minutes.unwrap() < without_elev.sunrise.minutes.unwrap() - 4.0);
        assert!(with_elev.maghrib.minutes.unwrap() > without_elev.maghrib.minutes.unwrap() + 4.0);

        // High-latitude summer (Stockholm 59.33° N, June 21) — AngleBased guarantees valid Fajr/Isha.
        let stockholm = Location::new(59.3293, 18.0686, "Europe/Stockholm");
        let summer = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let hl = engine(Settings::new()).day(&stockholm, summer).unwrap();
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
        let e = PrayerEngine::new(MethodPreset::MoonsightingCommittee.into());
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
    fn night_is_halved_from_maghrib_to_fajr_or_sunrise() {
        let loc = Location::new(21.4225, 39.8262, "Asia/Riyadh");
        let rules = |s| Rules::using([MethodPreset::UmmAlQura.into()]).with(s);
        let e = PrayerEngine::new(rules(Settings::new().rounding(RoundingMode::None)));
        let d = e.day(&loc, ymd(2026, 9, 1)).unwrap();
        assert!(d.maghrib.minutes.unwrap().fract() != 0.0, "no rounding keeps fractions");
        assert_eq!(d.maghrib.time_hms.len(), 8);
        let n = e.night(&loc, ymd(2026, 9, 1)).unwrap();
        let next_fajr = e.day(&loc, ymd(2026, 9, 2)).unwrap().fajr;
        assert_eq!((&n.start, &n.end), (&d.maghrib, &next_fajr));
        let (start, end) = (n.start.timestamp_ms.unwrap(), n.end.timestamp_ms.unwrap());
        assert!((n.middle.timestamp_ms.unwrap() - start - (end - start) / 2).abs() <= 1);
        assert!((n.last_third.timestamp_ms.unwrap() - start - (end - start) * 2 / 3).abs() <= 1);
        let sunrise = PrayerEngine::new(rules(Settings::new().midnight_rule(MidnightRule::MaghribToSunrise)));
        assert!(sunrise.night(&loc, ymd(2026, 9, 1)).unwrap().middle.timestamp_ms > n.middle.timestamp_ms);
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
        let v = call(ffi::mihrab_prayer_day, r#"{"location":{"latitude":21.4225,"longitude":39.8262,"time_zone":"Asia/Riyadh"},"date":"2026-09-01","rules":{"use":"UmmAlQura"}}"#);
        assert!(v["ok"] == true && v["data"]["fajr"]["time24"].is_string(), "{v}");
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
            let engine = PrayerEngine::new(Rules::using([MethodPreset::Mwl.into()]).with(Settings::new().high_latitude(rule)));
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
            let engine = PrayerEngine::default();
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

    // In a calibrated country Hanafi moves asr alone, by as much as it does in the astronomical engine.
    #[test]
    fn hanafi_asr_in_every_calibrated_country() {
        let places = [
            ("MA", 34.0209, -6.8416, "Africa/Casablanca"), ("AE", 25.2, 55.27, "Asia/Dubai"), ("JO", 31.95, 35.93, "Asia/Amman"),
            ("OM", 23.59, 58.41, "Asia/Muscat"), ("SA", 21.42, 39.83, "Asia/Riyadh"), ("EG", 30.04, 31.24, "Africa/Cairo"),
            ("TN", 36.8, 10.18, "Africa/Tunis"), ("QA", 25.29, 51.53, "Asia/Qatar"), ("KW", 29.37, 47.98, "Asia/Kuwait"),
            ("BH", 26.22, 50.58, "Asia/Bahrain"), ("TR", 41.01, 28.95, "Europe/Istanbul"), ("MY", 3.14, 101.69, "Asia/Kuala_Lumpur"),
            ("ID", -6.2, 106.8, "Asia/Jakarta"), ("YE", 15.35, 44.2, "Asia/Aden"), ("KZ", 51.13, 71.43, "Asia/Almaty"),
            ("KG", 42.87, 74.59, "Asia/Bishkek"), ("PS", 31.78, 35.22, "Asia/Hebron"), ("LY", 32.89, 13.19, "Africa/Tripoli"),
            ("LB", 33.89, 35.5, "Asia/Beirut"), ("DZ", 36.75, 3.06, "Africa/Algiers"), ("SY", 33.51, 36.28, "Asia/Damascus"),
            ("IQ", 33.31, 44.36, "Asia/Baghdad"), ("SG", 1.35, 103.82, "Asia/Singapore"),
        ];
        assert_eq!(places.len(), crate::calibrated_countries().len());
        let engine = |m: Method, s: Settings| PrayerEngine::new(Rules::using([m]).with(s));
        let (plain, exact) = (Settings::new(), Settings::new().rounding(RoundingMode::None));
        let (cal, cal_h) = (engine(Method::Calibrated, plain), engine(Method::Calibrated, plain.asr(Asr::Hanafi)));
        let mwl = MethodPreset::Mwl.into();
        let (ast, ast_h) = (engine(mwl, exact), engine(mwl, exact.asr(Asr::Hanafi)));
        for (cc, lat, lng, tz) in places {
            let loc = Location::new(lat, lng, tz).with_country(cc);
            for i in 0..73 {
                let d = NaiveDate::from_ymd_opt(2026, 1, 3).unwrap() + chrono::Duration::days(i * 5);
                let (a, b) = (cal.day(&loc, d).unwrap(), cal_h.day(&loc, d).unwrap());
                assert_eq!([&a.fajr, &a.sunrise, &a.dhuhr, &a.maghrib, &a.isha], [&b.fajr, &b.sunrise, &b.dhuhr, &b.maghrib, &b.isha], "{cc} {d}");
                let m = |e: &PrayerEngine| e.day(&loc, d).unwrap().asr.minutes.unwrap();
                // Their official asr is already Hanafi.
                let expected = if ["KZ", "KG"].contains(&cc) { 0.0 } else { m(&ast_h) - m(&ast) };
                let moved = b.asr.minutes.unwrap() - a.asr.minutes.unwrap();
                assert!((moved - expected).abs() <= 1.5, "{cc} {d}: asr moves {moved} min, expected {expected:.1}");
                assert!(b.asr.minutes < b.maghrib.minutes, "{cc} {d}: asr after maghrib");
            }
        }
    }

    // Where the angle is reached well inside the portion (Makkah), the rules change nothing.
    #[test]
    fn rules_leave_normal_latitudes_untouched() {
        let makkah = Location::new(21.4225, 39.8262, "Asia/Riyadh");
        let d = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
        let plain = PrayerEngine::new(MethodPreset::Mwl.into()).day(&makkah, d).unwrap();
        for rule in [HighLatitudeRule::AngleBased, HighLatitudeRule::OneSeventhOfTheNight, HighLatitudeRule::MiddleOfTheNight] {
            let r = PrayerEngine::new(Rules::using([MethodPreset::Mwl.into()]).with(Settings::new().high_latitude(rule))).day(&makkah, d).unwrap();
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
        let cfg = Rules::using([MethodPreset::Mwl.into()]).with(Settings::new().high_latitude(HighLatitudeRule::OneSeventhOfTheNight));
        let engine = PrayerEngine::new(cfg);
        let mut checked = 0;
        for (lat, lng, tz_name) in places {
            let tz = crate::tz::Zone::parse(tz_name).unwrap();
            let p = engine.prepare(&Location::new(lat, lng, tz_name)).unwrap();
            let mut d = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
            while d.year() == 2026 {
                let day = p.day(d).unwrap();
                let mut all = vec![&day.fajr, &day.sunrise, &day.dhuhr, &day.asr, &day.maghrib, &day.isha];
                let (imsak, night) = (day.imsak(10.0).unwrap(), p.night(d));
                all.push(&imsak);
                if let Ok(n) = &night {
                    all.push(&n.middle);
                    all.push(&n.last_third);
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
        let engine = PrayerEngine::default();
        for (lat, lng, tz_name, cc) in places {
            let tz = crate::tz::Zone::parse(tz_name).unwrap();
            let p = engine.prepare(&Location::new(lat, lng, tz_name).with_country(cc)).unwrap();
            let mut d = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
            while d.year() == 2026 {
                let day = p.day(d).unwrap();
                let n = p.night(d).unwrap();
                for i in [&day.fajr, &day.sunrise, &day.dhuhr, &day.asr, &day.maghrib, &day.isha,
                          &n.middle, &n.last_third] {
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
    use crate::{authority, Asr, CalculationSource, Location, Method, MethodPreset, PrayerEngine, PreparedLocation, Rules, Settings};
    use chrono::{Datelike, NaiveDate};

    fn loc(lat: f64, lng: f64, tz: &str, cc: &str) -> Location {
        let mut l = Location::new(lat, lng, tz);
        l.country_code = Some(cc.into());
        l
    }

    const CHAIN: [Method; 3] = [Method::Calibrated, Method::LocalAuthority, Method::Preset(MethodPreset::Mwl)];

    fn only(id: &'static str) -> Rules {
        Rules::using([Method::Authority(id)])
    }

    fn isna_hanafi() -> Rules {
        Rules::using([MethodPreset::Isna.into()]).with(Settings::new().asr(Asr::Hanafi))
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
        assert_eq!(auth(&off.prepare(&kazan).unwrap()), None);
        let on = PrayerEngine::new(Rules::using(CHAIN));
        assert_eq!(auth(&on.prepare(&kazan).unwrap()), Some("dum-rt".into()));
        assert_eq!(auth(&on.prepare(&berlin).unwrap()), None); // Diyanet is extended in DE: only on request
        assert_eq!(auth(&on.prepare(&rabat).unwrap()), None); // calibrated first
        assert_eq!(auth(&on.prepare(&nyc).unwrap()), None);
        let follow = PrayerEngine::new(only("diyanet"));
        assert_eq!(auth(&follow.prepare(&berlin).unwrap()), Some("diyanet".into())); // a Diyanet follower abroad
        assert_eq!(auth(&on.prepare(&base).unwrap()), None); // no authority: astronomical
    }

    #[test]
    fn days_match_the_model_and_instants_match_the_clock() {
        for (l, id, cc) in [
            (loc(55.7963, 49.1088, "Europe/Moscow", "RU"), "dum-rt", "RU"),
            (loc(52.52, 13.405, "Europe/Berlin", "DE"), "diyanet", "DE"),
            (loc(43.8486, 18.3564, "Europe/Sarajevo", "BA"), "takvim-izbih", "BA"),
        ] {
            let p = PrayerEngine::new(only(id)).prepare(&l).unwrap();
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
    fn an_authority_covers_its_places_only() {
        let only = PrayerEngine::new(only("takvim-izbih"));
        let sa = loc(43.8486, 18.3564, "Europe/Sarajevo", "BA");
        let p = only.prepare(&sa).unwrap();
        assert_eq!(auth(&p), Some("takvim-izbih".into()));
        assert!(p.night(NaiveDate::from_ymd_opt(2026, 12, 31).unwrap()).is_ok()); // reads 2027-01-01
        assert!(only.prepare(&loc(44.7866, 20.4489, "Europe/Belgrade", "RS")).is_err()); // Belgrade: not covered
        assert!(PrayerEngine::new(Rules::using([Method::Authority("nope")])).prepare(&sa).is_err());
    }

    #[test]
    fn one_engine_rules_per_place_and_changes() {
        let d = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let kazan = loc(55.7963, 49.1088, "Europe/Moscow", "RU");
        let berlin = loc(52.52, 13.405, "Europe/Berlin", "DE");
        let isna = isna_hanafi();
        let diyanet = only("diyanet");
        let engine = PrayerEngine::default();
        // rules given with a place are exactly an engine with those rules
        assert_eq!(engine.prepare((&berlin, &isna)).unwrap().day(d).unwrap(), PrayerEngine::new(isna.clone()).day(&berlin, d).unwrap());
        // batches: per place rules, None = defaults, same as one call each
        let out = engine.batch_day(&[(&kazan, None), (&berlin, Some(&diyanet)), (&berlin, Some(&isna))], d);
        assert_eq!(out[0].result.as_ref().unwrap(), &engine.day(&kazan, d).unwrap());
        assert_eq!(out[1].result.as_ref().unwrap(), &engine.prepare((&berlin, &diyanet)).unwrap().day(d).unwrap());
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
    fn every_batch_matches_single_calls() {
        let d = NaiveDate::from_ymd_opt(2026, 3, 1).unwrap();
        let e2 = NaiveDate::from_ymd_opt(2026, 3, 9).unwrap();
        let kazan = loc(55.7963, 49.1088, "Europe/Moscow", "RU");
        let rabat = loc(34.0209, -6.8416, "Africa/Casablanca", "MA");
        let isna = Rules::using([MethodPreset::Isna.into()]).with(Settings::new().offsets(crate::PerPrayer::default().fajr(2.0)));
        let dum = only("dum-rt");
        let engine = PrayerEngine::new(Rules::using(CHAIN));
        let places = [(&kazan, None), (&rabat, Some(&isna)), (&kazan, Some(&dum)), (&rabat, None)];
        let single = |l: &Location, r: Option<&Rules>| match r {
            Some(r) => engine.prepare((l, r)).unwrap(),
            None => engine.prepare(l).unwrap(),
        };
        let m = engine.batch_month(&places, 2026, 2);
        let y = engine.batch_year(&places, 2026);
        let g = engine.batch_range(&places, d, e2);
        let bd = engine.batch_day(&places, d);
        for (i, (l, r)) in places.iter().enumerate() {
            let p = single(l, *r);
            assert_eq!(m[i].result.as_ref().unwrap(), &p.month(2026, 2).unwrap(), "month {i}");
            assert_eq!(y[i].result.as_ref().unwrap(), &p.year(2026).unwrap(), "year {i}");
            assert_eq!(g[i].result.as_ref().unwrap(), &p.range(d, e2).unwrap(), "range {i}");
            assert_eq!(bd[i].result.as_ref().unwrap(), &p.day(d).unwrap(), "day {i}");
            assert_eq!(&bd[i].location, *l);
        }
        // the plain batches are the same as pairs without rules
        let locs = [kazan.clone(), rabat.clone()];
        let none = [(&kazan, None), (&rabat, None)];
        assert_eq!(format!("{:?}", engine.batch_year(&locs, 2026)), format!("{:?}", engine.batch_year(&none, 2026)));
        // an error stays with its place
        let bad = only("dum-rt");
        let out = engine.batch_day(&[(&rabat, Some(&bad)), (&kazan, None)], d);
        assert!(out[0].result.is_err() && out[1].result.is_ok());
    }

    #[test]
    fn set_rules_snapshots_are_never_mixed() {
        let d = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let berlin = loc(52.52, 13.405, "Europe/Berlin", "DE");
        let a = isna_hanafi();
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
}
