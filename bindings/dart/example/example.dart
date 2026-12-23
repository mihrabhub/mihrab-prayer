// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

import 'package:mihrab_prayer/mihrab_prayer.dart';

void main() {
  // The prebuilt native library from GitHub Releases
  // (.so on Linux/Android, .dll on Windows, .dylib on macOS/iOS).
  final mihrab = MihrabPrayer.open('libmihrab_prayer.so');
  final engine = mihrab.engine(const Rules(asr: Madhhab.hanafi));

  const makkah = Location(21.4225, 39.8262, 'Asia/Riyadh', countryCode: 'SA');
  final day = engine.day(makkah, '2026-12-15');
  print('Fajr:    ${day.fajr}');
  print('Sunrise: ${day.sunrise}');
  print('Dhuhr:   ${day.dhuhr}');
  print('Asr:     ${day.asr}');
  print('Maghrib: ${day.maghrib}');
  print('Isha:    ${day.isha}');

  print('Istanbul Qibla: ${mihrab.qibla(41.0082, 28.9784).bearingDeg} deg');
  print('Engine: ${mihrab.engineVersion()} | Rules: ${mihrab.rulesVersion()}');
}
