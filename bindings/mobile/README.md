# mihrab-prayer — Kotlin (Android) & Swift (iOS / macOS)

Native **UniFFI** bindings for **Kotlin** and **Swift** over Mihrab's Rust core (`mihrab-prayer`).

- Website: <https://mihrabhub.com>
- Library docs: <https://mihrabhub.com/prayer/library>
- Verification study: <https://mihrabhub.com/prayer/verify-engine>

---

## Installation

Download the latest prebuilt archive from [GitHub Releases](https://github.com/mihrabhub/mihrab-prayer/releases/latest):

### Android (Kotlin / Java)
1. Download **`mihrab-prayer-android-kotlin.zip`** from the latest release.
2. Copy `jniLibs/` into `app/src/main/jniLibs/` (`arm64-v8a`, `armeabi-v7a`, `x86_64`).
3. Copy `kotlin/` (`mihrab_prayer_mobile.kt` and `mihrab_prayer_operators.kt`) into `app/src/main/java/`.
4. Add JNA to your `app/build.gradle(.kts)`:
   ```kotlin
   implementation("net.java.dev.jna:jna:5.14.0@aar")
   ```

### iOS & macOS (Swift)
1. Download **`mihrab-prayer-swift-xcframework.zip`** from the latest release.
2. Drag **`MihrabPrayerFFI.xcframework`** into your Xcode target under **Frameworks, Libraries, and Embedded Content**.
3. Add `swift/mihrab_prayer_mobile.swift` and `swift/mihrab_prayer_operators.swift` to your Xcode target.

---

## Kotlin

```kotlin
import uniffi.mihrab_prayer_mobile.*

val engine = MobilePrayerEngine()   // calibrated countries by their official rule, Muslim World League elsewhere
val makkah = MobileLocation(21.4225, 39.8262, "Asia/Riyadh", countryCode = "SA")
val paris = MobileLocation(48.8566, 2.3522, "Europe/Paris", countryCode = "FR")

val calc = engine.prepare(makkah)               // prepare once, compute many days
val day = calc.day(2026, 12u, 22u)
println("${day.fajr.time24} ${day.maghrib.time24}")
val months = calc.year(2026).groupBy { it.date.take(7) }

val night = calc.nightAt(System.currentTimeMillis())
println("${night.middle.time24} ${night.lastThird.time24}")

// What you set is applied everywhere, official rules included; the rest comes from the method
val rules = MobileRules(
    methods = listOf(MobileMethod.CALIBRATED, MobileMethod.LOCAL_AUTHORITY, MobileMethod.MWL),
    asr = MobileAsr.Hanafi,
    offsets = MobileMinutes(fajr = 2.0),
    countries = listOf(MobileCountryRules(listOf("FR"), methods = listOf(MobileMethod.FRANCE))),
)
engine.setRules(rules)                          // safe while other threads compute
val one = engine.prepare(paris, rules.copy(asr = MobileAsr.Shafii))   // rules for one place

// Many places on all cores; a place may have its own rules
val days = engine.batchDay(listOf(MobilePlace(makkah), MobilePlace(paris, rules)), 2026, 12u, 22u)

println(mobileResolveCountry(rules, "YE").exceptions.map { it.name })   // the rule used, and where it differs
```

## Swift

```swift
let engine = try MobilePrayerEngine()   // calibrated countries by their official rule, Muslim World League elsewhere
let makkah = MobileLocation(latitude: 21.4225, longitude: 39.8262, timeZone: "Asia/Riyadh", countryCode: "SA")
let paris = MobileLocation(latitude: 48.8566, longitude: 2.3522, timeZone: "Europe/Paris", countryCode: "FR")

let calc = try engine.prepare(location: makkah)   // prepare once, compute many days
let day = try calc.day(year: 2026, month: 12, day: 22)
print(day.fajr.time24, day.maghrib.time24)
let months = Dictionary(grouping: try calc.year(year: 2026)) { $0.date.prefix(7) }

let night = try calc.nightAt(timestampMs: Int64(Date().timeIntervalSince1970 * 1000))
print(night.middle.time24, night.lastThird.time24)

// What you set is applied everywhere, official rules included; the rest comes from the method
var rules = MobileRules(
    methods: [.calibrated, .localAuthority, .mwl],
    countries: [MobileCountryRules(codes: ["FR"], methods: [.france])],
    asr: .hanafi,
    offsets: MobileMinutes(fajr: 2)
)
try engine.setRules(rules: rules)                 // safe while other threads compute
rules.asr = .shafii
let one = try engine.prepare(location: paris, rules: rules)   // rules for one place

// Many places on all cores; a place may have its own rules
let days = try engine.batchDay(places: [MobilePlace(location: makkah), MobilePlace(location: paris, rules: rules)],
                               year: 2026, month: 12, day: 22)

print(try mobileResolveCountry(rules: rules, countryCode: "YE").exceptions.map { $0.name })   // the rule used, and where it differs
```

## Comparing times

`day.isha - day.maghrib` is a `java.time.Duration` in Kotlin and seconds (`TimeInterval?`) in Swift; `<`, `<=`, `>` and `>=`
compare the moments. Where there is no time (`--:--`), Kotlin throws an `IllegalStateException`; in Swift the difference
is `nil` and the comparisons are false.

## Rules

**What you set is applied everywhere**, official rules included, and changes nothing else; what you leave out comes from
the method. Without any setting the calibrated countries use their official rule and other places the Muslim World
League's method. Only input without a meaning is refused: an unknown name, an empty list, an angle outside 8 to 24, an
angle and an interval together.

| Setting | What it does |
|---|---|
| `methods` | A method, or several in order: the first that covers the place computes it. Default: `calibrated`, then `mwl` |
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

In Kotlin and Swift the names are enum cases: `MobileMethod.UMM_AL_QURA` and `.ummAlQura`. `none` is `NO_TIME` /
`.noTime` for `highLatitude` and `KEEP_SECONDS` / `.keepSeconds` for `rounding`, because `.none` on a Swift optional
means nil. Per-prayer settings take `MobileMinutes(fajr = 2.0)` or `MobileMinutes(all = 1.0)`.

Change rules with `copy(...)` in Kotlin, or a `var` in Swift, and store them with `mobileRulesToJson` /
`mobileRulesFromJson`. Rules given for a place replace the engine's entirely. A prepared place keeps the rules it was prepared with.

Also: `mobileImsak(day, minutes)`, `calc.compare(csv)` against a published table, `mobileMethods()`,
`mobileQibla(lat, lng)`. An imsak time takes the minutes you choose, from 0 to 20 before fajr. It is for products that show such a time; the
fast begins at fajr.

Upgrading from 2.x: see [MIGRATION-3.0.md](https://github.com/mihrabhub/mihrab-prayer/blob/main/docs/MIGRATION-3.0.md).

---

## License

Licensed under the **Mozilla Public License 2.0** — see [`LICENSE`](https://github.com/mihrabhub/mihrab-prayer/blob/main/LICENSE). Free and paid, open or closed
products are welcome; changes to the engine's own files are shared back under the same license. The names
“MihrabHub” and “Mihrab Prayer” and the logo are covered by [`TRADEMARKS.md`](https://github.com/mihrabhub/mihrab-prayer/blob/main/TRADEMARKS.md).

Showing this line with the prayer times is not required, but we ask for it: it tells users where the times come
from so they can report errors, and it keeps this waqf known.

> `Powered by Mihrab Prayer - mihrabhub.com`
