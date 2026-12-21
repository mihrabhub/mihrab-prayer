// The README's Dart examples, verbatim (only the library path comes from the command line).
// Run: dart run test/readme_test.dart <path to mihrab_prayer.dll/.so/.dylib>
import 'dart:io';
import 'package:mihrab_prayer/mihrab_prayer.dart';

void check(bool ok, String what) {
  if (!ok) {
    stderr.writeln('FAIL: $what');
    exit(1);
  }
  print('ok: $what');
}

void main(List<String> args) {
  final engine = MihrabPrayer.open(args[0]);

  final makkah = {
      'latitude': 21.4225,
      'longitude': 39.8262,
      'time_zone': 'Asia/Riyadh',
      'country_code': 'SA',
      'city_name': 'Makkah',
      'elevation_m': 277.0,
  };
  final day = engine.day(location: makkah, date: '2026-12-15');

  print(day['fajr']['time24']);
  print(day['maghrib']['time24']);
  print('Engine: ${engine.engineVersion()} | Rules: ${engine.rulesVersion()}');

  // --- Rules section ---
  final berlin = {'latitude': 52.52, 'longitude': 13.405, 'time_zone': 'Europe/Berlin', 'country_code': 'DE'};
  final isna = {'preset': 'isna', 'asr_madhhab': 'hanafi', 'offsets': {'fajr': 2}};
  
  final berlinDay = engine.day(location: berlin, date: '2026-12-15', rules: isna);
  final both = engine.batchDay(
    locations: [makkah, {...berlin, 'rules': isna}],
    date: '2026-12-15',
  );
  print(both[1]['day']['fajr']['time24']);
  check(berlinDay['fajr']['minutes'] == both[1]['day']['fajr']['minutes'] && both[0]['ok'] == true, 'README rules example');
  final plain = engine.day(location: berlin, date: '2026-12-15');
  check(berlinDay['asr']['minutes'] > plain['asr']['minutes'], 'README rules change the result');
  check(day['source']['Calibrated']['country_code'] == 'SA', 'README quick start');
}
