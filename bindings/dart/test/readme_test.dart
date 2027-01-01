// The README's Dart example, verbatim between the marks (`bindings/python/tests/test_readme.py` compares them).
// Run: dart run test/readme_test.dart <path to mihrab_prayer.dll/.so/.dylib>
import 'package:mihrab_prayer/mihrab_prayer.dart' hide MihrabPrayer;
import 'package:mihrab_prayer/mihrab_prayer.dart' as lib show MihrabPrayer;

void main(List<String> args) {
  final MihrabPrayer = (
    open: (String _) => lib.MihrabPrayer.open(args[0])
  ); // ignore: non_constant_identifier_names
  // README-BEGIN
  final mihrab = MihrabPrayer.open(
      'libmihrab_prayer.so'); // .dll on Windows, .dylib on macOS
  const makkah = Location(21.4225, 39.8262, 'Asia/Riyadh', countryCode: 'SA');
  const paris = Location(48.8566, 2.3522, 'Europe/Paris', countryCode: 'FR');

  final engine = mihrab
      .engine(); // calibrated countries by their official rule, Muslim World League elsewhere
  final calc = engine.prepare(makkah);
  final day = calc.day('2026-12-15');
  print('${day.fajr} ${day.maghrib} ${day.imsak(10)}');
  final months = byMonth(calc.year(2026));

  final night =
      calc.nightAt(DateTime.now()); // the night in progress, or the coming one
  print('${night.middle} ${night.lastThird}');

  // What you set is applied everywhere, official rules included; the rest comes from the method
  const rules = Rules(
    use: [Method.calibrated, Method.localAuthority, Method.mwl],
    asr: Madhhab.hanafi,
    offsets: PerPrayer(fajr: 2),
    countries: [
      CountryRules(['FR'], use: [Method.france])
    ],
  );
  final custom = mihrab.engine(rules);
  final one = engine.prepare(
      paris, rules.change(asr: Madhhab.shafii)); // rules for one place

  // Many places on all cores; a place may have its own rules
  final days = custom.batchDay(
      [const Place(makkah), const Place(paris, Rules())], '2026-12-15');

  // The rule in effect in a country, and the regions where it differs
  print(mihrab
      .resolveCountry(rules, 'YE')
      .exceptions
      .map((region) => region.name));
  // README-END
  if (months.length != 12 ||
      one.applied.method != 'france' ||
      days.first.source != 'calibrated' ||
      days.length != 2 ||
      day.source != 'calibrated') throw StateError('README example');
  print('ok: README example');
}
