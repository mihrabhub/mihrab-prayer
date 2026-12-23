# Upgrading to mihrab-prayer 2.0

2.0 gives the settings one name, `Rules`, and lets one engine compute every place with its own rules. The times
themselves do not change, except in Morocco and Malaysia: for the same rules, 2.0 returns the same results as 1.2.2, to the
second, which our regression suite checks on more than a million frozen records. Morocco's calibrated rule was
refitted on the Ministry's own city coordinates and altitudes, and takes the altitude from a terrain grid instead
of the elevation you pass; Malaysia is now computed per JAKIM zone. Times there can move by a minute or two (see
the changelog).

## What changed, by binding

### Rust

| 1.x | 2.0 |
|---|---|
| `CalculationConfig` | `Rules` (same fields, plus `authorities`) |
| `PrayerEngine::new(config)` | `PrayerEngine::new(rules)` |
| `engine.config()` | `engine.rules()` (an `Arc<Rules>`: the rules can now change) |
| a second engine for other settings | `engine.prepare_with(&place, &rules)`, `batch_*_with(&[(&place, Some(&rules))])` |
| | `engine.set_rules(rules)`, `engine.is_current(&prepared)` |
| | `prepared.rules()` |

- `Rules` and the enums `AsrMadhhab`, `RoundingMode`, `HighLatitudeRule`, `MethodPreset`, `TwilightModel`,
  `Shafaq`, `MidnightRule`, `CalculationMode`, `CalculationSource` are now `#[non_exhaustive]`: build `Rules` from
  `Rules::default()`, `Rules::preset(..)` or `Rules::from_json(..)` and change fields or use the `with_*` methods;
  `match` on these enums needs a `_` arm.
- `CalculationSource` has a new variant, `Authority { id }`, used only when you turn official authorities on.
- New: `MethodPreset::ALL`, `MethodPreset::parse("isna")`, `Rules::authority("diyanet")`, `Rules::from_json`.

### Python

| 1.x | 2.0 |
|---|---|
| `CalculationConfig(...)` | `Rules(...)` |
| `PrayerEngine(config=...)` | `PrayerEngine(rules=...)` |
| `engine.config` | `engine.rules` |
| `calculate_day(location_json, date, config_json)` | `calculate_day(location_json, date, rules_json)` (same position) |
| | `prepare_with`, `batch_*_with`, `set_rules`, `is_current`, `Rules.preset`, `Rules.authority`, `with_*` |
| | `day.source`, `day.authority`, `prepared.rules` |

**Check this if you passed a preset.** In 1.x an argument you left out of `CalculationConfig` took a fixed value
(`asr_madhhab="shafii"`, `high_latitude="none"`, `rounding="nearest"`) that replaced the preset's own. In 2.0 an
argument you leave out keeps the preset's value. So `CalculationConfig(preset="karachi")` used no high-latitude
rule, while `Rules(preset="karachi")` uses the preset's (angle-based). To keep the 1.x times exactly, pass those
three arguments explicitly:

```python
Rules(preset="karachi", asr_madhhab="shafii", high_latitude="none", rounding="nearest")
```

`PrayerEngine()` with no arguments is unchanged.

### JavaScript / TypeScript (WASM)

- The last argument of every function is the rules; it was named `config`. Calls are unchanged: same position,
  same keys, plus `"preset"` (the base the other keys override) and `"authorities"`.
- Nested objects may be partial (`{ "offsets": { "fajr": 2 } }`), and names are accepted in any case
  (`"hanafi"`, `"Hanafi"`).
- `batchDay` returns plain objects (in 1.x its entries were JavaScript `Map`s, so `result[0].day.fajr` did not work).
- A location in `batchDay` may carry its own `"rules"`.

### C FFI and Dart

- The JSON key `"config"` is now `"rules"` (C FFI), and the Dart parameter `config:` is now `rules:`.
- A location in a batch may carry its own `"rules"`.

### Kotlin and Swift (UniFFI)

| 1.x | 2.0 |
|---|---|
| `MobileCalculationConfig(...)` | `MobileRules(...)` (plus `authorities`) |
| `MobilePrayerEngine(config)` | `MobilePrayerEngine(rules)`, which can now throw (an unknown authority id) |
| | `mobileRules(preset)`: start from the defaults or a preset's own settings, then `copy(...)` / `var` |
| | `prepareWith`, `batch*With(listOf(MobilePlace(location, rules)))`, `setRules`, `isCurrent` |
| | `day.source`, `day.authority`; presets `JAKIM`, `KEMENAG`, `TUNISIA`, `ALGERIA`, `MOROCCO`, `PORTUGAL`, `JORDAN` |

`MobilePrayerEngine.calibrated()` is unchanged. The `adhan` drop-ins (`mihrab_prayer.adhan`, `MihrabAdhan.kt`,
`MihrabAdhan.swift`) were removed after 2.0.0.

## Official authorities (new, off by default)

Besides the 23 calibrated countries, some authorities have their own model: `diyanet` (Türkiye, and its rule
extended to cities worldwide), `dum-rt` (Tatarstan) and `takvim-izbih` (Bosnia and Herzegovina, Sandžak). Nothing
changes unless you ask for them: `authorities: "auto"` uses a place's official body where there is one (calibrated
countries first, then the official body, then your method), and `Rules::authority("diyanet")` asks for one by name.
Each day reports who computed it in `source`.
