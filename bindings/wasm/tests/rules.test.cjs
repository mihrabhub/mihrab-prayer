// Run: wasm-pack build --target nodejs && node tests/rules.test.cjs [package folder] [output file]
// With an output file it also writes times that _regression compares with the other languages.
const path = require("path"), fs = require("fs"), assert = require("assert/strict");
const mp = require(path.resolve(process.argv[2] ?? path.join(__dirname, "../pkg")));
const { PrayerEngine, Method, Madhhab, HighLatitude, Rounding, Shafaq, Midnight } = mp;
const ok = (value, what) => { assert(value, what); console.log("ok:", what); };
const throws = (f, text, what) => { assert.throws(f, (e) => e instanceof Error && text.test(e.message), what); console.log("ok:", what); };
const PRAYERS = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"];
const times = (d) => PRAYERS.map((p) => d[p].time24).join(" ");
const place = (latitude, longitude, time_zone, country_code) => ({ latitude, longitude, time_zone, country_code });
const kazan = place(55.7963, 49.1088, "Europe/Moscow", "RU"), berlin = place(52.52, 13.405, "Europe/Berlin", "DE");
const rabat = place(34.0209, -6.8416, "Africa/Casablanca", "MA"), makkah = place(21.4225, 39.8262, "Asia/Riyadh", "SA");

const plain = new PrayerEngine();
ok(plain.day(kazan, "2026-06-01").source === "astronomical", "default: no authority");
const auto = new PrayerEngine({ use: [Method.CALIBRATED, Method.LOCAL_AUTHORITY, Method.MWL] });
ok(auto.day(kazan, "2026-06-01").authority === "dum-rt" && auto.day(berlin, "2026-06-01").source === "astronomical" && auto.day(rabat, "2026-06-01").source === "calibrated", "order of use");

// constants are the plain names
ok(Method.ISNA === "isna" && Method.DUM_RT === "dum-rt" && Madhhab.HANAFI === "hanafi" && Shafaq.AHMER === "ahmer", "constants are strings");
assert.deepEqual(mp.methods().map((m) => m.name), Method.ALL);
for (const n of Method.ALL) assert.equal(Method[n.toUpperCase().replace("-", "_")], n);
for (const [cls, key, extra] of [[HighLatitude, "high_latitude", {}], [Rounding, "rounding", {}], [Shafaq, "shafaq", { use: "moonsighting" }], [Midnight, "midnight_rule", {}], [Madhhab, "asr", {}]]) {
  const names = Object.getOwnPropertyNames(cls).filter((k) => /^[A-Z_]+$/.test(k));
  assert(names.length >= 2);
  for (const k of names) new PrayerEngine({ ...extra, [key]: cls[k] });
}
ok(true, "every constant is accepted");

// every setting reaches the engine, official rules included
const all = {
  use: ["calibrated", "moonsighting"], fajr_angle: 16, isha_interval: 80, ramadan_isha_interval: 100, maghrib_angle: 4, asr: 1.5,
  high_latitude: "one_seventh", rounding: { fajr: "floor" }, offsets: 1, method_offsets: false, elevation: true, elevation_on_twilight: true,
  elevation_coeff: 0.03, sunrise_dip: 0.8, sunset_dip: 0.9, shafaq: "ahmer", midnight_rule: "maghrib_to_sunrise",
  countries: [{ code: ["FR", "BE"], use: "france", asr: "hanafi", offsets: { isha: -2 } }],
};
const a = mp.resolveRules(all, rabat);
ok(a.fajr_angle === 16 && a.isha_interval === 80 && a.ramadan_isha_interval === 100 && a.maghrib_angle === 4 && a.asr === 1.5 && a.rounding.fajr === "floor" && a.offsets.asr === 1 && a.method_offsets.dhuhr === 0 && a.custom.length === 16, "every setting is applied in Morocco");
const changed = mp.changeRules(all, { isha_angle: 13, fajr_angle: null });
const fr = mp.resolveRules(changed, "FR");
ok(fr.method === "france" && fr.asr === "hanafi" && fr.offsets.isha === -2 && fr.offsets.fajr === 1 && fr.isha_angle === 13 && fr.isha_interval === null && fr.fajr_angle === 12, "country rules, and changeRules");
const engine = new PrayerEngine(all);
assert.deepEqual(new PrayerEngine(JSON.parse(JSON.stringify(engine.rules))).rules, engine.rules);
ok(new PrayerEngine({ use: "mwl", asr: undefined }).rules.asr === undefined, "undefined fields are left out");
ok(times(new PrayerEngine({ asr: "hanafi" }).day(rabat, "2026-12-22")) === "05:54 07:26 12:31 15:45 17:27 18:47", "hanafi asr in Rabat");
const sa = new PrayerEngine({ isha_interval: 80 }).day(makkah, "2026-02-25");
ok(sa.is_ramadan && sa.isha.timestamp_ms - sa.maghrib.timestamp_ms === 80 * 60000, "an interval holds in Ramadan too");

