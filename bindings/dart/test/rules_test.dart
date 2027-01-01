// Run: dart run test/rules_test.dart <path to mihrab_prayer.dll/.so/.dylib> [output file]
// With an output file it also writes times that _regression compares with the other languages.
import 'dart:convert';
import 'dart:io';
import 'package:mihrab_prayer/mihrab_prayer.dart';

void check(bool ok, String what) {
  if (!ok) {
    stderr.writeln('FAIL: $what');
    exit(1);
  }
  print('ok: $what');
}

bool fails(void Function() f, [String text = '']) {
  try {
    f();
  } on MihrabPrayerException catch (e) {
    return e.message.contains(text);
  }
  return false;
}

String times(PrayerDay d) => d.time24.join(' ');

const kazan = Location(55.7963, 49.1088, 'Europe/Moscow', countryCode: 'RU');
const berlin = Location(52.52, 13.405, 'Europe/Berlin', countryCode: 'DE');
const rabat =
    Location(34.0209, -6.8416, 'Africa/Casablanca', countryCode: 'MA');
const makkah = Location(21.4225, 39.8262, 'Asia/Riyadh', countryCode: 'SA');

void main(List<String> args) {
  final mp = MihrabPrayer.open(args[0]);
  final plain = mp.engine();

  // methods, in order
  check(plain.day(kazan, '2026-06-01').source == 'astronomical',
      'default: no authority');
  final auto = mp.engine(
      const Rules(use: [Method.calibrated, Method.localAuthority, Method.mwl]));
  check(auto.day(kazan, '2026-06-01').authority == 'dum-rt',
      'local authority in Kazan');
  check(auto.day(berlin, '2026-06-01').source == 'astronomical',
      'none in Berlin');
  check(auto.day(rabat, '2026-06-01').source == 'calibrated',
      'calibrated first in Rabat');
  const nk = Location(55.6379, 51.815, 'Europe/Moscow', countryCode: 'RU');
  final march = mp.engine(const Rules(use: [Method.dumRt])).month(nk, 2026, 3);
  check(
      march.length == 31 &&
          march.every(
              (d) => d.authority == 'dum-rt' && d.dhuhr.time24 == '11:50'),
      'Nizhnekamsk fixed dhuhr');
  check(mp.methods().map((m) => m.name).join() == Method.values.join(),
      'Method.values is the engine\'s list');

  // every setting reaches the engine, official rules included
  const all = Rules(
    use: [Method.calibrated, Method.moonsighting],
    fajrAngle: 16,
    ishaInterval: 80,
    ramadanIshaInterval: 100,
    maghribAngle: 4,
    asr: 1.5,
    highLatitude: HighLatitude.oneSeventh,
    rounding: PerPrayer(fajr: Rounding.floor),
    offsets: PerPrayer.all(1),
    methodOffsets: false,
    elevation: true,
    elevationOnTwilight: true,
    elevationCoeff: 0.03,
    sunriseDip: 0.8,
    sunsetDip: 0.9,
    shafaq: Shafaq.ahmer,
    midnightRule: Midnight.maghribToSunrise,
    countries: [
      CountryRules(['FR', 'BE'],
          use: [Method.france],
          asr: Madhhab.hanafi,
          offsets: PerPrayer(isha: -2))
    ],
  );
  final a = mp.resolve(all, rabat);
  check(
      a.fajrAngle == 16 &&
          a.ishaInterval == 80 &&
          a.ramadanIshaInterval == 100 &&
          a.maghribAngle == 4 &&
          a.asr == 1.5 &&
          a.rounding['fajr'] == 'floor' &&
          a.offsets['asr'] == 1 &&
          a.methodOffsets['dhuhr'] == 0 &&
          a.custom.length == 16,
      'every setting is applied in Morocco');
  final fr = mp.resolveCountry(all.change(ishaAngle: 13), 'FR');
  check(
      fr.method == 'france' &&
          fr.asr == 'hanafi' &&
          fr.offsets['isha'] == -2 &&
          fr.offsets['fajr'] == 1 &&
          fr.ishaAngle == 13 &&
          fr.ishaInterval == null,
      'country rules, and change()');
  final again =
      Rules.fromJson(jsonDecode(jsonEncode(all)) as Map<String, dynamic>);
  check(jsonEncode(again) == jsonEncode(all), 'rules survive JSON');
  check(
      times(mp
              .engine(const Rules(asr: Madhhab.hanafi))
              .day(rabat, '2026-12-22')) ==
          '05:54 07:26 12:31 15:45 17:27 18:47',
      'hanafi asr in Rabat');
  final sa = mp.engine(const Rules(ishaInterval: 80)).prepare(makkah);
  check(
      sa.day('2026-02-25').isRamadan &&
          sa.day('2026-02-25').isha.timestampMs! -
                  sa.day('2026-02-25').maghrib.timestampMs! ==
              80 * 60000,
      'an interval holds in Ramadan too');

  // one place, many days
  final calc = plain.prepare(rabat);
  final year = calc.year(2026);
  check(
      year.length == 365 &&
          byMonth(year).length == 12 &&
          byMonth(year)[1].length == 28,
      'year and byMonth');
  check(
      times(calc.range('2026-12-22', '2026-12-22').single) ==
          times(plain.day(rabat, '2026-12-22')),
      'range');
  final night = calc.night('2026-12-22');
  check(
      '$night'.contains('middle 23:41') &&
          calc.nightAt(night.middle.dateTime!).date == '2026-12-22' &&
          calc
                  .nightAt(
                      night.end.dateTime!.subtract(const Duration(minutes: 1)))
                  .date ==
              '2026-12-22',
      'night and nightAt');
  final day = calc.day('2026-12-22');
  check(
      day.imsak(10).time24 == '05:44' &&
          day.imsak(-10).time24 == '05:44' &&
          fails(() => day.imsak(21)),
      'imsak');
  check(day.fajr.dateTime == DateTime.utc(2026, 12, 22, 5, 54),
      'dateTime is UTC');
  check(
      calc.applied.methodOffsets['dhuhr'] == 5 &&
          calc
                  .withRules(const Rules(asr: 'hanafi'))
                  .day('2026-12-22')
                  .asr
                  .time24 ==
              '15:45',
      'applied and withRules');
  final report = calc.compare('date,fajr,isha\n2026-12-22,05:54,18:48\n');
  check(
      report.times == 2 &&
          report.exact == 50 &&
          report.within1 == 100 &&
          report.worst.single['prayer'] == 'isha',
      'compare');
  final yemen = mp.resolveCountry(const Rules(), 'YE');
  check(
      yemen.exceptions.any((e) =>
          e.name == 'Marib' &&
          e.nameAr != null &&
          e.changes['fajr_angle'] == 17),
      'exceptions');

  // batches, rules per place
  const isna = Rules(use: [Method.isna], offsets: PerPrayer(fajr: 2));
  const places = [Place(kazan), Place(berlin, isna)];
  final own = plain.prepare(berlin, isna);
  check(
      times(plain.batchDay(places, '2026-06-01')[1]) ==
          times(own.day('2026-06-01')),
      'batchDay');
  String join(List<PrayerDay> d) => d.map(times).join();
  check(
      join(plain.batchMonth(places, 2026, 2)[1]) == join(own.month(2026, 2)) &&
          join(plain.batchYear(places, 2026)[0]) ==
              join(plain.year(kazan, 2026)) &&
          join(plain.batchRange(places, '2026-03-01', '2026-03-09')[1]) ==
              join(own.range('2026-03-01', '2026-03-09')),
      'other batches');

  // differences and comparisons
  final (d1, d2) =
      (plain.day(berlin, '2026-03-01'), plain.day(berlin, '2026-03-01'));
  check(
      (d1.isha - d1.maghrib).inMilliseconds ==
          d1.isha.timestampMs! - d1.maghrib.timestampMs!,
      'difference');
  check(
      d1.fajr < d1.isha &&
          d1.isha > d1.fajr &&
          d1.fajr <= d2.fajr &&
          d1.fajr >= d2.fajr,
      'comparisons');
  check(
      d1.fajr == d2.fajr &&
          d1.fajr.hashCode == d2.fajr.hashCode &&
          d1.fajr != d1.isha,
      'same moment');
  final none = plain
      .day(const Location(78.22, 15.65, 'Arctic/Longyearbyen'), '2026-12-22')
      .sunrise;
  try {
    none - d1.fajr;
    check(false, 'no time');
  } on StateError catch (e) {
    check(e.message.contains('no time') && none.timestampMs == null, 'no time');
  }

  // errors
  check(fails(() => mp.engine(const Rules(use: ['nope'])), 'unknown method'),
      'unknown method');
  check(
      fails(() => mp.engine(const Rules(use: [])), 'empty') &&
          fails(() => mp.engine(const Rules(use: [Method.mwl, Method.isna])),
              'never'),
      'order of use');
  check(
      fails(() => mp.engine(const Rules(ishaAngle: 17, ishaInterval: 90)),
          'not both'),
      'angle and interval');
  check(
      fails(
          () =>
              mp.engine(const Rules(use: [Method.calibrated])).prepare(berlin),
          'cover'),
      'not covered, at prepare');
  check(
      fails(() => plain.batchDay([], '2026-06-01'), 'empty') &&
          fails(() => plain.day(rabat, '2026-02-30')),
      'empty batch, bad date');
  check(
      fails(
          () => plain.day(
              const Location(41, 29, 'Europe/Istanbul', countryCode: 'Turkey'),
              '2026-06-01'),
          'country code'),
      'bad country code');
  check(
      mp.qibla(34.0209, -6.8416).bearingDeg > 90 &&
          mp.solarPosition(DateTime.utc(2026, 6, 21, 12), 0, 0).declinationDeg >
              23,
      'qibla and sun');
  check(
      mp.calibratedCountries().length == 23 &&
          mp.engineVersion().isNotEmpty &&
          mp.rulesVersion().isNotEmpty,
      'versions');

  if (args.length > 1) dump(mp, args[1]);
}

/// Reads `cases.json` beside the output file: [{location, rules}], and writes a year of each.
void dump(MihrabPrayer mp, String out) {
  final cases = jsonDecode(File('$out.cases').readAsStringSync()) as List;
  final lines = <String>[];
  for (final (i, c) in cases.indexed) {
    final calc = mp
        .engine(Rules.fromJson(c['rules'] as Map<String, dynamic>))
        .prepare(Location.fromJson(c['location'] as Map<String, dynamic>));
    for (final d in calc.year(2026)) {
      lines.add(
          '$i|${d.date}|${d.source}|${d.authority ?? ''}|${d.times.map((t) => t.timestampMs ?? '-').join(',')}');
    }
  }
  File(out).writeAsStringSync('${lines.join('\n')}\n');
}
