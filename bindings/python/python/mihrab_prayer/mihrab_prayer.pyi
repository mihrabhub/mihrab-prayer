# Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
# This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
# was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Types and documentation of the native module, for editors and type checkers. The same texts are the `///`
# comments in src/lib.rs (what `help()` shows); tests/test_stubs.py fails when the two differ.

from datetime import datetime as _datetime, timedelta as _timedelta
from os import PathLike
from datetime import datetime as _datetime
from os import PathLike
from datetime import datetime as _datetime
from os import PathLike
from typing import Any, Dict, List, Literal, Optional, Sequence, TextIO, Tuple, TypedDict, Union, final

_Method = Literal[
    "calibrated", "local_authority", "diyanet", "dum-rt", "takvim-izbih", "mwl", "isna", "egypt", "umm_al_qura",
    "karachi", "dubai", "qatar", "kuwait", "singapore", "turkey_diyanet", "moonsighting", "gulf", "france",
    "russia", "jakim", "kemenag", "tunisia", "algeria", "morocco", "portugal", "jordan",
]
_Madhhab = Literal["shafii", "maliki", "hanbali", "hanafi"]
_HighLatitude = Literal["angle_based", "one_seventh", "middle_of_the_night", "nearest_latitude", "none"]
_Rounding = Literal["nearest", "ceil", "floor", "none"]
_Shafaq = Literal["general", "ahmer", "abyad"]
_Midnight = Literal["maghrib_to_fajr", "maghrib_to_sunrise"]
_Places = Sequence[Union[Location, Tuple[Location, Rules], Tuple[Location, Optional[Rules]]]]

class _RoundingByPrayer(TypedDict, total=False):
    fajr: _Rounding
    sunrise: _Rounding
    dhuhr: _Rounding
    asr: _Rounding
    maghrib: _Rounding
    isha: _Rounding

class _MinutesByPrayer(TypedDict, total=False):
    fajr: float
    sunrise: float
    dhuhr: float
    asr: float
    maghrib: float
    isha: float

class _CountryCode(TypedDict):
    code: Union[str, Sequence[str]]

class _Country(_CountryCode, total=False):
    use: Union[_Method, Sequence[_Method]]
    fajr_angle: float
    isha_angle: float
    isha_interval: float
    ramadan_isha_interval: float
    maghrib_angle: float
    asr: Union[_Madhhab, float]
    high_latitude: _HighLatitude
    rounding: Union[_Rounding, _RoundingByPrayer]
    offsets: Union[float, _MinutesByPrayer]
    method_offsets: bool
    elevation: bool
    elevation_on_twilight: bool
    elevation_coeff: float
    sunrise_dip: float
    sunset_dip: float
    shafaq: _Shafaq
    midnight_rule: _Midnight

@final
class Location:
    """A place to compute prayer times for.

    Args:
        latitude: degrees, north positive (-90 to 90).
        longitude: degrees, east positive (-180 to 180).
        time_zone: IANA name, e.g. `"Africa/Casablanca"`.
        country_code: two-letter ISO code, e.g. `"MA"`. The official rules need it: without it only a method that
            covers every place (`"mwl"`) can be used.
        city_name: city name; a few official rules use it to recognise a city.
        ascii_name: the city name in Latin letters, used the same way.
        city_id: an identifier of your choice; not needed.
        elevation_m: height above sea level in metres; makes sunrise earlier and maghrib later.

    Raises:
        ValueError: a coordinate is out of range, or the country code does not exist.

    Example:
        >>> rabat = Location(34.0209, -6.8416, "Africa/Casablanca", country_code="MA")
    """

    def __init__(
        self,
        latitude: float,
        longitude: float,
        time_zone: str,
        country_code: Optional[str] = None,
        city_name: Optional[str] = None,
        ascii_name: Optional[str] = None,
        city_id: Optional[str] = None,
        elevation_m: float = 0.0,
    ) -> None: ...
    def qibla(self) -> Qibla:
        """Direction of the Kaaba from here and the distance to it."""
    @property
    def time_zone(self) -> str:
        """IANA time zone name."""
    @property
    def latitude(self) -> float:
        """Degrees, north positive."""
    @property
    def country_code(self) -> Optional[str]:
        """Two-letter ISO country code, or `None`."""
    @property
    def city_name(self) -> Optional[str]:
        """City name, or `None`."""
    @property
    def elevation_m(self) -> float:
        """Height above sea level in metres."""
    @property
    def longitude(self) -> float:
        """Degrees, east positive."""

