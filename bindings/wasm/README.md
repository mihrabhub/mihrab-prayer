# mihrab-prayer

**Fast, lightweight, 100% offline JavaScript / TypeScript (WebAssembly) prayer-time library — zero runtime dependencies, Rust-backed, calibrated to official calendars in 23 countries, and accurate anywhere on Earth.**

- **Zero dependencies & 100% offline:** self-contained WebAssembly module with TypeScript definitions; no API keys and no network calls.
- **Calibrated to official calendars:** per-country rules fitted to the published calendars of 23 countries (the study and a tool to compare with official schedules yourself: [prayer-calibration](https://github.com/mihrabhub/prayer-calibration)), plus a full astronomical solver for every location on Earth.
- **One Rust engine everywhere:** identical results across JavaScript/TypeScript, Rust, Python, and Dart/Flutter.

- Website: <https://mihrabhub.com>
- Library documentation: <https://mihrabhub.com/prayer/library>
- Verification study: <https://mihrabhub.com/prayer/verify-engine>
- Public calibration proof: <https://github.com/mihrabhub/prayer-calibration>
- Source repository: <https://github.com/mihrabhub/mihrab-prayer>
- Also available on [crates.io (Rust)](https://crates.io/crates/mihrab-prayer) and [PyPI (Python)](https://pypi.org/project/mihrab-prayer/)

## Install

```bash
npm install mihrab-prayer
```

## Quick Start

```ts
import { PrayerEngine, byMonth, compareTimes, differenceMs, imsak, isSameTime } from "mihrab-prayer";

const jakarta = { latitude: -6.2088, longitude: 106.8456, time_zone: "Asia/Jakarta", country_code: "ID" };

const engine = new PrayerEngine();        // calibrated countries by their official rule, Muslim World League elsewhere
const day = engine.day(jakarta, "2026-12-15");
console.log(day.fajr.time24, day.maghrib.time24);
new Date(day.isha.timestamp_ms!);         // the instant; null where the sun gives no time
imsak(day, 10).time24;                    // 10 minutes before fajr
differenceMs(day.isha, day.maghrib);      // isha - maghrib, in milliseconds
compareTimes(day.fajr, day.isha) < 0;     // fajr is before isha; also for sort()
isSameTime(day.fajr, day.isha);           // false

const calc = engine.prepare(jakarta);     // prepare once, compute many days
const months = byMonth(calc.year(2026));
const night = calc.nightAt(new Date());   // the night in progress, or the coming one
console.log(night.middle.time24, night.last_third.time24);
```

An imsak time takes the minutes you choose, from 0 to 20 before fajr. It is for products that show such a time; the
fast begins at fajr.

## Rules

Rules are a plain object, so `JSON.stringify` stores them. TypeScript checks every name and value.

```ts
import { Madhhab, Method, changeRules, resolveRules, type Rules } from "mihrab-prayer";

const rules: Rules = {
  use: [Method.CALIBRATED, Method.LOCAL_AUTHORITY, Method.MWL],
  asr: Madhhab.HANAFI,                    // the constants are plain text: "hanafi" works too
  offsets: { fajr: 2 },
  countries: [{ code: "FR", use: "france" }],
};
engine.setRules(rules);

const later = changeRules(rules, { isha_interval: 90, asr: null });   // null takes a setting out

// The rule in effect at a place or in a country, and the regions where it differs
calc.applied;
resolveRules(rules, "YE").exceptions.map((region) => region.name);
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

### Rules per place, many places at once

```ts
const berlin = { latitude: 52.52, longitude: 13.405, time_zone: "Europe/Berlin", country_code: "DE" };
const isna: Rules = { use: "isna", asr: "hanafi" };

engine.prepare(berlin, isna).day("2026-12-15");                    // rules for one place
engine.batchDay([jakarta, [berlin, isna]], "2026-12-15");          // also batchMonth, batchYear, batchRange
engine.isCurrent(calc);                                            // false: the rules changed since
```

Rules given for a place replace the engine's entirely. A prepared place keeps the rules it was prepared with.

Also: `calc.compare(csv)` measures the times against a published table, `methods()`, `qibla(lat, lng)`,
`solarPosition(moment, lat, lng)`, `calibratedCountries()`. Wrong input throws an `Error` that says what is wrong.

Upgrading from 2.x: see [MIGRATION-3.0.md](https://github.com/mihrabhub/mihrab-prayer/blob/main/docs/MIGRATION-3.0.md).

## License

Licensed under the **Mozilla Public License 2.0** — see [`LICENSE`](https://github.com/mihrabhub/mihrab-prayer/blob/main/LICENSE). Free and paid, open or closed
products are welcome; changes to the engine's own files are shared back under the same license. The names
“MihrabHub” and “Mihrab Prayer” and the logo are covered by [`TRADEMARKS.md`](https://github.com/mihrabhub/mihrab-prayer/blob/main/TRADEMARKS.md).

Showing this line with the prayer times is not required, but we ask for it: it tells users where the times come
from so they can report errors, and it keeps this waqf known.

> `Powered by Mihrab Prayer - mihrabhub.com`
