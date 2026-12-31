# mihrab-prayer

**Fast, lightweight, 100% offline Python prayer-time library — zero runtime dependencies, Rust-backed, calibrated to official calendars in 23 countries, and accurate anywhere on Earth.**

- **Zero dependencies & 100% offline:** self-contained native binary wheel; no external Python packages, no API keys, and no network calls.
- **Ultra-fast & multi-core:** backed by Rust with `rayon` parallel batching (~870,000 prayer times/sec across CPU cores; up to 17× faster than pure-Python alternatives).
- **Calibrated to official calendars:** per-country rules fitted to the published calendars of 23 countries (the study and a tool to compare with official schedules yourself: [prayer-calibration](https://github.com/mihrabhub/prayer-calibration)), plus a full astronomical solver for every location on Earth.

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

## Quick Start

```python
from mihrab_prayer import Location, PrayerEngine

istanbul = Location(41.0082, 28.9784, "Europe/Istanbul", country_code="TR", city_name="Istanbul")

engine = PrayerEngine()            # calibrated countries by their official rule, Muslim World League elsewhere
day = engine.day(istanbul, 2026, 12, 15)
print(day.fajr.time24, day.maghrib.time24)
fajr, sunrise, dhuhr, asr, maghrib, isha = day.time24
print(day.isha.datetime)           # a datetime with its time zone
print(day.isha - day.maghrib)      # a timedelta; day.fajr < day.isha and == compare the moments
print(day.imsak(10).time24)        # 10 minutes before fajr
```

An imsak time takes the minutes you choose, from 0 to 20 before fajr. It is for products that show such a time; the
fast begins at fajr.

### One place, many days

```python
from mihrab_prayer import by_month

calc = engine.prepare(istanbul)    # prepare once, compute many days
for month in by_month(calc.year(2026)):
    print(month[0].date, len(month))
span = calc.range("2026-01-01", "2026-12-31")

night = calc.night(2026, 12, 15)   # from maghrib to the next fajr; night_at(moment) for the one in progress
print(night.middle.time24, night.last_third.time24)
```

## Rules

```python
from mihrab_prayer import Madhhab, Method, Rules

rules = Rules(
    use=[Method.CALIBRATED, Method.LOCAL_AUTHORITY, Method.MWL],
    asr=Madhhab.HANAFI,
    offsets={"fajr": 2},
    countries=[{"code": "FR", "use": "france"}],
)
engine = PrayerEngine(rules)
kazan = Location(55.7963, 49.1088, "Europe/Moscow", country_code="RU")
assert engine.day(kazan, 2026, 12, 15).authority == "dum-rt"
```

**What you set is applied everywhere**, official rules included, and changes nothing else; what you leave out comes from
the method. Without any setting the calibrated countries use their official rule and other places the Muslim World
League's method. Only input without a meaning is refused: an unknown name, an empty list, an angle outside 8 to 24, an
angle and an interval together.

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

**Methods.** `calibrated` is the official rule of the 23 calibrated countries. `local_authority` is the official body of
the place where it has a model of its own: `diyanet` (Türkiye), `dum-rt` (Tatarstan), `takvim-izbih` (Bosnia and
Herzegovina, Sandžak). Each of the three can also be named; `diyanet` then covers cities worldwide. The others are
fixed angles and work everywhere: `mwl`, `isna`, `egypt`, `umm_al_qura`, `karachi`, `dubai`, `qatar`, `kuwait`,
`singapore`, `turkey_diyanet`, `moonsighting`, `gulf`, `france`, `russia`, `jakim`, `kemenag`, `tunisia`, `algeria`,
`morocco`, `portugal`, `jordan`. They must therefore come last in the list.

Names are plain text: `Madhhab.HANAFI` is `"hanafi"`, and either works. `methods()` lists the methods with their angles.
Editors complete and check all of it, and `help(Rules)` shows the details.

Rules do not change; `rules.change(...)` returns others. `to_json()` and `Rules.from_json()` store them.

```python
later = rules.change(isha_interval=90, offsets={"isha": 5})
assert Rules.from_json(later.to_json()) == later
```

### Which rule is in effect?

```python
print(engine.prepare(istanbul).applied)     # the method used here, with your settings applied
yemen = Rules().resolve("YE")               # or for a country, without computing any time
print(yemen.fajr_angle, [region.name for region in yemen.exceptions])
```

To measure the times against a published table (CSV, `date,fajr,sunrise,dhuhr,asr,maghrib,isha`):

```python
import io
table = io.StringIO("date,fajr,isha\n2026-12-15,06:42,19:01\n")   # or the path of a file
report = calc.compare(table)
print(report.exact, report.max_diff, report.worst)
```

### Rules per place, many places at once

```python
berlin = Location(52.52, 13.405, "Europe/Berlin", country_code="DE")
isna = Rules(use="isna", asr="hanafi")

calc = engine.prepare(berlin, isna)                            # rules for one place
days = engine.batch_day([kazan, (berlin, isna)], 2026, 12, 15) # on all cores, without the GIL
# also batch_month, batch_year, batch_range

calc = engine.prepare(berlin)
engine.set_rules(isna)             # the user changed the settings: safe while other threads compute
if not engine.is_current(calc):
    calc = engine.prepare(berlin)
```

Rules given for a place replace the engine's entirely. A prepared place keeps the rules it was prepared with.

Upgrading from 2.x: see [MIGRATION-3.0.md](https://github.com/mihrabhub/mihrab-prayer/blob/main/docs/MIGRATION-3.0.md).

---

## Coming from `adhanpy`

| adhanpy | mihrab-prayer |
|---|---|
| `CalculationMethod.MUSLIM_WORLD_LEAGUE` | `Rules(use="mwl")` |
| `params.madhab = Madhab.HANAFI` | `Rules(asr="hanafi")` |
| `params.high_latitude_rule = HighLatitudeRule.SEVENTH_OF_THE_NIGHT` | `Rules(high_latitude="one_seventh")` |
| `PrayerAdjustments(fajr=2)` | `Rules(offsets={"fajr": 2})` |
| `PrayerTimes((lat, lng), date, ...)` | `PrayerEngine(rules).day(Location(lat, lng, "Europe/London"), 2026, 12, 15)` |
| `pt.fajr` (a `datetime`) | `day.fajr.datetime`, or `day.fajr.time24` |

The times are Mihrab's own: expect differences from adhan of a minute or so, more at high latitudes.

---

## Utilities

```python
from datetime import datetime, timezone
import mihrab_prayer

q = mihrab_prayer.qibla(34.0209, -6.8416)          # or location.qibla()
print(q.bearing_deg, q.distance_km)
sun = mihrab_prayer.solar_position(datetime.now(timezone.utc), 34.0209, -6.8416)
print(sun.altitude_deg)

print(mihrab_prayer.calibrated_countries())        # the 23 country codes
print(mihrab_prayer.is_calibrated_country("MY"))   # True
```

Every result has `to_dict()`.

---

## License

Licensed under the **Mozilla Public License 2.0** — see [`LICENSE`](https://github.com/mihrabhub/mihrab-prayer/blob/main/LICENSE). Free and paid, open or closed
products are welcome; changes to the engine's own files are shared back under the same license. The names
“MihrabHub” and “Mihrab Prayer” and the logo are covered by [`TRADEMARKS.md`](https://github.com/mihrabhub/mihrab-prayer/blob/main/TRADEMARKS.md).

Showing this line with the prayer times is not required, but we ask for it: it tells users where the times come
from so they can report errors, and it keeps this waqf known.

> `Powered by Mihrab Prayer - mihrabhub.com`
