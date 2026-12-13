# mihrab-prayer

Calibrated & customizable astronomical prayer-time calculation engine in Rust by **Mihrab Team** ([mihrabhub.com](https://mihrabhub.com)), with multi-language bindings for **JavaScript/TypeScript (WASM)**, **Python (PyO3)**, and **C / Dart / Flutter (FFI)**.

## Features
- **Calibrated Country Rules (23 countries):** Verified against official calendars (see [mihrabhub/prayer-calibration](https://github.com/mihrabhub/prayer-calibration)).
- **Pure Astronomical Solver:** Works anywhere on Earth with 11 global presets (`MWL`, `UmmAlQura`, `Egypt`, `ISNA`, `Karachi`, `Dubai`, `Qatar`, `Kuwait`, `Singapore`, `TurkeyDiyanet`, `MoonsightingCommittee`) or full custom parameters.
- **Full Customization:** Elevation enable/disable toggle, asymmetric sunrise/sunset horizon dip, precaution/ihtiyat minutes, custom offsets, high-latitude fallback rules, rounding modes, Sunnah night times, and multi-city batch schedules.
- **Solar & Qibla Utilities:** `solar_position()` and `qibla()` (bearing + distance in km).

## Automated Multi-Language Releases
Tagging a release (`git tag v1.0.0 && git push --tags`) triggers `.github/workflows/release.yml` to test and publish automatically to:
- **crates.io** (requires `CARGO_REGISTRY_TOKEN` secret)
- **npm** (`@mihrabhub/prayer-times`, requires `NPM_TOKEN` secret)
- **PyPI** (`mihrab-prayer`, requires `PYPI_API_TOKEN` secret)
- **GitHub Releases** (precompiled C/Dart FFI binaries `.dll`, `.so`, `.dylib` + `mihrab_prayer.h`)

## License
Licensed under the **Mihrab Calibration Engine License 1.0** — see [LICENSE](LICENSE) and [LICENSE_AR.md](LICENSE_AR.md).
