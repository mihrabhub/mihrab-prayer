// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

#ifndef MIHRAB_PRAYER_H
#define MIHRAB_PRAYER_H

#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/*
 * All JSON-returning functions allocate a UTF-8 string of the form:
 *   {"ok": true, "data": ...}   or   {"ok": false, "error": "..."}
 * Free every returned pointer with mihrab_prayer_free_string().
 *
 * "location": "latitude", "longitude" (degrees, north and east positive), "time_zone" (IANA name), and optionally
 *   "country_code" (two letters; the official rules need it), "city_name", "ascii_name", "city_id", "elevation_m".
 * "rules" (optional, every key optional). What you set is applied everywhere, official rules included; what you leave
 *   out comes from the method:
 *   "use": a method's name or a list of names; the first one that covers the place computes it.
 *     Default: ["calibrated", "mwl"].
 *       "calibrated": the official rule of the calibrated countries;
 *       "local_authority": the official body of the place, where there is one;
 *       "diyanet", "dum-rt", "takvim-izbih": one authority;
 *       "mwl", "isna", "egypt", "umm_al_qura", "karachi", "dubai", "qatar", "kuwait", "singapore",
 *       "turkey_diyanet", "moonsighting", "gulf", "france", "russia", "jakim", "kemenag", "tunisia", "algeria",
 *       "morocco", "portugal", "jordan": these cover every place, so nothing can follow them.
 *   "fajr_angle", "isha_angle": degrees below the horizon, 8 to 24
 *   "isha_interval": isha this many minutes after maghrib, all year, instead of an angle
 *   "ramadan_isha_interval": the same in Ramadan only
 *   "maghrib_angle": degrees below the horizon, instead of sunset
 *   "asr": "shafii", "maliki", "hanbali", "hanafi" or a shadow length (0.5 to 3)
 *   "high_latitude": "angle_based", "one_seventh", "middle_of_the_night", "nearest_latitude", "none"
 *   "rounding": "nearest", "ceil", "floor", "none"; for all prayers, or {"fajr": "ceil", ...}
 *   "offsets": your minutes, always added; one number for all prayers, or {"fajr": 2, "isha": -1, ...}
 *   "method_offsets": false leaves out the method's own minutes
 *   "elevation", "elevation_on_twilight": true or false;  "elevation_coeff", "sunrise_dip", "sunset_dip": degrees
 *   "shafaq": "general", "ahmer", "abyad" ("moonsighting" only)
 *   "midnight_rule": "maghrib_to_fajr", "maghrib_to_sunrise"
 *   "countries": a list of {"code": "FR" or ["US", "CA"], "use": ..., any setting above}: what differs there
 * A day: "date", "time_zone", "source" ("calibrated", "astronomical" or "authority"), "authority" (its id, for that
 *   source), "is_ramadan", and "fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha". A time: "time24" ("HH:MM", or
 *   "--:--" when there is none), "time_hms", "minutes" and "timestamp_ms" (null when there is none).
 */

/* Frees a string returned by any function below. */
void mihrab_prayer_free_string(char *ptr);

/* One day: {"location": {...}, "date": "YYYY-MM-DD", "rules": {...}} */
char *mihrab_prayer_day(const char *input_json);

/* Every day of a month: {"location", "year", "month", "rules"} */
char *mihrab_prayer_month(const char *input_json);

/* Every day of a year: {"location", "year", "rules"} */
char *mihrab_prayer_year(const char *input_json);

/* Every day from start to end, both included: {"location", "start", "end", "rules"} */
char *mihrab_prayer_range(const char *input_json);

/*
 * The same for many places, on all CPU cores: "locations" (a list) in place of "location". A location may carry its own
 * "rules". Each result has "location", "ok", and "error" or "day" (batch_day) or "days" (the others).
 */
char *mihrab_prayer_batch_day(const char *input_json);
char *mihrab_prayer_batch_month(const char *input_json);
char *mihrab_prayer_batch_year(const char *input_json);
char *mihrab_prayer_batch_range(const char *input_json);

/*
 * A night: {"location", "date", "rules"} gives the one that begins at that day's maghrib; {"location", "timestamp_ms",
 * "rules"} the one in progress at that moment, or the coming one during the day.
 * -> {"date", "time_zone", "start", "middle", "last_third", "end", "duration_minutes"}
 */
char *mihrab_prayer_night(const char *input_json);

/* An imsak time: {"day": a computed day, "minutes": 0 to 20 before fajr; the sign does not matter} -> a time */
char *mihrab_prayer_imsak(const char *input_json);

/*
 * Compares the computed times with a published table: {"location", "table", "rules"}. "table" is CSV text whose first
 * line names the columns: date,fajr,sunrise,dhuhr,asr,maghrib,isha (YYYY-MM-DD and 24-hour HH:MM).
 * -> {"days", "times", "exact", "within_1" (percent), "max_diff", "not_computed", "prayers", "worst"}
 */
char *mihrab_prayer_compare(const char *input_json);

/*
 * The rule in effect at a place, {"location", "rules"}, or in a country, {"country_code", "rules"}: the method and all
 * its parameters with your settings applied. "exceptions" lists the regions whose rule differs.
 */
char *mihrab_prayer_resolve(const char *input_json);

/* Checks rules and writes them in their standard form: {"rules", "changes"}; "changes" are laid over "rules" first. */
char *mihrab_prayer_rules(const char *input_json);

/* {"latitude", "longitude"} -> {"bearing_deg" (clockwise from true north), "distance_km"} */
char *mihrab_prayer_qibla(const char *input_json);

/* {"timestamp_ms", "latitude", "longitude"} -> {"altitude_deg", "declination_deg", "hour_angle_deg"} */
char *mihrab_prayer_solar_position(const char *input_json);

/* Every method that "use" accepts: [{"name", "kind", "fajr_angle", "isha_angle", "isha_interval", ...}] */
char *mihrab_prayer_methods(void);

/* ISO codes of the countries with a calibrated official rule. */
char *mihrab_prayer_calibrated_countries(void);

/* 1 if the country has a calibrated official rule, 0 otherwise. */
int32_t mihrab_prayer_is_calibrated_country(const char *country_code);

/* Version of the engine. */
char *mihrab_prayer_engine_version(void);

/* Date of the calibrated country rules, ISO 8601. */
char *mihrab_prayer_rules_version(void);


#ifdef __cplusplus
}
#endif

#endif /* MIHRAB_PRAYER_H */
