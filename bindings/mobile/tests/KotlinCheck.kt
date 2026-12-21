// Kotlin binding check: compiled with the generated UniFFI bindings + MihrabAdhan.kt, run on the JVM with JNA (>= 5.12)
// against the mobile library. Writes a dump compared with the core by _regression tooling.
import com.mihrabhub.prayer.adhan.*
import uniffi.mihrab_prayer_mobile.*
import java.io.File
import java.time.ZoneId

fun check(ok: Boolean, what: String) { if (!ok) { System.err.println("FAIL: $what"); kotlin.system.exitProcess(1) }; println("ok: $what") }

fun loc(lat: Double, lng: Double, tz: String, cc: String?) = MobileLocation(lat, lng, tz, cc, null, null, null, 0.0)

fun rules(preset: MobileMethodPreset? = null, mode: MobileCalculationMode = MobileCalculationMode.AUTO, authorities: String? = null,
          madhhab: MobileAsrMadhhab = MobileAsrMadhhab.SHAFII, hl: MobileHighLatitudeRule = MobileHighLatitudeRule.ANGLE_BASED) =
    MobileRules(mode, preset, null, null, null, madhhab, hl, MobileRoundingMode.NEAREST, null, false, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, authorities)

fun line(key: String, d: MobilePrayerDay) = "$key|${d.date}|${d.source}|${d.authority ?: ""}|" +
    listOf(d.fajr, d.sunrise, d.dhuhr, d.asr, d.maghrib, d.isha).joinToString(",") { it.minutes?.toInt()?.toString() ?: "-" }

// The README's Kotlin examples, verbatim: they must compile and run.
fun readmeExamples() {

    val engine = MobilePrayerEngine(null)   // default rules: calibrated where available, MWL elsewhere
    val makkah = MobileLocation(
        latitude = 21.4225, longitude = 39.8262, timeZone = "Asia/Riyadh",
        countryCode = "SA", cityName = "Makkah", asciiName = null, cityId = null, elevationM = 277.0
    )
    val berlin = MobileLocation(52.52, 13.405, "Europe/Berlin", "DE", "Berlin", null, null, 34.0)
    
    // Prepare once, compute any number of days/months/years with zero repeated setup
    val calc = engine.prepare(makkah)
    val day = calc.day(2026, 12u, 15u)
    val year = calc.year(2026)
    
    // Rules: start from the defaults or a preset, change what you need
    val isna = mobileRules(MobileMethodPreset.ISNA).copy(asrMadhhab = MobileAsrMadhhab.HANAFI, fajrOffsetMin = 2.0)
    val berlinDay = engine.prepareWith(berlin, isna).day(2026, 12u, 15u)             // rules for one place
    val both = engine.batchDayWith(listOf(MobilePlace(makkah, null), MobilePlace(berlin, isna)), 2026, 12u, 15u)
    
    // The user changed the settings: safe while other threads compute
    engine.setRules(isna)
    if (!engine.isCurrent(calc)) { /* prepare the place again */ }
    
    // Multi-core parallel batch across cities (rayon)
    val batch = engine.batchRange(listOf(makkah), "2020-01-01", "2029-12-31")
    check(berlinDay == MobilePrayerEngine(isna).day(berlin, 2026, 12u, 15u) && both[1] == berlinDay && !engine.isCurrent(calc) && batch[0].size == 3653, "README example")
    val auto = MobilePrayerEngine(mobileRules(null).copy(authorities = "auto"))
    val kazan = MobileLocation(55.7963, 49.1088, "Europe/Moscow", "RU", "Kazan", null, null, 60.0)
    check(auto.day(kazan, 2026, 12u, 15u).authority == "dum-rt" && day.fajr.time24.isNotEmpty() && year.size == 365, "README authorities example")
}

// The site's Kotlin example (mihrabhub.com/prayer/library), verbatim.
fun siteExample() {
    val engine = MobilePrayerEngine.calibrated()
    val makkah = MobileLocation(21.4225, 39.8262, "Asia/Riyadh", "SA", "Makkah", null, null, 277.0)
    val day = engine.prepare(makkah).day(2026, 12u, 15u)
    check(day.source == "calibrated", "site example")
}

