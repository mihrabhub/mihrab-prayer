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
  calculate_day,
  calculate_month,
  calculate_year,
  batch_day,
  qibla,
  calibrated_countries,
} from "mihrab-prayer";

const jakarta = {
  latitude: -6.2088,
  longitude: 106.8456,
  time_zone: "Asia/Jakarta",
  country_code: "ID",
  city_name: "Jakarta",
  elevation_m: 8.0,
};

// Single day (auto-calibrated for ID)
const day = calculate_day(jakarta, "2026-12-15", null);
console.log(day.fajr.time24, day.maghrib.time24, day.isha.time24);

// Full month or full year
const december = calculate_month(jakarta, 2026, 12, null);
const year2026 = calculate_year(jakarta, 2026, null);

// Qibla bearing (degrees) & distance to Kaaba (km)
const q = qibla(34.0209, -6.8416);

// All 23 calibrated ISO-3166-1 alpha-2 country codes
console.log(calibrated_countries());
```

## License

Licensed under the **Mozilla Public License 2.0** — see [`LICENSE`](https://github.com/mihrabhub/mihrab-prayer/blob/main/LICENSE). Free and paid, open or closed
products are welcome; changes to the engine's own files are shared back under the same license. The names
“MihrabHub” and “Mihrab Prayer” and the logo are covered by [`TRADEMARKS.md`](https://github.com/mihrabhub/mihrab-prayer/blob/main/TRADEMARKS.md).

Showing this line with the prayer times is not required, but we ask for it: it tells users where the times come
from so they can report errors, and it keeps this waqf known.

> `Powered by Mihrab Prayer - mihrabhub.com`
