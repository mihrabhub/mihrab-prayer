// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

import Foundation

/// Drop-in `adhan-swift` compatibility layer backed by Mihrab's Rust engine.
///
/// Existing iOS / macOS apps using `Adhan` can replace the import and optionally call
/// `MihrabAdhan.useCalibrated(true)` once at startup to activate official 23-country
/// calibration across every `PrayerTimes(...)` call without changing call sites.

public struct Coordinates: Hashable {
    public let latitude: Double
    public let longitude: Double

    public init(latitude: Double, longitude: Double) {
        self.latitude = latitude
        self.longitude = longitude
    }
}

public enum CalculationMethod: String, CaseIterable {
    case muslimWorldLeague
    case egyptian
    case karachi
    case ummAlQura
    case dubai
    case moonsightingCommittee
    case northAmerica
    case kuwait
    case qatar
    case singapore
    case turkey
    case calibrated
    case other

    internal var preset: MobileMethodPreset? {
        switch self {
        case .muslimWorldLeague: return .mwl
        case .egyptian: return .egypt
        case .karachi: return .karachi
        case .ummAlQura: return .ummAlQura
        case .dubai: return .dubai
        case .moonsightingCommittee: return .moonsightingCommittee
        case .northAmerica: return .isna
        case .kuwait: return .kuwait
        case .qatar: return .qatar
        case .singapore: return .singapore
        case .turkey: return .turkeyDiyanet
        case .calibrated, .other: return nil
        }
    }

    public var params: CalculationParameters {
        CalculationParameters(method: self)
    }
}

public enum Madhab: String {
    case shafi
    case hanafi

    internal var core: MobileAsrMadhhab {
        self == .hanafi ? .hanafi : .shafii
    }
}

public enum HighLatitudeRule: String {
    case middleOfTheNight
    case seventhOfTheNight
    case twilightAngle

    internal var core: MobileHighLatitudeRule {
        switch self {
        case .middleOfTheNight: return .middleOfTheNight
        case .seventhOfTheNight: return .oneSeventhOfTheNight
        case .twilightAngle: return .angleBased
        }
    }
}

public struct PrayerAdjustments: Hashable {
    public var fajr: Int
    public var sunrise: Int
    public var dhuhr: Int
    public var asr: Int
    public var maghrib: Int
    public var isha: Int

    public init(fajr: Int = 0, sunrise: Int = 0, dhuhr: Int = 0, asr: Int = 0, maghrib: Int = 0, isha: Int = 0) {
        self.fajr = fajr
        self.sunrise = sunrise
        self.dhuhr = dhuhr
        self.asr = asr
        self.maghrib = maghrib
        self.isha = isha
    }
}

public struct CalculationParameters: Hashable {
    public var method: CalculationMethod
    public var fajrAngle: Double?
    public var ishaAngle: Double?
    public var ishaInterval: Int
    public var madhab: Madhab
    public var highLatitudeRule: HighLatitudeRule
    public var adjustments: PrayerAdjustments
    public var methodAdjustments: PrayerAdjustments

    public init(
        method: CalculationMethod = .muslimWorldLeague,
        fajrAngle: Double? = nil,
        ishaAngle: Double? = nil,
        ishaInterval: Int = 0,
        madhab: Madhab = .shafi,
        highLatitudeRule: HighLatitudeRule = .middleOfTheNight,
        adjustments: PrayerAdjustments = PrayerAdjustments(),
        methodAdjustments: PrayerAdjustments = PrayerAdjustments()
    ) {
        self.method = method
        self.fajrAngle = fajrAngle
        self.ishaAngle = ishaAngle
        self.ishaInterval = ishaInterval
        self.madhab = madhab
        self.highLatitudeRule = highLatitudeRule
        self.adjustments = adjustments
        self.methodAdjustments = methodAdjustments
    }
}

public enum MihrabAdhan {
    private static let lock = NSLock()
    private static var overrideCalibrated = false
    private static var overrideCountry: String? = nil
    private static var engineCache: [String: MobilePrayerEngine] = [:]
    private static var preparedCache: [String: MobilePreparedLocation] = [:]

    private static let tzToCountry: [String: String] = [
        "Asia/Dubai": "AE", "Asia/Bahrain": "BH", "Africa/Algiers": "DZ",
        "Africa/Cairo": "EG", "Asia/Jakarta": "ID", "Asia/Makassar": "ID",
        "Asia/Jayapura": "ID", "Asia/Pontianak": "ID", "Asia/Baghdad": "IQ",
        "Asia/Amman": "JO", "Asia/Bishkek": "KG", "Asia/Kuwait": "KW",
        "Asia/Almaty": "KZ", "Asia/Qyzylorda": "KZ", "Asia/Aqtobe": "KZ",
        "Asia/Aqtau": "KZ", "Asia/Atyrau": "KZ", "Asia/Oral": "KZ",
        "Asia/Qostanay": "KZ", "Asia/Beirut": "LB", "Africa/Tripoli": "LY",
        "Africa/Casablanca": "MA", "Africa/El_Aaiun": "MA",
        "Asia/Kuala_Lumpur": "MY", "Asia/Kuching": "MY", "Asia/Muscat": "OM",
        "Asia/Gaza": "PS", "Asia/Hebron": "PS", "Asia/Qatar": "QA",
        "Asia/Riyadh": "SA", "Asia/Singapore": "SG", "Asia/Damascus": "SY",
        "Africa/Tunis": "TN", "Europe/Istanbul": "TR", "Asia/Istanbul": "TR",
        "Asia/Aden": "YE",
    ]

