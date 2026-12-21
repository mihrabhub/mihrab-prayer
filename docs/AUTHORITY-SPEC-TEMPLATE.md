# Authority spec template

One file per official authority: `data/authorities/<id>.json`. The engine reads it, so every rule
the authority applies must be either a value here or the name of a model that already exists.
The worked example is [`data/authorities/diyanet.json`](../data/authorities/diyanet.json).

## How to research an authority

1. **Collect tables.** Download the authority's own published tables, not an app that copies them.
   Get at least one full year for at least 10 cities. Spread the cities over latitudes and time
   zones, and include the highest latitude it publishes for. Keep the raw files and where they came from.
2. **Fit the rules.** Fit the angles, the asr rule, the temkin, the rounding and the high-latitude rule.
   For each rule, record the evidence: the minute-match rate it gives and the cities it was fitted on.
3. **Hold out.** Freeze the model, then score it on cities that were not used to fit it.
4. **Separate source errors.** Some differences are constant shifts. One cause is the authority's
   clock being off from the IANA time zone. Another is a city published with wrong coordinates. Fix
   these by correcting the shift; list them under `coverage.<cc>.note`. They are never fitted into the model.
   The same holds for any error in the published tables: the model computes the correct value and the
   error is documented in `source_errors` (see below).
5. **Freeze a reference sample**: `_regression/authorities/<id>/reference.jsonl`, with the authority's
   published minutes and the frozen model's minutes per city and day, plus a summary of scores per set.
   The engine must reproduce the frozen model exactly before it ships.

## Fields

