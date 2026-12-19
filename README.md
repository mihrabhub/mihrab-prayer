<div align="center">

# mihrab-prayer

**A pure astronomical prayer-time engine. For 23 countries we reverse-engineered each authority's calculation rule
from its published timetables (angles, rounding, precautionary minutes), with no stored tables or hand-tuned offsets.
The same engine also runs as a plain astronomical calculator with no rules at all.**

[![crates.io](https://img.shields.io/crates/v/mihrab-prayer?color=0F6E56)](https://crates.io/crates/mihrab-prayer)
[![PyPI](https://img.shields.io/pypi/v/mihrab-prayer?color=0F6E56)](https://pypi.org/project/mihrab-prayer/)
[![npmjs.com](https://img.shields.io/npm/v/mihrab-prayer?color=0F6E56)](https://www.npmjs.com/package/mihrab-prayer)
[![pub.dev](https://img.shields.io/pub/v/mihrab_prayer?color=0F6E56)](https://pub.dev/packages/mihrab_prayer)
[![license](https://img.shields.io/badge/license-MPL--2.0-0F6E56)](LICENSE)

[mihrabhub.com](https://mihrabhub.com) ·
[Library docs](https://mihrabhub.com/prayer/library) ·
[How we prove the figures](https://mihrabhub.com/prayer/verify-engine) ·
[Check it yourself: prayer-calibration](https://github.com/mihrabhub/prayer-calibration) ·
[WordPress plugin](https://github.com/mihrabhub/mihrab-prayer-wp)

</div>

## Installation

One name everywhere:

| Language | Install |
|---|---|
| Rust | `cargo add mihrab-prayer` |
| Python | `pip install mihrab-prayer` (includes `mihrab_prayer.adhan` 1-line `adhanpy` drop-in) |
| JavaScript / TypeScript (WASM) | `npm i mihrab-prayer` |
| Kotlin (Android) | UniFFI + `MihrabAdhan.kt` (`adhan` drop-in) in [GitHub Releases](https://github.com/mihrabhub/mihrab-prayer/releases) · [docs](bindings/mobile/README.md) |
| Swift (iOS / macOS) | XCFramework + `MihrabAdhan.swift` (`adhan` drop-in) in [GitHub Releases](https://github.com/mihrabhub/mihrab-prayer/releases) · [docs](bindings/mobile/README.md) |
| C / Dart / Flutter (FFI) | `mihrab_prayer` binaries and header in [GitHub Releases](https://github.com/mihrabhub/mihrab-prayer/releases) |

```rust
use mihrab_prayer::{Location, PrayerEngine};

let casablanca = Location::new(33.5731, -7.5898, "Africa/Casablanca").with_country("MA");
let calc = PrayerEngine::calibrated().prepare(&casablanca)?;
let day = calc.day_str("2026-12-13")?;
println!("fajr {}  maghrib {}", day.fajr.time24, day.maghrib.time24);
```

Python (native zero-JSON API + multi-core `batch_*`, or 1-line `adhanpy` drop-in via `mihrab_prayer.adhan` — see [Python docs](bindings/python/README.md)):

```python
from mihrab_prayer import Location, PrayerEngine

istanbul = Location(41.0082, 28.9784, "Europe/Istanbul", country_code="TR", city_name="Istanbul", elevation_m=39.0)
engine = PrayerEngine()
day = engine.prepare(istanbul).day(2026, 12, 13)
print(day.fajr.time24, day.maghrib.time24)

# Drop-in adhanpy compatibility:
from datetime import date
from zoneinfo import ZoneInfo
from mihrab_prayer.adhan import PrayerTimes, CalculationMethod
pt = PrayerTimes((51.5072, -0.1276), date(2026, 6, 15), calculation_method=CalculationMethod.MUSLIM_WORLD_LEAGUE, time_zone=ZoneInfo("Europe/London"))
```

## Features
- **Lightweight, Fast & 100% Offline:** zero runtime dependencies, no network calls, no API keys — native Rust performance with `PreparedLocation` caching and multi-core `rayon` batching (~870,000 prayer times/sec).
- **Calibrated Country Rules (23 countries):** the same rules and the same results as the Mihrab app, verified
  against official calendars. The verification tool and the study live in
  [mihrabhub/prayer-calibration](https://github.com/mihrabhub/prayer-calibration).
- **Pure Astronomical Solver:** works anywhere on Earth with global presets (`MWL`, `UmmAlQura`, `Egypt`, `ISNA`,
  `Karachi`, `Dubai`, `Qatar`, `Kuwait`, `Singapore`, `TurkeyDiyanet`, `MoonsightingCommittee`, and more) or full
  custom parameters. Where no official calendar exists, this is what you use.
- **Full Customization:** elevation toggle, asymmetric sunrise/sunset horizon dip, precaution minutes, offsets,
  high-latitude rules (middle of the night, one seventh, angle-based, nearest latitude), rounding, optional imsak,
  midnight and the last third of the night, multi-city batches.
- **Solar & Qibla Utilities:** `solar_position()` and `qibla()` (bearing + distance in km).

## Use it in your product

Free and paid, open or closed products are welcome under the [Mozilla Public License 2.0](LICENSE)
([Arabic summary](LICENSE_AR.md)). If you change the engine's own files and distribute them, share those files
under the same license; your own code stays yours. The names and logo are covered by [TRADEMARKS.md](TRADEMARKS.md).

Showing `Powered by Mihrab Prayer - mihrabhub.com` with the times is not required, but we ask for it (see
[NOTICE](NOTICE)).

## Releases (maintainers)
Tagging a release (`git tag v1.0.0 && git push --tags`) triggers `.github/workflows/release.yml` to test and publish automatically to:
- **crates.io** (requires `CARGO_REGISTRY_TOKEN` secret)
- **GitHub Releases** (precompiled C/Dart FFI binaries `.dll`, `.so`, `.dylib` + `mihrab_prayer.h`)

## License
Licensed under the **Mozilla Public License 2.0** — see [LICENSE](LICENSE), [NOTICE](NOTICE) and
[TRADEMARKS.md](TRADEMARKS.md). Versions up to 1.1.0 were released under the Mihrab Calibration Engine License 1.0.