@final
class Rules:
    """How prayer times are computed: which methods to use, and your own settings. Everything is optional.

    What you set is applied everywhere, on official rules too; what you leave out comes from the method that
    computes the place. Every setting can be read back under its own name (`rules.fajr_angle`); `None` means you
    did not set it. Rules never change: `change()` returns new ones.

    Args:
        use: a method's name, or a list in order: the first one that covers the place computes it. Names:
            `"calibrated"` (the official rule in the calibrated countries), `"local_authority"` (the model of the
            place's official body, where there is one), an authority (`"diyanet"`, `"dum-rt"`, `"takvim-izbih"`),
            or a method that covers every place (`"mwl"`, `"isna"`, `"egypt"`...; `methods()` lists them with
            their angles). Default: `["calibrated", "mwl"]`.
        countries: what differs in some countries: a dict, or a list of dicts, each with `"code"` (two letters or a
            list of them) and any of `use` and the settings below. What a country leaves out comes from the
            general settings.
        fajr_angle: degrees of the sun below the horizon at fajr (8 to 24).
        isha_angle: degrees of the sun below the horizon at isha (8 to 24), all year.
        isha_interval: isha this many minutes after maghrib, all year, instead of an angle. Not together with
            `isha_angle`.
        ramadan_isha_interval: the same in Ramadan only; the rest of the year keeps its angle or interval.
        maghrib_angle: degrees of the sun below the horizon at maghrib, instead of sunset.
        asr: `"shafii"`, `"maliki"`, `"hanbali"` (all three: a shadow of one length), `"hanafi"` (two), or a shadow
            length (0.5 to 3).
        high_latitude: what to do when the sun does not reach the fajr or isha angle: `"angle_based"`,
            `"one_seventh"`, `"middle_of_the_night"`, `"nearest_latitude"`, or `"none"` (no time).
        rounding: `"nearest"`, `"ceil"`, `"floor"` or `"none"` (keep the seconds), for all prayers or by prayer:
            `{"fajr": "ceil"}`.
        offsets: your minutes, always added to the result: a number for all six times, or by prayer:
            `{"fajr": 2, "isha": -1}`.
        method_offsets: `False` leaves out the minutes the method itself adds (precaution, temkin). They are used
            by default; `resolve(...).method_offsets` shows them.
        elevation: whether `Location.elevation_m` counts for sunrise and maghrib.
        elevation_on_twilight: whether it also counts for fajr and isha.
        elevation_coeff: horizon dip in degrees per square root of a metre.
        sunrise_dip: degrees of the sun's centre below the horizon at sunrise.
        sunset_dip: the same at sunset.
        shafaq: twilight of the `"moonsighting"` method's isha: `"general"`, `"ahmer"` (red) or `"abyad"` (white).
        midnight_rule: where the night ends, for its middle and last third: `"maghrib_to_fajr"` (default) or
            `"maghrib_to_sunrise"`.

    Raises:
        ValueError: an unknown name (the message lists the accepted ones) or a value that means nothing.

    Example:
        >>> rules = Rules(
        ...     use=["calibrated", "local_authority", "mwl"],
        ...     asr="hanafi",
        ...     offsets={"fajr": 2},
        ...     countries=[{"code": "FR", "use": "france"}, {"code": ["US", "CA"], "use": "isna"}],
        ... )
        >>> engine = PrayerEngine(rules)
    """

    def __init__(
        self,
        use: Optional[Union[_Method, Sequence[_Method]]] = None,
        *,
        countries: Optional[Union[_Country, Sequence[_Country]]] = None,
        fajr_angle: Optional[float] = None,
        isha_angle: Optional[float] = None,
        isha_interval: Optional[float] = None,
        ramadan_isha_interval: Optional[float] = None,
        maghrib_angle: Optional[float] = None,
        asr: Optional[Union[_Madhhab, float]] = None,
        high_latitude: Optional[_HighLatitude] = None,
        rounding: Optional[Union[_Rounding, _RoundingByPrayer]] = None,
        offsets: Optional[Union[float, _MinutesByPrayer]] = None,
        method_offsets: Optional[bool] = None,
        elevation: Optional[bool] = None,
        elevation_on_twilight: Optional[bool] = None,
        elevation_coeff: Optional[float] = None,
        sunrise_dip: Optional[float] = None,
        sunset_dip: Optional[float] = None,
        shafaq: Optional[_Shafaq] = None,
        midnight_rule: Optional[_Midnight] = None,
    ) -> None: ...
    def change(
        self,
        *,
        use: Optional[Union[_Method, Sequence[_Method]]] = ...,
        countries: Optional[Union[_Country, Sequence[_Country]]] = ...,
        fajr_angle: Optional[float] = ...,
        isha_angle: Optional[float] = ...,
        isha_interval: Optional[float] = ...,
        ramadan_isha_interval: Optional[float] = ...,
        maghrib_angle: Optional[float] = ...,
        asr: Optional[Union[_Madhhab, float]] = ...,
        high_latitude: Optional[_HighLatitude] = ...,
        rounding: Optional[Union[_Rounding, _RoundingByPrayer]] = ...,
        offsets: Optional[Union[float, _MinutesByPrayer]] = ...,
        method_offsets: Optional[bool] = ...,
        elevation: Optional[bool] = ...,
        elevation_on_twilight: Optional[bool] = ...,
        elevation_coeff: Optional[float] = ...,
        sunrise_dip: Optional[float] = ...,
        sunset_dip: Optional[float] = ...,
        shafaq: Optional[_Shafaq] = ...,
        midnight_rule: Optional[_Midnight] = ...,
    ) -> Rules:
        """These rules with some settings changed, by the names `Rules(...)` takes. A setting given here replaces the
        earlier one whole; `None` unsets it. The others stay.

        Example:
            >>> later = rules.change(fajr_angle=17, offsets=None)
        """
    def resolve(self, where: Union[Location, str]) -> Applied:
        """The rule in effect at a place, or in a country, with your settings applied. No time is computed.

        Args:
            where: a `Location`, or a two-letter country code. For a country, `exceptions` lists every region whose
                rule differs; for a place, its exception is applied and is the only one listed.

        Raises:
            ValueError: no method in `use` covers it, or the country code does not exist.
        """
    def to_dict(self) -> Dict[str, Any]:
        """What is set, as a dict; `Rules(**d)` makes the same rules."""
    def to_json(self) -> str:
        """The same as JSON text, to store it; `Rules.from_json` reads it back."""
    @staticmethod
    def from_json(text: str) -> Rules:
        """Rules from the JSON text `to_json()` wrote."""
    @property
    def isha_angle(self) -> Optional[float]:
        """Degrees of the sun below the horizon at isha, or `None`."""
    @property
    def high_latitude(self) -> Optional[_HighLatitude]:
        """What is done when the sun does not reach the angle, or `None`."""
    @property
    def method_offsets(self) -> Optional[bool]:
        """`False` when the method's own minutes are left out, or `None`."""
    @property
    def countries(self) -> List[Dict[str, Any]]:
        """What differs by country, as a list of dicts."""
    @property
    def elevation(self) -> Optional[bool]:
        """Whether elevation counts, or `None`."""
    @property
    def sunrise_dip(self) -> Optional[float]:
        """Degrees of the sun's centre below the horizon at sunrise, or `None`."""
    @property
    def rounding(self) -> Optional[Dict[str, _Rounding]]:
        """Rounding by prayer, for the prayers set, or `None`."""
    @property
    def offsets(self) -> Optional[Dict[str, float]]:
        """Your minutes by prayer, for the prayers set, or `None`."""
    @property
    def ramadan_isha_interval(self) -> Optional[float]:
        """The same in Ramadan only, or `None`."""
    @property
    def use(self) -> List[_Method]:
        """The methods to use, in order."""
    @property
    def sunset_dip(self) -> Optional[float]:
        """The same at sunset, or `None`."""
    @property
    def fajr_angle(self) -> Optional[float]:
        """Degrees of the sun below the horizon at fajr, or `None` when not set."""
    @property
    def elevation_coeff(self) -> Optional[float]:
        """Horizon dip in degrees per square root of a metre, or `None`."""
    @property
    def shafaq(self) -> Optional[_Shafaq]:
        """Twilight of the `"moonsighting"` method's isha, or `None`."""
    @property
    def asr(self) -> Optional[Union[Literal["shafii", "hanafi"], float]]:
        """`"shafii"`, `"hanafi"`, a shadow length, or `None`."""
    @property
    def elevation_on_twilight(self) -> Optional[bool]:
        """Whether elevation counts for fajr and isha, or `None`."""
    @property
    def midnight_rule(self) -> Optional[_Midnight]:
        """Where the night ends, or `None`."""
    @property
    def isha_interval(self) -> Optional[float]:
        """Isha this many minutes after maghrib, or `None`."""
    @property
    def maghrib_angle(self) -> Optional[float]:
        """Degrees of the sun below the horizon at maghrib, or `None` (sunset)."""
    def __eq__(self, other: object) -> bool: ...

