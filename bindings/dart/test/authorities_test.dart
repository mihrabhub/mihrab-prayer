// Run: dart run test/authorities_test.dart <path to mihrab_prayer.dll/.so/.dylib>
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
  final mp = MihrabPrayer.open(args[0]);
  final kazan = {'latitude': 55.7963, 'longitude': 49.1088, 'time_zone': 'Europe/Moscow', 'country_code': 'RU'};
  final plain = mp.day(location: kazan, date: '2026-06-01');
  check(plain['source'] == 'Astronomical', 'off by default, no authority key');
  final viaConfig = mp.day(location: kazan, date: '2026-06-01', rules: {'authorities': 'auto'});
  check(viaConfig['source']['Authority']['id'] == 'dum-rt', 'auto picks dum-rt in Kazan');
  final nk = {'latitude': 55.6379, 'longitude': 51.815, 'time_zone': 'Europe/Moscow', 'country_code': 'RU'};
  final m = mp.month(location: nk, year: 2026, month: 3, rules: {'authorities': 'dum-rt'});
  check(m.length == 31 && m.every((d) => d['source']['Authority']['id'] == 'dum-rt' && d['dhuhr']['time24'] == '11:50'), 'Nizhnekamsk fixed dhuhr, all days tagged');
  final berlin = {'latitude': 52.52, 'longitude': 13.405, 'time_zone': 'Europe/Berlin', 'country_code': 'DE'};
  check(mp.day(location: berlin, date: '2026-06-01', rules: {'authorities': 'auto'})['source'] == 'Astronomical', 'Diyanet not auto in Berlin');
  check(mp.day(location: berlin, date: '2026-06-01', rules: {'authorities': 'diyanet'})['source']['Authority']['id'] == 'diyanet', 'Diyanet on request in Berlin');
  final batch = mp.batchDay(locations: [kazan, {...berlin, 'rules': {'preset': 'isna'}}], date: '2026-06-01', rules: {'authorities': 'auto'});
  final isna = mp.day(location: berlin, date: '2026-06-01', rules: {'preset': 'isna'});
  check(batch[0]['day']['source']['Authority']['id'] == 'dum-rt' && batch[1]['day'].toString() == isna.toString(), 'batch: rules per location');
  var threw = false;
  try {
    mp.day(location: kazan, date: '2026-06-01', rules: {'authorities': 'nope'});
  } on StateError {
    threw = true;
  }
  check(threw, 'unknown authority is an error');
}
