//! What `Rules` promises: each setting is applied everywhere, on official rules too, and changes nothing else.

use chrono::NaiveDate;
use mihrab_prayer::*;
use serde_json::{json, Value};

const PRAYERS: [&str; 6] = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];

fn ymd(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).unwrap()
}
fn rules(v: Value) -> Rules {
    Rules::from_json(&v).unwrap()
}
fn err(v: Value) -> String {
    Rules::from_json(&v).expect_err(&v.to_string()).to_string()
}
fn place(cc: &str, lat: f64, lng: f64, tz: &str) -> Location {
    Location::new(lat, lng, tz).with_country(cc)
}
fn rabat() -> Location { place("MA", 34.0209, -6.8416, "Africa/Casablanca") }
fn paris() -> Location { place("FR", 48.8566, 2.3522, "Europe/Paris") }

/// One place in each calibrated country, and one under each authority, with the rules that select it.
fn official_places() -> Vec<(Location, Value)> {
    let mut v: Vec<(Location, Value)> = [
        ("MA", 34.0209, -6.8416, "Africa/Casablanca"), ("AE", 25.2, 55.27, "Asia/Dubai"), ("JO", 31.95, 35.93, "Asia/Amman"),
        ("OM", 23.59, 58.41, "Asia/Muscat"), ("SA", 21.42, 39.83, "Asia/Riyadh"), ("EG", 30.04, 31.24, "Africa/Cairo"),
        ("TN", 36.8, 10.18, "Africa/Tunis"), ("QA", 25.29, 51.53, "Asia/Qatar"), ("KW", 29.37, 47.98, "Asia/Kuwait"),
        ("BH", 26.22, 50.58, "Asia/Bahrain"), ("TR", 41.01, 28.95, "Europe/Istanbul"), ("MY", 3.14, 101.69, "Asia/Kuala_Lumpur"),
        ("ID", -6.2, 106.8, "Asia/Jakarta"), ("YE", 15.35, 44.2, "Asia/Aden"), ("KZ", 43.24, 76.89, "Asia/Almaty"),
        ("KG", 42.87, 74.59, "Asia/Bishkek"), ("PS", 31.78, 35.22, "Asia/Hebron"), ("LY", 32.89, 13.19, "Africa/Tripoli"),
        ("LB", 33.89, 35.5, "Asia/Beirut"), ("DZ", 36.75, 3.06, "Africa/Algiers"), ("SY", 33.51, 36.28, "Asia/Damascus"),
        ("IQ", 33.31, 44.36, "Asia/Baghdad"), ("SG", 1.35, 103.82, "Asia/Singapore"),
    ].map(|(cc, a, b, tz)| (place(cc, a, b, tz), json!("calibrated"))).to_vec();
    assert_eq!(v.len(), calibrated_countries().len());
    v.push((place("RU", 55.7963, 49.1088, "Europe/Moscow"), json!("dum-rt")));
    v.push((place("BA", 43.8486, 18.3564, "Europe/Sarajevo"), json!("takvim-izbih")));
    v.push((place("BE", 41.0, 4.35, "Europe/Brussels"), json!("diyanet")));
    v
}
fn dates() -> Vec<NaiveDate> {
    vec![ymd(2026, 1, 10), ymd(2026, 2, 25), ymd(2026, 4, 5), ymd(2026, 9, 5), ymd(2026, 11, 20)]
}
fn mins(d: &PrayerDay) -> [f64; 6] {
    d.times().map(|t| t.minutes.unwrap())
}

/// Computes each official place with and without `extra`; `check(name, date, plain, changed)`.
fn on_official(extra: Value, check: impl Fn(&str, NaiveDate, [f64; 6], [f64; 6])) {
    for (loc, method) in official_places() {
        let base = rules(json!({ "use": method }));
        let changed = base.change_json(&extra).unwrap();
        let e = PrayerEngine::default();
        let (a, b) = (e.prepare((&loc, &base)).unwrap(), e.prepare((&loc, &changed)).unwrap());
        for d in dates() {
            check(loc.country_code.as_deref().unwrap(), d, mins(&a.day(d).unwrap()), mins(&b.day(d).unwrap()));
        }
    }
}
fn only_moves(which: &[usize], cc: &str, d: NaiveDate, a: [f64; 6], b: [f64; 6]) {
    for i in 0..6 {
        if !which.contains(&i) {
            assert_eq!(a[i], b[i], "{cc} {d}: {} must not move", PRAYERS[i]);
        }
    }
}