@final
class Applied:
    """The rule in effect at a place or in a country: the method that covers it, with your settings applied. Made by
    `Rules.resolve` and `PreparedLocation.applied`.

    It describes the rule and is not a full recipe: official rules also have details no parameter shows, such as
    the reference points of Malaysia's zones.
    """

    def to_dict(self) -> Dict[str, Any]:
        """Everything, as a dict."""
    def to_json(self) -> str:
        """Everything, as JSON text."""
    @property
    def sunrise_dip(self) -> float:
        """Degrees of the sun's centre below the horizon at sunrise, before elevation."""
    @property
    def isha_interval(self) -> Optional[float]:
        """Minutes from maghrib to isha, or `None`."""
    @property
    def offsets(self) -> Dict[str, float]:
        """Your minutes for each prayer."""
    @property
    def isha_angle(self) -> Optional[float]:
        """The same at isha; `None` when isha is an interval."""
    @property
    def ramadan_method_offset(self) -> float:
        """Minutes the method adds in Ramadan to maghrib, and to an isha counted from it."""
    @property
    def shafaq(self) -> Optional[_Shafaq]:
        """Twilight of the `"moonsighting"` method's isha; `None` for other methods."""
    @property
    def sunset_dip(self) -> float:
        """The same at sunset."""
    @property
    def custom(self) -> List[str]:
        """The names of the settings you set yourself."""
    @property
    def asr(self) -> Union[Literal["shafii", "hanafi"], float]:
        """`"shafii"` (a shadow of one length), `"hanafi"` (two), or a shadow length."""
    @property
    def maghrib_angle(self) -> Optional[float]:
        """Degrees of the sun below the horizon at maghrib; `None`: sunset."""
    @property
    def method_offsets(self) -> Dict[str, float]:
        """The method's own minutes for each prayer."""
    @property
    def midnight_rule(self) -> _Midnight:
        """Where the night ends."""
    @property
    def ramadan_isha_interval(self) -> Optional[float]:
        """The same in Ramadan when it differs, or `None`."""
    @property
    def method(self) -> str:
        """What computes the place: `"calibrated"`, an authority (`"diyanet"`) or a method (`"mwl"`)."""
    @property
    def high_latitude(self) -> _HighLatitude:
        """What is done when the sun does not reach the angle."""
    @property
    def rounding(self) -> Dict[str, _Rounding]:
        """Rounding of each prayer."""
    @property
    def country(self) -> Optional[str]:
        """Two-letter country code, or `None`."""
    @property
    def fixed(self) -> Dict[str, str]:
        """Times that are the same all year, by prayer."""
    @property
    def exceptions(self) -> List[RegionRule]:
        """For a country: every region whose rule differs. For a place: the one applied there, if any."""
    @property
    def elevation(self) -> bool:
        """Whether the place's elevation counts."""
    @property
    def fajr_angle(self) -> float:
        """Degrees of the sun below the horizon at fajr."""
    def __eq__(self, other: object) -> bool: ...

