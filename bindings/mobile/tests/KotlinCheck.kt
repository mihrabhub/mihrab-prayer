// Kotlin binding check: compiled with the generated UniFFI bindings, run on the JVM with JNA against the mobile library.
// Usage: KotlinCheckKt [output file]. With one it also writes times that _regression compares with the other languages.
import uniffi.mihrab_prayer_mobile.*
import java.io.File

fun check(ok: Boolean, what: String) { if (!ok) { System.err.println("FAIL: $what"); kotlin.system.exitProcess(1) }; println("ok: $what") }

fun fails(text: String, f: () -> Unit): Boolean = try { f(); false } catch (e: MobilePrayerException) { text in (e.message ?: "") }

fun times(d: MobilePrayerDay) = mobileTimes(d).joinToString(" ") { it.time24 }

val kazan = MobileLocation(55.7963, 49.1088, "Europe/Moscow", "RU")
val berlin = MobileLocation(52.52, 13.405, "Europe/Berlin", "DE")
val rabat = MobileLocation(34.0209, -6.8416, "Africa/Casablanca", "MA")
val sarajevo = MobileLocation(43.8486, 18.3564, "Europe/Sarajevo", "BA")

// The README's Kotlin examples, verbatim: they must compile and run.
fun readmeExamples() {
    // README-BEGIN
    val engine = MobilePrayerEngine()   // calibrated countries by their official rule, Muslim World League elsewhere
    val makkah = MobileLocation(21.4225, 39.8262, "Asia/Riyadh", countryCode = "SA")
    val paris = MobileLocation(48.8566, 2.3522, "Europe/Paris", countryCode = "FR")

    val calc = engine.prepare(makkah)               // prepare once, compute many days
    val day = calc.day(2026, 12u, 22u)
    println("${day.fajr.time24} ${day.maghrib.time24}")
    val months = calc.year(2026).groupBy { it.date.take(7) }

    val night = calc.nightAt(System.currentTimeMillis())
    println("${night.middle.time24} ${night.lastThird.time24}")

    // What you set is applied everywhere, official rules included; the rest comes from the method
    val rules = MobileRules(
        methods = listOf(MobileMethod.CALIBRATED, MobileMethod.LOCAL_AUTHORITY, MobileMethod.MWL),
        asr = MobileAsr.Hanafi,
        offsets = MobileMinutes(fajr = 2.0),
        countries = listOf(MobileCountryRules(listOf("FR"), methods = listOf(MobileMethod.FRANCE))),
    )
    engine.setRules(rules)                          // safe while other threads compute
    val one = engine.prepare(paris, rules.copy(asr = MobileAsr.Shafii))   // rules for one place

    // Many places on all cores; a place may have its own rules
    val days = engine.batchDay(listOf(MobilePlace(makkah), MobilePlace(paris, rules)), 2026, 12u, 22u)

    println(mobileResolveCountry(rules, "YE").exceptions.map { it.name })   // the rule used, and where it differs
    // README-END
    check(months.size == 12 && one.applied().method == MobileMethod.FRANCE && days.size == 2 && !engine.isCurrent(calc), "README example")
}

