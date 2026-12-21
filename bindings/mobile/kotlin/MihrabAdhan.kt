// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

package com.mihrabhub.prayer.adhan

import uniffi.mihrab_prayer_mobile.*
import java.time.Instant
import java.time.ZoneId
import java.util.Date
import java.util.concurrent.ConcurrentHashMap

/**
 * Drop-in `adhan-java` / `adhan-kotlin` compatibility layer backed by Mihrab's Rust engine.
 *
 * Existing apps using `com.batoulapps.adhan` can switch imports and optionally call
 * `MihrabAdhan.useCalibrated(true)` once at startup to activate official 23-country calibration
 * across every `PrayerTimes(...)` call without changing any call sites.
 */
data class Coordinates(val latitude: Double, val longitude: Double)

data class DateComponents(val year: Int, val month: Int, val day: Int)

enum class CalculationMethod(internal val preset: MobileMethodPreset?) {
    MUSLIM_WORLD_LEAGUE(MobileMethodPreset.MWL),
    EGYPTIAN(MobileMethodPreset.EGYPT),
    KARACHI(MobileMethodPreset.KARACHI),
    UMM_AL_QURA(MobileMethodPreset.UMM_AL_QURA),
    DUBAI(MobileMethodPreset.DUBAI),
    MOON_SIGHTING_COMMITTEE(MobileMethodPreset.MOONSIGHTING_COMMITTEE),
    NORTH_AMERICA(MobileMethodPreset.ISNA),
    KUWAIT(MobileMethodPreset.KUWAIT),
    QATAR(MobileMethodPreset.QATAR),
    SINGAPORE(MobileMethodPreset.SINGAPORE),
    TURKEY(MobileMethodPreset.TURKEY_DIYANET),
    CALIBRATED(null),
    OTHER(null);

    fun getParameters(): CalculationParameters = CalculationParameters(method = this)
}

enum class Madhab(internal val core: MobileAsrMadhhab) {
    SHAFI(MobileAsrMadhhab.SHAFII),
    HANAFI(MobileAsrMadhhab.HANAFI)
}

enum class HighLatitudeRule(internal val core: MobileHighLatitudeRule) {
    MIDDLE_OF_THE_NIGHT(MobileHighLatitudeRule.MIDDLE_OF_THE_NIGHT),
    SEVENTH_OF_THE_NIGHT(MobileHighLatitudeRule.ONE_SEVENTH_OF_THE_NIGHT),
    TWILIGHT_ANGLE(MobileHighLatitudeRule.ANGLE_BASED)
}

data class PrayerAdjustments(
    var fajr: Int = 0,
    var sunrise: Int = 0,
    var dhuhr: Int = 0,
    var asr: Int = 0,
    var maghrib: Int = 0,
    var isha: Int = 0
)

data class CalculationParameters(
    var method: CalculationMethod = CalculationMethod.MUSLIM_WORLD_LEAGUE,
    var fajrAngle: Double? = null,
    var ishaAngle: Double? = null,
    var ishaInterval: Int = 0,
    var madhab: Madhab = Madhab.SHAFI,
    var highLatitudeRule: HighLatitudeRule = HighLatitudeRule.MIDDLE_OF_THE_NIGHT,
    var adjustments: PrayerAdjustments = PrayerAdjustments(),
    var methodAdjustments: PrayerAdjustments = PrayerAdjustments()
)

object MihrabAdhan {
    @Volatile
    private var overrideCalibrated: Boolean = false

    @Volatile
    private var overrideCountry: String? = null

    private val engineCache = ConcurrentHashMap<String, MobilePrayerEngine>()
    private val preparedCache = ConcurrentHashMap<String, MobilePreparedLocation>()

    private val tzToCountry = mapOf(
        "Asia/Dubai" to "AE", "Asia/Bahrain" to "BH", "Africa/Algiers" to "DZ",
        "Africa/Cairo" to "EG", "Asia/Jakarta" to "ID", "Asia/Makassar" to "ID",
        "Asia/Jayapura" to "ID", "Asia/Pontianak" to "ID", "Asia/Baghdad" to "IQ",
        "Asia/Amman" to "JO", "Asia/Bishkek" to "KG", "Asia/Kuwait" to "KW",
        "Asia/Almaty" to "KZ", "Asia/Qyzylorda" to "KZ", "Asia/Aqtobe" to "KZ",
        "Asia/Aqtau" to "KZ", "Asia/Atyrau" to "KZ", "Asia/Oral" to "KZ",
        "Asia/Qostanay" to "KZ", "Asia/Beirut" to "LB", "Africa/Tripoli" to "LY",
        "Africa/Casablanca" to "MA", "Africa/El_Aaiun" to "MA",
        "Asia/Kuala_Lumpur" to "MY", "Asia/Kuching" to "MY", "Asia/Muscat" to "OM",
        "Asia/Gaza" to "PS", "Asia/Hebron" to "PS", "Asia/Qatar" to "QA",
        "Asia/Riyadh" to "SA", "Asia/Singapore" to "SG", "Asia/Damascus" to "SY",
        "Africa/Tunis" to "TN", "Europe/Istanbul" to "TR", "Asia/Istanbul" to "TR",
        "Asia/Aden" to "YE"
    )

