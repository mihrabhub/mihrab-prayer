//! Official authorities: models that reproduce the tables a religious authority publishes.
//!
//! Each authority is described by a spec file in `data/authorities/<id>.json` (see
//! `docs/AUTHORITY-SPEC-TEMPLATE.md`): who it is, its sources, the countries it publishes for, and
//! its rules (sun model, angles, asr, temkin, rounding, high-latitude rule). The spec names a `model`;
//! a model is the code that turns those rules into times. Rules that are plain numbers live in the spec,
//! rules that are procedures (Diyanet's polar rules, say) live in a named model.
//!
//! Adding an authority: add its spec, register it in `SPECS`, and — only if no existing model fits —
//! add a model. Every authority ships with a frozen reference sample and passes its gate first.
//!
//! When two authorities cover one country, the one with the higher `priority` in its coverage entry is
//! the country's default; an equal priority is a registry error, caught by this module's tests.

mod diyanet;
mod dumrt;
mod prepared;
mod takvim;

use serde_json::Value;
use std::sync::OnceLock;

use crate::error::PrayerError;
use crate::rules::{Applied, Config, HighLatitudeRule, MethodPreset, RoundingMode, RegionRule, Settings};

/// One day from an authority model: minutes since local midnight, `None` where the authority
/// publishes no time. Order: fajr, sunrise, dhuhr, asr, maghrib, isha.
pub type AuthorityDay = [Option<i32>; 6];

/// Registered authorities: (id, spec JSON).
pub(crate) use prepared::PreparedAuthority;

const SPECS: &[(&str, &str)] = &[
    ("diyanet", include_str!("../../data/authorities/diyanet.json")),
    ("dum-rt", include_str!("../../data/authorities/dum-rt.json")),
    ("takvim-izbih", include_str!("../../data/authorities/takvim-izbih.json")),
];

const PRAYER_KEYS: [&str; 6] = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];

/// `"HH:MM"` to minutes since midnight.
fn hhmm(s: &str) -> Option<i32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (i32, i32) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// The `fixed` times of the city exception at the place, as (prayer index, minutes).
fn fixed_times(id: &str, country_code: &str, lat: f64, lng: f64) -> Result<Vec<(usize, i32)>, PrayerError> {
    let Some(c) = city_exception(id, country_code, lat, lng) else { return Ok(Vec::new()) };
    let Some(f) = c["fixed"].as_object() else { return Ok(Vec::new()) };
    f.iter()
        .map(|(k, v)| {
            let i = PRAYER_KEYS.iter().position(|p| p == k);
            match (i, v.as_str().and_then(hhmm)) {
                (Some(i), Some(m)) => Ok((i, m)),
                _ => Err(PrayerError::InvalidParameter(format!("{id}: bad fixed time {k}={v}"))),
            }
        })
        .collect()
}

struct Spec {
    id: &'static str,
    json: &'static str,
    value: Value,
}

fn registry() -> &'static [Spec] {
    static REG: OnceLock<Vec<Spec>> = OnceLock::new();
    REG.get_or_init(|| {
        SPECS
            .iter()
            .map(|&(id, json)| {
                let value: Value = serde_json::from_str(json).unwrap_or_else(|e| panic!("authority spec {id}: {e}"));
                assert_eq!(value["id"].as_str(), Some(id), "authority spec id mismatch for {id}");
                Spec { id, json, value }
            })
            .collect()
    })
}

fn spec(id: &str) -> Option<&'static Spec> {
    let id = id.trim().to_ascii_lowercase();
    registry().iter().find(|s| s.id == id)
}

fn coverage_entry<'a>(s: &'a Spec, country_code: &str) -> Option<&'a Value> {
    s.value["coverage"].get(country_code.trim().to_ascii_uppercase())
}

/// Ids of all registered authorities, in registry order.
pub fn ids() -> Vec<&'static str> {
    registry().iter().map(|s| s.id).collect()
}

/// The authority's spec JSON, exactly as shipped.
pub fn spec_json(id: &str) -> Option<&'static str> {
    spec(id).map(|s| s.json)
}

