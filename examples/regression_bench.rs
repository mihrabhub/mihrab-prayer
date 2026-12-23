//! Pre-merge performance baseline: median of repeated runs for the hot paths.
//! cargo run --release --example regression_bench -- <out.json>

use chrono::NaiveDate;
use mihrab_prayer::*;
use std::hint::black_box;
use std::time::Instant;

fn median_ns<F: FnMut()>(reps: usize, iters: usize, mut f: F) -> f64 {
    for _ in 0..iters { f(); } // warm-up
    let mut v: Vec<f64> = (0..reps)
        .map(|_| {
            let t = Instant::now();
            for _ in 0..iters { f(); }
            t.elapsed().as_nanos() as f64 / iters as f64
        })
        .collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[reps / 2]
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: regression_bench <out.json>");
    let d = NaiveDate::from_ymd_opt(2026, 6, 21).unwrap();
    let ma = Location::new(34.0209, -6.8416, "Africa/Casablanca").with_country("MA");
    let tr = Location::new(41.0082, 28.9784, "Europe/Istanbul").with_country("TR").with_elevation(39.0);
    let de = Location::new(52.52, 13.405, "Europe/Berlin").with_country("DE");
    let no = Location::new(69.6492, 18.9553, "Europe/Oslo").with_country("NO");
    let cal = PrayerEngine::new(Rules::using([Method::Calibrated]));
    let auto = PrayerEngine::default();
    let astro = PrayerEngine::new(MethodPreset::Mwl.into());
    let msc = PrayerEngine::new(MethodPreset::MoonsightingCommittee.into());

    let golden: Vec<serde_json::Value> = serde_json::from_str(include_str!("../data/golden.json")).unwrap();
    let mut cities: Vec<Location> = golden.iter().map(|g| {
        let i = &g["input"];
        Location::new(i["lat"].as_f64().unwrap(), i["lng"].as_f64().unwrap(), i["timeZone"].as_str().unwrap())
            .with_country(i["countryCode"].as_str().unwrap())
    }).collect();
    cities.truncate(200);

    let mut r: Vec<(String, f64)> = Vec::new();
    let mut add = |n: &str, ns: f64| { eprintln!("{:<40} {:>12.0} ns", n, ns); r.push((n.into(), ns)); };

    for (name, e, l) in [("calibrated_MA", &cal, &ma), ("calibrated_TR", &cal, &tr), ("auto_DE", &auto, &de),
                         ("astro_DE", &astro, &de), ("astro_NO_polar", &astro, &no), ("msc_DE", &msc, &de)] {
        add(&format!("prepare|{}", name), median_ns(21, 2000, || { black_box(e.prepare(black_box(l)).unwrap()); }));
        let p = e.prepare(l).unwrap();
        add(&format!("prepared.day|{}", name), median_ns(21, 2000, || { black_box(p.day(black_box(d)).unwrap()); }));
        add(&format!("engine.day|{}", name), median_ns(21, 1000, || { black_box(e.day(black_box(l), d).unwrap()); }));
        add(&format!("prepared.year|{}", name), median_ns(15, 10, || { black_box(p.year(2026).unwrap()); }));
    }
    add("batch_day|cal|200", median_ns(15, 20, || { black_box(cal.batch_day(&cities, d)); }));
    add("batch_year|cal|200", median_ns(9, 1, || { black_box(cal.batch_year(&cities, 2026)); }));
    add("batch_year|astro|200", median_ns(9, 1, || { black_box(astro.batch_year(&cities, 2026)); }));
    let s = NaiveDate::from_ymd_opt(2020, 1, 1).unwrap();
    let e2 = NaiveDate::from_ymd_opt(2029, 12, 31).unwrap();
    add("batch_range|cal|50x10y", median_ns(5, 1, || { black_box(cal.batch_range(&cities[..50], s, e2)); }));

    let json = serde_json::json!({
        "threads": std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        "results_ns": r.iter().map(|(k, v)| (k.clone(), serde_json::json!(v))).collect::<serde_json::Map<_, _>>(),
    });
    std::fs::write(&path, serde_json::to_string_pretty(&json).unwrap()).unwrap();
}
