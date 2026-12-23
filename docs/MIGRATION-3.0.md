# Upgrading to mihrab-prayer 3.0

3.0 gives `Rules` one flat list of settings with the same names in every language, and applies each one everywhere.
Rust, Python, JavaScript, Kotlin, Swift, Dart and C now have the same shape.

## What changes in the times

Without settings, the times are those of 2.0.0 with the corrections listed under 2.0.1 in the
[changelog](../CHANGELOG.md), which was not published on its own. With settings, four more things change:

- **Official rules follow your settings.** In the calibrated countries 2.x ignored the angles, the isha interval, the
  high-latitude rule, the rounding and the twilight model. 3.0 applies them. If you set them for other countries only,
  put them under `countries`, or leave them out.
- **Your minutes are always added.** `precaution`, which replaced a method's own minutes, is gone. Use `offsets`, and
  `method_offsets: false` to leave the method's own out.
- **An isha interval holds all year.** With `umm_al_qura` and `isha_interval: 80`, isha is 80 minutes after maghrib in
  Ramadan too; 2.x kept the method's own 120 there. Set `ramadan_isha_interval` for another one.
- **A preset no longer touches the official rules.** In mode `auto`, 2.x added the preset's own minutes (such as Dubai's
  +3 at maghrib) to the calibrated countries' times.

## Settings

| 2.x | 3.0 |
|---|---|
| no settings, or `mode: "auto"` with preset P | nothing, or `use: ["calibrated", P]` |
| `mode: "calibrated_only"` | `use: "calibrated"` |
| `mode: "astronomical_only"`, `preset: P` | `use: P` |
| `authorities: "auto"` | `use: ["calibrated", "local_authority", P]` |
| `authorities: "diyanet"` | `use: "diyanet"`, or `use: ["diyanet", P]` where it does not cover every place |
| `asr_madhhab: "hanafi"` | `asr: "hanafi"` (also `maliki`, `hanbali`, or a shadow length) |
| `isha_interval_min`, `ramadan_isha_interval_min` | `isha_interval`, `ramadan_isha_interval` |
| `precaution` | `offsets`, with `method_offsets: false` to replace the method's own |
| `horizon`, `elevation_enabled` | `sunrise_dip`, `sunset_dip`, `elevation`, `elevation_on_twilight`, `elevation_coeff` |
| `twilight: "moonsighting"` | `use: "moonsighting"` |
| `imsak_minutes` | `day.imsak(minutes)` |
| `include_sunnah`, `sunnah_times` | `calc.night(...)`, `calc.night_at(...)` |
| a rule per country: one engine or `prepare_with` each | `countries: [{ code: "FR", use: "france" }]` |

An unknown name, an empty `use`, or a method after one that already covers every place is an error.
So is a country code that is not two letters, such as `""`: leave it out when you do not know it.

The `adhan` compatibility layers of 2.0.0 (`mihrab_prayer.adhan`, `MihrabAdhan.kt`, `MihrabAdhan.swift`) are gone.

## Results

- `source` is text: `"calibrated"`, `"astronomical"` or `"authority"`. The authority's id is in `authority`. In JSON,
  2.x gave `{ "Authority": { "id": … } }`.
- The `imsak` and `sunnah` fields are gone from the day.
- New: `applied` and `resolve` (the rule in effect at a place or in a country), `compare` (against a published table),
  `methods`, `by_month`.

## By language

**Rust.** `Rules::using([...])`, `.with(Settings::new()…)`, `.country(CountryRules::new("FR")…)`. `prepare_with(&place, &rules)`
is `prepare((&place, &rules))`; the batches take places, or pairs of a place and its rules. `CalculationMode`,
`AsrMadhhab`, `HorizonConfig`, `PrayerOffsets`, `TwilightModel` and `AuthorityPolicy` are gone.

**Python.** `Rules(use=..., asr=..., offsets={...})` and `rules.change(...)` replace the presets and the `with_*` methods.
`prepare(location, rules)`; the batches take `Location` or `(Location, Rules)`. The JSON functions (`calculate_day` and
the others) are gone; `qibla` and `solar_position` return objects, and `day.fajr.datetime` gives a `datetime`.

**JavaScript.** `calculateDay(location, date, rules)` is `new PrayerEngine(rules).day(location, date)`, and the same for
the month, the year and the range. `batchDay` takes locations or `[location, rules]` and returns the days themselves.
`changeRules(rules, changes)` changes some settings. Errors are `Error` objects; they were strings.

**Kotlin and Swift.** `MobileRules(...)` has the settings above, all optional; what 2.x called a preset is a `MobileMethod`
in `methods`. Optional arguments can be left out. `prepareWith` is `prepare(location, rules)`, and every batch takes
`MobilePlace(location, rules)`. `MobilePrayerEngine.calibrated()` is `MobileRules(methods = listOf(MobileMethod.CALIBRATED))`.

**Dart.** Typed classes replace maps: `mihrab.engine(rules).day(location, date)`, `day.fajr.time24`.

**C.** The same functions with the new `"rules"` object, and new ones for the night, imsak, `resolve`, `compare`,
`methods` and the other batches. See `include/mihrab_prayer.h`.