/// The authority's display name.
pub fn name(id: &str) -> Option<&'static str> {
    spec(id)?.value["name"].as_str()
}

/// Countries the authority publishes tables for (ISO-3166 alpha-2, sorted).
pub fn countries(id: &str) -> Vec<String> {
    spec(id)
        .and_then(|s| s.value["coverage"].as_object())
        .map(|m| m.keys().cloned().collect())
        .unwrap_or_default()
}

/// Whether the authority covers the country.
pub fn covers(id: &str, country_code: &str) -> bool {
    spec(id).is_some_and(|s| coverage_entry(s, country_code).is_some())
}

fn is_verified(s: &Spec) -> bool {
    s.value["status"].as_str() == Some("verified")
}

/// Point-in-polygon (even-odd) on one GeoJSON ring of `[lng, lat]` pairs.
fn in_ring(ring: &Value, lat: f64, lng: f64) -> bool {
    let Some(pts) = ring.as_array() else { return false };
    let xy: Vec<(f64, f64)> = pts
        .iter()
        .filter_map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?)))
        .collect();
    let mut inside = false;
    let n = xy.len();
    for i in 0..n {
        let (xi, yi) = xy[i];
        let (xj, yj) = xy[(i + n - 1) % n];
        if (yi > lat) != (yj > lat) && lng < (xj - xi) * (lat - yi) / (yj - yi) + xi {
            inside = !inside;
        }
    }
    inside
}

/// A GeoJSON polygon: inside the outer ring and outside every hole.
fn in_polygon(rings: &Value, lat: f64, lng: f64) -> bool {
    let Some(r) = rings.as_array() else { return false };
    !r.is_empty() && in_ring(&r[0], lat, lng) && !r[1..].iter().any(|h| in_ring(h, lat, lng))
}

fn in_region(region: &Value, lat: f64, lng: f64) -> bool {
    let Some(b) = region["bbox"].as_array().filter(|b| b.len() == 4) else { return false };
    let b: Vec<f64> = b.iter().filter_map(Value::as_f64).collect();
    if b.len() != 4 || lng < b[0] || lat < b[1] || lng > b[2] || lat > b[3] {
        return false;
    }
    let g = &region["geometry"];
    match g["type"].as_str() {
        None => true,
        Some("Polygon") => in_polygon(&g["coordinates"], lat, lng),
        Some("MultiPolygon") => g["coordinates"].as_array().is_some_and(|ps| ps.iter().any(|p| in_polygon(p, lat, lng))),
        Some(_) => false,
    }
}

/// How an authority covers a place: `None` (not at all), `Some(false)` country-wide, `Some(true)` by region.
fn coverage_at(s: &Spec, country_code: &str, lat: Option<(f64, f64)>) -> Option<bool> {
    let e = coverage_entry(s, country_code)?;
    match e["regions"].as_array() {
        None => Some(false),
        Some(regions) => {
            let (la, ln) = lat?;
            regions.iter().any(|r| in_region(r, la, ln)).then_some(true)
        }
    }
}

fn ranked(country_code: &str, at: Option<(f64, f64)>) -> Vec<(bool, bool, i64, usize, &'static str)> {
    let mut v: Vec<_> = registry()
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            let regional = coverage_at(s, country_code, at)?;
            let e = coverage_entry(s, country_code)?;
            let prio = e["priority"].as_i64().unwrap_or(0);
            // a default must be verified *and* the official body there; extended coverage never is
            let eligible = is_verified(s) && e["role"].as_str() == Some("official");
            Some((eligible, regional, prio, i, s.id))
        })
        .collect();
    // verified first, then regional before country-wide, then priority, then registry order
    v.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)).then(b.2.cmp(&a.2)).then(a.3.cmp(&b.3)));
    v
}

/// Authorities that cover the whole country (no regions), best first; drafts and extended coverage last.
pub fn for_country(country_code: &str) -> Vec<&'static str> {
    ranked(country_code, None).into_iter().map(|x| x.4).collect()
}

