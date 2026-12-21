//! Runs the `diyanet` model over every city of the frozen reference and writes the engine's minutes.
//! cargo run --release --example diyanet_fixture_run -- <diyanet_reference.jsonl> <out.jsonl>
use mihrab_prayer::authority;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, BufWriter, Write};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let inp = BufReader::new(std::fs::File::open(&a[1]).unwrap());
    let mut out = BufWriter::new(std::fs::File::create(&a[2]).unwrap());
    for line in inp.lines() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let cc = r["cc"].as_str().unwrap();
        // the engine's own map, not the angle stored in the fixture: the map is what ships
        let angle = authority::diyanet_isha_angle(cc).unwrap_or_else(|| panic!("no Diyanet angle for {cc}"));
        let rows = r["rows"].as_array().unwrap();
        let year: i32 = rows[0]["date"].as_str().unwrap()[..4].parse().unwrap();
        let days = authority::diyanet_year_minutes(r["lat"].as_f64().unwrap(), r["lng"].as_f64().unwrap(),
                                         r["tz"].as_str().unwrap(), year, angle).unwrap();
        let out_rows: Vec<Value> = rows.iter().map(|x| {
            let ds = x["date"].as_str().unwrap();
            let d = chrono::NaiveDate::parse_from_str(ds, "%Y-%m-%d").unwrap();
            let v = days[chrono::Datelike::ordinal0(&d) as usize];
            json!({"date": ds, "fajr": v[0], "sunrise": v[1], "dhuhr": v[2], "asr": v[3], "maghrib": v[4], "isha": v[5]})
        }).collect();
        writeln!(out, "{}", json!({"cc": cc, "city": r["city"], "rows": out_rows})).unwrap();
    }
}