/// The time at which the sun is `deg` below the horizon, from the astronomical method alone.
fn sun_at(loc: &Location, d: NaiveDate, fajr: f64, isha: f64) -> (f64, f64) {
    let r = rules(json!({ "use": "mwl", "fajr_angle": fajr, "isha_angle": isha, "rounding": "none" }));
    let m = mins(&PrayerEngine::new(r).day(loc, d).unwrap());
    (m[0], m[5])
}

#[test]
fn angles_apply_on_official_rules() {
    on_official(json!({ "fajr_angle": 13, "isha_angle": 14 }), |cc, d, a, b| {
        only_moves(&[0, 5], cc, d, a, b);
        assert!(b[0] > a[0] + 3.0, "{cc} {d}: fajr at 13° is later: {} -> {}", a[0], b[0]);
    });
    // and the time is the sun's at that angle, plus the rule's own minutes (0 for these two in Morocco)
    let r = rules(json!({ "fajr_angle": 15, "isha_angle": 14, "method_offsets": false }));
    let e = PrayerEngine::new(r);
    for d in dates() {
        let (got, want) = (mins(&e.day(&rabat(), d).unwrap()), sun_at(&rabat(), d, 15.0, 14.0));
        assert!((got[0] - want.0).abs() <= 1.0 && (got[5] - want.1).abs() <= 1.0, "{d}: {got:?} {want:?}");
    }
}

#[test]
fn isha_interval_applies_on_official_rules_and_in_ramadan() {
    on_official(json!({ "isha_interval": 80 }), |cc, d, a, b| {
        only_moves(&[5], cc, d, a, b);
        // all year: Saudi Arabia's own Ramadan interval gives way too
        assert!((b[5] - b[4] - 80.0).abs() <= 1.0, "{cc} {d}: isha - maghrib = {}", b[5] - b[4]);
    });
    on_official(json!({ "isha_interval": 80, "ramadan_isha_interval": 110 }), |cc, d, _, b| {
        let want = if d == ymd(2026, 2, 25) { 110.0 } else { 80.0 };
        assert!((b[5] - b[4] - want).abs() <= 1.0, "{cc} {d}: isha - maghrib = {}", b[5] - b[4]);
    });
    let applied = rules(json!({ "use": "umm_al_qura", "isha_interval": 80 })).resolve(&rabat()).unwrap();
    assert_eq!((applied.isha_interval, applied.ramadan_isha_interval), (Some(80.0), None));
    on_official(json!({ "ramadan_isha_interval": 100 }), |cc, d, a, b| {
        only_moves(&[5], cc, d, a, b);
        if d == ymd(2026, 2, 25) {
            assert!((b[5] - b[4] - 100.0).abs() <= 1.0, "{cc} {d}: {}", b[5] - b[4]);
        } else {
            assert_eq!(a[5], b[5], "{cc} {d}: outside Ramadan nothing changes");
        }
    });
    // an angle asked for is used all year, Ramadan included
    let uaq = PrayerEngine::new(rules(json!({ "use": "umm_al_qura", "isha_angle": 17 })));
    let makkah = Location::new(21.4225, 39.8262, "Asia/Riyadh");
    let d = mins(&uaq.day(&makkah, ymd(2026, 2, 25)).unwrap());
    assert!((d[5] - sun_at(&makkah, ymd(2026, 2, 25), 18.0, 17.0).1).abs() <= 0.5);
}

#[test]
fn asr_shadow_applies_on_official_rules() {
    on_official(json!({ "asr": 1.5 }), |cc, d, a, b| {
        only_moves(&[3], cc, d, a, b);
        assert_ne!(a[3], b[3], "{cc} {d}");
    });
    // Kazakhstan's, Kyrgyzstan's and Tatarstan's official asr is Hanafi; Shafi'i can be asked for
    on_official(json!({ "asr": "shafii" }), |cc, d, a, b| {
        only_moves(&[3], cc, d, a, b);
        assert_eq!(b[3] < a[3] - 20.0, ["KZ", "KG", "RU"].contains(&cc), "{cc} {d}: {} -> {}", a[3], b[3]);
    });
}