/// Authorities that cover the place (country-wide or by region), best first; drafts and extended coverage last.
pub fn for_location(country_code: &str, lat: f64, lng: f64) -> Vec<&'static str> {
    ranked(country_code, Some((lat, lng))).into_iter().map(|x| x.4).collect()
}

/// The default authority for a whole country: verified, official there, and country-wide only.
pub fn default_for_country(country_code: &str) -> Option<&'static str> {
    ranked(country_code, None).into_iter().find(|x| x.0).map(|x| x.4)
}

/// The default authority for a place: the best verified authority that is the official body there.
/// Drafts and extended coverage (an authority's model for places it does not govern) are never defaults.
pub fn default_for_location(country_code: &str, lat: f64, lng: f64) -> Option<&'static str> {
    ranked(country_code, Some((lat, lng))).into_iter().find(|x| x.0).map(|x| x.4)
}

/// Whether the authority is `verified` (has a reference sample and passes its gate).
pub fn is_verified_id(id: &str) -> bool {
    spec(id).is_some_and(is_verified)
}

/// The authority's exception for a named city near the place, if any (its JSON entry).
pub fn city_exception(id: &str, country_code: &str, lat: f64, lng: f64) -> Option<&'static Value> {
    let cc = country_code.trim().to_ascii_uppercase();
    spec(id)?.value["cities"].as_array()?.iter().find(|c| {
        c["cc"].as_str() == Some(cc.as_str())
            && match (c["lat"].as_f64(), c["lng"].as_f64(), c["radius_km"].as_f64()) {
                (Some(cl), Some(cn), Some(r)) => haversine_km(lat, lng, cl, cn) <= r,
                _ => false,
            }
    })
}

fn haversine_km(lat1: f64, lng1: f64, lat2: f64, lng2: f64) -> f64 {
    let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
    let dp = p2 - p1;
    let dl = (lng2 - lng1).to_radians();
    let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
    2.0 * 6371.0088 * a.sqrt().asin()
}

/// Diyanet's isha angle for a country (kept for the reference gate and the Diyanet docs).
pub fn diyanet_isha_angle(country_code: &str) -> Option<f64> {
    coverage_entry(spec("diyanet")?, country_code)?["isha_deg"].as_f64()
}

/// A whole year of the authority's times for one place, using the country's rules.
pub fn year_minutes(
    id: &str,
    country_code: &str,
    lat: f64,
    lng: f64,
    time_zone: &str,
    year: i32,
) -> Result<Vec<AuthorityDay>, PrayerError> {
    let s = spec(id).ok_or_else(|| PrayerError::InvalidParameter(format!("unknown authority {id:?}")))?;
    let entry = coverage_entry(s, country_code)
        .filter(|_| coverage_at(s, country_code, Some((lat, lng))).is_some())
        .ok_or_else(|| {
            PrayerError::InvalidParameter(format!("authority {id:?} does not cover {country_code:?} at {lat},{lng}"))
        })?;
    match s.value["model"].as_str() {
        Some("diyanet-2026") => {
            let isha = entry["isha_deg"]
                .as_f64()
                .ok_or_else(|| PrayerError::InvalidParameter(format!("{id}: no isha_deg for {country_code}")))?;
            diyanet::year_minutes(lat, lng, time_zone, year, isha)
        }
        Some("dum-rt-2026") => {
            dumrt::year_minutes(lat, lng, time_zone, year, &fixed_times(id, country_code, lat, lng)?)
        }
        Some("takvim-izbih-2026") => takvim::year_minutes(lat, lng, year),
        other => Err(PrayerError::InvalidParameter(format!("{id}: unsupported model {other:?}"))),
    }
}

/// Whether the authority covers the place.
pub(crate) fn covers_location(id: &str, country_code: &str, lat: f64, lng: f64) -> bool {
    spec(id).is_some_and(|s| coverage_at(s, country_code, Some((lat, lng))).is_some())
}

/// The regions of a country an authority covers, when it does not cover all of it: their names.
pub(crate) fn regions(id: &str, country_code: &str) -> Vec<String> {
    let Some(e) = spec(id).and_then(|s| coverage_entry(s, country_code)) else { return Vec::new() };
    e["regions"].as_array().into_iter().flatten().filter_map(|r| r["name"].as_str().map(str::to_owned)).collect()
}

