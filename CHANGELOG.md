# Changelog

## 1.0.1

- High-latitude rules `AngleBased`, `OneSeventhOfTheNight` and `MiddleOfTheNight` now cap the time as in
  PrayTimes: fajr is never farther from sunrise (isha from maghrib) than the rule's share of the night. Before,
  the rule was used only once the sun stopped reaching the angle, so the times jumped on that day.
- Night length for these rules is measured from the actual sunset to the actual sunrise (previous sunset for
  fajr, next sunrise for isha) instead of reusing the same day's sunrise.
- New tests: Stockholm from March to October, and no change at normal latitudes.

## 1.0.0

- First release.
