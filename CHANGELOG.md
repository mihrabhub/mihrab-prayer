# Changelog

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