    /** Globally override manual `adhan` methods with Mihrab's 23-country official calibration. */
    @JvmStatic
    @JvmOverloads
    fun useCalibrated(enabled: Boolean = true, countryCode: String? = null) {
        overrideCalibrated = enabled
        overrideCountry = countryCode?.trim()?.uppercase()?.takeIf { it.isNotEmpty() }
    }

    internal fun computeDay(
        coordinates: Coordinates,
        date: DateComponents,
        params: CalculationParameters,
        timeZoneId: String,
        countryCode: String?,
        cityName: String?,
        elevationM: Double
    ): MobilePrayerDay {
        val effCountry = countryCode?.trim()?.uppercase()?.takeIf { it.isNotEmpty() }
            ?: if (overrideCalibrated) (overrideCountry ?: tzToCountry[timeZoneId]) else null
        val useCal = (params.method == CalculationMethod.CALIBRATED) ||
            (overrideCalibrated && effCountry != null)

        val mode = if (useCal) MobileCalculationMode.AUTO else MobileCalculationMode.ASTRONOMICAL_ONLY
        val cfgKey = "$mode|${params.method}|${params.fajrAngle}|${params.ishaAngle}|${params.ishaInterval}|${params.madhab}|${params.highLatitudeRule}|${params.adjustments}|${params.methodAdjustments}"
        val engine = engineCache.computeIfAbsent(cfgKey) {
            MobilePrayerEngine(
                MobileRules(
                    mode = mode,
                    preset = if (useCal) null else params.method.preset,
                    fajrAngle = params.fajrAngle,
                    ishaAngle = params.ishaAngle,
                    ishaIntervalMin = if (params.ishaInterval > 0) params.ishaInterval.toDouble() else null,
                    asrMadhhab = params.madhab.core,
                    highLatitude = params.highLatitudeRule.core,
                    rounding = MobileRoundingMode.NEAREST,
                    imsakMinutes = null,
                    includeSunnah = false,
                    fajrOffsetMin = (params.adjustments.fajr + params.methodAdjustments.fajr).toDouble(),
                    sunriseOffsetMin = (params.adjustments.sunrise + params.methodAdjustments.sunrise).toDouble(),
                    dhuhrOffsetMin = (params.adjustments.dhuhr + params.methodAdjustments.dhuhr).toDouble(),
                    asrOffsetMin = (params.adjustments.asr + params.methodAdjustments.asr).toDouble(),
                    maghribOffsetMin = (params.adjustments.maghrib + params.methodAdjustments.maghrib).toDouble(),
                    ishaOffsetMin = (params.adjustments.isha + params.methodAdjustments.isha).toDouble(),
                    authorities = null
                )
            )
        }

        val prepKey = "$cfgKey|${coordinates.latitude}|${coordinates.longitude}|$timeZoneId|$effCountry|$cityName|$elevationM"
        val prepared = preparedCache.computeIfAbsent(prepKey) {
            engine.prepare(
                MobileLocation(
                    latitude = coordinates.latitude,
                    longitude = coordinates.longitude,
                    timeZone = timeZoneId,
                    countryCode = effCountry,
                    cityName = cityName,
                    asciiName = null,
                    cityId = null,
                    elevationM = elevationM
                )
            )
        }
        return prepared.day(date.year, date.month.toUInt(), date.day.toUInt())
    }
}

class PrayerTimes @JvmOverloads constructor(
    coordinates: Coordinates,
    date: DateComponents,
    calculationParameters: CalculationParameters,
    timeZone: ZoneId = ZoneId.systemDefault(),
    countryCode: String? = null,
    cityName: String? = null,
    elevationM: Double = 0.0
) {
    val day: MobilePrayerDay = MihrabAdhan.computeDay(
        coordinates, date, calculationParameters, timeZone.id, countryCode, cityName, elevationM
    )

    val fajr: Date? = day.fajr.timestampMs?.let { Date.from(Instant.ofEpochMilli(it)) }
    val sunrise: Date? = day.sunrise.timestampMs?.let { Date.from(Instant.ofEpochMilli(it)) }
    val dhuhr: Date? = day.dhuhr.timestampMs?.let { Date.from(Instant.ofEpochMilli(it)) }
    val asr: Date? = day.asr.timestampMs?.let { Date.from(Instant.ofEpochMilli(it)) }
    val maghrib: Date? = day.maghrib.timestampMs?.let { Date.from(Instant.ofEpochMilli(it)) }
    val isha: Date? = day.isha.timestampMs?.let { Date.from(Instant.ofEpochMilli(it)) }
}