#[test]
fn offsets_are_always_added() {
    on_official(json!({ "offsets": { "fajr": 2, "dhuhr": -3, "isha": 30 } }), |cc, d, a, b| {
        assert_eq!([b[0] - a[0], b[1] - a[1], b[2] - a[2], b[3] - a[3], b[4] - a[4], b[5] - a[5]], [2.0, 0.0, -3.0, 0.0, 0.0, 30.0], "{cc} {d}");
    });
    on_official(json!({ "offsets": -4 }), |cc, d, a, b| {
        for i in 0..6 { assert_eq!(b[i] - a[i], -4.0, "{cc} {d}"); }
    });
}

#[test]
fn method_offsets_off_removes_the_methods_own_minutes_only() {
    let day = |v: Value, l: &Location| mins(&PrayerEngine::new(rules(v)).day(l, ymd(2026, 12, 22)).unwrap());
    // Morocco: 5 minutes after noon. The numbers of the design discussion.
    assert_eq!(day(json!({}), &rabat())[2], 751.0); // 12:31
    assert_eq!(day(json!({ "offsets": { "dhuhr": 2 } }), &rabat())[2], 753.0);
    assert_eq!(day(json!({ "method_offsets": false }), &rabat())[2], 746.0);
    assert_eq!(day(json!({ "method_offsets": false, "offsets": { "dhuhr": 2 } }), &rabat())[2], 748.0);
    // a method with none: nothing to remove
    assert_eq!(day(json!({ "use": "mwl", "method_offsets": false }), &paris()), day(json!({ "use": "mwl" }), &paris()));
    // Diyanet's temkin: -7, 5, 4, 7
    let ankara = place("TR", 39.93, 32.86, "Europe/Istanbul");
    let (with, without) = (day(json!({ "use": "diyanet" }), &ankara), day(json!({ "use": "diyanet", "method_offsets": false }), &ankara));
    assert_eq!([0, 1, 2, 3, 4, 5].map(|i| with[i] - without[i]), [0.0, -7.0, 5.0, 4.0, 7.0, 0.0]);
}

#[test]
fn every_minute_of_every_method_is_reported_and_removable() {
    // what `applied` says a method adds is what switching it off takes away (within its rounding)
    let e = PrayerEngine::default();
    for (loc, method) in official_places() {
        let r = rules(json!({ "use": method }));
        let off = r.change_json(&json!({ "method_offsets": false })).unwrap();
        let (a, b) = (e.prepare((&loc, &r)).unwrap(), e.prepare((&loc, &off)).unwrap());
        let own = serde_json::to_value(a.applied().method_offsets).unwrap();
        assert_eq!(serde_json::to_value(b.applied().method_offsets).unwrap(), json!({"fajr":0.0,"sunrise":0.0,"dhuhr":0.0,"asr":0.0,"maghrib":0.0,"isha":0.0}));
        let d = ymd(2026, 4, 5);
        let (x, y) = (mins(&a.day(d).unwrap()), mins(&b.day(d).unwrap()));
        for i in 0..6 {
            let says = own[PRAYERS[i]].as_f64().unwrap();
            assert!((x[i] - y[i] - says).abs() <= 1.0, "{:?} {}: reported {says}, removed {}", loc.country_code, PRAYERS[i], x[i] - y[i]);
        }
    }
}

#[test]
fn maghrib_angle_moves_maghrib_only() {
    for (loc, method) in official_places() {
        let base = rules(json!({ "use": method, "isha_angle": 14 }));
        let own = base.change_json(&json!({ "maghrib_angle": 4.5 })).unwrap();
        for d in dates() {
            let (a, b) = (mins(&PrayerEngine::new(base.clone()).day(&loc, d).unwrap()), mins(&PrayerEngine::new(own.clone()).day(&loc, d).unwrap()));
            only_moves(&[4], loc.country_code.as_deref().unwrap(), d, a, b);
            assert!(b[4] - a[4] > 8.0 && b[4] - a[4] < 34.0, "{:?} {d}: {}", loc.country_code, b[4] - a[4]);
        }
    }
}

