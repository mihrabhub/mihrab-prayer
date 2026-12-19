# mihrab-prayer

**Fast, lightweight, 100% offline Python prayer-time library — zero runtime dependencies, Rust-backed, calibrated to official calendars in 23 countries, and accurate anywhere on Earth.**

- **Zero dependencies & 100% offline:** self-contained native binary wheel; no external Python packages, no API keys, and no network calls.
- **Ultra-fast & multi-core:** backed by Rust with `rayon` parallel batching (~870,000 prayer times/sec across CPU cores; up to 17× faster than pure-Python alternatives).
- **Calibrated to official calendars:** per-country rules fitted to the published calendars of 23 countries (the study and a tool to compare with official schedules yourself: [prayer-calibration](https://github.com/mihrabhub/prayer-calibration)), plus a full astronomical solver for every location on Earth.
- **Drop-in `adhanpy` compatibility:** migrate existing `adhanpy` code in 1 line via `mihrab_prayer.adhan`.

- Website: <https://mihrabhub.com>
- Library documentation: <https://mihrabhub.com/prayer/library>
- Verification study: <https://mihrabhub.com/prayer/verify-engine>
- Public calibration proof: <https://github.com/mihrabhub/prayer-calibration>
- Source repository: <https://github.com/mihrabhub/mihrab-prayer>
- Also available on [crates.io (Rust)](https://crates.io/crates/mihrab-prayer) and [npm (JavaScript/WASM)](https://www.npmjs.com/package/mihrab-prayer)

## Install

```bash
pip install mihrab-prayer
```

Requires Python 3.9+. Prebuilt wheels are published for Windows, Linux, and macOS (no Rust toolchain required).

---

## Quick Start (Native Rust-Backed API)

Zero JSON overhead — returns typed Python objects directly from Rust:

```python
from mihrab_prayer import Location, PrayerEngine

istanbul = Location(
    41.0082,
    28.9784,
    "Europe/Istanbul",
    country_code="TR",
    city_name="Istanbul",
    elevation_m=39.0,
)

engine = PrayerEngine()  # Auto: uses official calibrated rules when available, astronomical solver otherwise
day = engine.day(istanbul, 2026, 12, 15)

print(day.fajr.time24, day.sunrise.time24, day.dhuhr.time24, day.asr.time24, day.maghrib.time24, day.isha.time24)
print(day.to_dict())
```

### Prepare Once for Repeated Calculations (`PreparedLocation`)

When computing months or multiple years for the same city, prepare the location once so its timezone, coordinates, and country calibration rules are resolved once in memory:

```python
calc = engine.prepare(istanbul)

december = calc.month(2026, 12)
year_2026 = calc.year(2026)
span = calc.range("2026-01-01", "2026-12-31")
```

### Multi-City Parallel Batches (`rayon`)

`batch_day`, `batch_month`, `batch_year`, and `batch_range` release the Python GIL and run across all CPU cores in Rust:

```python
cities = [
    Location(30.0444, 31.2357, "Africa/Cairo", country_code="EG", city_name="Cairo", elevation_m=23.0),
    Location(21.4225, 39.8262, "Asia/Riyadh", country_code="SA", city_name="Makkah", elevation_m=277.0),
    Location(51.5072, -0.1276, "Europe/London", country_code="GB", city_name="London", elevation_m=11.0),
]

# Full year for every city in parallel
schedules = engine.batch_year(cities, 2026)

# Or a multi-year range in parallel
ten_years = engine.batch_range(cities, "2020-01-01", "2029-12-31")
```

### Custom Configuration (`CalculationConfig`)

```python
from mihrab_prayer import CalculationConfig, PrayerEngine

# Force a global astronomical preset (mwl, isna, egypt, umm_al_qura, karachi, dubai, qatar, kuwait, singapore, turkey_diyanet, moonsighting, gulf, france, russia)
cfg = CalculationConfig(
    mode="astronomical",
    preset="karachi",
    asr_madhhab="hanafi",
    high_latitude="one_seventh",
    rounding="nearest",
    imsak_minutes=10.0,
)
engine = PrayerEngine(cfg)
```

---

## Migrating from `adhanpy` in 1 Line

`mihrab-prayer` includes a drop-in compatibility module (`mihrab_prayer.adhan`) with the same classes and timezone-aware `datetime` attributes as `adhanpy`:

```python
from datetime import date
from zoneinfo import ZoneInfo

# Replace:
# from adhanpy.PrayerTimes import PrayerTimes
# from adhanpy.calculation import CalculationMethod
from mihrab_prayer.adhan import PrayerTimes, CalculationMethod

pt = PrayerTimes(
    (51.5072, -0.1276),
    date(2026, 6, 15),
    calculation_method=CalculationMethod.MUSLIM_WORLD_LEAGUE,
    time_zone=ZoneInfo("Europe/London"),
)
print(pt.fajr, pt.sunrise, pt.dhuhr, pt.asr, pt.maghrib, pt.isha)
```

To upgrade **all** existing `adhanpy` calls in your codebase to Mihrab's official 23-country calibration without editing a single `PrayerTimes(...)` call, add one line at startup:

```python
from mihrab_prayer import adhan
adhan.use_calibrated(True)  # auto-detects calibrated countries from time_zone; falls back to your method elsewhere
```

Or pass `country_code` on a single call:

```python
pt = PrayerTimes(
    (3.1390, 101.6869),
    date(2026, 12, 15),
    time_zone=ZoneInfo("Asia/Kuala_Lumpur"),
    country_code="MY",
    city_name="Kuala Lumpur",
    elevation_m=50.0,
)
```

Supported compatibility classes: `PrayerTimes`, `CalculationMethod`, `CalculationParameters`, `Madhab`, `HighLatitudeRule`, `PrayerAdjustments`.

---

## Utilities & JSON API

```python
import json
import mihrab_prayer

# Qibla bearing (degrees) and distance to Kaaba (km)
print(json.loads(mihrab_prayer.qibla(34.0209, -6.8416)))

# List all 23 calibrated ISO-3166-1 alpha-2 country codes
print(mihrab_prayer.calibrated_countries())
print(mihrab_prayer.is_calibrated_country("MY"))  # True
```

The low-level JSON functions (`calculate_day`, `calculate_month`, `calculate_year`, `calculate_range`, `batch_day`, `batch_month`, `batch_year`, `batch_range`, `sunnah_times`, `solar_position`) remain available for full backward compatibility.

---

## License

Licensed under the **Mozilla Public License 2.0** — see [`LICENSE`](https://github.com/mihrabhub/mihrab-prayer/blob/main/LICENSE). Free and paid, open or closed
products are welcome; changes to the engine's own files are shared back under the same license. The names
“MihrabHub” and “Mihrab Prayer” and the logo are covered by [`TRADEMARKS.md`](https://github.com/mihrabhub/mihrab-prayer/blob/main/TRADEMARKS.md).

Showing this line with the prayer times is not required, but we ask for it: it tells users where the times come
from so they can report errors, and it keeps this waqf known.

> `Powered by Mihrab Prayer - mihrabhub.com`