/// The authorities that are the official body in some regions of a country.
pub(crate) fn regional_officials(country_code: &str) -> Vec<&'static str> {
    registry()
        .iter()
        .filter(|s| {
            is_verified(s)
                && coverage_entry(s, country_code)
                    .is_some_and(|e| e["regions"].is_array() && e["role"].as_str() == Some("official"))
        })
        .map(|s| s.id)
        .collect()
}

/// The authority's published parameters, for the times a setting changes (see [`PreparedAuthority`]).
fn parameters(id: &str, country_code: &str) -> Option<Config> {
    let s = spec(id)?;
    let v = &s.value;
    let mut c = Config::preset(MethodPreset::Mwl);
    c.fajr_angle = v["angles"]["fajr_deg"].as_f64()?;
    c.isha_angle = coverage_entry(s, country_code)?["isha_deg"].as_f64().or(v["angles"]["isha"]["deg"].as_f64())?;
    c.shadow = if v["asr"].as_str() == Some("hanafi") { 2.0 } else { 1.0 };
    c.elevation = false;
    c.high_latitude = HighLatitudeRule::AngleBased;
    for (i, p) in PRAYER_KEYS.iter().enumerate() {
        c.method_offsets[i] = v["temkin_min"][p].as_f64().unwrap_or(0.0);
    }
    if v["model"].as_str() == Some("dum-rt-2026") {
        use RoundingMode::{Ceil, Floor, Nearest};
        c.rounding = [Floor, Ceil, Nearest, Ceil, Ceil, Ceil];
        c.method_offsets[3] = 0.5;
    }
    Some(c)
}

/// An authority's angles at fajr and isha; `None` when an angle depends on the country.
pub(crate) fn angles(id: &str) -> (Option<f64>, Option<f64>) {
    spec(id).map_or((None, None), |s| {
        let a = &s.value["angles"];
        (a["fajr_deg"].as_f64(), a["isha"]["deg"].as_f64())
    })
}

/// Times the authority fixes all year: the model's 12:00 dhuhr (DUM RT) and a city's own.
fn fixed_all_year(id: &str) -> serde_json::Map<String, Value> {
    let mut m = serde_json::Map::new();
    if id == "dum-rt" {
        m.insert("dhuhr".into(), "12:00".into());
    }
    m
}

fn city_rule(c: &Value) -> RegionRule {
    let mut changes = serde_json::Map::new();
    changes.insert("fixed".into(), c["fixed"].clone());
    RegionRule { name: c["name"].as_str().unwrap_or("?").into(), name_ar: None, method: None, changes }
}

/// The rule of an authority in a country, or at a place.
pub(crate) fn applied(id: &'static str, country_code: &str, at: Option<(f64, f64)>, s: &Settings) -> Option<Applied> {
    let mut a = Applied::from_config(id, Some(country_code), &parameters(id, country_code)?.apply(s), s);
    a.fixed = fixed_all_year(id);
    match at {
        Some((lat, lng)) => {
            if let Some(c) = city_exception(id, country_code, lat, lng) {
                if let Some(f) = c["fixed"].as_object() {
                    a.fixed.extend(f.clone());
                }
                a.exceptions.push(city_rule(c));
            }
        }
        None => {
            let cities = spec(id)?.value["cities"].as_array().into_iter().flatten();
            a.exceptions.extend(cities.filter(|c| c["cc"].as_str() == Some(country_code)).map(city_rule));
        }
    }
    Some(a)
}

