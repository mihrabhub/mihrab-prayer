//! Pre-merge regression snapshot: runs a wide, deterministic matrix of locations × configurations × dates ×
//! public functions through the engine and writes one JSON record per line. Run before and after a change, then
//! compare the two files with `scripts/regression/compare.py`: every record must be identical.
//!
//! cargo run --release --example regression_snapshot -- <out.jsonl>

use chrono::{Datelike, NaiveDate};
#[path = "shared/rules_2x.rs"]
mod rules_2x;
use mihrab_prayer::{
    calculate_calibrated_json, calibrated_countries, calibrated_rules, is_calibrated_country, is_ramadan, qibla,
    rules_version, solar_position, sun_horizontal, HighLatitudeRule, Location, MethodPreset, MidnightRule,
    PrayerError, RoundingMode, Shafaq,
};
use rules_2x::{AsrMadhhab, CalculationMode, HorizonConfig, PrayerEngine, PrayerOffsets, Rules};
use serde_json::{json, Value};
use std::io::{BufWriter, Write};

fn d(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

fn res<T: serde::Serialize>(r: Result<T, PrayerError>) -> Value {
    match r {
        Ok(v) => json!({ "ok": v }),
        Err(e) => json!({ "err": format!("{:?}", e) }),
    }
}

struct Out {
    w: BufWriter<std::fs::File>,
    n: usize,
}
impl Out {
    fn rec(&mut self, key: String, v: Value) {
        writeln!(self.w, "{}", json!({ "k": key, "v": v })).unwrap();
        self.n += 1;
    }
}

fn loc_key(l: &Location) -> String {
    format!(
        "{:.5},{:.5},{},{},{}",
        l.latitude,
        l.longitude,
        l.time_zone,
        l.country_code.clone().unwrap_or_default(),
        l.elevation_m
    )
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: regression_snapshot <out.jsonl>");
    let mut out = Out { w: BufWriter::new(std::fs::File::create(&path).unwrap()), n: 0 };

    // ---------- locations ----------
    let golden: Vec<Value> = serde_json::from_str(include_str!("../data/golden.json")).unwrap();
    let mut calibrated_locs: Vec<Location> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for g in &golden {
        let i = &g["input"];
        let mut l = Location::new(i["lat"].as_f64().unwrap(), i["lng"].as_f64().unwrap(), i["timeZone"].as_str().unwrap())
            .with_country(i["countryCode"].as_str().unwrap())
            .with_elevation(i["elevationM"].as_f64().unwrap_or(0.0));
        if let Some(c) = i["city"].as_str() { l = l.with_city(c); }
        if let Some(c) = i["asciiName"].as_str() { l = l.with_ascii_name(c); }
        if let Some(c) = i["cityId"].as_str() { l = l.with_city_id(c); }
        if seen.insert(loc_key(&l) + l.city_id.as_deref().unwrap_or("")) {
            calibrated_locs.push(l);
        }
    }
    // (lat, lng, tz, country, elevation)
    let extra_raw: &[(f64, f64, &str, &str, f64)] = &[
        (69.6492, 18.9553, "Europe/Oslo", "NO", 0.0),          // Tromsø, polar
        (64.1466, -21.9426, "Atlantic/Reykjavik", "IS", 0.0),  // Reykjavik
        (78.2232, 15.6267, "Arctic/Longyearbyen", "SJ", 0.0),  // Svalbard
        (60.1699, 24.9384, "Europe/Helsinki", "FI", 0.0),
        (52.52, 13.405, "Europe/Berlin", "DE", 34.0),
        (51.5074, -0.1278, "Europe/London", "GB", 11.0),
        (48.8566, 2.3522, "Europe/Paris", "FR", 35.0),
        (40.7128, -74.006, "America/New_York", "US", 10.0),
        (-33.8688, 151.2093, "Australia/Sydney", "AU", 0.0),
        (-54.8019, -68.303, "America/Argentina/Ushuaia", "AR", 0.0),
        (-45.8788, 170.5028, "Pacific/Auckland", "NZ", 0.0),
        (-33.4489, -70.6693, "America/Santiago", "CL", 520.0),
        (0.0, 0.0, "Etc/UTC", "", 0.0),                         // null island, no country
        (-13.8333, -171.7667, "Pacific/Apia", "WS", 0.0),       // date line
        (1.8721, -157.4278, "Pacific/Kiritimati", "KI", 0.0),   // UTC+14
        (27.7172, 85.324, "Asia/Kathmandu", "NP", 1400.0),      // +5:45
        (28.6139, 77.209, "Asia/Kolkata", "IN", 216.0),         // +5:30
        (-34.9285, 138.6007, "Australia/Adelaide", "AU", 50.0), // +9:30 with DST
        (33.5333, -5.1167, "Africa/Casablanca", "MA", 1665.0),  // Ifrane, high elevation
        (31.6295, -7.9811, "Africa/Casablanca", "MA", 466.0),   // Marrakech
        (-16.5, -68.15, "America/La_Paz", "BO", 3640.0),        // La Paz
        (21.4225, 39.8262, "Asia/Riyadh", "SA", 277.0),         // Makkah
        (41.0082, 28.9784, "Europe/Istanbul", "TR", 39.0),
        (43.2389, 76.8897, "Asia/Almaty", "KZ", 800.0),
        (89.9, 0.0, "Etc/UTC", "", 0.0),                        // near pole
        (-89.9, 0.0, "Etc/UTC", "", 0.0),
        (25.2048, 55.2708, "Asia/Dubai", "", 5.0),              // Dubai without country code
        (25.2048, 55.2708, "Asia/Dubai", "ae", 5.0),            // lowercase code
    ];
    let extra_locs: Vec<Location> = extra_raw
        .iter()
        .map(|&(la, ln, tz, cc, el)| {
            let l = Location::new(la, ln, tz).with_elevation(el);
            if cc.is_empty() { l } else { l.with_country(cc) }
        })
        .collect();
    let mut all_locs = calibrated_locs.clone();
    all_locs.extend(extra_locs.iter().cloned());

    // ---------- dates ----------
    let critical: Vec<NaiveDate> = [
        "2026-01-01", "2026-02-18", "2026-02-19", "2026-03-19", "2026-03-20", "2026-03-21", "2026-03-29",
        "2026-04-05", "2026-05-08", "2026-06-11", "2026-06-12", "2026-06-21", "2026-06-30", "2026-07-15",
        "2026-09-19", "2026-09-20", "2026-09-23", "2026-10-25", "2026-11-01", "2026-12-21", "2026-12-31",
        "2025-03-01", "2025-07-01", "2027-02-08", "2028-02-29", "2030-01-15", "2035-06-21", "2000-01-01",
    ]
    .iter()
    .map(|s| d(s))
    .collect();

    // ---------- configurations ----------
    let presets = [
        MethodPreset::Mwl, MethodPreset::Isna, MethodPreset::Egypt, MethodPreset::UmmAlQura, MethodPreset::Karachi,
        MethodPreset::Dubai, MethodPreset::Qatar, MethodPreset::Kuwait, MethodPreset::Singapore,
        MethodPreset::TurkeyDiyanet, MethodPreset::MoonsightingCommittee, MethodPreset::Gulf, MethodPreset::France,
        MethodPreset::Russia, MethodPreset::Jakim, MethodPreset::Kemenag, MethodPreset::Tunisia,
        MethodPreset::Algeria, MethodPreset::Morocco, MethodPreset::Portugal, MethodPreset::Jordan,
    ];
    let hls = [
        HighLatitudeRule::None, HighLatitudeRule::MiddleOfTheNight, HighLatitudeRule::OneSeventhOfTheNight,
        HighLatitudeRule::AngleBased, HighLatitudeRule::NearestLatitude,
    ];
    let rounds = [RoundingMode::None, RoundingMode::Floor, RoundingMode::Nearest, RoundingMode::Ceil];
    let madh = [AsrMadhhab::Shafii, AsrMadhhab::Hanafi];

    let mut cfgs: Vec<(String, Rules)> = vec![
        ("default".into(), Rules::default()),
        ("calibrated".into(), Rules::calibrated()),
        ("calibrated_only".into(), Rules::calibrated().with_mode(CalculationMode::CalibratedOnly)),
    ];
    for p in presets {
        cfgs.push((format!("preset:{:?}", p), Rules::preset(p)));
        cfgs.push((format!("preset_auto:{:?}", p), Rules::preset(p).with_mode(CalculationMode::Auto)));
    }
    for m in madh {
        for h in hls {
            for r in rounds {
                cfgs.push((
                    format!("mwl:{:?}:{:?}:{:?}", m, h, r),
                    Rules::preset(MethodPreset::Mwl).with_asr_madhhab(m).with_high_latitude(h).with_rounding(r),
                ));
            }
        }
    }
    for sh in [Shafaq::General, Shafaq::Ahmer, Shafaq::Abyad] {
        for mr in [MidnightRule::MaghribToFajr, MidnightRule::MaghribToSunrise] {
            cfgs.push((
                format!("msc:{:?}:{:?}", sh, mr),
                Rules::preset(MethodPreset::MoonsightingCommittee)
                    .with_shafaq(sh)
                    .with_midnight_rule(mr)
                    .with_sunnah_times(true),
            ));
        }
    }
    let base = Rules::preset(MethodPreset::Mwl);
    cfgs.extend(vec![
        ("imsak10".into(), base.clone().with_imsak(Some(10.0))),
        ("sunnah".into(), base.clone().with_sunnah_times(true)),
        ("accurate".into(), base.clone().accurate()),
        ("offsets".into(), base.clone().with_offsets(PrayerOffsets::zero().fajr(-2.0).isha(3.5).asr(1.0))),
        ("precaution".into(), base.clone().with_precaution(PrayerOffsets::zero().dhuhr(4.0).maghrib(2.0))),
        ("isha_interval".into(), base.clone().with_isha_interval(75.0).with_ramadan_isha_interval(105.0)),
        ("angles_19_5_17_5".into(), base.clone().with_fajr_angle(19.5).with_isha_angle(17.5)),
        ("elev_on".into(), base.clone().with_elevation_enabled(true)),
        ("horizon_dip".into(), base.clone().with_horizon(HorizonConfig::standard().with_horizon_dip(1.2, 0.9))),
        ("horizon_elev_twilight".into(), base.clone().with_horizon(
            HorizonConfig::standard().with_elevation_enabled(true).with_elevation_on_twilight(true).with_elevation_coeff(0.035))),
        ("calibrated_user_offsets".into(), Rules::calibrated().with_offsets(PrayerOffsets::zero().fajr(1.0).isha(-1.0))),
        ("calibrated_sunnah_imsak".into(), Rules::calibrated().with_sunnah_times(true).with_imsak(Some(15.0))),
        ("calibrated_hanafi".into(), Rules::calibrated().with_asr_madhhab(AsrMadhhab::Hanafi)),
        ("calibrated_round_none".into(), Rules::calibrated().with_rounding(RoundingMode::None)),
    ]);
    // deterministic random combinations
    let mut s: u64 = 0x9E3779B97F4A7C15;
    let mut rnd = |n: u64| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; (s % n) as usize };
    for i in 0..200 {
        let mut c = Rules::preset(presets[rnd(presets.len() as u64)])
            .with_asr_madhhab(madh[rnd(2)])
            .with_high_latitude(hls[rnd(5)])
            .with_rounding(rounds[rnd(4)])
            .with_sunnah_times(rnd(2) == 1)
            .with_mode([CalculationMode::Auto, CalculationMode::AstronomicalOnly][rnd(2)]);
        if rnd(3) == 0 { c = c.with_imsak(Some((5 + rnd(15)) as f64)); }
        if rnd(3) == 0 { c = c.with_elevation_enabled(true); }
        if rnd(4) == 0 { c = c.with_offsets(PrayerOffsets::zero().fajr(rnd(5) as f64 - 2.0).isha(rnd(5) as f64 - 2.0)); }
        if rnd(5) == 0 { c = c.with_midnight_rule(MidnightRule::MaghribToSunrise); }
        cfgs.push((format!("rand{}", i), c));
    }
    eprintln!("locations: {} calibrated + {} extra, configs: {}", calibrated_locs.len(), extra_locs.len(), cfgs.len());

    // ---------- A: calibrated engine, every day of 2026, every calibrated location ----------
    let cal = PrayerEngine::calibrated();
    for l in &calibrated_locs {
        let p = cal.prepare(l).unwrap();
        let year = p.year(2026).unwrap();
        for day in &year {
            out.rec(format!("A|{}|{}|{}", loc_key(l), l.city_id.clone().unwrap_or_default(), day.date), json!(day));
        }
        // the single-day path must agree with the year path
        for dt in [d("2026-01-15"), d("2026-06-21"), d("2026-09-20"), d("2026-12-31")] {
            let one = p.day(dt).unwrap();
            let y = &year[dt.ordinal0() as usize];
            out.rec(format!("A_day_eq_year|{}|{}", loc_key(l), dt), json!(&one == y));
        }
    }

    // ---------- B: every configuration × every location × critical dates ----------
    for (name, c) in &cfgs {
        let e = PrayerEngine::new(c.clone());
        for l in &all_locs {
            match e.prepare(l) {
                Ok(p) => {
                    for dt in &critical {
                        out.rec(format!("B|{}|{}|{}", name, loc_key(l), dt), res(p.day(*dt)));
                    }
                    out.rec(format!("B_sunnah|{}|{}", name, loc_key(l)), res(p.sunnah_times(d("2026-06-21"))));
                }
                Err(err) => out.rec(format!("B_prepare|{}|{}", name, loc_key(l)), json!({ "err": format!("{:?}", err) })),
            }
            out.rec(format!("B_mid|{}|{}", name, loc_key(l)), res(e.midnight(l, d("2026-03-20"))));
        }
    }

    // ---------- C: month / range / batch APIs ----------
    let sample: Vec<Location> = all_locs.iter().step_by(7).cloned().collect();
    for (name, c) in cfgs.iter().take(12) {
        let e = PrayerEngine::new(c.clone());
        for l in &sample {
            out.rec(format!("C_month|{}|{}", name, loc_key(l)), res(e.month(l, 2026, 3)));
            out.rec(format!("C_range|{}|{}", name, loc_key(l)), res(e.range(l, d("2026-12-25"), d("2027-01-05"))));
            out.rec(format!("C_day_str|{}|{}", name, loc_key(l)), res(e.day_str(l, "2026-07-01")));
        }
        let bd = e.batch_day(&sample, d("2026-06-21"));
        out.rec(format!("C_batch_day|{}", name), json!(bd.iter().map(|b| res(b.result.clone())).collect::<Vec<_>>()));
        let bm = e.batch_month(&sample, 2026, 2);
        out.rec(format!("C_batch_month|{}", name), json!(bm.iter().map(|b| res(b.result.clone())).collect::<Vec<_>>()));
        let by = e.batch_year(&sample[..4.min(sample.len())], 2026);
        out.rec(format!("C_batch_year|{}", name), json!(by.iter().map(|b| res(b.result.clone())).collect::<Vec<_>>()));
        let br = e.batch_range(&sample, d("2026-09-15"), d("2026-09-25"));
        out.rec(format!("C_batch_range|{}", name), json!(br.iter().map(|b| res(b.result.clone())).collect::<Vec<_>>()));
    }

    // ---------- D: free functions ----------
    for g in &golden {
        out.rec(format!("D_json|{}", g["input"]), res(calculate_calibrated_json(&g["input"])));
    }
    for l in &all_locs {
        out.rec(format!("D_qibla|{}", loc_key(l)), res(qibla(l.latitude, l.longitude)));
        out.rec(format!("D_astro|{}", loc_key(l)), res(PrayerEngine::new(base.clone()).day(l, d("2026-04-05"))));
        for ms in [0.0, 1_767_225_600_000.0, 1_782_000_000_000.0] {
            out.rec(format!("D_solar|{}|{}", loc_key(l), ms), json!(solar_position(ms, l.latitude, l.longitude)));
            out.rec(format!("D_sunh|{}|{}", loc_key(l), ms), json!(sun_horizontal(ms, l.latitude, l.longitude)));
        }
    }
    for s in ["2026-02-18", "2026-02-19", "2026-03-19", "2026-03-20", "2027-02-08", "1900-01-01", "bad", "2026-13-01"] {
        out.rec(format!("D_ramadan|{}", s), json!(is_ramadan(s)));
    }
    out.rec("D_countries".into(), json!(calibrated_countries()));
    for cc in ["MA", "ma", "DE", "", "XX", "TR"] {
        out.rec(format!("D_is_cal|{}", cc), json!(is_calibrated_country(cc)));
    }
    out.rec("D_rules_version".into(), json!(rules_version()));
    out.rec("D_rules".into(), calibrated_rules().clone());
    let day = mihrab_prayer::PrayerEngine::default().day(&calibrated_locs[0], d("2026-03-20")).unwrap();
    for ms in [0i64, 1_773_990_000_000, 1_774_020_000_000, 1_774_060_000_000] {
        out.rec(format!("D_progress|{}", ms), json!(day.progress_at(ms)));
    }

    // ---------- E: invalid input handling ----------
    let bad: Vec<(&str, Location)> = vec![
        ("lat>90", Location::new(91.0, 0.0, "Etc/UTC")),
        ("lng<-180", Location::new(0.0, -181.0, "Etc/UTC")),
        ("nan", Location::new(f64::NAN, 0.0, "Etc/UTC")),
        ("badtz", Location::new(10.0, 10.0, "Mars/Olympus")),
        ("neg_elev", Location::new(10.0, 10.0, "Etc/UTC").with_elevation(-500.0)),
        ("unknown_cc", Location::new(10.0, 10.0, "Etc/UTC").with_country("ZZ")),
    ];
    for (n, l) in &bad {
        for (cn, c) in cfgs.iter().take(3) {
            out.rec(format!("E|{}|{}", n, cn), res(PrayerEngine::new(c.clone()).day(l, d("2026-06-21"))));
        }
    }
    let e = PrayerEngine::new(Rules::default());
    out.rec("E_range_rev".into(), res(e.range(&calibrated_locs[0], d("2026-02-01"), d("2026-01-01"))));
    out.rec("E_day_str_bad".into(), res(e.day_str(&calibrated_locs[0], "2026-02-30")));
    out.rec("E_bad_angle".into(), res(PrayerEngine::new(base.clone().with_fajr_angle(f64::NAN)).day(&extra_locs[4], d("2026-06-21"))));

    out.w.flush().unwrap();
    eprintln!("records: {}", out.n);
}