fun main(args: Array<String>) {
    readmeExamples()
    siteExample()
    val out = File(args[0]).printWriter()
    val kazan = loc(55.7963, 49.1088, "Europe/Moscow", "RU")
    val berlin = loc(52.52, 13.405, "Europe/Berlin", "DE")
    // authorities through the mobile engine: a whole year each
    val auto = MobilePrayerEngine(rules(authorities = "auto"))
    auto.year(kazan, 2026).forEach { out.println(line("auto|kazan", it)) }
    MobilePrayerEngine(rules(authorities = "diyanet")).year(berlin, 2026).forEach { out.println(line("diyanet|berlin", it)) }
    MobilePrayerEngine(rules(authorities = "takvim-izbih")).year(loc(43.8486, 18.3564, "Europe/Sarajevo", "BA"), 2026).forEach { out.println(line("izbih|sarajevo", it)) }
    MobilePrayerEngine(null).year(berlin, 2026).forEach { out.println(line("default|berlin", it)) }
    MobilePrayerEngine(rules(preset = MobileMethodPreset.JORDAN, mode = MobileCalculationMode.ASTRONOMICAL_ONLY)).year(loc(31.95, 35.93, "Asia/Amman", "JO"), 2026).forEach { out.println(line("jordan|amman", it)) }
    // the adhan-style wrapper
    for ((name, m) in listOf("mwl" to CalculationMethod.MUSLIM_WORLD_LEAGUE, "isna" to CalculationMethod.NORTH_AMERICA, "cal" to CalculationMethod.CALIBRATED)) {
        for (mo in 1..12) {
            val pt = PrayerTimes(Coordinates(34.0209, -6.8416), DateComponents(2026, mo, 15), CalculationParameters(method = m, madhab = Madhab.HANAFI),
                ZoneId.of("Africa/Casablanca"), "MA")
            out.println(line("adhan|$name|rabat", pt.day))
        }
    }
    out.close()

    check(auto.day(kazan, 2026, 6u, 1u).authority == "dum-rt", "auto picks dum-rt in Kazan")
    check(auto.day(berlin, 2026, 6u, 1u).authority == null, "Diyanet not auto in Berlin")
    check(auto.day(loc(34.0209, -6.8416, "Africa/Casablanca", "MA"), 2026, 6u, 1u).source == "calibrated", "calibrated first")
    // one engine, rules per place, changes after setup
    val e = MobilePrayerEngine(null)
    val isna = rules(preset = MobileMethodPreset.ISNA, mode = MobileCalculationMode.ASTRONOMICAL_ONLY, madhhab = MobileAsrMadhhab.HANAFI)
    val want = MobilePrayerEngine(isna).day(berlin, 2026, 6u, 1u)
    check(e.prepareWith(berlin, isna).day(2026, 6u, 1u) == want, "prepareWith equals an engine with those rules")
    val b = e.batchDayWith(listOf(MobilePlace(kazan, null), MobilePlace(berlin, isna), MobilePlace(berlin, rules(authorities = "diyanet"))), 2026, 6u, 1u)
    check(b[0] == e.day(kazan, 2026, 6u, 1u) && b[1] == want && b[2].authority == "diyanet", "batchDayWith: rules per place")
    val places = listOf(MobilePlace(kazan, null), MobilePlace(berlin, isna))
    val m = e.batchMonthWith(places, 2026, 2u); val y = e.batchYearWith(places, 2026); val g = e.batchRangeWith(places, "2026-03-01", "2026-03-09")
    check(m[0] == e.month(kazan, 2026, 2u) && m[1] == e.prepareWith(berlin, isna).month(2026, 2u), "batchMonthWith")
    check(y[0] == e.year(kazan, 2026) && y[1] == e.prepareWith(berlin, isna).year(2026), "batchYearWith")
    check(g[1] == e.prepareWith(berlin, isna).range("2026-03-01", "2026-03-09") && g[1].size == 9, "batchRangeWith")
    for (pr in MobileMethodPreset.values()) MobilePrayerEngine(rules(preset = pr)).day(berlin, 2026, 6u, 1u)
    check(true, "every preset, the 7 new ones included")
    val p = e.prepare(berlin)
    check(e.isCurrent(p), "prepared is current")
    e.setRules(isna)
    check(!e.isCurrent(p) && e.day(berlin, 2026, 6u, 1u) == want, "setRules: new defaults, old prepared is a snapshot")
    val threads = (1..4).map { Thread { repeat(30) { e.day(berlin, 2026, 6u, 1u) } }.also { it.start() } }
    repeat(30) { i -> e.setRules(if (i % 2 == 0) isna else rules()) }
    threads.forEach { it.join() }
    check(true, "setRules while other threads compute")
    var threw = false
    try { MobilePrayerEngine(rules(authorities = "nope")) } catch (ex: MobilePrayerException) { threw = true }
    check(threw, "unknown authority is an error")
}
