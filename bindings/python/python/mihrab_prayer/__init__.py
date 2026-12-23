# Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
# This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
# was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

from .mihrab_prayer import *  # noqa: F401, F403

__doc__ = mihrab_prayer.__doc__  # noqa: F405


# The names the library accepts, as constants. Each one is plain text: Madhhab.HANAFI == "hanafi", and the text
# itself is accepted everywhere.


class Method:
    """Names for `use`. `Method.ALL` is all of them; `methods()` gives their angles."""

    CALIBRATED = "calibrated"
    LOCAL_AUTHORITY = "local_authority"
    DIYANET = "diyanet"
    DUM_RT = "dum-rt"
    TAKVIM_IZBIH = "takvim-izbih"
    MWL = "mwl"
    ISNA = "isna"
    EGYPT = "egypt"
    UMM_AL_QURA = "umm_al_qura"
    KARACHI = "karachi"
    DUBAI = "dubai"
    QATAR = "qatar"
    KUWAIT = "kuwait"
    SINGAPORE = "singapore"
    TURKEY_DIYANET = "turkey_diyanet"
    MOONSIGHTING = "moonsighting"
    GULF = "gulf"
    FRANCE = "france"
    RUSSIA = "russia"
    JAKIM = "jakim"
    KEMENAG = "kemenag"
    TUNISIA = "tunisia"
    ALGERIA = "algeria"
    MOROCCO = "morocco"
    PORTUGAL = "portugal"
    JORDAN = "jordan"
    ALL = (
        CALIBRATED, LOCAL_AUTHORITY, DIYANET, DUM_RT, TAKVIM_IZBIH, MWL,
        ISNA, EGYPT, UMM_AL_QURA, KARACHI, DUBAI, QATAR,
        KUWAIT, SINGAPORE, TURKEY_DIYANET, MOONSIGHTING, GULF, FRANCE,
        RUSSIA, JAKIM, KEMENAG, TUNISIA, ALGERIA, MOROCCO,
        PORTUGAL, JORDAN,
    )


class Madhhab:
    """Names for `asr`. The first three are the same time: a shadow of one length."""

    SHAFII = "shafii"
    MALIKI = "maliki"
    HANBALI = "hanbali"
    HANAFI = "hanafi"


class HighLatitude:
    """Names for `high_latitude`."""

    ANGLE_BASED = "angle_based"
    ONE_SEVENTH = "one_seventh"
    MIDDLE_OF_THE_NIGHT = "middle_of_the_night"
    NEAREST_LATITUDE = "nearest_latitude"
    NONE = "none"


class Rounding:
    """Names for `rounding`."""

    NEAREST = "nearest"
    CEIL = "ceil"
    FLOOR = "floor"
    NONE = "none"


class Shafaq:
    """Names for `shafaq`."""

    GENERAL = "general"
    AHMER = "ahmer"
    ABYAD = "abyad"


class Midnight:
    """Names for `midnight_rule`."""

    MAGHRIB_TO_FAJR = "maghrib_to_fajr"
    MAGHRIB_TO_SUNRISE = "maghrib_to_sunrise"