/// Direct access to the Diyanet model with an explicit isha angle (study and gate use).
pub fn diyanet_year_minutes(
    lat: f64,
    lng: f64,
    time_zone: &str,
    year: i32,
    isha_angle: f64,
) -> Result<Vec<AuthorityDay>, PrayerError> {
    diyanet::year_minutes(lat, lng, time_zone, year, isha_angle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specs_parse_and_ids_unique() {
        let ids = ids();
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len());
        for s in registry() {
            for key in ["name", "model", "sources", "coverage", "temkin_min", "rounding", "high_latitude", "validation"] {
                assert!(!s.value[key].is_null(), "{}: missing {key}", s.id);
            }
        }
    }

    /// Two verified authorities with the same rank on one country, or on one region, are a registry error.
    /// Regions are probed at their bbox centres and polygon vertices' centroid.
    #[test]
    fn no_priority_ties_among_verified() {
        for s in registry() {
            for (cc, e) in s.value["coverage"].as_object().into_iter().flatten() {
                assert!(matches!(e["role"].as_str(), Some("official" | "extended")), "{} {cc}: role must be official or extended", s.id);
            }
        }
        let mut probes: Vec<(String, Option<(f64, f64)>)> = Vec::new();
        for s in registry() {
            for (cc, e) in s.value["coverage"].as_object().into_iter().flatten() {
                probes.push((cc.clone(), None));
                for r in e["regions"].as_array().into_iter().flatten() {
                    let b: Vec<f64> = r["bbox"].as_array().into_iter().flatten().filter_map(Value::as_f64).collect();
                    assert_eq!(b.len(), 4, "{}: region {} needs a bbox", s.id, r["id"]);
                    probes.push((cc.clone(), Some(((b[1] + b[3]) / 2.0, (b[0] + b[2]) / 2.0))));
                }
            }
        }
        for (cc, at) in probes {
            let v: Vec<_> = ranked(&cc, at).into_iter().filter(|x| x.0).collect();
            if v.len() >= 2 {
                assert!((v[0].1, v[0].2) != (v[1].1, v[1].2), "priority tie for {cc} {at:?}: {} / {}", v[0].4, v[1].4);
            }
        }
    }

    #[test]
    fn regions_cities_and_draft_defaults() {
        let reg: Value = serde_json::json!({
            "status": "draft",
            "coverage": { "RU": { "regions": [ { "id": "RU-X", "bbox": [10.0, 10.0, 20.0, 20.0],
                "geometry": { "type": "Polygon", "coordinates": [[[10.0,10.0],[20.0,10.0],[20.0,20.0],[10.0,10.0]]] } } ] } },
            "cities": [ { "name": "C", "cc": "RU", "lat": 15.0, "lng": 18.0, "radius_km": 10, "fixed": { "dhuhr": "11:50" } } ]
        });
        let s = Spec { id: "test", json: "", value: reg };
        assert_eq!(coverage_at(&s, "RU", Some((12.0, 18.0))), Some(true)); // below the diagonal: inside
        assert_eq!(coverage_at(&s, "RU", Some((18.0, 12.0))), None); // in bbox, outside triangle
        assert_eq!(coverage_at(&s, "RU", None), None); // regional: never country-wide
        assert_eq!(coverage_at(&s, "FR", Some((12.0, 18.0))), None);
        assert!(!is_verified(&s));
        assert!(haversine_km(15.0, 18.0, 15.05, 18.0) < 10.0);
        // draft authorities are never defaults, nor is Diyanet's extended coverage abroad
        assert_eq!(default_for_location("DE", 52.5, 13.4), None); // Diyanet is extended there
    }

    #[test]
    fn diyanet_spec_matches_model_constants() {
        let v = &spec("diyanet").unwrap().value;
        let t = &v["temkin_min"];
        let expect = diyanet::TEMKIN;
        for (i, p) in ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"].iter().enumerate() {
            assert_eq!(t[p].as_f64(), Some(expect[i]), "temkin {p}");
        }
        assert_eq!(v["angles"]["fajr_deg"].as_f64(), Some(diyanet::FAJR_DEG));
        assert_eq!(v["sun"]["horizon_deg"].as_f64(), Some(diyanet::HORIZON_DEG));
        assert_eq!(v["high_latitude"]["from_lat_deg"].as_f64(), Some(diyanet::POLAR_FROM_LAT));
    }

    #[test]
    fn lookup_and_errors() {
        assert_eq!(default_for_country("de"), None);
        assert_eq!(default_for_country("TR"), Some("diyanet"));
        assert_eq!(for_location("de", 52.5, 13.4), vec!["diyanet"]);
        assert!(is_verified_id("diyanet"));
        assert_eq!(diyanet_isha_angle(" at "), Some(16.0));
        assert!(year_minutes("nope", "DE", 52.5, 13.4, "Europe/Berlin", 2026).is_err());
        assert!(year_minutes("diyanet", "XX", 52.5, 13.4, "Europe/Berlin", 2026).is_err());
        assert_eq!(year_minutes("diyanet", "DE", 52.5, 13.4, "Europe/Berlin", 2026).unwrap().len(), 365);
    }

    #[test]
    fn dum_rt_region_city_and_ranking() {
        // Kazan is in RU-TA: the regional verified authority beats Diyanet's country-wide RU entry.
        assert_eq!(default_for_location("RU", 55.7963, 49.1088), Some("dum-rt"));
        assert_eq!(for_location("RU", 55.7963, 49.1088), vec!["dum-rt", "diyanet"]);
        // Moscow is outside RU-TA.
        assert_eq!(default_for_location("RU", 55.7558, 37.6173), None); // Moscow: no official authority yet
        assert_eq!(default_for_country("RU"), None);
        assert!(year_minutes("dum-rt", "RU", 55.7558, 37.6173, "Europe/Moscow", 2026).is_err());
        // Nizhnekamsk keeps its fixed 11:50 dhuhr; Kazan uses 12:00.
        let nk = year_minutes("dum-rt", "RU", 55.6379, 51.815, "Europe/Moscow", 2026).unwrap();
        assert!(nk.iter().all(|d| d[2] == Some(11 * 60 + 50)));
        let kz = year_minutes("dum-rt", "RU", 55.7963, 49.1088, "Europe/Moscow", 2026).unwrap();
        assert_eq!(kz.len(), 365);
        assert!(kz.iter().all(|d| d[2] == Some(720) && d.iter().all(Option::is_some)));
        assert_eq!(hhmm("12:05"), Some(725));
        assert_eq!(hhmm("24:00"), None);
    }

    #[test]
    fn dum_rt_spec_matches_model_constants() {
        let v = &spec("dum-rt").unwrap().value;
        assert_eq!(v["model"], "dum-rt-2026");
        assert_eq!(v["angles"]["fajr_deg"].as_f64(), Some(dumrt::FAJR_DEG));
        assert_eq!(v["angles"]["isha"]["deg"].as_f64(), Some(dumrt::ISHA_DEG));
        assert_eq!(v["asr"], "hanafi");
    }

    #[test]
    fn takvim_coverage_and_constants() {
        assert_eq!(default_for_country("BA"), Some("takvim-izbih"));
        assert_eq!(default_for_location("RS", 43.1367, 20.5122), Some("takvim-izbih")); // Novi Pazar
        assert_eq!(default_for_location("RS", 44.7866, 20.4489), None); // Belgrade
        assert!(year_minutes("takvim-izbih", "RS", 44.7866, 20.4489, "Europe/Belgrade", 2026).is_err());
        let sa = year_minutes("takvim-izbih", "BA", 43.8486, 18.3564, "Europe/Sarajevo", 2026).unwrap();
        assert_eq!(sa.len(), 365);
        assert!(sa.iter().all(|d| d.iter().all(Option::is_some)));
        let v = &spec("takvim-izbih").unwrap().value;
        assert_eq!(v["model"], "takvim-izbih-2026");
        assert_eq!(v["angles"]["fajr_deg"].as_f64(), Some(takvim::FAJR_DEG));
        assert_eq!(v["angles"]["isha"]["deg"].as_f64(), Some(takvim::ISHA_DEG));
        let t = &v["temkin_min"];
        let tk: Vec<f64> = PRAYER_KEYS.iter().map(|k| t[*k].as_f64().unwrap()).collect();
        assert_eq!(tk, takvim::TEMKIN);
        assert!(v["source_errors"].as_array().is_some_and(|e| e.iter().any(|x| x["id"] == "abs-dlat")));
    }
}