#[test]
fn rounding_applies_per_prayer() {
    on_official(json!({ "rounding": { "sunrise": "none", "asr": "none" } }), |cc, d, a, b| {
        for i in [0, 4, 5] { assert_eq!(a[i], b[i], "{cc} {d}"); }
        for i in [1, 3] { assert!((a[i] - b[i]).abs() <= 1.6, "{cc} {d} {}: {} {}", PRAYERS[i], a[i], b[i]); }
        assert!(b[1].fract() != 0.0 || b[3].fract() != 0.0, "{cc} {d}: seconds are kept");
    });
}

#[test]
fn horizon_and_elevation_apply_on_official_rules() {
    on_official(json!({ "sunrise_dip": 3, "sunset_dip": 3 }), |cc, d, a, b| {
        for i in [0, 2, 3] { assert_eq!(a[i], b[i], "{cc} {d}"); }
        assert!(b[1] < a[1] - 7.0 && b[4] > a[4] + 7.0, "{cc} {d}: {a:?} {b:?}");
    });
    for (loc, method) in official_places() {
        let high = loc.clone().with_elevation(1500.0);
        let on = PrayerEngine::new(rules(json!({ "use": method, "elevation": true, "elevation_coeff": 0.0347 })));
        let off = PrayerEngine::new(rules(json!({ "use": method, "elevation": false })));
        let (a, b) = (mins(&off.day(&high, ymd(2026, 4, 5)).unwrap()), mins(&on.day(&high, ymd(2026, 4, 5)).unwrap()));
        if loc.country_code.as_deref() != Some("MA") { // Morocco uses the ground's own altitude
            assert!(a[1] - b[1] >= 4.0 && b[4] - a[4] >= 4.0, "{:?}: {a:?} {b:?}", loc.country_code);
        }
    }
}

#[test]
fn high_latitude_applies_on_official_rules() {
    // Petropavl, 54.9°N: the sun does not reach 15° in June. Kazakhstan's own rule is angle_based.
    let north = place("KZ", 54.87, 69.14, "Asia/Almaty");
    let d = ymd(2026, 6, 21);
    let get = |v: Value| PrayerEngine::new(rules(v)).day(&north, d).unwrap();
    let plain = mins(&get(json!({})));
    let none = get(json!({ "high_latitude": "none" }));
    assert!(none.fajr.minutes.is_none() && none.isha.minutes.is_none());
    let night = 1440.0 - (plain[4] - plain[1]);
    for (rule, part) in [("one_seventh", 1.0 / 7.0), ("middle_of_the_night", 0.5)] {
        let m = mins(&get(json!({ "high_latitude": rule })));
        assert!((plain[1] - m[0] - night * part).abs() <= 12.0, "{rule}: {plain:?} {m:?}");
    }
    let near = get(json!({ "high_latitude": "nearest_latitude" }));
    assert!(near.fajr.minutes.is_some() && near.isha.minutes.is_some());
    // the same choice on an authority: only fajr and isha
    let kazan = place("RU", 55.7963, 49.1088, "Europe/Moscow");
    let r = |v: Value| mins(&PrayerEngine::new(rules(v)).day(&kazan, d).unwrap());
    let (a, b) = (r(json!({ "use": "dum-rt" })), r(json!({ "use": "dum-rt", "high_latitude": "one_seventh" })));
    only_moves(&[0, 5], "RU", d, a, b);
    assert!(a[0] != b[0]);
}

#[test]
fn settings_left_out_change_nothing() {
    let e = PrayerEngine::default();
    for (loc, method) in official_places() {
        let r = rules(json!({ "use": method }));
        // unsetting what was set gives the same rules, and an empty change too
        assert_eq!(r.change_json(&json!({ "fajr_angle": 15, "offsets": 3 })).unwrap().change_json(&json!({ "fajr_angle": null, "offsets": null })).unwrap(), r);
        assert_eq!(r.change_json(&json!({})).unwrap(), r);
        assert!(e.prepare((&loc, &r)).unwrap().applied().custom.is_empty());
    }
    assert_eq!(rules(json!({})), Rules::default());
    assert_eq!(rules(Value::Null), Rules::default());
}

