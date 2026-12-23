//! An authority model bound to one place, for [`crate::PrayerEngine`]: days are cut from the model's
//! whole-year tables (several models look at other days of the year), cached per year.
//!
//! A setting that changes how a time is found (an angle, the asr shadow, a rounding…) cannot be read off the
//! model's table: that time, and only that one, is computed by the astronomical solver with the authority's
//! published parameters and the setting. Your offsets and `method_offsets` work on the model's own times.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::{Datelike, Duration, NaiveDate};

use super::AuthorityDay;
use crate::astronomy::PreparedAstronomical;
use crate::error::PrayerError;
use crate::rules::{RoundingMode, Settings};
use crate::ramadan;
use crate::tz::{Local, Zone};
use crate::types::{CalculationSource, Location, PrayerDay, PrayerInstant};

#[derive(Debug, Clone)]
pub(crate) struct PreparedAuthority {
    id: &'static str,
    country_code: String,
    lat: f64,
    lng: f64,
    time_zone: String,
    zone: Zone,
    /// The solver for the times a setting changes, and which those are.
    solver: Option<Box<PreparedAstronomical>>,
    solved: [bool; 6],
    /// The user's isha interval, outside Ramadan and in it: counted from the maghrib above.
    interval: [Option<f64>; 2],
    /// The user's offsets of maghrib and isha, and isha's rounding.
    evening: (f64, f64, RoundingMode),
    /// Minutes added to the model's own times.
    extra: [f64; 6],
    years: Arc<Mutex<HashMap<i32, Arc<Vec<AuthorityDay>>>>>,
}

impl PreparedAuthority {
    pub(crate) fn new(id: &'static str, country_code: &str, loc: &Location, s: &Settings) -> Result<Self, PrayerError> {
        let zone = Zone::parse(&loc.time_zone).ok_or_else(|| PrayerError::InvalidTimeZone(loc.time_zone.clone()))?;
        let own = super::parameters(id, country_code)
            .ok_or_else(|| PrayerError::InvalidParameter(format!("authority {id:?} does not cover {country_code:?}")))?;
        let drop_own = s.method_offsets == Some(false);
        let twilight = s.high_latitude.is_some() || s.elevation_on_twilight == Some(true);
        let height = s.elevation == Some(true) || s.elevation_coeff.is_some();
        let mut solved = [
            s.fajr_angle.is_some() || twilight,
            s.sunrise_dip.is_some() || height,
            false,
            s.asr.is_some_and(|a| a.shadow() != own.shadow),
            s.maghrib_angle.is_some() || s.sunset_dip.is_some() || height,
            s.isha_angle.is_some() || twilight,
        ];
        let fixed = super::fixed_all_year(id);
        let mut extra = [0.0; 6];
        for i in 0..6 {
            let part_minute = own.method_offsets[i].fract() != 0.0;
            solved[i] |= s.rounding.values()[i].is_some_and(|r| r != own.rounding[i]) || (drop_own && part_minute);
            solved[i] &= !fixed.contains_key(super::PRAYER_KEYS[i]);
            let temkin = if drop_own { own.method_offsets[i] } else { 0.0 };
            extra[i] = s.offsets.values()[i].unwrap_or(0.0) - temkin;
        }
        let solver = if solved.contains(&true) {
            let mut c = own.apply(s);
            c.elevation |= s.elevation_coeff.is_some() && s.elevation != Some(false);
            Some(Box::new(PreparedAstronomical::new(loc, c)?))
        } else {
            None
        };
        let p = Self {
            id,
            country_code: country_code.to_string(),
            lat: loc.latitude,
            lng: loc.longitude,
            time_zone: loc.time_zone.clone(),
            zone,
            solver,
            solved,
            interval: [s.isha_interval, s.ramadan_isha_interval.or(s.isha_interval)],
            evening: (
                s.offsets.values()[4].unwrap_or(0.0),
                s.offsets.values()[5].unwrap_or(0.0),
                s.rounding.values()[5].unwrap_or(RoundingMode::Nearest),
            ),
            extra,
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

    fn instant(&self, date: NaiveDate, minutes: Option<i32>, extra: f64) -> PrayerInstant {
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
        if extra == 0.0 {
            return PrayerInstant::at(m as f64, ts);
        }
        let moved = (m as f64 + extra + 0.5).floor();
        PrayerInstant::at(moved, ts + ((moved - m as f64) * 60_000.0) as i64)
    }

    pub(crate) fn day(&self, date: NaiveDate) -> Result<PrayerDay, PrayerError> {
        let year = self.year(date.year())?;
        let d = year[date.ordinal0() as usize];
        let mut t = std::array::from_fn::<_, 6, _>(|i| self.instant(date, d[i], self.extra[i]));
        if let Some(solver) = &self.solver {
            let own = solver.day(date)?;
            for (i, v) in own.times().into_iter().enumerate() {
                if self.solved[i] {
                    t[i] = v.clone();
                }
            }
        }
        let is_ramadan = ramadan::is_ramadan_date(date).unwrap_or(false);
        if let Some(interval) = self.interval[is_ramadan as usize] {
            let (maghrib_off, isha_off, rounding) = self.evening;
            t[5] = match (t[4].minutes, t[4].timestamp_ms) {
                (Some(m), Some(ts)) => {
                    let at = crate::astronomy::apply_rounding(m - maghrib_off + interval + isha_off, rounding);
                    PrayerInstant::at(at, ts + ((at - m) * 60_000.0).round() as i64)
                }
                _ => PrayerInstant::none(),
            };
        }
        let [fajr, sunrise, dhuhr, asr, maghrib, isha] = t;
        Ok(PrayerDay {
            date: date.format("%Y-%m-%d").to_string(),
            time_zone: self.time_zone.clone(),
            source: CalculationSource::Authority { id: self.id.to_string() },
            is_ramadan,
            fajr,
            sunrise,
            dhuhr,
            asr,
            maghrib,
            isha,
        })
    }
}
