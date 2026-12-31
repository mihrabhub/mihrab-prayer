// Swift binding check (named main.swift because Swift only allows top-level code there): builds against the generated
// UniFFI bindings and the mobile library. Run by .github/workflows/mobile-bindings.yml on Linux and swift-macos.yml on a Mac.
import Foundation

func check(_ ok: Bool, _ what: String) {
    if !ok { FileHandle.standardError.write("FAIL: \(what)\n".data(using: .utf8)!); exit(1) }
    print("ok: \(what)")
}

func fails(_ f: () throws -> Void) -> Bool {
    do { try f(); return false } catch { return true }
}

func times(_ d: MobilePrayerDay) -> String { mobileTimes(day: d).map { $0.time24 }.joined(separator: " ") }

let kazan = MobileLocation(latitude: 55.7963, longitude: 49.1088, timeZone: "Europe/Moscow", countryCode: "RU")
let berlin = MobileLocation(latitude: 52.52, longitude: 13.405, timeZone: "Europe/Berlin", countryCode: "DE")
let rabat = MobileLocation(latitude: 34.0209, longitude: -6.8416, timeZone: "Africa/Casablanca", countryCode: "MA")

// The README's Swift example, verbatim: it must compile and run.
func readmeExample() throws {
    // README-BEGIN
    let engine = try MobilePrayerEngine()   // calibrated countries by their official rule, Muslim World League elsewhere
    let makkah = MobileLocation(latitude: 21.4225, longitude: 39.8262, timeZone: "Asia/Riyadh", countryCode: "SA")
    let paris = MobileLocation(latitude: 48.8566, longitude: 2.3522, timeZone: "Europe/Paris", countryCode: "FR")

    let calc = try engine.prepare(location: makkah)   // prepare once, compute many days
    let day = try calc.day(year: 2026, month: 12, day: 22)
    print(day.fajr.time24, day.maghrib.time24)
    let months = Dictionary(grouping: try calc.year(year: 2026)) { $0.date.prefix(7) }

    let night = try calc.nightAt(timestampMs: Int64(Date().timeIntervalSince1970 * 1000))
    print(night.middle.time24, night.lastThird.time24)

    // What you set is applied everywhere, official rules included; the rest comes from the method
    var rules = MobileRules(
        methods: [.calibrated, .localAuthority, .mwl],
        countries: [MobileCountryRules(codes: ["FR"], methods: [.france])],
        asr: .hanafi,
        offsets: MobileMinutes(fajr: 2)
    )
    try engine.setRules(rules: rules)                 // safe while other threads compute
    rules.asr = .shafii
    let one = try engine.prepare(location: paris, rules: rules)   // rules for one place

    // Many places on all cores; a place may have its own rules
    let days = try engine.batchDay(places: [MobilePlace(location: makkah), MobilePlace(location: paris, rules: rules)],
                                   year: 2026, month: 12, day: 22)

    print(try mobileResolveCountry(rules: rules, countryCode: "YE").exceptions.map { $0.name })   // the rule used, and where it differs
    // README-END
    check(months.count == 12 && one.applied().method == .france && days.count == 2 && !engine.isCurrent(prepared: calc), "README example")
}