#[test]
fn use_picks_the_first_method_that_covers_the_place() {
    let r = rules(json!({ "use": ["calibrated", "local_authority", "france"] }));
    let method = |l: &Location| r.resolve(l).unwrap().method;
    assert_eq!(method(&rabat()), "calibrated");
    assert_eq!(method(&place("RU", 55.7963, 49.1088, "Europe/Moscow")), "dum-rt");
    assert_eq!(method(&place("RU", 55.7558, 37.6173, "Europe/Moscow")), "france");
    assert_eq!(method(&paris()), "france");
    assert_eq!(method(&Location::new(34.0, -6.8, "Africa/Casablanca")), "france"); // no country code
    // nothing covers the place: an error that says what to do
    let only = rules(json!({ "use": "calibrated" }));
    let e = PrayerEngine::new(only).day(&paris(), ymd(2026, 1, 1)).unwrap_err().to_string();
    assert!(e.contains("calibrated") && e.contains("FR") && e.contains("mwl"), "{e}");
    let e = rules(json!({ "use": "calibrated" })).resolve(&Location::new(34.0, -6.8, "Africa/Casablanca")).unwrap_err().to_string();
    assert!(e.contains("country code"), "{e}");
}

#[test]
fn countries_hold_differences_only() {
    let r = rules(json!({
        "use": ["calibrated", "mwl"], "asr": "hanafi", "offsets": { "fajr": 1, "isha": 2 },
        "countries": [
            { "code": "FR", "use": "france", "offsets": { "isha": 0 } },
            { "code": ["us", "CA"], "use": "isna", "fajr_angle": 16 },
            { "code": "TR", "use": "diyanet", "asr": "shafii" },
            { "code": "MA", "fajr_angle": 18 }
        ]
    }));
    let fr = r.resolve_country("fr").unwrap();
    assert_eq!((fr.method.as_str(), fr.fajr_angle, fr.asr), ("france", 12.0, Asr::Hanafi));
    assert_eq!((fr.offsets.fajr, fr.offsets.isha), (1.0, 0.0));
    let ca = r.resolve_country("CA").unwrap();
    assert_eq!((ca.method.as_str(), ca.fajr_angle, ca.isha_angle), ("isna", 16.0, Some(15.0)));
    let tr = r.resolve_country("TR").unwrap();
    assert_eq!((tr.method.as_str(), tr.asr), ("diyanet", Asr::Shafii));
    let ma = r.resolve_country("MA").unwrap();
    assert_eq!((ma.method.as_str(), ma.fajr_angle), ("calibrated", 18.0));
    // the times are those of the same rules written out for that country
    let flat = rules(json!({ "use": "france", "asr": "hanafi", "offsets": { "fajr": 1, "isha": 0 } }));
    let d = ymd(2026, 3, 1);
    assert_eq!(PrayerEngine::new(r.clone()).day(&paris(), d).unwrap(), PrayerEngine::new(flat).day(&paris(), d).unwrap());
    // one entry may be given without a list; JSON goes there and back
    let one = rules(json!({ "countries": { "code": "FR", "use": "france" } }));
    assert_eq!(one.resolve(&paris()).unwrap().method, "france");
    assert_eq!(Rules::from_json(&r.to_json()).unwrap(), r);
    assert_eq!(Rules::from_json(&one.to_json()).unwrap(), one);
    // an isha angle in a country replaces a general interval, and the reverse
    let r = rules(json!({ "use": "mwl", "isha_interval": 90, "ramadan_isha_interval": 120, "countries": { "code": "FR", "isha_angle": 13 } }));
    let fr = r.resolve_country("FR").unwrap();
    assert_eq!((fr.isha_angle, fr.isha_interval, fr.ramadan_isha_interval), (Some(13.0), None, None));
}

