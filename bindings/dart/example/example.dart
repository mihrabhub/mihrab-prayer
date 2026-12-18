// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:mihrab_prayer/mihrab_prayer.dart';

void main() {
  // Load the prebuilt native library from GitHub Releases
  // (.so on Linux/Android, .dll on Windows, .dylib on macOS/iOS).
  final engine = MihrabPrayer.open('libmihrab_prayer.so');

  final day = engine.day(
    location: {
      'latitude': 21.4225,
      'longitude': 39.8262,
      'time_zone': 'Asia/Riyadh',
      'country_code': 'SA',
      'city_name': 'Makkah',
      'elevation_m': 277.0,
    },
    date: '2026-12-15',
  );

  print('Fajr:    ${day['fajr']['time24']}');
  print('Sunrise: ${day['sunrise']['time24']}');
  print('Dhuhr:   ${day['dhuhr']['time24']}');
  print('Asr:     ${day['asr']['time24']}');
  print('Maghrib: ${day['maghrib']['time24']}');
  print('Isha:    ${day['isha']['time24']}');

  final qibla = engine.qibla(41.0082, 28.9784);
  print('Istanbul Qibla: ${qibla['bearing_deg']} deg');
  print('Engine: ${engine.engineVersion()} | Rules: ${engine.rulesVersion()}');
}