@final
class RegionRule:
    """A region whose rule differs from its country's."""

    @property
    def name(self) -> str:
        """The region's or city's name in English."""
    @property
    def method(self) -> Optional[str]:
        """The method used there when it is another one, or `None`."""
    @property
    def changes(self) -> Dict[str, Any]:
        """What differs there, with its value there, by the names of `Applied`. Official rules may also give
        `reference` (the point the authority computes from), `solar_year` (the year whose sun it uses; `None`: the
        day's own), `elevation_m` and `seasonal_minutes`.
        """
    @property
    def name_ar(self) -> Optional[str]:
        """Its official name in Arabic, or `None`."""

@final
class PrayerInstant:
    """One prayer's time. `str(day.fajr)` is `day.fajr.time24`. `a - b` is a `timedelta`; `a < b` and `a == b` compare the
    moments. Without a time (`"--:--"`), `-` and `<` raise `ValueError`."""

    def __sub__(self, other: PrayerInstant) -> _timedelta: ...
    def __lt__(self, other: PrayerInstant) -> bool: ...
    def __le__(self, other: PrayerInstant) -> bool: ...
    def __gt__(self, other: PrayerInstant) -> bool: ...
    def __ge__(self, other: PrayerInstant) -> bool: ...
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

    @property
    def time_hms(self) -> str:
        """Local time `"HH:MM:SS"`, or `"--:--:--"` when there is none."""
    @property
    def datetime(self) -> Optional[_datetime]:
        """A `datetime` in the place's local time, with its offset from UTC; `None` when there is no time."""
    @property
    def timestamp_ms(self) -> Optional[int]:
        """Unix time in milliseconds (UTC), or `None`."""
    @property
    def time24(self) -> str:
        """Local time `"HH:MM"`, or `"--:--"` when there is none (polar day or night)."""
    @property
    def minutes(self) -> Optional[float]:
        """Minutes after the local midnight that begins `day.date` (1440 or more: after the next midnight), or `None`."""