#[test]
fn resolve_a_country_lists_its_exceptions() {
    let r = Rules::default();
    let ye = r.resolve_country("YE").unwrap();
    assert_eq!(ye.fajr_angle, 16.5);
    let names: Vec<_> = ye.exceptions.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Mukalla", "Seiyun", "Marib", "Al Ghaydah"]);
    let marib = &ye.exceptions[2];
    assert_eq!(marib.changes["fajr_angle"], json!(17.0));
    assert_eq!(marib.changes["isha_angle"], json!(16.5));
    assert_eq!(marib.name_ar.as_deref(), Some("مأرب"));
    // the place itself: values with the exception applied, and that exception alone
    let at = r.resolve(&place("YE", 15.4625, 45.3258, "Asia/Aden")).unwrap();
    assert_eq!((at.fajr_angle, at.isha_angle, at.exceptions.len()), (17.0, Some(16.5), 1));
    assert_eq!(&at.exceptions[0], marib);
    // a setting of yours holds in every region, so it is no longer a difference
    let own = rules(json!({ "fajr_angle": 15 })).resolve_country("YE").unwrap();
    assert!(own.exceptions.iter().all(|e| !e.changes.contains_key("fajr_angle")));
    // another body inside a country
    let ru = rules(json!({ "use": ["local_authority", "mwl"] })).resolve_country("RU").unwrap();
    assert_eq!(ru.method, "mwl");
    let t = ru.exceptions.iter().find(|e| e.method.as_deref() == Some("dum-rt")).unwrap();
    assert!(t.name.contains("Tatarstan"), "{t:?}");
    assert!(rules(json!({ "use": "dum-rt" })).resolve_country("RU").unwrap_err().to_string().contains("Tatarstan"));
    // every exception has an English name, whatever the country
    for cc in calibrated_countries() {
        for e in r.resolve_country(&cc).unwrap().exceptions {
            assert!(e.name.is_ascii() || e.name.starts_with("North of"), "{cc}: {}", e.name);
            assert!(!e.changes.is_empty(), "{cc}: {}", e.name);
        }
    }
    assert!(r.resolve_country("ID").unwrap().exceptions.is_empty());
    assert_eq!(r.resolve_country("MY").unwrap().exceptions.len(), 54);
    assert_eq!(r.resolve_country("KZ").unwrap().exceptions[0].name, "North of 48°N");
    assert!(r.resolve_country("XX").is_err());
}

#[test]
fn resolve_and_applied_agree() {
    for (loc, method) in official_places() {
        let r = rules(json!({ "use": method, "asr": "hanafi" }));
        let a = PrayerEngine::new(r.clone()).prepare(&loc).unwrap().applied();
        assert_eq!(a, r.resolve(&loc).unwrap());
        assert_eq!(a.custom, ["asr"]);
        let j = a.to_json();
        assert_eq!(j["country"], json!(loc.country_code));
        assert_eq!(j["asr"], "hanafi");
        assert!(!j["fajr_angle"].is_null());
    }
}

#[test]
fn meaningless_input_is_an_error() {
    for (v, says) in [
        (json!({ "use": "nope" }), "unknown method"),
        (json!({ "use": [] }), "empty"),
        (json!({ "use": ["mwl", "calibrated"] }), "never be used"),
        (json!({ "use": ["diyanet", "diyanet"] }), "twice"),
        (json!({ "use": 3 }), "use must be"),
        (json!({ "preset": "isna" }), "unknown setting"),
        (json!({ "fajr_angel": 15 }), "unknown setting"),
        (json!({ "fajr_angle": 7.9 }), "from 8 to 24"),
        (json!({ "isha_angle": 24.1 }), "from 8 to 24"),
        (json!({ "fajr_angle": "15" }), "number"),
        (json!({ "isha_angle": 17, "isha_interval": 90 }), "not both"),
        (json!({ "isha_interval": 0 }), "isha_interval"),
        (json!({ "asr": "hanfi" }), "hanafi"),
        (json!({ "asr": 5 }), "asr"),
        (json!({ "rounding": "up" }), "nearest"),
        (json!({ "rounding": { "zuhr": "ceil" } }), "dhuhr"),
        (json!({ "offsets": {} }), "empty"),
        (json!({ "offsets": { "fajr": "x" } }), "offsets.fajr"),
        (json!({ "offsets": { "fajr": 1000 } }), "offsets.fajr"),
        (json!({ "method_offsets": { "dhuhr": 2 } }), "offsets"),
        (json!({ "shafaq": "ahmer" }), "moonsighting"),
        (json!({ "countries": [{ "use": "isna" }] }), "code"),
        (json!({ "countries": { "code": "Turkey" } }), "country code"),
        (json!({ "countries": { "code": "UK" } }), "GB"),
        (json!({ "countries": [{ "code": "FR" }, { "code": ["DE", "FR"] }] }), "twice"),
        (json!({ "countries": { "code": "FR", "angle": 3 } }), "unknown setting"),
        (json!({ "countries": { "code": "FR", "shafaq": "ahmer" } }), "moonsighting"),
        (json!([1]), "object"),
    ] {
        let e = err(v.clone());
        assert!(e.contains(says), "{v}: {e}");
    }
    let nan = Rules::default().with(Settings::new().offsets(PerPrayer::default().fajr(f64::NAN)));
    assert!(PrayerEngine::new(nan).day(&rabat(), ymd(2026, 1, 1)).is_err());
    for cc in ["Morocco", "TX", "", "ZZ"] {
        assert!(PrayerEngine::default().day(&place(cc, 34.0, -6.8, "Africa/Casablanca"), ymd(2026, 1, 1)).is_err(), "{cc:?}");
    }
    for d in ["2026-2-1", "01/02/2026", "2026-02-30", "", "2026-01-01x"] {
        let e = PrayerEngine::default().day_str(&rabat(), d).unwrap_err().to_string();
        assert!(e.contains(d), "{e}");
    }
}

