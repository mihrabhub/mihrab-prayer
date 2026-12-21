# mihrab-prayer — Kotlin (Android) & Swift (iOS / macOS)

Native **UniFFI** bindings for **Kotlin** and **Swift** backed directly by Mihrab's zero-JSON, multi-core Rust core (`mihrab-prayer`), plus **1-line drop-in `adhan` compatibility adapters** (`MihrabAdhan.kt` and `MihrabAdhan.swift`).

- Website: <https://mihrabhub.com>
- Library docs: <https://mihrabhub.com/prayer/library>
- Verification study: <https://mihrabhub.com/prayer/verify-engine>

---

## Installation

Download the latest prebuilt archive from [GitHub Releases](https://github.com/mihrabhub/mihrab-prayer/releases/latest):

### Android (Kotlin / Java)
1. Download **`mihrab-prayer-android-kotlin.zip`** from the latest release.
2. Copy `jniLibs/` into `app/src/main/jniLibs/` (`arm64-v8a`, `armeabi-v7a`, `x86_64`).
3. Copy `kotlin/` (`mihrab_prayer_mobile.kt` and `MihrabAdhan.kt`) into `app/src/main/java/`.
4. Add JNA to your `app/build.gradle(.kts)`:
   ```kotlin
   implementation("net.java.dev.jna:jna:5.14.0@aar")
   ```

### iOS & macOS (Swift)
1. Download **`mihrab-prayer-swift-xcframework.zip`** from the latest release.
2. Drag **`MihrabPrayerFFI.xcframework`** into your Xcode target under **Frameworks, Libraries, and Embedded Content**.
3. Add `swift/mihrab_prayer_mobile.swift` (and optionally `swift/MihrabAdhan.swift` for 1-line `adhan-swift` compatibility) to your Xcode target.

---

## 1. Modern High-Speed Native API (Zero JSON, Zero Bottleneck)

### Kotlin (Android)
```kotlin
import uniffi.mihrab_prayer_mobile.*

val engine = MobilePrayerEngine(null)   // default rules: calibrated where available, MWL elsewhere
val makkah = MobileLocation(
    latitude = 21.4225, longitude = 39.8262, timeZone = "Asia/Riyadh",
    countryCode = "SA", cityName = "Makkah", asciiName = null, cityId = null, elevationM = 277.0
)
val berlin = MobileLocation(52.52, 13.405, "Europe/Berlin", "DE", "Berlin", null, null, 34.0)

// Prepare once, compute any number of days/months/years with zero repeated setup
val calc = engine.prepare(makkah)
val day = calc.day(2026, 12u, 15u)
val year = calc.year(2026)

// Rules: start from the defaults or a preset, change what you need
val isna = mobileRules(MobileMethodPreset.ISNA).copy(asrMadhhab = MobileAsrMadhhab.HANAFI, fajrOffsetMin = 2.0)
val berlinDay = engine.prepareWith(berlin, isna).day(2026, 12u, 15u)             // rules for one place
val both = engine.batchDayWith(listOf(MobilePlace(makkah, null), MobilePlace(berlin, isna)), 2026, 12u, 15u)

// The user changed the settings: safe while other threads compute
engine.setRules(isna)
if (!engine.isCurrent(calc)) { /* prepare the place again */ }

// Multi-core parallel batch across cities (rayon)
val batch = engine.batchRange(listOf(makkah), "2020-01-01", "2029-12-31")
```

### Swift (iOS / macOS)
```swift
let engine = try MobilePrayerEngine(rules: nil)
let makkah = MobileLocation(
    latitude: 21.4225, longitude: 39.8262, timeZone: "Asia/Riyadh",
    countryCode: "SA", cityName: "Makkah", asciiName: nil, cityId: nil, elevationM: 277.0
)
let berlin = MobileLocation(latitude: 52.52, longitude: 13.405, timeZone: "Europe/Berlin",
    countryCode: "DE", cityName: "Berlin", asciiName: nil, cityId: nil, elevationM: 34.0)

let calc = try engine.prepare(location: makkah)
let day = try calc.day(year: 2026, month: 12, day: 15)
let year = try calc.year(year: 2026)

var isna = mobileRules(preset: .isna)
isna.asrMadhhab = .hanafi
isna.fajrOffsetMin = 2
let berlinDay = try engine.prepareWith(location: berlin, rules: isna).day(year: 2026, month: 12, day: 15)
let both = try engine.batchDayWith(places: [MobilePlace(location: makkah, rules: nil),
                                            MobilePlace(location: berlin, rules: isna)], year: 2026, month: 12, day: 15)

try engine.setRules(rules: isna)
if !engine.isCurrent(prepared: calc) { /* prepare the place again */ }

// Multi-core parallel batch across cities (rayon)
let batch = try engine.batchRange(locations: [makkah], start: "2020-01-01", end: "2029-12-31")
```

Rules given for a place replace the defaults entirely. A prepared place keeps the rules it was prepared with.

### Official authorities

Besides the 23 calibrated countries, some authorities have their own model: `diyanet` (Türkiye, and its rule
extended to cities worldwide), `dum-rt` (Tatarstan) and `takvim-izbih` (Bosnia and Herzegovina, Sandžak). They are
off by default. Set `authorities` in the rules to `"auto"` (calibrated first, then the place's official body, then
your method) or to an authority id. Each day reports `source` (`"calibrated"`, `"astronomical"` or `"authority"`)
and `authority` (its id, or null):

```kotlin
val auto = MobilePrayerEngine(mobileRules(null).copy(authorities = "auto"))
val kazan = MobileLocation(55.7963, 49.1088, "Europe/Moscow", "RU", "Kazan", null, null, 60.0)
println(auto.day(kazan, 2026, 12u, 15u).authority)   // dum-rt
```

---

## 2. Drop-In `adhan` Compatibility (1-Line Migration)

### Kotlin (`MihrabAdhan.kt`)
```kotlin
import com.mihrabhub.prayer.adhan.*

// Optional: activate official 23-country calibration globally without editing existing call sites
MihrabAdhan.useCalibrated(true)

val pt = PrayerTimes(
    Coordinates(21.4225, 39.8262),
    DateComponents(2026, 12, 15),
    CalculationMethod.MUSLIM_WORLD_LEAGUE.getParameters()
)
println("${pt.fajr} · ${pt.maghrib}")
```

### Swift (`MihrabAdhan.swift`)
```swift
MihrabAdhan.useCalibrated(true)

let pt = PrayerTimes(
    coordinates: Coordinates(latitude: 21.4225, longitude: 39.8262),
    date: DateComponents(year: 2026, month: 12, day: 15),
    calculationParameters: CalculationMethod.muslimWorldLeague.params
)
print(pt?.fajr ?? "", pt?.maghrib ?? "")
```

---

## License

Licensed under the **Mozilla Public License 2.0** — see [`LICENSE`](https://github.com/mihrabhub/mihrab-prayer/blob/main/LICENSE). Free and paid, open or closed
products are welcome; changes to the engine's own files are shared back under the same license. The names
“MihrabHub” and “Mihrab Prayer” and the logo are covered by [`TRADEMARKS.md`](https://github.com/mihrabhub/mihrab-prayer/blob/main/TRADEMARKS.md).

Showing this line with the prayer times is not required, but we ask for it: it tells users where the times come
from so they can report errors, and it keeps this waqf known.

> `Powered by Mihrab Prayer - mihrabhub.com`