@final
class PrayerDay:
    """The prayer times of one day at one place."""

    def imsak(self, minutes: float) -> PrayerInstant:
        """An imsak time, `minutes` before fajr: from 0 to 20, and the sign does not matter (`-10` is `10`). It is for
        products that show such a time; the fast begins at fajr.
        """
    def to_dict(self) -> Dict[str, Any]:
        """A dict with `date`, `time_zone`, `is_ramadan` and the six times as `"HH:MM"`."""
    @property
    def sunrise(self) -> PrayerInstant:
        """Sunrise (the end of fajr's time)."""
    @property
    def asr(self) -> PrayerInstant:
        """Asr."""
    @property
    def is_ramadan(self) -> bool:
        """Whether the day is in Ramadan."""
    @property
    def fajr(self) -> PrayerInstant:
        """Fajr."""
    @property
    def time_zone(self) -> str:
        """IANA time zone name of the times."""
    @property
    def isha(self) -> PrayerInstant:
        """Isha."""
    @property
    def time_hms(self) -> Tuple[str, str, str, str, str, str]:
        """The six times in the same order, as `"HH:MM:SS"`."""
    @property
    def source(self) -> Literal["calibrated", "astronomical", "authority"]:
        """What computed the day: `"calibrated"` (a country's official rule), `"astronomical"` (a method such as
        `"mwl"`) or `"authority"`. `PreparedLocation.applied` tells more.
        """
    @property
    def time24(self) -> Tuple[str, str, str, str, str, str]:
        """The six times in the same order, as `"HH:MM"`: `fajr, sunrise, dhuhr, asr, maghrib, isha = day.time24`."""
    @property
    def maghrib(self) -> PrayerInstant:
        """Maghrib."""
    @property
    def times(self) -> Tuple[PrayerInstant, PrayerInstant, PrayerInstant, PrayerInstant, PrayerInstant, PrayerInstant]:
        """The six times in order: fajr, sunrise, dhuhr, asr, maghrib, isha."""
    @property
    def dhuhr(self) -> PrayerInstant:
        """Dhuhr."""
    @property
    def authority(self) -> Optional[str]:
        """The authority that computed this day (e.g. `"dum-rt"`), or `None`."""
    @property
    def date(self) -> str:
        """`"YYYY-MM-DD"`."""

@final
class Night:
    """One night, from maghrib to the next day's fajr (or sunrise, by `midnight_rule`)."""

    @property
    def middle(self) -> PrayerInstant:
        """The middle of the night."""
    @property
    def date(self) -> str:
        """`"YYYY-MM-DD"`: the day whose maghrib begins the night."""
    @property
    def end(self) -> PrayerInstant:
        """The next day's fajr (or sunrise)."""
    @property
    def start(self) -> PrayerInstant:
        """Maghrib of that day."""
    @property
    def last_third(self) -> PrayerInstant:
        """The start of the last third of the night."""
    @property
    def duration_minutes(self) -> float:
        """Length of the night in minutes."""