do {
    try readmeExample()
    let e = try MobilePrayerEngine()
    let auto = try MobilePrayerEngine(rules: MobileRules(methods: [.calibrated, .localAuthority, .mwl]))
    let inKazan = try auto.day(location: kazan, year: 2026, month: 6, day: 1)
    let inBerlin = try auto.day(location: berlin, year: 2026, month: 6, day: 1)
    let inRabat = try auto.day(location: rabat, year: 2026, month: 6, day: 1)
    check(inKazan.authority == "dum-rt" && inBerlin.source == "astronomical" && inRabat.source == "calibrated", "order of methods")
    check(mobileMethods().count == 26, "every method is listed")

    // every setting reaches the engine, official rules included
    let country = MobileCountryRules(codes: ["FR", "BE"], methods: [.france], asr: .hanafi, offsets: MobileMinutes(isha: -2))
    let all = MobileRules(
        methods: [.calibrated, .moonsighting], countries: [country], fajrAngle: 16, ishaInterval: 80, ramadanIshaInterval: 100,
        maghribAngle: 4, asr: .shadow(length: 1.5), highLatitude: .noTime, rounding: MobileRoundingByPrayer(fajr: .floor),
        offsets: MobileMinutes(all: 1), methodOffsets: false, elevation: true, elevationOnTwilight: true, elevationCoeff: 0.03,
        sunriseDip: 0.8, sunsetDip: 0.9, shafaq: .ahmer, midnightRule: .maghribToSunrise)
    let a = try mobileResolve(rules: all, location: rabat)
    check(a.fajrAngle == 16 && a.ishaInterval == 80 && a.ramadanIshaInterval == 100 && a.maghribAngle == 4, "angles and intervals in Morocco")
    check(a.asr == .shadow(length: 1.5) && a.highLatitude == .noTime && a.rounding.fajr == .floor && a.offsets.asr == 1, "asr, rounding, minutes")
    check(a.methodOffsets.dhuhr == 0 && a.custom.count == 16, "every setting is applied in Morocco")
    let fr = try mobileResolveCountry(rules: all, countryCode: "FR")
    check(fr.method == .france && fr.asr == .hanafi && fr.offsets.isha == -2 && fr.offsets.fajr == 1, "country rules")
    let again = try mobileRulesFromJson(text: try mobileRulesToJson(rules: all))
    let same = try mobileResolve(rules: again, location: rabat)
    check(same == a, "rules survive JSON")
    let hanafi = try MobilePrayerEngine(rules: MobileRules(asr: .hanafi)).day(location: rabat, year: 2026, month: 12, day: 22)
    check(times(hanafi) == "05:54 07:26 12:31 15:45 17:27 18:47", "hanafi asr in Rabat")

    let calc = try e.prepare(location: rabat)
    let day = try calc.day(year: 2026, month: 12, day: 22)
    let night = try calc.night(year: 2026, month: 12, day: 22)
    let during = try calc.nightAt(timestampMs: night.end.timestampMs! - 60000)
    check(night.middle.time24 == "23:41" && during == night, "night and nightAt")
    let imsak = try mobileImsak(day: day, minutes: -10)
    check(imsak.time24 == "05:44" && fails { _ = try mobileImsak(day: day, minutes: 21) }, "imsak")
    let other = try calc.withRules(rules: MobileRules(asr: .hanafi)).day(year: 2026, month: 12, day: 22)
    check(calc.applied().methodOffsets.dhuhr == 5 && other.asr.time24 == "15:45", "applied and withRules")
    let report = try calc.compare(table: "date,fajr,isha\n2026-12-22,05:54,18:48\n")
    check(report.exact == 50 && report.within1 == 100 && report.worst.first?.prayer == "isha", "compare")

    let isna = MobileRules(methods: [.isna], asr: .hanafi, offsets: MobileMinutes(fajr: 2))
    let places = [MobilePlace(location: kazan), MobilePlace(location: berlin, rules: isna)]
    let own = try e.prepare(location: berlin, rules: isna)
    let want = try own.day(year: 2026, month: 6, day: 1)
    let batch = try e.batchDay(places: places, year: 2026, month: 6, day: 1)
    let ownMonth = try own.month(year: 2026, month: 2)
    let months = try e.batchMonth(places: places, year: 2026, month: 2)
    let ownRange = try own.range(start: "2026-03-01", end: "2026-03-09")
    let ranges = try e.batchRange(places: places, start: "2026-03-01", end: "2026-03-09")
    let years = try e.batchYear(places: places, year: 2026)
    check(batch[1] == want && months[1] == ownMonth && ranges[1] == ownRange && years[0].count == 365, "batches: rules per place")

    let p = try e.prepare(location: berlin)
    check(e.isCurrent(prepared: p), "prepared is current")
    try e.setRules(rules: isna)
    let now = try e.day(location: berlin, year: 2026, month: 6, day: 1)
    check(!e.isCurrent(prepared: p) && now == want, "setRules: new defaults, old prepared is a snapshot")
    let group = DispatchGroup()
    for _ in 0..<4 {
        DispatchQueue.global().async(group: group) { for _ in 0..<30 { _ = try? e.day(location: berlin, year: 2026, month: 6, day: 1) } }
    }
    for i in 0..<30 { try e.setRules(rules: i % 2 == 0 ? isna : MobileRules()) }
    group.wait()
    check(true, "setRules while other threads compute")

    let none = try e.day(location: MobileLocation(latitude: 78.22, longitude: 15.65, timeZone: "Arctic/Longyearbyen", countryCode: nil),
                         year: 2026, month: 12, day: 22).sunrise
    check(want.isha - want.maghrib == Double(want.isha.timestampMs! - want.maghrib.timestampMs!) / 1000, "difference")
    check(want.fajr < want.isha && want.isha > want.fajr && want.fajr <= want.fajr && want.fajr >= want.fajr, "comparisons")
    check(none - want.fajr == nil && !(none < want.fajr) && !(none >= want.fajr), "no time")

    check(fails { _ = try MobilePrayerEngine(rules: MobileRules(methods: [])) }, "empty methods")
    check(fails { _ = try MobilePrayerEngine(rules: MobileRules(methods: [.mwl, .isna])) }, "order of methods is checked")
    check(fails { _ = try MobilePrayerEngine(rules: MobileRules(ishaAngle: 17, ishaInterval: 90)) }, "angle and interval")
    check(fails { _ = try e.prepare(location: berlin, rules: MobileRules(methods: [.calibrated])) }, "not covered")
    check(fails { _ = try e.batchDay(places: [], year: 2026, month: 6, day: 1) }, "empty batch")
} catch {
    check(false, "unexpected error: \(error)")
}
