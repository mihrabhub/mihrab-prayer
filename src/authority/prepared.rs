//! An authority model bound to one place, for [`crate::PrayerEngine`]: days are cut from the model's
//! whole-year tables (several models look at other days of the year), cached per year.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{Datelike, Duration, NaiveDate};

use super::AuthorityDay;
use crate::error::PrayerError;
use crate::ramadan;
use crate::tz::{Local, Zone};
use crate::types::{CalculationSource, PrayerDay, PrayerInstant};

#[derive(Debug, Clone)]
pub(crate) struct PreparedAuthority {
    id: &'static str,
    country_code: String,
    lat: f64,
    lng: f64,
    time_zone: String,
    zone: Zone,
    years: Arc<Mutex<HashMap<i32, Arc<Vec<AuthorityDay>>>>>,
}

impl PreparedAuthority {
    pub(crate) fn new(id: &'static str, country_code: &str, lat: f64, lng: f64, time_zone: &str) -> Result<Self, PrayerError> {
        let zone = Zone::parse(time_zone).ok_or_else(|| PrayerError::InvalidTimeZone(time_zone.to_string()))?;
        let p = Self {
            id,
            country_code: country_code.to_string(),
            lat,
            lng,
            time_zone: time_zone.to_string(),
            zone,
            years: Arc::default(),
        };
        // Fails early (coverage, coordinates) rather than on the first day.
        p.year(2026)?;
        Ok(p)
    }


    pub(crate) fn zone(&self) -> &Zone {
        &self.zone
    }

    fn year(&self, year: i32) -> Result<Arc<Vec<AuthorityDay>>, PrayerError> {
        if let Some(y) = self.years.lock().unwrap().get(&year) {
            return Ok(y.clone());
        }
        let days = Arc::new(super::year_minutes(self.id, &self.country_code, self.lat, self.lng, &self.time_zone, year)?);
        self.years.lock().unwrap().insert(year, days.clone());
        Ok(days)
    }

    fn instant(&self, date: NaiveDate, minutes: Option<i32>) -> PrayerInstant {
        let Some(m) = minutes else { return PrayerInstant::none() };
        let naive = date.and_hms_opt(0, 0, 0).unwrap() + Duration::minutes(m as i64);
        let ts = match self.zone.from_local(naive) {
            Local::Single(ts) | Local::Ambiguous(ts) => ts,
            // A published time inside a clock gap: read it with the offset in force just before.
            Local::None => {
                let before = naive - Duration::hours(3);
                let utc_guess = before.and_utc().timestamp_millis();
                let off = self.zone.offset_secs_at(utc_guess);
                naive.and_utc().timestamp_millis() - off * 1000
            }
        };
        PrayerInstant::at(m as f64, ts)
    }

    pub(crate) fn day(&self, date: NaiveDate) -> Result<PrayerDay, PrayerError> {
        let year = self.year(date.year())?;
        let d = year[date.ordinal0() as usize];
        Ok(PrayerDay {
            date: date.format("%Y-%m-%d").to_string(),
            time_zone: self.time_zone.clone(),
            source: CalculationSource::Authority { id: self.id.to_string() },
            is_ramadan: ramadan::is_ramadan_date(date).unwrap_or(false),
            imsak: None,
            fajr: self.instant(date, d[0]),
            sunrise: self.instant(date, d[1]),
            dhuhr: self.instant(date, d[2]),
            asr: self.instant(date, d[3]),
            maghrib: self.instant(date, d[4]),
            isha: self.instant(date, d[5]),
            sunnah: None,
        })
    }
}
