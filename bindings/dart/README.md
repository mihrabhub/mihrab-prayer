# mihrab_prayer

Fast, 100% offline Islamic prayer-time calculation library for **Dart & Flutter**, backed by the native Rust core of [`mihrab-prayer`](https://github.com/mihrabhub/mihrab-prayer) via `dart:ffi`.

- **Officially calibrated for 23 countries** against national religious authority calendars, with a full astronomical solver everywhere else on Earth.
- **100% offline** — zero network calls, zero API keys.
- **Version helpers** — `engineVersion()` and `rulesVersion()` to check against `https://mihrabhub.com/prayer/version.json`.

## Installation

```bash
dart pub add mihrab_prayer
# or for Flutter:
flutter pub add mihrab_prayer
```

Download the prebuilt native shared library (`libmihrab_prayer.so` / `mihrab_prayer.dll` / `libmihrab_prayer.dylib`) from [GitHub Releases](https://github.com/mihrabhub/mihrab-prayer/releases).

## Quick Start

```dart
final mihrab = MihrabPrayer.open('libmihrab_prayer.so');   // .dll on Windows, .dylib on macOS
const makkah = Location(21.4225, 39.8262, 'Asia/Riyadh', countryCode: 'SA');
const paris = Location(48.8566, 2.3522, 'Europe/Paris', countryCode: 'FR');

final engine = mihrab.engine();   // calibrated countries by their official rule, Muslim World League elsewhere
final calc = engine.prepare(makkah);
final day = calc.day('2026-12-15');
print('${day.fajr} ${day.maghrib} ${day.imsak(10)}');
final months = byMonth(calc.year(2026));

final night = calc.nightAt(DateTime.now());   // the night in progress, or the coming one
print('${night.middle} ${night.lastThird}');

// What you set is applied everywhere, official rules included; the rest comes from the method
const rules = Rules(
  use: [Method.calibrated, Method.localAuthority, Method.mwl],
  asr: Madhhab.hanafi,
  offsets: PerPrayer(fajr: 2),
  countries: [CountryRules(['FR'], use: [Method.france])],
);
final custom = mihrab.engine(rules);
final one = engine.prepare(paris, rules.change(asr: Madhhab.shafii));   // rules for one place

// Many places on all cores; a place may have its own rules
final days = custom.batchDay([const Place(makkah), const Place(paris, Rules())], '2026-12-15');

// The rule in effect in a country, and the regions where it differs
print(mihrab.resolveCountry(rules, 'YE').exceptions.map((region) => region.name));
```

An imsak time takes the minutes you choose, from 0 to 20 before fajr. It is for products that show such a time; the
fast begins at fajr.

## Rules

**What you set is applied everywhere**, official rules included, and changes nothing else; what you leave out comes from
the method. Without any setting the calibrated countries use their official rule and other places the Muslim World
League's method. Only input without a meaning is refused: an unknown name, an empty list, an angle outside 8 to 24, an
angle and an interval together.

| Setting | What it does |
|---|---|
| `use` | A method, or several in order: the first that covers the place computes it. Default: `calibrated`, then `mwl` |
| `countries` | The same settings for some countries only |
| `fajrAngle` `ishaAngle` | Degrees of the sun below the horizon (8 to 24) |
| `ishaInterval` | Isha this many minutes after maghrib, all year, instead of an angle |
| `ramadanIshaInterval` | The same in Ramadan only |
| `maghribAngle` | Degrees at maghrib, instead of sunset |
| `asr` | `shafii`, `maliki`, `hanbali` (one shadow length), `hanafi` (two), or your own length (0.5 to 3) |
| `highLatitude` | Where the sun does not reach the angle: `angle_based`, `one_seventh`, `middle_of_the_night`, `nearest_latitude`, `none` |
| `rounding` | `nearest`, `ceil`, `floor`, `none` (keeps the seconds), for all prayers or some |
| `offsets` | Your minutes, for all prayers or some; always added |
| `methodOffsets` | `false` leaves out the method's own minutes |
| `elevation` `elevationOnTwilight` `elevationCoeff` | Whether and how height counts |
| `sunriseDip` `sunsetDip` | Degrees of the sun's centre below the horizon at sunrise and sunset |
| `shafaq` | Twilight in the `moonsighting` method: `general`, `ahmer`, `abyad` |
| `midnightRule` | Where the night ends: `maghrib_to_fajr`, `maghrib_to_sunrise` |

**Methods.** `calibrated` is the official rule of the 23 calibrated countries. `local_authority` is the official body of
the place where it has a model of its own: `diyanet` (Türkiye), `dum-rt` (Tatarstan), `takvim-izbih` (Bosnia and
Herzegovina, Sandžak). Each of the three can also be named; `diyanet` then covers cities worldwide. The others are
fixed angles and work everywhere: `mwl`, `isna`, `egypt`, `umm_al_qura`, `karachi`, `dubai`, `qatar`, `kuwait`,
`singapore`, `turkey_diyanet`, `moonsighting`, `gulf`, `france`, `russia`, `jakim`, `kemenag`, `tunisia`, `algeria`,
`morocco`, `portugal`, `jordan`. They must therefore come last in the list.

The constants (`Method.isna`, `Madhhab.hanafi`) are plain text, and the text itself works too. `Rules.toJson` and
`Rules.fromJson` store rules. Rules given for a place
replace the engine's entirely. An engine keeps the rules it was made with: when the user changes them, make another one.

Also: `calc.compare(csv)` measures the times against a published table, `mihrab.methods()`, `mihrab.qibla(lat, lng)`,
`byMonth(days)`. Wrong input throws a `MihrabPrayerException` that says what is wrong.

Upgrading from 2.x: see [MIGRATION-3.0.md](https://github.com/mihrabhub/mihrab-prayer/blob/main/docs/MIGRATION-3.0.md).

## Links

- Website: [mihrabhub.com](https://mihrabhub.com)
- Documentation: [mihrabhub.com/prayer/library](https://mihrabhub.com/prayer/library)
- Verification study: [mihrabhub.com/prayer/verify-engine](https://mihrabhub.com/prayer/verify-engine)
- Live benchmarks: [mihrabhub.com/prayer/benchmarks](https://mihrabhub.com/prayer/benchmarks)
- Source code: [github.com/mihrabhub/mihrab-prayer](https://github.com/mihrabhub/mihrab-prayer)

## License

Licensed under the **Mozilla Public License 2.0** — see [`LICENSE`](https://github.com/mihrabhub/mihrab-prayer/blob/main/LICENSE). Free and paid, open or closed
products are welcome; changes to the engine's own files are shared back under the same license. The names
“MihrabHub” and “Mihrab Prayer” and the logo are covered by [`TRADEMARKS.md`](https://github.com/mihrabhub/mihrab-prayer/blob/main/TRADEMARKS.md).

Showing this line with the prayer times is not required, but we ask for it: it tells users where the times come
from so they can report errors, and it keeps this waqf known.

> `Powered by Mihrab Prayer - mihrabhub.com`
