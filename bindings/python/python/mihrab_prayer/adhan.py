"""Drop-in ``adhanpy``-compatible adapter backed by Mihrab's Rust engine.

Existing ``adhanpy`` code can migrate in one line::

    # Before:
    # from adhanpy.PrayerTimes import PrayerTimes
    # from adhanpy.calculation import CalculationMethod

    # After:
    from mihrab_prayer.adhan import PrayerTimes, CalculationMethod

Pass ``country_code="MA"`` (or ``CalculationMethod.CALIBRATED``) to enable
Mihrab's official 23-country calibration rules on top of the familiar API.
"""

from __future__ import annotations

import json
from dataclasses import dataclass
from datetime import date as _date, datetime, timezone
from enum import Enum
from typing import Optional, Tuple, Union
from zoneinfo import ZoneInfo

from .mihrab_prayer import CalculationConfig, Location, PrayerEngine


class CalculationMethod(Enum):
    NONE = "none"
    CALIBRATED = "calibrated"
    MUSLIM_WORLD_LEAGUE = "mwl"
    EGYPTIAN = "egypt"
    KARACHI = "karachi"
    UMM_AL_QURA = "umm_al_qura"
    DUBAI = "dubai"
    MOON_SIGHTING_COMMITTEE = "moonsighting"
    NORTH_AMERICA = "isna"
    KUWAIT = "kuwait"
    QATAR = "qatar"
    SINGAPORE = "singapore"
    UOIF = "france"
    TURKEY_DIYANET = "turkey_diyanet"
    GULF = "gulf"
    RUSSIA = "russia"


class Madhab(Enum):
    SHAFI = "shafii"
    HANAFI = "hanafi"


class HighLatitudeRule(Enum):
    NONE = "none"
    MIDDLE_OF_THE_NIGHT = "middle_of_the_night"
    SEVENTH_OF_THE_NIGHT = "one_seventh"
    TWILIGHT_ANGLE = "angle_based"
    NEAREST_LATITUDE = "nearest_latitude"


@dataclass
class PrayerAdjustments:
    fajr: int = 0
    sunrise: int = 0
    dhuhr: int = 0
    asr: int = 0
    maghrib: int = 0
    isha: int = 0

    def _is_zero(self) -> bool:
        return (
            self.fajr == 0
            and self.sunrise == 0
            and self.dhuhr == 0
            and self.asr == 0
            and self.maghrib == 0
            and self.isha == 0
        )


class CalculationParameters:
    def __init__(
        self,
        method: Optional[CalculationMethod] = None,
        adjustments: Optional[PrayerAdjustments] = None,
        method_adjustments: Optional[PrayerAdjustments] = None,
        isha_interval: int = 0,
        fajr_angle: float = 0.0,
        isha_angle: float = 0.0,
        madhab: Madhab = Madhab.SHAFI,
        high_latitude_rule: HighLatitudeRule = HighLatitudeRule.MIDDLE_OF_THE_NIGHT,
    ) -> None:
        self.method = method
        self.adjustments = adjustments or PrayerAdjustments()
        self.method_adjustments = method_adjustments or PrayerAdjustments()
        self.isha_interval = isha_interval
        self.fajr_angle = fajr_angle
        self.isha_angle = isha_angle
        self.madhab = madhab
        self.high_latitude_rule = high_latitude_rule


_ENGINE_CACHE: dict[tuple, PrayerEngine] = {}


