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
 */

void mihrab_prayer_free_string(char *ptr);

char *mihrab_prayer_day(const char *input_json);
char *mihrab_prayer_month(const char *input_json);
char *mihrab_prayer_year(const char *input_json);
char *mihrab_prayer_range(const char *input_json);
char *mihrab_prayer_batch_day(const char *input_json);
char *mihrab_prayer_qibla(const char *input_json);
char *mihrab_prayer_solar_position(const char *input_json);
char *mihrab_prayer_calibrated_countries(void);
int32_t mihrab_prayer_is_calibrated_country(const char *country_code);
char *mihrab_prayer_engine_version(void);
char *mihrab_prayer_rules_version(void);

#ifdef __cplusplus
}
#endif

#endif /* MIHRAB_PRAYER_H */
