## 1.1.0

- One license source: the repository root `LICENSE` and `LICENSE_AR.md`. Every package (crates.io, PyPI, npm,
  pub.dev, Kotlin, Swift and the C libraries) now ships both files, identical to the root ones; the stale copies
  in the Python and npm packages are gone.
- The release stops if any license copy is committed, a manifest points elsewhere, the versions differ, or a
  built package lacks the license or carries a different one (`scripts/license.py`).
- Python package builds again (1.0.9 did not reach PyPI because of a name clash in the bindings).

## 1.0.9

- Initial `pub.dev` release of `mihrab_prayer` (Dart/Flutter FFI wrapper over the `mihrab-prayer` Rust core).
- Supports calibrated prayer times for 23 countries, full global astronomical solver, Qibla bearing, solar position, batch calculations, `engineVersion()`, and `rulesVersion()`.
