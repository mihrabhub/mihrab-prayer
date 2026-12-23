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
| Python | `pip install mihrab-prayer` |
| JavaScript / TypeScript (WASM) | `npm i mihrab-prayer` |
| Kotlin (Android) | UniFFI in [GitHub Releases](https://github.com/mihrabhub/mihrab-prayer/releases) · [docs](bindings/mobile/README.md) |
| Swift (iOS / macOS) | XCFramework in [GitHub Releases](https://github.com/mihrabhub/mihrab-prayer/releases) · [docs](bindings/mobile/README.md) |
| C / Dart / Flutter (FFI) | `mihrab_prayer` binaries and header in [GitHub Releases](https://github.com/mihrabhub/mihrab-prayer/releases) |

```rust
use mihrab_prayer::{Asr, CountryRules, Location, Method, MethodPreset, PerPrayer, PrayerEngine, Rules, Settings};

let casablanca = Location::new(33.5731, -7.5898, "Africa/Casablanca").with_country("MA");
let paris = Location::new(48.8566, 2.3522, "Europe/Paris").with_country("FR");

// Calibrated countries by their official rule, the Muslim World League's method elsewhere
let engine = PrayerEngine::default();
let calc = engine.prepare(&casablanca)?;                 // prepare once, compute many days
let day = calc.day_str("2026-12-13")?;
println!("fajr {}  maghrib {}", day.fajr.time24, day.maghrib.time24);

// What you set is applied everywhere, official rules included; the rest comes from the method
let rules = Rules::using([Method::Calibrated, Method::LocalAuthority, MethodPreset::Mwl.into()])
    .with(Settings::new().asr(Asr::Hanafi).offsets(PerPrayer::default().fajr(2.0)))
    .country(CountryRules::new("FR").using([MethodPreset::France.into()]));
println!("{:?}", rules.resolve(&paris)?);                // the rule in effect there

let year = engine.prepare((&paris, &rules))?.year(2026)?;  // rules for one place
engine.set_rules(rules);                                 // or for all: safe while other threads compute
```

Python (more in the [Python docs](bindings/python/README.md); [JavaScript](bindings/wasm/README.md),
[Kotlin and Swift](bindings/mobile/README.md) and [Dart](bindings/dart/README.md) have the same shape):

```python
from mihrab_prayer import Location, PrayerEngine, Rules

istanbul = Location(41.0082, 28.9784, "Europe/Istanbul", country_code="TR", city_name="Istanbul")
engine = PrayerEngine(Rules(asr="hanafi"))
day = engine.day(istanbul, 2026, 12, 13)
print(day.fajr.time24, day.maghrib.time24)
```

## Rules

One value, `Rules`, says how times are computed. It has the same settings and the same names in every language:

| Setting | What it does |
|---|---|
| `use` | A method, or several in order: the first that covers the place computes it. Default: `calibrated`, then `mwl` |
| `countries` | The same settings for some countries only |
| `fajr_angle` `isha_angle` | Degrees of the sun below the horizon (8 to 24) |
| `isha_interval` | Isha this many minutes after maghrib, all year, instead of an angle |
| `ramadan_isha_interval` | The same in Ramadan only |
| `maghrib_angle` | Degrees at maghrib, instead of sunset |
| `asr` | `shafii`, `maliki`, `hanbali` (one shadow length), `hanafi` (two), or your own length (0.5 to 3) |
| `high_latitude` | Where the sun does not reach the angle: `angle_based`, `one_seventh`, `middle_of_the_night`, `nearest_latitude`, `none` |
| `rounding` | `nearest`, `ceil`, `floor`, `none` (keeps the seconds), for all prayers or some |
| `offsets` | Your minutes, for all prayers or some; always added |
| `method_offsets` | `false` leaves out the method's own minutes |
| `elevation` `elevation_on_twilight` `elevation_coeff` | Whether and how height counts |
| `sunrise_dip` `sunset_dip` | Degrees of the sun's centre below the horizon at sunrise and sunset |
| `shafaq` | Twilight in the `moonsighting` method: `general`, `ahmer`, `abyad` |
| `midnight_rule` | Where the night ends: `maghrib_to_fajr`, `maghrib_to_sunrise` |

**What you set is applied everywhere**, official rules included, and changes nothing else; what you leave out comes from
the method. Without any setting the calibrated countries use their official rule and other places the Muslim World
League's method. Only input without a meaning is refused: an unknown name, an empty list, an angle outside 8 to 24, an
angle and an interval together.

**Methods.** `calibrated` is the official rule of the 23 calibrated countries. `local_authority` is the official body of
the place where it has a model of its own: `diyanet` (Türkiye), `dum-rt` (Tatarstan), `takvim-izbih` (Bosnia and
Herzegovina, Sandžak). Each of the three can also be named; `diyanet` then covers cities worldwide. The others are
fixed angles and work everywhere: `mwl`, `isna`, `egypt`, `umm_al_qura`, `karachi`, `dubai`, `qatar`, `kuwait`,
`singapore`, `turkey_diyanet`, `moonsighting`, `gulf`, `france`, `russia`, `jakim`, `kemenag`, `tunisia`, `algeria`,
`morocco`, `portugal`, `jordan`. They must therefore come last in the list.

Rules are given to the engine, which can change them at any time while other threads compute, or to one place.
Rules given for a place replace the engine's entirely. A prepared place keeps the rules it was prepared with.

To see the rule in effect at a place or in a country, with the regions that differ from it, use `resolve`; to measure
the times against a published table, `compare`. Each day says who computed it in `source` (`calibrated`, `astronomical`
or `authority`).

Rules are stored as the same JSON in every language, and the C interface takes them in that form:

```json
{ "use": ["calibrated", "mwl"], "asr": "hanafi", "offsets": { "fajr": 2 }, "countries": [{ "code": "FR", "use": "france" }] }
```

Upgrading from 2.x: see [docs/MIGRATION-3.0.md](docs/MIGRATION-3.0.md).

## Features
- **Lightweight, Fast & 100% Offline:** zero runtime dependencies, no network calls, no API keys — native Rust performance with `PreparedLocation` caching and multi-core `rayon` batching (~870,000 prayer times/sec).
- **Calibrated Country Rules (23 countries):** rules fitted on and verified against official calendars. Malaysia
  is computed per JAKIM zone, and Morocco takes the altitude the way the Ministry does, from a terrain grid
  (SRTM data courtesy of NASA/USGS). The verification tool and the study live in
  [mihrabhub/prayer-calibration](https://github.com/mihrabhub/prayer-calibration).
- **Pure Astronomical Solver:** works anywhere on Earth with 21 known methods or your own angles. Where no official
  calendar exists, this is what you use.
- **Your settings, everywhere:** angles, intervals, asr, horizon and elevation, high latitudes, rounding and minutes, for
  every place or per country, on the official rules too.
- **Official authority models (opt-in):** Diyanet, DUM RT (Tatarstan) and IZBiH (Bosnia and Herzegovina), each
  reproducing the authority's published timetable from its own rule.
- **The night and imsak:** the middle and the last third of the night, and an imsak time of your choice.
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
