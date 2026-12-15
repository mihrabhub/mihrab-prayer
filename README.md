<div align="center">

# mihrab-prayer

**The prayer-time engine of the Mihrab app, as a library: calibrated to the official calendar in 23 countries,
accurate anywhere on Earth.**

[![crates.io](https://img.shields.io/crates/v/mihrab-prayer?color=0F6E56)](https://crates.io/crates/mihrab-prayer)
[![PyPI](https://img.shields.io/pypi/v/mihrab-prayer?color=0F6E56)](https://pypi.org/project/mihrab-prayer/)
[![verified](https://img.shields.io/badge/verified-474%2F474%20golden%20cases-0F6E56)](https://github.com/mihrabhub/prayer-calibration)
[![license](https://img.shields.io/badge/license-Mihrab%20Engine%20License-B8862F)](LICENSE)

[mihrabhub.com](https://mihrabhub.com) ·
[Library docs](https://mihrabhub.com/prayer/library) ·
[How we prove the figures](https://mihrabhub.com/prayer/verify-engine) ·
[Check it yourself: prayer-calibration](https://github.com/mihrabhub/prayer-calibration)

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

rabat = Location(34.0209, -6.8416, "Africa/Casablanca", country_code="MA", city_name="Rabat", elevation_m=50.0)
engine = PrayerEngine()
day = engine.prepare(rabat).day(2026, 12, 13)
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

This repository is the place to use the engine. Free and paid products are welcome under the
[Mihrab Calibration Engine License](LICENSE) ([Arabic](LICENSE_AR.md)): show
`Prayer times calculated by the Mihrab engine · mihrabhub.com` with the times, keep the engine up to date, and keep
your product free of content that Islam forbids. The engine is source-available, not open source.

## Releases (maintainers)
Tagging a release (`git tag v1.0.0 && git push --tags`) triggers `.github/workflows/release.yml` to test and publish automatically to:
- **crates.io** (requires `CARGO_REGISTRY_TOKEN` secret)
- **npm** (`mihrab-prayer`, requires `NPM_TOKEN` secret)
- **PyPI** (`mihrab-prayer`, requires `PYPI_API_TOKEN` secret)
- **GitHub Releases** (precompiled C/Dart FFI binaries `.dll`, `.so`, `.dylib` + `mihrab_prayer.h`)

## License
Licensed under the **Mihrab Calibration Engine License 1.0** — see [LICENSE](LICENSE) and [LICENSE_AR.md](LICENSE_AR.md).