#[test]
fn names_are_read_in_any_form() {
    for m in Method::all() {
        assert_eq!(Method::parse(m.as_str()).unwrap(), m);
        assert_eq!(Method::parse(&m.as_str().to_uppercase().replace('_', "-")).unwrap(), m);
    }
    for (a, want) in [("Shafi'i", Asr::Shafii), ("MALIKI", Asr::Shafii), ("hanbali", Asr::Shafii), ("Hanafi", Asr::Hanafi)] {
        assert_eq!(Asr::parse(a).unwrap(), want);
    }
    // "diyanet" is the authority's model; its angles alone are "turkey_diyanet"
    assert_eq!(Method::parse("diyanet").unwrap(), Method::Authority("diyanet"));
    // every code an authority covers is a country code
    for id in authority::ids() {
        for cc in authority::countries(id) {
            assert!(place(&cc, 0.0, 0.0, "UTC").validate().is_ok(), "{cc}");
        }
    }
}

#[test]
fn imsak_is_minutes_before_fajr_whatever_the_sign() {
    let d = PrayerEngine::default().day(&rabat(), ymd(2026, 3, 1)).unwrap();
    let f = d.fajr.minutes.unwrap();
    for (n, want) in [(10.0, 10.0), (-10.0, 10.0), (0.0, 0.0), (20.0, 20.0), (-20.0, 20.0), (7.5, 7.5)] {
        let i = d.imsak(n).unwrap();
        assert_eq!(f - i.minutes.unwrap(), want);
        assert_eq!(d.fajr.timestamp_ms.unwrap() - i.timestamp_ms.unwrap(), (want * 60_000.0) as i64);
    }
    for n in [20.5, -21.0, 600.0, f64::NAN, f64::INFINITY] {
        assert!(d.imsak(n).is_err(), "{n}");
    }
    // the clock goes forward between imsak and fajr: Paris, 29 March 2026, 02:00 -> 03:00
    let e = PrayerEngine::new(rules(json!({ "use": "mwl", "offsets": { "fajr": -152 } })));
    let d = e.day(&paris(), ymd(2026, 3, 29)).unwrap();
    let (f, i) = (d.fajr.clone(), d.imsak(20.0).unwrap());
    assert_eq!(f.timestamp_ms.unwrap() - i.timestamp_ms.unwrap(), 1_200_000);
    assert_eq!(f.minutes.unwrap() - i.minutes.unwrap(), 80.0, "{} {}", i.time24, f.time24);
}

#[test]
fn night_at_follows_the_night_not_the_date() {
    for loc in [rabat(), paris(), place("SA", 21.4225, 39.8262, "Asia/Riyadh")] {
        let p = PrayerEngine::default().prepare(&loc).unwrap();
        let (d, next) = (ymd(2026, 12, 21), ymd(2026, 12, 22));
        let night = p.night(d).unwrap();
        let (start, end) = (night.start.timestamp_ms.unwrap(), night.end.timestamp_ms.unwrap());
        assert_eq!(night.date, "2026-12-21");
        let third = night.last_third.timestamp_ms.unwrap();
        for t in [start, third - 1, third, third + 1, end - 1] {
            assert_eq!(p.night_at(t).unwrap(), night); // before and after midnight: the same night
        }
        assert_eq!(p.night_at(end).unwrap(), p.night(next).unwrap()); // fajr has come: the next one
        assert_eq!(p.night_at(start - 3_600_000).unwrap(), night); // afternoon: the coming one
    }
}