    /// Globally override manual `Adhan` methods with Mihrab's 23-country official calibration.
    public static func useCalibrated(_ enabled: Bool = true, countryCode: String? = nil) {
        lock.lock()
        defer { lock.unlock() }
        overrideCalibrated = enabled
        overrideCountry = countryCode?.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
    }

    internal static func computeDay(
        coordinates: Coordinates,
        date: DateComponents,
        params: CalculationParameters,
        timeZoneId: String,
        countryCode: String?,
        cityName: String?,
        elevationM: Double
    ) throws -> MobilePrayerDay {
        guard let y = date.year, let m = date.month, let d = date.day else {
            throw MobilePrayerError.Message(message: "DateComponents must contain year, month, and day")
        }
        lock.lock()
        let ov = overrideCalibrated
        let ovCC = overrideCountry
        lock.unlock()

        let effCountry = countryCode?.trimmingCharacters(in: .whitespacesAndNewlines).uppercased()
            ?? (ov ? (ovCC ?? tzToCountry[timeZoneId]) : nil)
        let useCal = (params.method == .calibrated) || (ov && effCountry != nil)
        let mode: MobileCalculationMode = useCal ? .auto : .astronomicalOnly
        let cfgKey = "\(mode)|\(params)"

        lock.lock()
        let engine: MobilePrayerEngine
        if let cached = engineCache[cfgKey] {
            engine = cached
        } else {
            let created: MobilePrayerEngine
            do { created = try MobilePrayerEngine(rules: MobileRules(
                mode: mode,
                preset: useCal ? nil : params.method.preset,
                fajrAngle: params.fajrAngle,
                ishaAngle: params.ishaAngle,
                ishaIntervalMin: params.ishaInterval > 0 ? Double(params.ishaInterval) : nil,
                asrMadhhab: params.madhab.core,
                highLatitude: params.highLatitudeRule.core,
                rounding: .nearest,
                imsakMinutes: nil,
                includeSunnah: false,
                fajrOffsetMin: Double(params.adjustments.fajr + params.methodAdjustments.fajr),
                sunriseOffsetMin: Double(params.adjustments.sunrise + params.methodAdjustments.sunrise),
                dhuhrOffsetMin: Double(params.adjustments.dhuhr + params.methodAdjustments.dhuhr),
                asrOffsetMin: Double(params.adjustments.asr + params.methodAdjustments.asr),
                maghribOffsetMin: Double(params.adjustments.maghrib + params.methodAdjustments.maghrib),
                ishaOffsetMin: Double(params.adjustments.isha + params.methodAdjustments.isha),
                authorities: nil
            )) } catch { lock.unlock(); throw error }
            engineCache[cfgKey] = created
            engine = created
        }

        let prepKey = "\(cfgKey)|\(coordinates.latitude)|\(coordinates.longitude)|\(timeZoneId)|\(effCountry ?? "")|\(cityName ?? "")|\(elevationM)"
        let prepared: MobilePreparedLocation
        if let cached = preparedCache[prepKey] {
            prepared = cached
        } else {
            lock.unlock()
            let created = try engine.prepare(location: MobileLocation(
                latitude: coordinates.latitude,
                longitude: coordinates.longitude,
                timeZone: timeZoneId,
                countryCode: effCountry,
                cityName: cityName,
                asciiName: nil,
                cityId: nil,
                elevationM: elevationM
            ))
            lock.lock()
            preparedCache[prepKey] = created
            prepared = created
        }
        lock.unlock()

        return try prepared.day(year: Int32(y), month: UInt32(m), day: UInt32(d))
    }
}

public struct PrayerTimes {
    public let day: MobilePrayerDay
    public let fajr: Date?
    public let sunrise: Date?
    public let dhuhr: Date?
    public let asr: Date?
    public let maghrib: Date?
    public let isha: Date?

    public init?(
        coordinates: Coordinates,
        date: DateComponents,
        calculationParameters: CalculationParameters,
        timeZone: TimeZone = .current,
        countryCode: String? = nil,
        cityName: String? = nil,
        elevationM: Double = 0.0
    ) {
        guard let computed = try? MihrabAdhan.computeDay(
            coordinates: coordinates,
            date: date,
            params: calculationParameters,
            timeZoneId: timeZone.identifier,
            countryCode: countryCode,
            cityName: cityName,
            elevationM: elevationM
        ) else {
            return nil
        }
        self.day = computed
        self.fajr = computed.fajr.timestampMs.map { Date(timeIntervalSince1970: Double($0) / 1000.0) }
        self.sunrise = computed.sunrise.timestampMs.map { Date(timeIntervalSince1970: Double($0) / 1000.0) }
        self.dhuhr = computed.dhuhr.timestampMs.map { Date(timeIntervalSince1970: Double($0) / 1000.0) }
        self.asr = computed.asr.timestampMs.map { Date(timeIntervalSince1970: Double($0) / 1000.0) }
        self.maghrib = computed.maghrib.timestampMs.map { Date(timeIntervalSince1970: Double($0) / 1000.0) }
        self.isha = computed.isha.timestampMs.map { Date(timeIntervalSince1970: Double($0) / 1000.0) }
    }
}
