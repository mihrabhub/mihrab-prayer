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
import 'package:mihrab_prayer/mihrab_prayer.dart';

void main() {
  final engine = MihrabPrayer.open('libmihrab_prayer.so');

  final day = engine.day(
    location: {
      'latitude': 21.4225,
      'longitude': 39.8262,
      'time_zone': 'Asia/Riyadh',
      'country_code': 'SA',
      'city_name': 'Makkah',
      'elevation_m': 277.0,
    },
    date: '2026-12-15',
  );

  print(day['fajr']['time24']);
  print(day['maghrib']['time24']);
  print('Engine: ${engine.engineVersion()} | Rules: ${engine.rulesVersion()}');
}
```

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