#[test]
fn compare_with_a_table() {
    let p = PrayerEngine::default().prepare(&rabat()).unwrap();
    let mut csv = String::from("date,fajr,sunrise,dhuhr,asr,maghrib,isha\n");
    for d in p.month(2026, 12).unwrap() {
        csv += &format!("{},{}\n", d.date, d.times().map(|t| t.time24.clone()).join(","));
    }
    let r = p.compare_csv(&csv).unwrap();
    assert_eq!((r.days, r.times, r.exact, r.within_1, r.max_diff, r.worst.len()), (31, 186, 100.0, 100.0, 0, 0));
    // two altered times, a BOM, Windows line ends, another column order, an empty cell
    let day = p.day(ymd(2026, 12, 22)).unwrap();
    assert_eq!(day.dhuhr.time24, "12:31");
    let r = p.compare_csv("\u{feff}Date, Dhuhr ,Isha\r\n2026-12-22,12:28,\r\n\r\n2026-12-23,12:31,\"00:10\"\r\n").unwrap();
    assert_eq!((r.days, r.times), (2, 3));
    assert_eq!(r.prayers.iter().map(|p| (p.prayer.as_str(), p.times)).collect::<Vec<_>>(), [("dhuhr", 2), ("isha", 1)]);
    assert_eq!(r.worst[0].prayer, "isha");
    assert!(r.worst[0].diff.unwrap() < 0, "{:?}", r.worst[0]); // around midnight: the short way
    assert_eq!(r.worst[1].diff, Some(3));
    assert!(r.to_string().contains("2026-12-22"));
    for (csv, says) in [
        ("", "empty"),
        ("date,fajr\n", "no days"),
        ("fajr\n05:00", "date"),
        ("date\n2026-01-01", "no prayer"),
        ("date,zuhr\n", "zuhr"),
        ("date,fajr\n2026-01-01,5h30", "line 2"),
        ("date,fajr\n2026-01-01,05:30\n01/02/2026,05:30", "line 3"),
        ("date,fajr\n2026-01-01,05:30\n2026-01-01,05:30", "twice"),
        ("date,fajr\n2026-01-01", "line 2"),
        ("date,fajr\n2026-01-01,25:00", "25:00"),
    ] {
        let e = p.compare_csv(csv).unwrap_err().to_string();
        assert!(e.contains(says), "{csv:?}: {e}");
    }
}

#[test]
fn instants_subtract_and_compare() {
    let e = PrayerEngine::default();
    let at = |lat, lng, tz| e.day(&Location::new(lat, lng, tz), ymd(2026, 12, 22)).unwrap();
    let (paris, london) = (at(48.8566, 2.3522, "Europe/Paris"), at(48.8566, 2.3522, "Europe/London"));
    let gap = (&paris.isha - &paris.maghrib).unwrap();
    assert_eq!(gap.num_milliseconds(), paris.isha.timestamp_ms.unwrap() - paris.maghrib.timestamp_ms.unwrap());
    assert_eq!(&paris.maghrib - &paris.isha, Some(-gap));
    assert!(paris.fajr < paris.isha && paris.isha > paris.fajr && paris.fajr <= paris.fajr.clone());
    // One moment in two time zones: no gap, and no order that `==` would contradict.
    assert_eq!((&paris.dhuhr - &london.dhuhr).unwrap().num_milliseconds(), 0);
    assert!(paris.dhuhr != london.dhuhr && paris.dhuhr.partial_cmp(&london.dhuhr).is_none());
    let none = at(78.22, 15.65, "Arctic/Longyearbyen").sunrise;
    assert_eq!(none.timestamp_ms, None);
    assert_eq!(&none - &paris.fajr, None);
    assert!(none.partial_cmp(&paris.fajr).is_none() && none <= none.clone());
}