@final
class Comparison:
    """How computed times compare with a published table. `print(report)` shows it as text."""

    def to_dict(self) -> Dict[str, Any]:
        """Everything, as a dict."""
    @property
    def within_1(self) -> float:
        """Percent of the times within one minute."""
    @property
    def times(self) -> int:
        """Times compared."""
    @property
    def worst(self) -> List[Dict[str, Any]]:
        """The ten largest differences, largest first: a list of dicts with `date`, `prayer`, `table`, `computed` and
        `diff` (computed minus table, in minutes).
        """
    @property
    def days(self) -> int:
        """Days in the table."""
    @property
    def not_computed(self) -> int:
        """Times in the table for which nothing was computed (polar day or night). They count as not equal."""
    @property
    def prayers(self) -> List[Dict[str, Any]]:
        """Each prayer of the table: a list of dicts with `prayer`, `times`, `exact`, `within_1`, `max_diff` and
        `mean_diff` (positive: the computed times are later).
        """
    @property
    def exact(self) -> float:
        """Percent of the times equal to the minute."""
    @property
    def max_diff(self) -> int:
        """Largest difference in minutes, either way."""

@final
class PreparedLocation:
    """A place made ready once, for computing many days fast. Made by `PrayerEngine.prepare`. It never changes:
    `with_rules` returns another one.
    """

    def with_rules(self, rules: Rules) -> PreparedLocation:
        """The same place prepared with other rules. This one does not change."""
    def day(self, year: int, month: int, day: int) -> PrayerDay:
        """The times of one day."""
    def day_str(self, date: str) -> PrayerDay:
        """The times of one day, from `"YYYY-MM-DD"`."""
    def month(self, year: int, month: int) -> List[PrayerDay]:
        """Every day of a month."""
    def year(self, year: int) -> List[PrayerDay]:
        """Every day of a year."""
    def range(self, start: str, end: str) -> List[PrayerDay]:
        """Every day from `start` to `end`, both `"YYYY-MM-DD"` and both included."""
    def night(self, year: int, month: int, day: int) -> Night:
        """The night that begins at this day's maghrib: its middle and its last third."""
    def night_at(self, moment: Union[_datetime, float]) -> Night:
        """The night in progress at a moment, or the coming one during the day. After midnight it is the night that
        began the evening before.

        Args:
            moment: a `datetime` with a time zone, e.g. `datetime.now(timezone.utc)`, or Unix time in milliseconds.
        """
    def compare(self, table: Union[str, PathLike[str], TextIO]) -> Comparison:
        """Compares these times with a published table and returns a report. Nothing is changed by it.

        Args:
            table: path of a CSV file, or an open one. The first line names the columns:
                `date,fajr,sunrise,dhuhr,asr,maghrib,isha` (in any order; prayers may be missing). Dates are
                `YYYY-MM-DD`, times are 24-hour `HH:MM`.

        Raises:
            ValueError: the table cannot be read; the message names the line.
        """
    @property
    def rules(self) -> Rules:
        """The rules this place was prepared with."""
    @property
    def location(self) -> Location:
        """The place."""
    @property
    def applied(self) -> Applied:
        """The rule in effect here: the method used, with your settings applied."""