def _build_engine(
    calculation_method: Optional[CalculationMethod],
    params: Optional[CalculationParameters],
    has_country_code: bool,
) -> PrayerEngine:
    method = (params.method if params is not None else None) or calculation_method
    adj = params.adjustments if params is not None else PrayerAdjustments()
    madj = params.method_adjustments if params is not None else PrayerAdjustments()
    madhab = params.madhab if params is not None else Madhab.SHAFI
    hlr = params.high_latitude_rule if params is not None else HighLatitudeRule.MIDDLE_OF_THE_NIGHT
    fajr_angle = params.fajr_angle if params is not None else 0.0
    isha_angle = params.isha_angle if params is not None else 0.0
    isha_interval = params.isha_interval if params is not None else 0

    key = (
        method,
        has_country_code,
        madhab,
        hlr,
        fajr_angle,
        isha_angle,
        isha_interval,
        (adj.fajr, adj.sunrise, adj.dhuhr, adj.asr, adj.maghrib, adj.isha),
        (madj.fajr, madj.sunrise, madj.dhuhr, madj.asr, madj.maghrib, madj.isha),
    )
    cached = _ENGINE_CACHE.get(key)
    if cached is not None:
        return cached

    if method == CalculationMethod.CALIBRATED or (method is None and has_country_code):
        mode = "auto"
        preset = None
    else:
        mode = "astronomical"
        preset = (
            method.value
            if method is not None and method not in (CalculationMethod.NONE, CalculationMethod.CALIBRATED)
            else None
        )

    has_offsets = not adj._is_zero() or not madj._is_zero()
    if has_offsets:
        # Use JSON config path only when custom per-prayer adjustments are provided.
        base_cfg = CalculationConfig(
            mode=mode,
            preset=preset,
            fajr_angle=fajr_angle if fajr_angle > 0 else None,
            isha_angle=isha_angle if isha_angle > 0 else None,
            isha_interval_min=float(isha_interval) if isha_interval > 0 else None,
            asr_madhhab=madhab.value,
            high_latitude=hlr.value,
        )
        # Apply adjustments through CalculationConfig.from_json cleanly.
        cfg_dict = {
            "mode": "Auto" if mode == "auto" else "AstronomicalOnly",
            "fajr_angle": fajr_angle if fajr_angle > 0 else 18.0,
            "isha_angle": isha_angle if isha_angle > 0 else 17.0,
            "isha_interval_min": float(isha_interval) if isha_interval > 0 else None,
            "asr_madhhab": "Hanafi" if madhab == Madhab.HANAFI else "Shafii",
            "offsets": {
                "fajr": float(adj.fajr + madj.fajr),
                "sunrise": float(adj.sunrise + madj.sunrise),
                "dhuhr": float(adj.dhuhr + madj.dhuhr),
                "asr": float(adj.asr + madj.asr),
                "maghrib": float(adj.maghrib + madj.maghrib),
                "isha": float(adj.isha + madj.isha),
            },
        }
        del base_cfg
        cfg = CalculationConfig.from_json(json.dumps(cfg_dict))
    else:
        cfg = CalculationConfig(
            mode=mode,
            preset=preset,
            fajr_angle=fajr_angle if fajr_angle > 0 else None,
            isha_angle=isha_angle if isha_angle > 0 else None,
            isha_interval_min=float(isha_interval) if isha_interval > 0 else None,
            asr_madhhab=madhab.value,
            high_latitude=hlr.value,
        )

    engine = PrayerEngine(cfg)
    _ENGINE_CACHE[key] = engine
    return engine


def _to_datetime(timestamp_ms: Optional[int], tz: Optional[ZoneInfo]) -> Optional[datetime]:
    if timestamp_ms is None:
        return None
    dt = datetime.fromtimestamp(timestamp_ms / 1000.0, tz=timezone.utc)
    return dt.astimezone(tz) if tz is not None else dt


class PrayerTimes:
    """``adhanpy``-compatible prayer-time calculator backed by Mihrab's Rust core."""

    def __init__(
        self,
        coordinates: Tuple[float, float],
        date: Union[_date, datetime],
        calculation_method: Optional[CalculationMethod] = None,
        calculation_parameters: Optional[CalculationParameters] = None,
        time_zone: Optional[Union[ZoneInfo, str]] = None,
        *,
        country_code: Optional[str] = None,
        city_name: Optional[str] = None,
        elevation_m: float = 0.0,
    ) -> None:
        lat, lng = coordinates
        if isinstance(time_zone, ZoneInfo):
            tz_obj: Optional[ZoneInfo] = time_zone
            tz_name = time_zone.key
        elif isinstance(time_zone, str) and time_zone.strip():
            tz_name = time_zone.strip()
            tz_obj = ZoneInfo(tz_name)
        else:
            tz_name = "UTC"
            tz_obj = ZoneInfo("UTC")

        engine = _build_engine(
            calculation_method,
            calculation_parameters,
            has_country_code=bool(country_code),
        )
        loc = Location(
            float(lat),
            float(lng),
            tz_name,
            country_code=country_code,
            city_name=city_name,
            elevation_m=elevation_m,
        )
        day = engine.day(loc, date.year, date.month, date.day)
        self.day = day
        self.time_zone = tz_obj
        self.fajr = _to_datetime(day.fajr.timestamp_ms, tz_obj)
        self.sunrise = _to_datetime(day.sunrise.timestamp_ms, tz_obj)
        self.dhuhr = _to_datetime(day.dhuhr.timestamp_ms, tz_obj)
        self.asr = _to_datetime(day.asr.timestamp_ms, tz_obj)
        self.maghrib = _to_datetime(day.maghrib.timestamp_ms, tz_obj)
        self.isha = _to_datetime(day.isha.timestamp_ms, tz_obj)

    def __repr__(self) -> str:
        return (
            f"PrayerTimes(fajr={self.day.fajr.time24!r}, sunrise={self.day.sunrise.time24!r}, "
            f"dhuhr={self.day.dhuhr.time24!r}, asr={self.day.asr.time24!r}, "
            f"maghrib={self.day.maghrib.time24!r}, isha={self.day.isha.time24!r})"
        )


__all__ = [
    "CalculationMethod",
    "CalculationParameters",
    "HighLatitudeRule",
    "Madhab",
    "PrayerAdjustments",
    "PrayerTimes",
]
