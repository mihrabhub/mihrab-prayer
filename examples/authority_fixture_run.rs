//! Runs an authority through the public registry over every city of its frozen reference and writes
//! the engine's minutes. Uses `authority::year_minutes`, so coverage and city exceptions are exercised.
//! cargo run --release --example authority_fixture_run -- <id> <reference.jsonl> <out.jsonl>
use mihrab_prayer::authority;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, BufWriter, Write};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let id = &a[1];
    let inp = BufReader::new(std::fs::File::open(&a[2]).unwrap());
    let mut out = BufWriter::new(std::fs::File::create(&a[3]).unwrap());
    for line in inp.lines() {
        let r: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let cc = r["cc"].as_str().unwrap();
        let rows = r["rows"].as_array().unwrap();
        let year: i32 = rows[0]["date"].as_str().unwrap()[..4].parse().unwrap();
        let (lat, lng) = (r["lat"].as_f64().unwrap(), r["lng"].as_f64().unwrap());
        let days = authority::year_minutes(id, cc, lat, lng, r["tz"].as_str().unwrap(), year)
            .unwrap_or_else(|e| panic!("{id} {}: {e}", r["city"]));
        let out_rows: Vec<Value> = rows.iter().map(|x| {
            let ds = x["date"].as_str().unwrap();
            let d = chrono::NaiveDate::parse_from_str(ds, "%Y-%m-%d").unwrap();
            let v = days[chrono::Datelike::ordinal0(&d) as usize];
            json!({"date": ds, "fajr": v[0], "sunrise": v[1], "dhuhr": v[2], "asr": v[3], "maghrib": v[4], "isha": v[5]})
        }).collect();
        writeln!(out, "{}", json!({"cc": cc, "city": r["city"], "rows": out_rows})).unwrap();
    }
}