@final
class PrayerEngine:
    """Computes prayer times. Make one and keep it: it is safe to use from several threads.

    Args:
        rules: the default rules (`Rules()` when left out).

    Example:
        >>> engine = PrayerEngine()
        >>> rabat = Location(34.0209, -6.8416, "Africa/Casablanca", country_code="MA")
        >>> day = engine.day(rabat, 2026, 12, 15)
        >>> fajr, sunrise, dhuhr, asr, maghrib, isha = day.time24
    """

    def __init__(self, rules: Optional[Rules] = None) -> None: ...
    def set_rules(self, rules: Rules) -> None:
        """Replaces the default rules (safe while other threads compute). Places prepared before keep theirs."""
    def is_current(self, prepared: PreparedLocation) -> bool:
        """Whether `prepared` was prepared with rules equal to the current default rules."""
    def prepare(self, location: Location, rules: Optional[Rules] = None) -> PreparedLocation:
        """Makes a place ready once, to compute many days faster. It keeps the rules it was made with; for others use
        its `with_rules`.

        Args:
            location: the place.
            rules: rules for this place, instead of the engine's defaults.
        """
    def day(self, location: Location, year: int, month: int, day: int) -> PrayerDay:
        """The times of one day at a place."""
    def day_str(self, location: Location, date: str) -> PrayerDay:
        """The times of one day at a place, from `"YYYY-MM-DD"`."""
    def month(self, location: Location, year: int, month: int) -> List[PrayerDay]:
        """Every day of a month at a place."""
    def year(self, location: Location, year: int) -> List[PrayerDay]:
        """Every day of a year at a place."""
    def range(self, location: Location, start: str, end: str) -> List[PrayerDay]:
        """Every day from `start` to `end`, both `"YYYY-MM-DD"` and both included."""
    def batch_day(self, locations: _Places, year: int, month: int, day: int) -> List[PrayerDay]:
        """One day for many places, on all CPU cores; results in the order of `locations`.

        Args:
            locations: each item is a `Location`, or `(Location, Rules)` to give a place its own rules instead of
                the engine's defaults.
        """
    def batch_month(self, locations: _Places, year: int, month: int) -> List[List[PrayerDay]]:
        """A month for many places, on all CPU cores: one list of days per place. Takes the same `locations` as
        `batch_day`.
        """
    def batch_year(self, locations: _Places, year: int) -> List[List[PrayerDay]]:
        """A year for many places, on all CPU cores: one list of days per place. Takes the same `locations` as
        `batch_day`.
        """
    def batch_range(self, locations: _Places, start: str, end: str) -> List[List[PrayerDay]]:
        """Every day from `start` to `end` (`"YYYY-MM-DD"`, included) for many places, on all CPU cores. Takes the same
        `locations` as `batch_day`.
        """
    @property
    def rules(self) -> Rules:
        """The engine's current default rules."""

@final
class Qibla:
    """Direction of the Kaaba and the distance to it."""

    @property
    def distance_km(self) -> float:
        """Kilometres along the great circle."""
    @property
    def bearing_deg(self) -> float:
        """Degrees clockwise from true north."""

@final
class SolarPosition:
    """Where the sun is, seen from a place."""

    @property
    def declination_deg(self) -> float:
        """Declination in degrees."""
    @property
    def altitude_deg(self) -> float:
        """Degrees above the horizon (negative: below)."""
    @property
    def hour_angle_deg(self) -> float:
        """Hour angle in degrees."""

def by_month(days: Sequence[PrayerDay]) -> List[List[PrayerDay]]:
    """Splits days into months: a list with one list of days per month, in order. The days are the same objects.

    Args:
        days: what `year()`, `month()` or `range()` returned.

    Raises:
        ValueError: the list is empty.

    Example:
        >>> for month in by_month(calc.year(2026)):
        ...     print(month[0].date, len(month))
    """

def methods() -> List[Dict[str, Any]]:
    """Every method `use` accepts, with its angles: a list of dicts with `name`, `kind` (`"official"`, `"authority"` or
    `"preset"`), `fajr_angle`, `isha_angle`, `isha_interval` and `ramadan_isha_interval`. `None`: it depends on the
    place, or does not apply.
    """

def authority_ids() -> List[str]:
    """Ids of the authorities with a model of their own (e.g. `"diyanet"`, `"dum-rt"`, `"takvim-izbih"`)."""

def default_authority(country_code: str, latitude: float, longitude: float) -> Optional[str]:
    """The authority `"local_authority"` means at a place, or `None`."""

def qibla(latitude: float, longitude: float) -> Qibla:
    """Direction of the Kaaba from a point and the distance to it. `Location.qibla()` does the same for a place."""

def solar_position(moment: Union[_datetime, float], latitude: float, longitude: float) -> SolarPosition:
    """Where the sun is at a moment: a `datetime` with a time zone, or Unix time in milliseconds."""

def calibrated_countries() -> List[str]:
    """ISO codes of the countries with a calibrated official rule."""

def is_calibrated_country(code: str) -> bool:
    """Whether a country has a calibrated official rule, e.g. `"MA"`."""

def engine_version() -> str:
    """Version of the engine, e.g. `"3.0.0"`."""

def rules_version() -> str:
    """Date of the calibrated country rules, ISO 8601."""
