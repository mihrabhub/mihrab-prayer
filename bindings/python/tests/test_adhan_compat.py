"""Regression tests for the adhanpy-compatible adapter (mihrab_prayer.adhan).

Run with pytest, or directly: python tests/test_adhan_compat.py
"""

import datetime as _dt

from mihrab_prayer import adhan as A
from mihrab_prayer.adhan import (
    CalculationMethod,
    CalculationParameters,
    HighLatitudeRule,
    PrayerAdjustments,
    PrayerTimes,
)

DATE = _dt.date(2026, 6, 21)
PRAYERS = ("fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha")
CITIES = {
    "Dubai": ((25.2048, 55.2708), "Asia/Dubai", CalculationMethod.DUBAI),
    "Makkah": ((21.4225, 39.8262), "Asia/Riyadh", CalculationMethod.UMM_AL_QURA),
    "Fes": ((34.0331, -5.0003), "Africa/Casablanca", CalculationMethod.MUSLIM_WORLD_LEAGUE),
    "Oslo": ((59.91, 10.75), "Europe/Oslo", CalculationMethod.MUSLIM_WORLD_LEAGUE),
}


def _ms(pt):
    return [getattr(pt, p).timestamp() for p in PRAYERS]


def _delta_min(a, b):
    return [round((y - x) / 60) for x, y in zip(_ms(a), _ms(b))]


def test_adjustment_changes_only_its_prayer():
    """A one-minute asr adjustment must not drop the method's preset, offsets or high-latitude rule."""
    A.use_calibrated(False)
    rules = (HighLatitudeRule.MIDDLE_OF_THE_NIGHT, HighLatitudeRule.SEVENTH_OF_THE_NIGHT)
    for rule in rules:
        for name, (coords, tz, method) in CITIES.items():
            base = PrayerTimes(coords, DATE, calculation_parameters=CalculationParameters(
                method=method, high_latitude_rule=rule), time_zone=tz)
            adj = PrayerTimes(coords, DATE, calculation_parameters=CalculationParameters(
                method=method, high_latitude_rule=rule,
                adjustments=PrayerAdjustments(asr=1)), time_zone=tz)
            assert _delta_min(base, adj) == [0, 0, 0, 1, 0, 0], (name, rule)


def test_explicit_method_adjustments_replace_builtin_ones():
    A.use_calibrated(False)
    coords, tz, method = CITIES["Dubai"]
    plain = PrayerTimes(coords, DATE, calculation_parameters=CalculationParameters(
        method=CalculationMethod.MUSLIM_WORLD_LEAGUE, fajr_angle=18.2, isha_angle=18.2), time_zone=tz)
    explicit = PrayerTimes(coords, DATE, calculation_parameters=CalculationParameters(
        method=CalculationMethod.MUSLIM_WORLD_LEAGUE, fajr_angle=18.2, isha_angle=18.2,
        method_adjustments=PrayerAdjustments(sunrise=-3, dhuhr=3, asr=3, maghrib=3)), time_zone=tz)
    assert _delta_min(plain, explicit) == [0, -3, 3, 3, 3, 0]


def test_use_calibrated_overrides_method_inside_parameters():
    try:
        for name, (coords, tz, method) in CITIES.items():
            A.use_calibrated(False)
            legacy = PrayerTimes(coords, DATE, calculation_method=method, time_zone=tz)
            A.use_calibrated(True)
            via_method = PrayerTimes(coords, DATE, calculation_method=method, time_zone=tz)
            via_params = PrayerTimes(coords, DATE, calculation_parameters=CalculationParameters(
                method=method), time_zone=tz)
            assert _ms(via_method) == _ms(via_params), name
            if tz in A._TZ_TO_COUNTRY:
                assert _ms(via_params) != _ms(legacy), name
            else:
                assert _ms(via_params) == _ms(legacy), name
    finally:
        A.use_calibrated(False)


def test_adjustment_on_top_of_calibration():
    try:
        A.use_calibrated(True)
        for name, (coords, tz, method) in CITIES.items():
            if tz not in A._TZ_TO_COUNTRY:
                continue
            base = PrayerTimes(coords, DATE, calculation_method=method, time_zone=tz)
            adj = PrayerTimes(coords, DATE, calculation_parameters=CalculationParameters(
                method=method, adjustments=PrayerAdjustments(asr=1)), time_zone=tz)
            assert _delta_min(base, adj) == [0, 0, 0, 1, 0, 0], name
    finally:
        A.use_calibrated(False)


if __name__ == "__main__":
    for fn in list(globals().values()):
        if callable(fn) and getattr(fn, "__name__", "").startswith("test_"):
            fn()
            print("ok", fn.__name__)