fun main(args: Array<String>) {
    readmeExamples()
    val e = MobilePrayerEngine()
    val auto = MobilePrayerEngine(MobileRules(methods = listOf(MobileMethod.CALIBRATED, MobileMethod.LOCAL_AUTHORITY, MobileMethod.MWL)))
    check(auto.day(kazan, 2026, 6u, 1u).authority == "dum-rt", "local authority in Kazan")
    check(auto.day(berlin, 2026, 6u, 1u).source == "astronomical", "none in Berlin")
    check(auto.day(rabat, 2026, 6u, 1u).source == "calibrated", "calibrated first in Rabat")
    check(MobileMethod.values().toList() == mobileMethods().map { it.method }, "every method is listed")
    for (m in MobileMethod.values()) if (m.ordinal >= 5) MobilePrayerEngine(MobileRules(methods = listOf(m))).day(berlin, 2026, 6u, 1u)

    // every setting reaches the engine, official rules included
    val country = MobileCountryRules(listOf("FR", "BE"), methods = listOf(MobileMethod.FRANCE), asr = MobileAsr.Hanafi, offsets = MobileMinutes(isha = -2.0))
    val all = MobileRules(
        methods = listOf(MobileMethod.CALIBRATED, MobileMethod.MOONSIGHTING), countries = listOf(country), fajrAngle = 16.0,
        ishaInterval = 80.0, ramadanIshaInterval = 100.0, maghribAngle = 4.0, asr = MobileAsr.Shadow(1.5),
        highLatitude = MobileHighLatitude.NO_TIME, rounding = MobileRoundingByPrayer(fajr = MobileRounding.FLOOR),
        offsets = MobileMinutes(all = 1.0), methodOffsets = false, elevation = true, elevationOnTwilight = true, elevationCoeff = 0.03,
        sunriseDip = 0.8, sunsetDip = 0.9, shafaq = MobileShafaq.AHMER, midnightRule = MobileMidnight.MAGHRIB_TO_SUNRISE)
    val a = mobileResolve(all, rabat)
    check(a.fajrAngle == 16.0 && a.ishaInterval == 80.0 && a.ramadanIshaInterval == 100.0 && a.maghribAngle == 4.0 && a.asr == MobileAsr.Shadow(1.5) &&
        a.highLatitude == MobileHighLatitude.NO_TIME && a.rounding.fajr == MobileRounding.FLOOR && a.offsets.asr == 1.0 &&
        a.methodOffsets.dhuhr == 0.0 && a.custom.size == 16, "every setting is applied in Morocco")
    val fr = mobileResolveCountry(all, "FR")
    check(fr.method == MobileMethod.FRANCE && fr.asr == MobileAsr.Hanafi && fr.offsets.isha == -2.0 && fr.offsets.fajr == 1.0, "country rules")
    val again = mobileRulesFromJson(mobileRulesToJson(all))
    check(mobileRulesToJson(again) == mobileRulesToJson(all) && mobileResolve(again, rabat) == a, "rules survive JSON")
    check(times(MobilePrayerEngine(MobileRules(asr = MobileAsr.Hanafi)).day(rabat, 2026, 12u, 22u)) == "05:54 07:26 12:31 15:45 17:27 18:47", "hanafi asr in Rabat")
    val sa = MobilePrayerEngine(MobileRules(ishaInterval = 80.0)).day(MobileLocation(21.4225, 39.8262, "Asia/Riyadh", "SA"), 2026, 2u, 25u)
    check(sa.isRamadan && sa.isha.timestampMs!! - sa.maghrib.timestampMs!! == 80 * 60000L, "an interval holds in Ramadan too")

    val calc = e.prepare(rabat)
    val day = calc.day(2026, 12u, 22u)
    val night = calc.night(2026, 12u, 22u)
    check(night.middle.time24 == "23:41" && calc.nightAt(night.end.timestampMs!! - 60000) == night, "night and nightAt")
    check(mobileImsak(day, 10.0).time24 == "05:44" && mobileImsak(day, -10.0).time24 == "05:44" && fails("20 minutes") { mobileImsak(day, 21.0) }, "imsak")
    check(calc.applied().methodOffsets.dhuhr == 5.0 && calc.withRules(MobileRules(asr = MobileAsr.Hanafi)).day(2026, 12u, 22u).asr.time24 == "15:45", "applied and withRules")
    val report = calc.compare("date,fajr,isha\n2026-12-22,05:54,18:48\n")
    check(report.exact == 50.0 && report.within1 == 100.0 && report.worst.single().prayer == "isha", "compare")
    check(mobileResolveCountry(MobileRules(), "YE").exceptions.any { it.name == "Marib" && it.nameAr != null && it.changes["fajr_angle"] == "17.0" }, "exceptions")

    val isna = MobileRules(methods = listOf(MobileMethod.ISNA), asr = MobileAsr.Hanafi, offsets = MobileMinutes(fajr = 2.0))
    val places = listOf(MobilePlace(kazan), MobilePlace(berlin, isna))
    val own = e.prepare(berlin, isna)
    val want = own.day(2026, 6u, 1u)
    check(want == MobilePrayerEngine(isna).day(berlin, 2026, 6u, 1u) && e.batchDay(places, 2026, 6u, 1u) == listOf(e.day(kazan, 2026, 6u, 1u), want), "batchDay: rules per place")
    check(e.batchMonth(places, 2026, 2u) == listOf(e.month(kazan, 2026, 2u), own.month(2026, 2u)) &&
        e.batchYear(places, 2026) == listOf(e.year(kazan, 2026), own.year(2026)) &&
        e.batchRange(places, "2026-03-01", "2026-03-09")[1] == own.range("2026-03-01", "2026-03-09"), "other batches")

    val p = e.prepare(berlin)
    check(e.isCurrent(p), "prepared is current")
    e.setRules(isna)
    check(!e.isCurrent(p) && e.day(berlin, 2026, 6u, 1u) == want && e.rules() == e.prepare(berlin).rules(), "setRules: new defaults, old prepared is a snapshot")
    val threads = (1..4).map { Thread { repeat(30) { e.day(berlin, 2026, 6u, 1u) } }.also { it.start() } }
    repeat(30) { i -> e.setRules(if (i % 2 == 0) isna else MobileRules()) }
    threads.forEach { it.join() }
    check(true, "setRules while other threads compute")

    val none = e.day(MobileLocation(78.22, 15.65, "Arctic/Longyearbyen", null), 2026, 12u, 22u).sunrise
    check((want.isha - want.maghrib).toMillis() == want.isha.timestampMs!! - want.maghrib.timestampMs!!, "difference")
    check(want.fajr < want.isha && want.isha > want.fajr && want.fajr <= want.fajr.copy() && want.fajr == want.fajr.copy(), "comparisons")
    check(try { none - want.fajr; false } catch (x: IllegalStateException) { "no time" in x.message!! }, "no time")

    check(fails("empty") { MobilePrayerEngine(MobileRules(methods = emptyList())) }, "empty methods")
    check(fails("never") { MobilePrayerEngine(MobileRules(methods = listOf(MobileMethod.MWL, MobileMethod.ISNA))) }, "order of methods")
    check(fails("not both") { MobilePrayerEngine(MobileRules(ishaAngle = 17.0, ishaInterval = 90.0)) }, "angle and interval")
    check(fails("cover") { e.prepare(berlin, MobileRules(methods = listOf(MobileMethod.CALIBRATED))) }, "not covered")
    check(fails("empty") { e.batchDay(emptyList(), 2026, 6u, 1u) } && fails("no such day") { e.day(berlin, 2026, 2u, 30u) }, "empty batch, bad date")

    if (args.isNotEmpty()) File(args[0]).printWriter().use { out ->
        File(args[0] + ".mobile-cases").readLines().forEachIndexed { i, l ->   // lat, lng, zone, country and the rules' JSON, by tabs
            val (lat, lng, tz, cc, json) = l.split("\t")
            val calcs = MobilePrayerEngine(mobileRulesFromJson(json)).prepare(MobileLocation(lat.toDouble(), lng.toDouble(), tz, cc))
            calcs.year(2026).forEach { d -> out.print("$i|${d.date}|${d.source}|${d.authority ?: ""}|" + mobileTimes(d).joinToString(",") { "${it.timestampMs ?: "-"}" } + "\n") }
        }
    }
}
