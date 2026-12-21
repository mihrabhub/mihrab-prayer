## 2.0.0

Same times as 1.2.2 for the same rules (checked against 1,006,501 frozen Rust records, 3,381 Python records and
the published comparisons). The API changes; see [docs/MIGRATION-2.0.md](https://github.com/mihrabhub/mihrab-prayer/blob/main/docs/MIGRATION-2.0.md).

- **One engine, rules per place.** `CalculationConfig` is now `Rules`. One `PrayerEngine` keeps default rules
  that can change at any time (`set_rules`, safe while other threads compute); `prepare_with` and `batch_*_with`
  take other rules for one place or each place of a batch. `is_current` tells whether a prepared place still has
  the engine's rules. The same in Python, Kotlin and Swift; the JSON bindings (C FFI, WASM, Dart) take a
  `"rules"` object, and each batch location may carry its own.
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

## 1.0.9

- Initial `pub.dev` release of `mihrab_prayer` (Dart/Flutter FFI wrapper over the `mihrab-prayer` Rust core).
- Supports calibrated prayer times for 23 countries, full global astronomical solver, Qibla bearing, solar position, batch calculations, `engineVersion()`, and `rulesVersion()`.
