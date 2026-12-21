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
import {
  calculateDay,
  calculateMonth,
  calculateYear,
  batchDay,
  qibla,
  calibratedCountries,
} from "mihrab-prayer";

const jakarta = {
  latitude: -6.2088,
  longitude: 106.8456,
  time_zone: "Asia/Jakarta",
  country_code: "ID",
  city_name: "Jakarta",
  elevation_m: 8.0,
};
const berlin = { latitude: 52.52, longitude: 13.405, time_zone: "Europe/Berlin", country_code: "DE" };

// Single day with the default rules (calibrated for ID)
const day = calculateDay(jakarta, "2026-12-15", null);
console.log(day.fajr.time24, day.maghrib.time24, day.isha.time24);

// Full month or full year
const december = calculateMonth(jakarta, 2026, 12, null);
const year2026 = calculateYear(jakarta, 2026, null);

// Rules: a preset as the base, then only what you change
const isna = { preset: "isna", asr_madhhab: "hanafi", offsets: { fajr: 2 } };
const berlinDay = calculateDay(berlin, "2026-12-15", isna);

// Several cities at once; a city may carry its own rules
const both = batchDay([jakarta, { ...berlin, rules: isna }], "2026-12-15", null);

// Qibla bearing (degrees) & distance to Kaaba (km)
const q = qibla(34.0209, -6.8416);

// All 23 calibrated ISO-3166-1 alpha-2 country codes
console.log(calibratedCountries());
```

## Rules

The last argument of every function is the rules: `null` for the defaults (calibrated where available, MWL
elsewhere), or an object. `"preset"` is the base and every other key overrides it; nested objects change only the
keys they name. Keys: `mode` (`"auto"`, `"calibrated_only"`, `"astronomical_only"`), `preset`, `fajr_angle`,
`isha_angle`, `isha_interval_min`, `ramadan_isha_interval_min`, `asr_madhhab`, `high_latitude`, `rounding`,
`offsets`, `precaution`, `horizon`, `elevation_enabled`, `twilight`, `shafaq`, `midnight_rule`, `imsak_minutes`,
`include_sunnah`, `authorities`.

**Official authorities.** Besides the 23 calibrated countries, some authorities have their own model: `diyanet`
(Türkiye, and its rule extended to cities worldwide), `dum-rt` (Tatarstan) and `takvim-izbih` (Bosnia and
Herzegovina, Sandžak). They are off by default; `authorities: "auto"` uses the place's official body where there is
one, and `authorities: "diyanet"` asks for one by name. `day.source` says who computed the day:

```ts
const kazan = { latitude: 55.7963, longitude: 49.1088, time_zone: "Europe/Moscow", country_code: "RU" };
calculateDay(kazan, "2026-12-15", { authorities: "auto" }).source;   // { Authority: { id: "dum-rt" } }
```

Upgrading from 1.x: the last argument was named `config`; it is now the rules, with the same keys plus `preset`
and `authorities`.

## License

Licensed under the **Mozilla Public License 2.0** — see [`LICENSE`](https://github.com/mihrabhub/mihrab-prayer/blob/main/LICENSE). Free and paid, open or closed
products are welcome; changes to the engine's own files are shared back under the same license. The names
“MihrabHub” and “Mihrab Prayer” and the logo are covered by [`TRADEMARKS.md`](https://github.com/mihrabhub/mihrab-prayer/blob/main/TRADEMARKS.md).

Showing this line with the prayer times is not required, but we ask for it: it tells users where the times come
from so they can report errors, and it keeps this waqf known.

> `Powered by Mihrab Prayer - mihrabhub.com`
