// Swift binding check (named main.swift because Swift only allows top-level code there): builds against the generated
// UniFFI bindings + MihrabAdhan.swift and the mobile library. Run by .github/workflows/mobile-bindings.yml on Linux and swift-macos.yml on a Mac.
import Foundation

func check(_ ok: Bool, _ what: String) {
    if !ok { FileHandle.standardError.write("FAIL: \(what)\n".data(using: .utf8)!); exit(1) }
    print("ok: \(what)")
}

func loc(_ lat: Double, _ lng: Double, _ tz: String, _ cc: String?) -> MobileLocation {
    MobileLocation(latitude: lat, longitude: lng, timeZone: tz, countryCode: cc, cityName: nil, asciiName: nil, cityId: nil, elevationM: 0)
}

func rules(preset: MobileMethodPreset? = nil, mode: MobileCalculationMode = .auto, authorities: String? = nil,
           madhhab: MobileAsrMadhhab = .shafii) -> MobileRules {
    MobileRules(mode: mode, preset: preset, fajrAngle: nil, ishaAngle: nil, ishaIntervalMin: nil, asrMadhhab: madhhab,
                highLatitude: .angleBased, rounding: .nearest, imsakMinutes: nil, includeSunnah: false,
                fajrOffsetMin: 0, sunriseOffsetMin: 0, dhuhrOffsetMin: 0, asrOffsetMin: 0, maghribOffsetMin: 0,
                ishaOffsetMin: 0, authorities: authorities)
}

do {
    do { // the site's Swift example (mihrabhub.com/prayer/library), verbatim
    let engine = MobilePrayerEngine.calibrated()
    let makkah = MobileLocation(latitude: 21.4225, longitude: 39.8262, timeZone: "Asia/Riyadh", countryCode: "SA", cityName: "Makkah", asciiName: nil, cityId: nil, elevationM: 277.0)
    let day = try engine.prepare(location: makkah).day(year: 2026, month: 12, day: 15)
    check(day.source == "calibrated", "site example")
    }
    do { // the README's Swift example, verbatim
    let engine = try MobilePrayerEngine(rules: nil)
    let makkah = MobileLocation(
        latitude: 21.4225, longitude: 39.8262, timeZone: "Asia/Riyadh",
        countryCode: "SA", cityName: "Makkah", asciiName: nil, cityId: nil, elevationM: 277.0
    )
    let berlin = MobileLocation(latitude: 52.52, longitude: 13.405, timeZone: "Europe/Berlin",
        countryCode: "DE", cityName: "Berlin", asciiName: nil, cityId: nil, elevationM: 34.0)
    
    let calc = try engine.prepare(location: makkah)
    let day = try calc.day(year: 2026, month: 12, day: 15)
    let year = try calc.year(year: 2026)
    
    var isna = mobileRules(preset: .isna)
    isna.asrMadhhab = .hanafi
    isna.fajrOffsetMin = 2
    let berlinDay = try engine.prepareWith(location: berlin, rules: isna).day(year: 2026, month: 12, day: 15)
    let both = try engine.batchDayWith(places: [MobilePlace(location: makkah, rules: nil),
                                                MobilePlace(location: berlin, rules: isna)], year: 2026, month: 12, day: 15)
    
    try engine.setRules(rules: isna)
    if !engine.isCurrent(prepared: calc) { /* prepare the place again */ }
    
    // Multi-core parallel batch across cities (rayon)
    let batch = try engine.batchRange(locations: [makkah], start: "2020-01-01", end: "2029-12-31")
    check(berlinDay == (try MobilePrayerEngine(rules: isna).day(location: berlin, year: 2026, month: 12, day: 15)) && both[1] == berlinDay
          && !engine.isCurrent(prepared: calc) && batch[0].count == 3653 && year.count == 365 && !day.fajr.time24.isEmpty, "README example")
    }
    let kazan = loc(55.7963, 49.1088, "Europe/Moscow", "RU")
    let berlin = loc(52.52, 13.405, "Europe/Berlin", "DE")
    let auto = try MobilePrayerEngine(rules: rules(authorities: "auto"))
    check(try auto.day(location: kazan, year: 2026, month: 6, day: 1).authority == "dum-rt", "auto picks dum-rt in Kazan")
    check(try auto.day(location: berlin, year: 2026, month: 6, day: 1).authority == nil, "Diyanet not auto in Berlin")
    check(try auto.day(location: loc(34.0209, -6.8416, "Africa/Casablanca", "MA"), year: 2026, month: 6, day: 1).source == "calibrated", "calibrated first")
    check(try auto.year(location: kazan, year: 2026).allSatisfy { $0.authority == "dum-rt" }, "a whole year by dum-rt")
    let nk = try MobilePrayerEngine(rules: rules(authorities: "dum-rt")).day(location: loc(55.6379, 51.815, "Europe/Moscow", "RU"), year: 2026, month: 6, day: 1)
    check(nk.dhuhr.time24 == "11:50", "Nizhnekamsk fixed dhuhr")

    let e = try MobilePrayerEngine(rules: nil)
    let isna = rules(preset: .isna, mode: .astronomicalOnly, madhhab: .hanafi)
    let want = try MobilePrayerEngine(rules: isna).day(location: berlin, year: 2026, month: 6, day: 1)
    check(try e.prepareWith(location: berlin, rules: isna).day(year: 2026, month: 6, day: 1) == want, "prepareWith equals an engine with those rules")
    let b = try e.batchDayWith(places: [MobilePlace(location: kazan, rules: nil), MobilePlace(location: berlin, rules: isna),
                                        MobilePlace(location: berlin, rules: rules(authorities: "diyanet"))], year: 2026, month: 6, day: 1)
    check(b[0] == (try e.day(location: kazan, year: 2026, month: 6, day: 1)) && b[1] == want && b[2].authority == "diyanet", "batchDayWith: rules per place")
    let p = try e.prepare(location: berlin)
    check(e.isCurrent(prepared: p), "prepared is current")
    try e.setRules(rules: isna)
    check(!e.isCurrent(prepared: p) && (try e.day(location: berlin, year: 2026, month: 6, day: 1)) == want, "setRules: new defaults, old prepared is a snapshot")
    let group = DispatchGroup()
    for _ in 0..<4 {
        DispatchQueue.global().async(group: group) { for _ in 0..<30 { _ = try? e.day(location: berlin, year: 2026, month: 6, day: 1) } }
    }
    for i in 0..<30 { try e.setRules(rules: i % 2 == 0 ? isna : rules()) }
    group.wait()
    check(true, "setRules while other threads compute")
    var threw = false
    do { _ = try MobilePrayerEngine(rules: rules(authorities: "nope")) } catch { threw = true }
    check(threw, "unknown authority is an error")

    // adhan-style wrapper
    let pt = PrayerTimes(coordinates: Coordinates(latitude: 34.0209, longitude: -6.8416),
                         date: DateComponents(year: 2026, month: 6, day: 15),
                         calculationParameters: CalculationParameters(method: .calibrated),
                         timeZone: TimeZone(identifier: "Africa/Casablanca")!, countryCode: "MA")
    check(pt?.day.source == "calibrated" && pt?.fajr != nil, "MihrabAdhan wrapper (calibrated Rabat)")
} catch {
    check(false, "unexpected error: \(error)")
}
