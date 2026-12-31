# Changelog

## 3.0.1

- **Morocco (`MA`) Asr physical refraction:** Uses solar noon declination (`asr_zawal`) with barometric-pressure-scaled atmospheric refraction (`exp(-h / 8434.0)`) on the SRTM terrain elevation, removing the flat `+0.25` minute Asr offset. On the 46-city / 4,186-day frozen holdout dataset, Asr exact minute match rises from `88.17%` to `95.15%` (`MAE` `0.118 -> 0.048 min`, bias `-0.0012 min`, seasonal drift reduced by `94%`). All other prayers and countries are unchanged.
- **Prayer times subtract and compare.** `day.isha - day.maghrib`, `<` and `==` work on the moments themselves: Python gives a
  `timedelta`, Dart and Kotlin a `Duration`, Swift seconds, and Rust an `Option<Duration>` (`&a - &b`). In Python and Dart
  `==` used to compare the objects.
- **JavaScript** has no operators for objects, so it gets `differenceMs(a, b)`, `compareTimes(a, b)` (also for `sort`) and
  `isSameTime(a, b)`.

## 3.0.0

Without settings, no time changes from 2.0.1. The API changes; see [docs/MIGRATION-3.0.md](https://github.com/mihrabhub/mihrab-prayer/blob/main/docs/MIGRATION-3.0.md).

- **What you set is applied everywhere.** Every setting now works on the official rules too, where 2.x ignored most of
  them. What you leave out comes from the method.
- **One flat `Rules`, the same in every language.** `use` lists the methods to try in order (calibrated countries,
  authorities, presets), and `countries` holds what differs in some countries. The modes, presets, `precaution` and
  nested objects are gone.
- **An isha interval holds all year,** Ramadan included, unless you set `ramadan_isha_interval`.
- **See the rule in effect:** `applied` at a place, `resolve` for a place or a country, with the regions that differ.
- **Compare with a published table:** `compare` reads a CSV table and reports how many times agree, by prayer.
- **The night and imsak are functions:** `night`, `night_at` (the night in progress) and `imsak(minutes)`.
- **Asr by any shadow length,** and `maliki` and `hanbali` as names.
- **Kotlin, Swift, Dart and JavaScript follow the same shape:** engine, prepared place, rules per place, and optional
  arguments that can be left out. Dart is typed; JavaScript has classes and throws `Error` objects.

## 2.0.1

Not published on its own: these changes reach the registries with 3.0.0.

- **The adhan compatibility layers are removed** (`mihrab_prayer.adhan`, `MihrabAdhan.kt`, `MihrabAdhan.swift`).
  They used Mihrab's own calculation behind adhan's names, so their times were often not adhan's. Use `Rules` and
  `PrayerEngine`; the Python README shows the matching names.
- **High latitudes: sunset after midnight.** Where the sun sets after local midnight (Reykjavik and Nuuk around the
  June solstice) maghrib, isha and the sunnah times were missing. They are now given, with their instants on the next
  calendar day; so is a sunrise that falls before local midnight. No time that 2.0.0 gave is moved, except asr, fajr
  and isha on those same days, which now use the real sunset and night.
- **`rules_version()` is the date of the current rules.** 2.0.0 changed Morocco and Malaysia but kept the older date.
- **macOS and Swift files are back.** No macOS runner was available for the 2.0.0 release, so it has no macOS wheel,
  dylib or Swift package. They are now cross-compiled on Linux, and nothing is
  published until every package is built. The XCFramework's module map has the name Xcode looks for.
- **Swift is tested.** The Swift bindings are now compiled and run against the library before every release.
- **Hanafi asr in the calibrated countries.** `asr_madhhab: hanafi` was silently ignored there. It now gives the later
  asr with everything else the country's rule uses; the other five times do not move. With the default madhhab nothing
  changes. Kazakhstan and Kyrgyzstan, whose official asr is Hanafi, are as before.
- **Types and documentation in every language.** Python ships type hints and JavaScript full TypeScript types (it had
  `any`), so editors show every setting, its accepted values and what it does. Every public item of the Rust, Kotlin,
  Swift, Dart and C interfaces is documented, including which settings a calibrated country does not apply. In
  JavaScript `rules` may now be left out; in Python an unknown name raises an error that lists the accepted ones.
- **One solar almanac for every engine.** The Diyanet, DUM RT and IZBiH models had their own (Meeus ch. 25); they now
  use the USNO almanac of the calibrated and astronomical engines. About 1.8% of these authorities' times move by one
  minute (one time in 652,000 by more: Kiruna, 11 December, asr +7). Agreement with the published tables is the same
  to within 0.3 points: Diyanet 99.7% of times within a minute, DUM RT 99.9%, IZBiH 95.2% (north of Sarajevo).
  Calibrated and astronomical times are unchanged.

## 2.0.0

Same times as 1.2.2 for the same rules everywhere except Morocco and Malaysia (checked against 1,006,501 frozen Rust records
and 3,381 Python records: every change is a Moroccan or Malaysian location). The API changes; see [docs/MIGRATION-2.0.md](docs/MIGRATION-2.0.md).

- **One engine, rules per place.** `CalculationConfig` is now `Rules`. One `PrayerEngine` keeps default rules
  that can change at any time (`set_rules`, safe while other threads compute); `prepare_with` and `batch_*_with`
  take other rules for one place or each place of a batch. `is_current` tells whether a prepared place still has
  the engine's rules. The same in Python, Kotlin and Swift; the JSON bindings (C FFI, WASM, Dart) take a
  `"rules"` object, and each batch location may carry its own.
- **Morocco: the rule is refitted on the Ministry's own reference points.** The first study used GeoNames
  coordinates and elevations; the Ministry computes from its own city table (published by the Mohammed VI Foundation
  of African Ulama), and the old rule needed 13 city exceptions to make up the difference. The new rule has none:
  Fajr 19.05°, Isha 17°, geometric horizon dip at sunrise, a dip growing as h^0.43 at maghrib, nearest-minute
  rounding. Against 124 cities × 92 days (Oct–Dec 2026), all six times are within a minute on every day (98.3%
  before), and 96.8% are exact (82.2% before), at every altitude up to 2,800 m. Moroccan times move by up to a
  minute, more for places that used an exception. In Morocco the engine no longer uses the elevation you pass: it
  takes the altitude the way the Ministry does, from a 105 KB grid of the highest terrain within 2 km, rounded up to
  50 m (`data/ma-srtm-elevation.bin`, from SRTM). With that grid and no elevation from the caller, all six times are
  within a minute on 95% of days (98.8% of times, never more than 3 minutes off).
- **Malaysia: times are computed per JAKIM zone.** JAKIM computes each of its zones from one reference point
  (the westernmost principle), not from the city. The engine now finds the zone a location falls in, from a 32 KB
  grid derived from the district boundaries (`data/my-jakim-zones.bin`; only zone indices and two longitudes per
  zone ship, never the polygons), and computes from the zone's reference point (latitude, longitude, and a longitude for sunrise), fitted on
  even days of JAKIM's own tables.
  Kelantan's isha is 17°. The 3 Malaysian exceptions are removed. On the odd days, unseen by the fit (26 zones), all six
  times are within a minute on 100% of days (75.5% before), 90% exact (51% before).
- **Official authority models, off by default:** Diyanet (Türkiye, and its rule extended to cities worldwide),
  DUM RT (Tatarstan) and IZBiH (Bosnia and Herzegovina, Sandžak). `authorities: "auto"` or an authority id turns
  them on; each day reports who computed it (`source`, new variant `Authority { id }`).
- `Rules::from_json`: an optional `"preset"` as the base, partial nested objects, names in any case.
- `MethodPreset::ALL` and `MethodPreset::parse`; Kotlin and Swift gain the 7 presets they lacked (JAKIM, KEMENAG,
  TUNISIA, ALGERIA, MOROCCO, PORTUGAL, JORDAN) and `mobileRules(preset)` to start from a preset's own settings.
- Python: `Rules` arguments you leave out keep the preset's values (1.x replaced them with fixed defaults).
- WASM: `batchDay` returns plain objects instead of `Map`s.
- `Rules` and the public enums are `#[non_exhaustive]`.
- Docs: every code example in the READMEs and on mihrabhub.com/prayer/library runs in the tests.

## 1.2.2

- Dart package: `lib/mihrab_prayer.dart` formatted with `dart format`.
- No change to the code or the calculations.

## 1.2.1

- `NOTICE` refers to `LICENSE` instead of repeating the MPL notice, so license scanners read it as a notice, not a
  second license.
- The npm package no longer ships `LICENSE_AR.md` (still in the repository and the other packages).
- No change to the code or the calculations.

## 1.2.0

- License: the engine is now under the **Mozilla Public License 2.0** (OSI-approved), replacing the Mihrab
  Calibration Engine License 1.0. Versions up to 1.1.0 keep their original license.
- New `TRADEMARKS.md`: how the names “MihrabHub” and “Mihrab Prayer” and the logo may be used.
- The attribution line `Powered by Mihrab Prayer - mihrabhub.com` is now a request, not a condition.
- Every source file carries the copyright and MPL header; every package ships `LICENSE`, `LICENSE_AR.md`,
  `NOTICE` and `TRADEMARKS.md`.
- No change to the calculations or the calibration rules.

## 1.1.0

- One license source: the repository root `LICENSE` and `LICENSE_AR.md`. Every package (crates.io, PyPI, npm,
  pub.dev, Kotlin, Swift and the C libraries) now ships both files, identical to the root ones; the stale copies
  in the Python and npm packages are gone.
- The release stops if any license copy is committed, a manifest points elsewhere, the versions differ, or a
  built package lacks the license or carries a different one (`scripts/license.py`).
- Python package builds again (1.0.9 did not reach PyPI because of a name clash in the bindings).

## 1.0.1

- High-latitude rules `AngleBased`, `OneSeventhOfTheNight` and `MiddleOfTheNight` now cap the time as in
  PrayTimes: fajr is never farther from sunrise (isha from maghrib) than the rule's share of the night. Before,
  the rule was used only once the sun stopped reaching the angle, so the times jumped on that day.
- Night length for these rules is measured from the actual sunset to the actual sunrise (previous sunset for
  fajr, next sunrise for isha) instead of reusing the same day's sunrise.
- New tests: Stockholm from March to October, and no change at normal latitudes.

## 1.0.0

- First release.