// one place, many days
const calc = plain.prepare(rabat), year = calc.year(2026), day = calc.day("2026-12-22");
const months = mp.byMonth(year);
ok(year.length === 365 && months.length === 12 && months[1].length === 28 && months[1][0] === year[31], "year and byMonth");
const night = calc.night("2026-12-22");
ok(night.middle.time24 === "23:41" && calc.nightAt(new Date(night.middle.timestamp_ms)).date === "2026-12-22" && calc.nightAt(night.end.timestamp_ms - 60000).date === "2026-12-22", "night and nightAt");
ok(mp.imsak(day, 10).time24 === "05:44" && mp.imsak(day, -10).time24 === "05:44", "imsak");
ok(new Date(day.fajr.timestamp_ms).toISOString() === "2026-12-22T05:54:00.000Z", "timestamps");
ok(calc.applied.method_offsets.dhuhr === 5 && calc.withRules({ asr: "hanafi" }).day("2026-12-22").asr.time24 === "15:45" && calc.location.country_code === "MA", "applied and withRules");
const report = calc.compare("date,fajr,isha\n2026-12-22,05:54,18:48\n");
ok(report.exact === 50 && report.within_1 === 100 && report.worst[0].prayer === "isha", "compare");
ok(mp.resolveRules(null, "YE").exceptions.some((e) => e.name === "Marib" && e.changes.fajr_angle === 17), "exceptions");
const polar = plain.day(place(69.65, 18.96, "Europe/Oslo", "NO"), "2026-06-21");
ok(polar.sunrise.time24 === "--:--" && polar.sunrise.minutes === null, "no time is null");
ok(plain.isCurrent(calc) && (plain.setRules({ use: "isna" }), !plain.isCurrent(calc)) && plain.day(berlin, "2026-06-01").source === "astronomical", "setRules");
plain.setRules({});

// batches, rules per place
const isna = { use: "isna", offsets: { fajr: 2 } }, places = [kazan, [berlin, isna], [rabat, null]], own = plain.prepare(berlin, isna);
assert.deepEqual(plain.batchDay(places, "2026-06-01")[1], own.day("2026-06-01"));
assert.deepEqual(plain.batchDay(places, "2026-06-01")[2], calc.day("2026-06-01"));
assert.deepEqual(plain.batchMonth(places, 2026, 2)[1], own.month(2026, 2));
assert.deepEqual(plain.batchYear(places, 2026)[0], plain.year(kazan, 2026));
assert.deepEqual(plain.batchRange(places, "2026-03-01", "2026-03-09")[1], own.range("2026-03-01", "2026-03-09"));
ok(true, "batches");

// differences and comparisons
{
  const a = plain.day(berlin, "2026-03-01"), none = plain.day(place(78.22, 15.65, "Arctic/Longyearbyen"), "2026-12-22").sunrise;
  ok(mp.differenceMs(a.isha, a.maghrib) === a.isha.timestamp_ms - a.maghrib.timestamp_ms && mp.differenceMs(a.fajr, a.isha) < 0, "differenceMs");
  ok(mp.compareTimes(a.fajr, a.isha) === -1 && mp.compareTimes(a.isha, a.fajr) === 1 && mp.compareTimes(a.fajr, { ...a.fajr }) === 0, "compareTimes");
  assert.deepEqual([a.isha, a.fajr, a.asr].sort(mp.compareTimes), [a.fajr, a.asr, a.isha]);
  ok(mp.isSameTime(a.fajr, { ...a.fajr }) && !mp.isSameTime(a.fajr, a.isha) && !mp.isSameTime(a.fajr, none) && mp.isSameTime(none, none), "isSameTime");
  throws(() => mp.differenceMs(none, a.fajr), /no time/, "no time");
  throws(() => mp.compareTimes(a.fajr, "05:00"), /expected/, "not a time");
}

throws(() => new PrayerEngine({ use: "nope" }), /unknown method/, "unknown method");
throws(() => new PrayerEngine({ use: [] }), /empty/, "empty use");
throws(() => new PrayerEngine({ use: ["mwl", "isna"] }), /never/, "order of use");
throws(() => new PrayerEngine({ fajr_angel: 15 }), /unknown setting/, "unknown setting");
throws(() => new PrayerEngine({ isha_angle: 17, isha_interval: 90 }), /not both/, "angle and interval");
throws(() => new PrayerEngine({ use: "calibrated" }).prepare(berlin), /cover/, "not covered");
throws(() => plain.batchDay([], "2026-06-01"), /empty/, "empty batch");
throws(() => plain.day(rabat, "2026-02-30"), /not a date/, "bad date");
throws(() => plain.day(place(41, 29, "Europe/Istanbul", "Turkey"), "2026-06-01"), /country code/, "bad country code");
throws(() => calc.nightAt(new Date(NaN)), /moment/, "bad moment");
throws(() => mp.imsak(day, 21), /20 minutes/, "imsak limit");
ok(mp.qibla(34.0209, -6.8416).bearing_deg > 90 && mp.solarPosition(new Date(Date.UTC(2026, 5, 21, 12)), 0, 0).declination_deg > 23, "qibla and sun");
ok(mp.calibratedCountries().length === 23 && mp.isCalibratedCountry("MA") && mp.engineVersion() && mp.rulesVersion(), "versions");

if (process.argv[3]) {
  const out = process.argv[3], lines = [];
  JSON.parse(fs.readFileSync(out + ".cases", "utf8")).forEach((c, i) => {
    for (const d of new PrayerEngine(c.rules).prepare(c.location).year(2026)) lines.push(`${i}|${d.date}|${d.source}|${d.authority ?? ""}|${PRAYERS.map((p) => d[p].timestamp_ms ?? "-")}`);
  });
  fs.writeFileSync(out, lines.join("\n") + "\n");
}