| Field | Required | Meaning |
|---|---|---|
| `spec_version` | yes | `2` (version 1 files, with country-wide coverage only, are still read) |
| `id` | yes | lowercase, stable, used in `chain` as `authority:<id>` |
| `name` | yes | official name |
| `model` | yes | engine model that runs this spec (see below) |
| `status` | yes | `draft` → `verified` (has a reference sample and passes its gate). Only `verified` can be a default |
| `sources` | yes | list of `{kind, what, url?, sha256?, note?}`. Kinds: `published_tables`, `official_document`, `study_model` |
| `sun.evaluation` | yes | `daily_00utc`, `per_prayer` (solved at each prayer), … |
| `sun.ephemeris` | yes | e.g. `meeus_ch25`, `nrel_spa` |
| `sun.horizon_deg` | yes | altitude used for sunrise/maghrib, e.g. `-0.8333` |
| `sun.elevation` | yes | `ignored` or `used` |
| `angles.fajr_deg` | yes | or `{kind:"angle", per_country:true}` |
| `angles.isha` | yes | `{kind:"angle", deg}`, `{kind:"angle", per_country:true}`, or `{kind:"interval", minutes, ramadan_minutes?}` |
| `asr` | yes | `shafii` or `hanafi` (or `per_country`) |
| `temkin_min` | yes | minutes added per prayer: `fajr, sunrise, dhuhr, asr, maghrib, isha` |
| `rounding.mode` | yes | `half_up`, `floor`, `ceil`, `none`, `up_except_sunrise_down`, … |
| `rounding.utc_offset` | yes | when the UTC offset is read: `local_noon_fold0`, `each_instant` |
| `time_zone` | yes | always `iana`. The engine never copies an authority's clock errors |
| `high_latitude.rule` | yes | `none`, `middle_of_the_night`, `one_seventh`, `angle_based`, `nearest_latitude`, or a named rule (e.g. `diyanet-polar`) |
| `high_latitude.from_lat_deg` | if a rule applies | latitude from which the rule is applied |
| `coverage` | yes | `{ "CC": { isha_deg?, fajr_deg?, asr?, priority?, regions?, note? } }`: the countries it publishes for, and any per-country values. Without `regions` the whole country is covered |
| `coverage.<cc>.regions` | if not the whole country | list of `{ id, name, bbox?, geometry? }`; see [Regions](#regions) |
| `cities` | no | per-city exceptions; see [Cities](#cities) |
| `source_errors` | if any | errors in the published tables, corrected by the model; see [Source errors](#source-errors-are-corrected-never-reproduced) |
| `validation.reference` | for `verified` | path of the frozen reference sample |
| `validation.gates` | for `verified` | minimum scores per set: `exact_pct`, `within_1min_pct`, `max_abs_min` |

### Regions

An authority that publishes for part of a country lists the parts. A place is covered when it falls inside one of them.

```json
"coverage": {
  "RU": {
    "priority": 10,
    "regions": [
      { "id": "RU-TA", "name": "Republic of Tatarstan",
        "bbox": [47.25, 53.97, 54.27, 56.68],
        "geometry": { "type": "Polygon", "coordinates": [[[lng, lat], ...]] } }
    ]
  }
}
```

- `id`: ISO 3166-2 code when one exists, else `<CC>-<name>`, e.g. `RS-Sandzak`.
- `bbox`: `[min_lng, min_lat, max_lng, max_lat]`. It is required, and it is the fast first test.
- `geometry`: GeoJSON `Polygon` or `MultiPolygon` in `[lng, lat]` order. When it is present the point
  must also fall inside it. Give the official administrative boundary and its source in `sources`.
  Simplify it to about 1 km; the file should stay small.
- A place covered by none of the regions is not covered by this authority, even inside the country.

### Cities

Exceptions the authority applies to named places, which its rules do not produce by themselves.
They are kept as data, never fitted into the model.

```json
"cities": [
  { "name": "Nizhnekamsk", "cc": "RU", "lat": 55.6366, "lng": 51.8245, "radius_km": 15,
    "fixed": { "dhuhr": "11:50" }, "note": "published dhuhr fixed at 11:50" },
  { "name": "Zelenodolsk", "cc": "RU", "lat": 55.8466, "lng": 48.5010, "radius_km": 10,
    "fixed": { "dhuhr": "12:05" } }
]
```

- A city matches a place within `radius_km` of its point.
- `fixed` gives a fixed local clock time per prayer (`"HH:MM"`). `offset_min` gives minutes added per prayer.
- Every exception needs evidence: the published table of that city in the reference sample.

### `priority` and defaults

- **Every coverage entry has a `role`.** `"official"`: the authority is the official body for prayer
  times there (Diyanet in Türkiye, DUM RT in Tatarstan, IZBiH in Bosnia and Sandžak). `"extended"`: the
  model reproduces the authority's own tables for a place where it is not the official body (Diyanet's
  tables for cities abroad). Extended coverage is never chosen automatically; it serves users who
  follow that authority wherever they live, and is used only when asked for by id.
- **Only `verified` authorities with an `official` role can be a default.** A `draft` or an `extended`
  entry is used only when the developer asks for it explicitly (`AuthorityPolicy::Only(id)`).
- When two verified authorities cover the same place, the one with the higher `priority` is the default.
  The default `priority` is `0`.
- A regional entry beats a country-wide one.
- A tie between two verified authorities on the same place is an error: the registry tests fail.

### Source errors are corrected, never reproduced

The engine follows the authority's rules, not the mistakes in its published tables. When a table
departs from the authority's own method because of an error, the model computes the correct value,
and the error is documented. It is never built into the model, and no switch reproduces it. The
known cases:

- A clock offset that differs from the IANA zone (Diyanet: CU, MA, PS, TJ). Use the IANA time; score
  after correcting the constant shift.
- A city published with wrong coordinates (Diyanet: NG). Exclude it from the accuracy gate and say why.
- A sign error in the method itself (Takvim IZBiH: south of Sarajevo, the published tables use
  `|lat − lat_Sarajevo|`, so cities south of Sarajevo get the day length of a city as far *north*).
  The model uses the signed latitude, which is the correct astronomy.

Document each one in `source_errors` at the top level of the spec, giving the cities or countries,
the cause, the evidence, and the published-versus-model score:

```json
"source_errors": [
  { "id": "abs-dlat", "where": ["BA: Mostar, Konjic, Goražde, Trebinje", "RS: Novi Pazar"],
    "cause": "published tables use |lat - 43.8486| instead of the signed difference",
    "evidence": "blind test on 4 southern cities; abs model 90.6–98.3% vs signed 29.5–82.9% within 1 min",
    "policy": "corrected" }
]
```

Gates then score two sets. The cities a source error touches are kept apart: there, the gate checks
that the engine reproduces the frozen model exactly, but the score against the published table is
reported, not gated. On the remaining cities, the gate requires the usual accuracy against the
published table.

### Models

| Model | Covers |
|---|---|
| `diyanet-2026` | Diyanet's worldwide tables, including its polar rules (frozen study model `1A4F5B02…`) |
| `parametric` *(planned)* | any authority whose rules are plain values in this spec: angles, asr, temkin, rounding and a standard high-latitude rule |

A new model is added only when the rules cannot be written as values. Name it `<authority>-<year>`
and freeze it against its own reference sample.

## Report back

Send for each authority:
- the spec JSON;
- the reference sample;
- the scores per set;
- the list of source errors, each with its cause.
