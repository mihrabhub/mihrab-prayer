// Copyright (c) 2026 MihrabHub - https://mihrabhub.com - https://github.com/mihrabhub/mihrab-prayer
// This Source Code Form is subject to the terms of the Mozilla Public License, v. 2.0. If a copy of the MPL
// was not distributed with this file, You can obtain one at https://mozilla.org/MPL/2.0/.

/// Offline Islamic prayer times for Dart and Flutter, computed by the native Rust library through `dart:ffi`:
/// official rules calibrated against the national calendars of 23 countries, and an astronomical solver everywhere.
///
/// ```dart
/// final mihrab = MihrabPrayer.open('libmihrab_prayer.so');
/// final engine = mihrab.engine(const Rules(asr: Madhhab.hanafi));
/// const rabat = Location(34.0209, -6.8416, 'Africa/Casablanca', countryCode: 'MA');
/// print(engine.day(rabat, '2026-12-22').time24);
/// ```
///
/// Wrong input throws a [MihrabPrayerException] with the reason.
library mihrab_prayer;

import 'dart:convert';
import 'dart:ffi';
import 'package:ffi/ffi.dart';

/// Wrong input: a bad place, date or rule, or a place no method covers.
class MihrabPrayerException implements Exception {
  /// Creates one.
  const MihrabPrayerException(this.message);

  /// The reason, in English.
  final String message;

  @override
  String toString() => 'MihrabPrayerException: $message';
}

/// The methods that `use` accepts. Each is its plain name, so `'isna'` works as well.
abstract final class Method {
  /// The official rule of the calibrated countries; covers those only.
  static const calibrated = 'calibrated';

  /// The official body of the place, where there is one.
  static const localAuthority = 'local_authority';

  /// Diyanet, Turkey.
  static const diyanet = 'diyanet';

  /// Spiritual Administration of Muslims of Tatarstan.
  static const dumRt = 'dum-rt';

  /// Islamic Community in Bosnia and Herzegovina.
  static const takvimIzbih = 'takvim-izbih';

  /// Muslim World League (18° / 17°).
  static const mwl = 'mwl';

  /// Islamic Society of North America (15° / 15°).
  static const isna = 'isna';

  /// Egyptian General Authority of Survey (19.5° / 17.5°).
  static const egypt = 'egypt';

  /// Umm Al-Qura University, Makkah (18.5° / 90 min, 120 in Ramadan).
  static const ummAlQura = 'umm_al_qura';

  /// University of Islamic Sciences, Karachi (18° / 18°).
  static const karachi = 'karachi';

  /// Dubai (18.2° / 18.2°).
  static const dubai = 'dubai';

  /// Qatar (18° / 90 min).
  static const qatar = 'qatar';

  /// Kuwait (18° / 17.5°).
  static const kuwait = 'kuwait';

  /// Singapore, MUIS (20° / 18°).
  static const singapore = 'singapore';

  /// Diyanet's angles (18° / 17°) and temkin; its full model is [diyanet].
  static const turkeyDiyanet = 'turkey_diyanet';

  /// Moonsighting Committee Worldwide (seasonal twilight).
  static const moonsighting = 'moonsighting';

  /// Gulf region (19.5° / 90 min).
  static const gulf = 'gulf';

  /// Union des Organisations Islamiques de France (12° / 12°).
  static const france = 'france';

  /// Spiritual Administration of Muslims of Russia (16° / 15°).
  static const russia = 'russia';

  /// JAKIM, Malaysia (20° / 18°).
  static const jakim = 'jakim';

  /// Kemenag, Indonesia (20° / 18°).
  static const kemenag = 'kemenag';

  /// Tunisia (18° / 18°).
  static const tunisia = 'tunisia';

  /// Algeria (18° / 17°).
  static const algeria = 'algeria';

  /// Morocco (19° / 17°).
  static const morocco = 'morocco';

  /// Comunidade Islâmica de Lisboa, Portugal (18° / 77 min).
  static const portugal = 'portugal';

  /// Ministry of Awqaf, Jordan (18° / 18°).
  static const jordan = 'jordan';

  /// All of them, in this order.
  static const values = [
    calibrated,
    localAuthority,
    diyanet,
    dumRt,
    takvimIzbih,
    mwl,
    isna,
    egypt,
    ummAlQura,
    karachi,
    dubai,
    qatar,
    kuwait,
    singapore,
    turkeyDiyanet,
    moonsighting,
    gulf,
    france,
    russia,
    jakim,
    kemenag,
    tunisia,
    algeria,
    morocco,
    portugal,
    jordan,
  ];
}

/// When asr begins.
abstract final class Madhhab {
  /// A shadow of one length.
  static const shafii = 'shafii';

  /// The same as [shafii].
  static const maliki = 'maliki';

  /// The same as [shafii].
  static const hanbali = 'hanbali';

  /// A shadow of two lengths: a later asr.
  static const hanafi = 'hanafi';
}

/// Fajr and isha where the sun does not reach their angle.
abstract final class HighLatitude {
  /// The angle divided by 60, as a part of the night.
  static const angleBased = 'angle_based';

  /// One seventh of the night.
  static const oneSeventh = 'one_seventh';

  /// Half of the night.
  static const middleOfTheNight = 'middle_of_the_night';

  /// The twilight of latitude 48.5°.
  static const nearestLatitude = 'nearest_latitude';

  /// No time.
  static const none = 'none';
}

/// How times are rounded to the minute.
abstract final class Rounding {
  /// To the nearest minute.
  static const nearest = 'nearest';

  /// Up.
  static const ceil = 'ceil';

  /// Down.
  static const floor = 'floor';

  /// Not rounded: times keep their seconds.
  static const none = 'none';
}

/// Twilight of isha in the `moonsighting` method.
abstract final class Shafaq {
  /// Between the red and the white.
  static const general = 'general';

  /// Red.
  static const ahmer = 'ahmer';

  /// White.
  static const abyad = 'abyad';
}

/// Where the night ends.
abstract final class Midnight {
  /// At the next day's fajr.
  static const maghribToFajr = 'maghrib_to_fajr';

  /// At the next day's sunrise.
  static const maghribToSunrise = 'maghrib_to_sunrise';
}

/// A place to compute prayer times for.
class Location {
  /// A place at [latitude] and [longitude], in degrees.
  const Location(
    this.latitude,
    this.longitude,
    this.timeZone, {
    this.countryCode,
    this.cityName,
    this.asciiName,
    this.cityId,
    this.elevationM = 0,
  });

  /// Reads what [toJson] wrote.
  factory Location.fromJson(Map<String, dynamic> j) => Location(
        (j['latitude'] as num).toDouble(),
        (j['longitude'] as num).toDouble(),
        j['time_zone'] as String,
        countryCode: j['country_code'] as String?,
        cityName: j['city_name'] as String?,
        asciiName: j['ascii_name'] as String?,
        cityId: j['city_id'] as String?,
        elevationM: ((j['elevation_m'] ?? 0) as num).toDouble(),
      );

  /// Degrees, north positive.
  final double latitude;

  /// Degrees, east positive.
  final double longitude;

  /// IANA name, e.g. `Africa/Casablanca`.
  final String timeZone;

  /// Two-letter ISO code, e.g. `MA`. The official rules need it.
  final String? countryCode;

  /// City name; a few official rules use it to recognise a city.
  final String? cityName;

  /// The city name in Latin letters, used the same way.
  final String? asciiName;

  /// An identifier of the city, used the same way.
  final String? cityId;

  /// Height above sea level in metres.
  final double elevationM;

  /// The place as JSON.
  Map<String, dynamic> toJson() => {
        'latitude': latitude,
        'longitude': longitude,
        'time_zone': timeZone,
        if (countryCode != null) 'country_code': countryCode,
        if (cityName != null) 'city_name': cityName,
        if (asciiName != null) 'ascii_name': asciiName,
        if (cityId != null) 'city_id': cityId,
        'elevation_m': elevationM,
      };
}

/// A value for some prayers, or the same one for [all].
class PerPrayer<T extends Object> {
  /// A value for each prayer named; the others keep the method's.
  const PerPrayer(
      {this.fajr, this.sunrise, this.dhuhr, this.asr, this.maghrib, this.isha});

  /// The same value for the six times.
  const PerPrayer.all(T value)
      : fajr = value,
        sunrise = value,
        dhuhr = value,
        asr = value,
        maghrib = value,
        isha = value;

  /// Reads one value or a map by prayer.
  static PerPrayer<T>? fromJson<T extends Object>(Object? j) {
    if (j == null) return null;
    if (j is! Map) return PerPrayer.all(j as T);
    return PerPrayer(
      fajr: j['fajr'] as T?,
      sunrise: j['sunrise'] as T?,
      dhuhr: j['dhuhr'] as T?,
      asr: j['asr'] as T?,
      maghrib: j['maghrib'] as T?,
      isha: j['isha'] as T?,
    );
  }

  /// One prayer's value.
  final T? fajr, sunrise, dhuhr, asr, maghrib, isha;

  /// The values by prayer.
  Map<String, T> toJson() => {
        if (fajr != null) 'fajr': fajr!,
        if (sunrise != null) 'sunrise': sunrise!,
        if (dhuhr != null) 'dhuhr': dhuhr!,
        if (asr != null) 'asr': asr!,
        if (maghrib != null) 'maghrib': maghrib!,
        if (isha != null) 'isha': isha!,
      };
}

/// The settings shared by [Rules] and [CountryRules]. Each one you set is applied to whatever method computes the
/// place, official rules included; each one you leave out comes from that method.
abstract class RuleSettings {
  /// For the subclasses.
  const RuleSettings({
    this.use,
    this.fajrAngle,
    this.ishaAngle,
    this.ishaInterval,
    this.ramadanIshaInterval,
    this.maghribAngle,
    this.asr,
    this.highLatitude,
    this.rounding,
    this.offsets,
    this.methodOffsets,
    this.elevation,
    this.elevationOnTwilight,
    this.elevationCoeff,
    this.sunriseDip,
    this.sunsetDip,
    this.shafaq,
    this.midnightRule,
  });

  /// The methods to use, in order: the first one that covers the place computes it. See [Method].
  final List<String>? use;

  /// Degrees of the sun below the horizon at fajr (8 to 24).
  final num? fajrAngle;

  /// Degrees of the sun below the horizon at isha (8 to 24), all year.
  final num? ishaAngle;

  /// Isha this many minutes after maghrib, all year, instead of an angle. Not together with
  /// [ishaAngle].
  final num? ishaInterval;

  /// The same in Ramadan only; the rest of the year keeps its angle or interval.
  final num? ramadanIshaInterval;

  /// Degrees of the sun below the horizon at maghrib, instead of sunset.
  final num? maghribAngle;

  /// When asr begins: a [Madhhab], or a shadow length as a number (0.5 to 3).
  final Object? asr;

  /// Fajr and isha where the sun does not reach their angle: a [HighLatitude].
  final String? highLatitude;

  /// How times are rounded to the minute: a [Rounding], for all prayers or some.
  final PerPrayer<String>? rounding;

  /// Your minutes, always added (negative: earlier), for all prayers or some.
  final PerPrayer<num>? offsets;

  /// `false` leaves out the method's own minutes.
  final bool? methodOffsets;

  /// Whether the place's elevation counts for sunrise and maghrib.
  final bool? elevation;

  /// Whether it also counts for fajr and isha.
  final bool? elevationOnTwilight;

  /// Horizon dip in degrees per square root of a metre.
  final num? elevationCoeff;

  /// Degrees of the sun's centre below the horizon at sunrise, before elevation.
  final num? sunriseDip;

  /// The same at sunset.
  final num? sunsetDip;

  /// Twilight of isha in the `moonsighting` method: a [Shafaq].
  final String? shafaq;

  /// Where the night ends for its middle and last third: a [Midnight].
  final String? midnightRule;

  Map<String, dynamic> _settings() => {
        if (use != null) 'use': use,
        if (fajrAngle != null) 'fajr_angle': fajrAngle,
        if (ishaAngle != null) 'isha_angle': ishaAngle,
        if (ishaInterval != null) 'isha_interval': ishaInterval,
        if (ramadanIshaInterval != null)
          'ramadan_isha_interval': ramadanIshaInterval,
        if (maghribAngle != null) 'maghrib_angle': maghribAngle,
        if (asr != null) 'asr': asr,
        if (highLatitude != null) 'high_latitude': highLatitude,
        if (rounding != null) 'rounding': rounding!.toJson(),
        if (offsets != null) 'offsets': offsets!.toJson(),
        if (methodOffsets != null) 'method_offsets': methodOffsets,
        if (elevation != null) 'elevation': elevation,
        if (elevationOnTwilight != null)
          'elevation_on_twilight': elevationOnTwilight,
        if (elevationCoeff != null) 'elevation_coeff': elevationCoeff,
        if (sunriseDip != null) 'sunrise_dip': sunriseDip,
        if (sunsetDip != null) 'sunset_dip': sunsetDip,
        if (shafaq != null) 'shafaq': shafaq,
        if (midnightRule != null) 'midnight_rule': midnightRule,
      };
}

/// What differs in one country or several. Offsets and rounding are laid over the general ones prayer by prayer.
class CountryRules extends RuleSettings {
  /// Rules for these country [codes], e.g. `['US', 'CA']`.
  const CountryRules(
    this.codes, {
    super.use,
    super.fajrAngle,
    super.ishaAngle,
    super.ishaInterval,
    super.ramadanIshaInterval,
    super.maghribAngle,
    super.asr,
    super.highLatitude,
    super.rounding,
    super.offsets,
    super.methodOffsets,
    super.elevation,
    super.elevationOnTwilight,
    super.elevationCoeff,
    super.sunriseDip,
    super.sunsetDip,
    super.shafaq,
    super.midnightRule,
  });

  /// Reads what [toJson] wrote.
  factory CountryRules.fromJson(Map<String, dynamic> j) => CountryRules(
        j['code'] is List
            ? (j['code'] as List).cast<String>()
            : [j['code'] as String],
        use: _names(j['use']),
        fajrAngle: j['fajr_angle'] as num?,
        ishaAngle: j['isha_angle'] as num?,
        ishaInterval: j['isha_interval'] as num?,
        ramadanIshaInterval: j['ramadan_isha_interval'] as num?,
        maghribAngle: j['maghrib_angle'] as num?,
        asr: j['asr'] as Object?,
        highLatitude: j['high_latitude'] as String?,
        rounding: PerPrayer.fromJson<String>(j['rounding']),
        offsets: PerPrayer.fromJson<num>(j['offsets']),
        methodOffsets: j['method_offsets'] as bool?,
        elevation: j['elevation'] as bool?,
        elevationOnTwilight: j['elevation_on_twilight'] as bool?,
        elevationCoeff: j['elevation_coeff'] as num?,
        sunriseDip: j['sunrise_dip'] as num?,
        sunsetDip: j['sunset_dip'] as num?,
        shafaq: j['shafaq'] as String?,
        midnightRule: j['midnight_rule'] as String?,
      );

  /// Two-letter country codes.
  final List<String> codes;

  /// What is set, as JSON.
  Map<String, dynamic> toJson() => {'code': codes, ..._settings()};
}

/// How prayer times are computed. Every setting is optional; without any, the calibrated countries use their official
/// rule and the rest of the world the Muslim World League's method.
///
/// ```dart
/// const rules = Rules(
///   use: [Method.calibrated, Method.localAuthority, Method.mwl],
///   asr: Madhhab.hanafi,
///   offsets: PerPrayer(fajr: 2),
///   countries: [CountryRules(['FR'], use: [Method.france])],
/// );
/// ```
class Rules extends RuleSettings {
  /// Rules with these settings. They are checked when given to an engine.
  const Rules({
    super.use,
    this.countries,
    super.fajrAngle,
    super.ishaAngle,
    super.ishaInterval,
    super.ramadanIshaInterval,
    super.maghribAngle,
    super.asr,
    super.highLatitude,
    super.rounding,
    super.offsets,
    super.methodOffsets,
    super.elevation,
    super.elevationOnTwilight,
    super.elevationCoeff,
    super.sunriseDip,
    super.sunsetDip,
    super.shafaq,
    super.midnightRule,
  });

  /// Reads what [toJson] wrote.
  factory Rules.fromJson(Map<String, dynamic> j) => Rules(
        use: _names(j['use']),
        countries: j['countries'] == null
            ? null
            : [
                for (final c in j['countries'] is List
                    ? j['countries'] as List
                    : [j['countries']])
                  CountryRules.fromJson((c as Map).cast<String, dynamic>())
              ],
        fajrAngle: j['fajr_angle'] as num?,
        ishaAngle: j['isha_angle'] as num?,
        ishaInterval: j['isha_interval'] as num?,
        ramadanIshaInterval: j['ramadan_isha_interval'] as num?,
        maghribAngle: j['maghrib_angle'] as num?,
        asr: j['asr'] as Object?,
        highLatitude: j['high_latitude'] as String?,
        rounding: PerPrayer.fromJson<String>(j['rounding']),
        offsets: PerPrayer.fromJson<num>(j['offsets']),
        methodOffsets: j['method_offsets'] as bool?,
        elevation: j['elevation'] as bool?,
        elevationOnTwilight: j['elevation_on_twilight'] as bool?,
        elevationCoeff: j['elevation_coeff'] as num?,
        sunriseDip: j['sunrise_dip'] as num?,
        sunsetDip: j['sunset_dip'] as num?,
        shafaq: j['shafaq'] as String?,
        midnightRule: j['midnight_rule'] as String?,
      );

  /// What differs in some countries.
  final List<CountryRules>? countries;

  /// These rules with some settings changed. An isha angle takes the place of an interval, and the reverse.
  /// Offsets and rounding given here replace the present ones. To take a setting out, make new [Rules].
  Rules change({
    List<String>? use,
    List<CountryRules>? countries,
    num? fajrAngle,
    num? ishaAngle,
    num? ishaInterval,
    num? ramadanIshaInterval,
    num? maghribAngle,
    Object? asr,
    String? highLatitude,
    PerPrayer<String>? rounding,
    PerPrayer<num>? offsets,
    bool? methodOffsets,
    bool? elevation,
    bool? elevationOnTwilight,
    num? elevationCoeff,
    num? sunriseDip,
    num? sunsetDip,
    String? shafaq,
    String? midnightRule,
  }) =>
      Rules(
        use: use ?? this.use,
        countries: countries ?? this.countries,
        fajrAngle: fajrAngle ?? this.fajrAngle,
        ishaAngle: ishaAngle ?? (ishaInterval != null ? null : this.ishaAngle),
        ishaInterval:
            ishaInterval ?? (ishaAngle != null ? null : this.ishaInterval),
        ramadanIshaInterval: ramadanIshaInterval ??
            (ishaAngle != null ? null : this.ramadanIshaInterval),
        maghribAngle: maghribAngle ?? this.maghribAngle,
        asr: asr ?? this.asr,
        highLatitude: highLatitude ?? this.highLatitude,
        rounding: rounding ?? this.rounding,
        offsets: offsets ?? this.offsets,
        methodOffsets: methodOffsets ?? this.methodOffsets,
        elevation: elevation ?? this.elevation,
        elevationOnTwilight: elevationOnTwilight ?? this.elevationOnTwilight,
        elevationCoeff: elevationCoeff ?? this.elevationCoeff,
        sunriseDip: sunriseDip ?? this.sunriseDip,
        sunsetDip: sunsetDip ?? this.sunsetDip,
        shafaq: shafaq ?? this.shafaq,
        midnightRule: midnightRule ?? this.midnightRule,
      );

  /// What is set, as JSON, to store it.
  Map<String, dynamic> toJson() => {
        ..._settings(),
        if (countries != null)
          'countries': [for (final c in countries!) c.toJson()],
      };
}

List<String>? _names(Object? v) => v == null
    ? null
    : v is List
        ? v.cast<String>()
        : [v as String];

Map<String, dynamic> _map(Object? v) => (v as Map).cast<String, dynamic>();

/// One prayer's time.
class PrayerInstant {
  PrayerInstant._(this.json);

  /// The time as JSON.
  final Map<String, dynamic> json;

  /// Local time `HH:MM`, or `--:--` when there is none (polar day or night).
  String get time24 => json['time24'] as String;

  /// Local time `HH:MM:SS`.
  String get timeHms => json['time_hms'] as String;

  /// Minutes after the local midnight that begins the day (1440 or more: after the next midnight), or null.
  double? get minutes => (json['minutes'] as num?)?.toDouble();

  /// Unix time in milliseconds, or null.
  int? get timestampMs => json['timestamp_ms'] as int?;

  /// The instant in UTC, or null. For a notification or a countdown.
  DateTime? get dateTime => timestampMs == null
      ? null
      : DateTime.fromMillisecondsSinceEpoch(timestampMs!, isUtc: true);

  int get _ms =>
      timestampMs ?? (throw StateError('PrayerInstant has no time ("--:--")'));

  /// The time from [other] to this one. Throws a [StateError] when one of them has no time.
  Duration operator -(PrayerInstant other) =>
      Duration(milliseconds: _ms - other._ms);

  /// Whether this moment is before [other]. The four comparisons throw a [StateError] when one of them has no time.
  bool operator <(PrayerInstant other) => _ms < other._ms;

  /// Whether this moment is [other] or before it.
  bool operator <=(PrayerInstant other) => _ms <= other._ms;

  /// Whether this moment is after [other].
  bool operator >(PrayerInstant other) => _ms > other._ms;

  /// Whether this moment is [other] or after it.
  bool operator >=(PrayerInstant other) => _ms >= other._ms;

  /// Whether both are the same moment, or both have no time.
  @override
  bool operator ==(Object other) =>
      other is PrayerInstant && timestampMs == other.timestampMs;

  @override
  int get hashCode => timestampMs.hashCode;

  @override
  String toString() => time24;
}

/// The prayer times of one day at one place.
class PrayerDay {
  PrayerDay._(this._lib, this.json);

  final MihrabPrayer _lib;

  /// The day as JSON.
  final Map<String, dynamic> json;

  /// `YYYY-MM-DD`.
  String get date => json['date'] as String;

  /// IANA time zone of the times.
  String get timeZone => json['time_zone'] as String;

  /// What computed the day: `calibrated`, `astronomical` or `authority`.
  String get source => json['source'] as String;

  /// The authority that computed the day, e.g. `dum-rt`, or null.
  String? get authority => json['authority'] as String?;

  /// Whether the day is in Ramadan.
  bool get isRamadan => json['is_ramadan'] as bool;

  /// Fajr.
  late final PrayerInstant fajr = _at('fajr');

  /// Sunrise, the end of fajr's time.
  late final PrayerInstant sunrise = _at('sunrise');

  /// Dhuhr.
  late final PrayerInstant dhuhr = _at('dhuhr');

  /// Asr.
  late final PrayerInstant asr = _at('asr');

  /// Maghrib.
  late final PrayerInstant maghrib = _at('maghrib');

  /// Isha.
  late final PrayerInstant isha = _at('isha');

  PrayerInstant _at(String k) => PrayerInstant._(_map(json[k]));

  /// The six times in order.
  List<PrayerInstant> get times => [fajr, sunrise, dhuhr, asr, maghrib, isha];

  /// The six times as `HH:MM`, in order.
  List<String> get time24 => [for (final t in times) t.time24];

  /// An imsak time, [minutes] before fajr: from 0 to 20, and the sign does not matter. It is for products that show
  /// such a time; the fast begins at fajr.
  PrayerInstant imsak(num minutes) => PrayerInstant._(_map(
      _lib._json('mihrab_prayer_imsak', {'day': json, 'minutes': minutes})));

  @override
  String toString() => 'PrayerDay($date: ${time24.join(' ')})';
}

/// One night, from maghrib to the next day's fajr (or sunrise, by [RuleSettings.midnightRule]).
class Night {
  Night._(this.json);

  /// The night as JSON.
  final Map<String, dynamic> json;

  /// `YYYY-MM-DD`: the day whose maghrib begins the night.
  String get date => json['date'] as String;

  /// Maghrib of that day.
  PrayerInstant get start => PrayerInstant._(_map(json['start']));

  /// The middle of the night.
  PrayerInstant get middle => PrayerInstant._(_map(json['middle']));

  /// The start of the last third.
  PrayerInstant get lastThird => PrayerInstant._(_map(json['last_third']));

  /// The next day's fajr (or sunrise).
  PrayerInstant get end => PrayerInstant._(_map(json['end']));

  /// Length in minutes.
  double get durationMinutes => (json['duration_minutes'] as num).toDouble();

  @override
  String toString() =>
      'Night($date: $start - $end, middle $middle, last third $lastThird)';
}

/// A region whose rule differs from its country's.
class RegionRule {
  RegionRule._(this.json);

  /// The region as JSON.
  final Map<String, dynamic> json;

  /// The region's or city's name in English.
  String get name => json['name'] as String;

  /// Its official name in Arabic, when the source gives one.
  String? get nameAr => json['name_ar'] as String?;

  /// The method used there, when it is another one.
  String? get method => json['method'] as String?;

  /// What differs there, with its value there.
  Map<String, dynamic> get changes => _map(json['changes']);
}

/// The rule in effect at a place or in a country: the method that covers it, with your settings applied.
///
/// It describes the rule and is not a full recipe: official rules also have details no parameter shows.
class Applied {
  Applied._(this.json);

  /// Everything, as JSON.
  final Map<String, dynamic> json;

  /// `calibrated`, an authority's id or a preset's name.
  String get method => json['method'] as String;

  /// The country code, when known.
  String? get country => json['country'] as String?;

  /// Degrees at fajr.
  double get fajrAngle => (json['fajr_angle'] as num).toDouble();

  /// Degrees at isha; null when isha is an interval all year.
  double? get ishaAngle => (json['isha_angle'] as num?)?.toDouble();

  /// Minutes from maghrib to isha, when isha is an interval.
  double? get ishaInterval => (json['isha_interval'] as num?)?.toDouble();

  /// The same in Ramadan, when it differs.
  double? get ramadanIshaInterval =>
      (json['ramadan_isha_interval'] as num?)?.toDouble();

  /// Degrees at maghrib; null: sunset.
  double? get maghribAngle => (json['maghrib_angle'] as num?)?.toDouble();

  /// A [Madhhab] or a shadow length.
  Object get asr => json['asr'] as Object;

  /// A [HighLatitude].
  String get highLatitude => json['high_latitude'] as String;

  /// Rounding of each prayer.
  Map<String, String> get rounding =>
      (json['rounding'] as Map).cast<String, String>();

  /// Your minutes, by prayer.
  Map<String, num> get offsets => (json['offsets'] as Map).cast<String, num>();

  /// The method's own minutes, by prayer.
  Map<String, num> get methodOffsets =>
      (json['method_offsets'] as Map).cast<String, num>();

  /// Minutes the method adds to maghrib in Ramadan.
  double get ramadanMethodOffset =>
      (json['ramadan_method_offset'] as num).toDouble();

  /// Whether the place's elevation counts.
  bool get elevation => json['elevation'] as bool;

  /// Degrees of the sun's centre below the horizon at sunrise.
  double get sunriseDip => (json['sunrise_dip'] as num).toDouble();

  /// The same at sunset.
  double get sunsetDip => (json['sunset_dip'] as num).toDouble();

  /// A [Shafaq], for the `moonsighting` method.
  String? get shafaq => json['shafaq'] as String?;

  /// A [Midnight].
  String get midnightRule => json['midnight_rule'] as String;

  /// Times that are the same all year, by prayer.
  Map<String, String> get fixed =>
      (json['fixed'] as Map).cast<String, String>();

  /// The names of the settings you set yourself.
  List<String> get custom => (json['custom'] as List).cast<String>();

  /// For a country: every region whose rule differs. For a place: the one applied there, if any.
  List<RegionRule> get exceptions =>
      [for (final e in json['exceptions'] as List) RegionRule._(_map(e))];
}

/// How computed times compare with a table.
class Comparison {
  Comparison._(this.json);

  /// Everything, as JSON.
  final Map<String, dynamic> json;

  /// Days in the table.
  int get days => json['days'] as int;

  /// Times compared.
  int get times => json['times'] as int;

  /// Percent of all times equal to the minute.
  double get exact => (json['exact'] as num).toDouble();

  /// Percent of all times within one minute.
  double get within1 => (json['within_1'] as num).toDouble();

  /// Largest difference in minutes.
  int get maxDiff => json['max_diff'] as int;

  /// Times in the table for which nothing was computed.
  int get notComputed => json['not_computed'] as int;

  /// Each prayer: `prayer`, `times`, `exact`, `within_1`, `max_diff`, `mean_diff`.
  List<Map<String, dynamic>> get prayers => (json['prayers'] as List).cast();

  /// The largest differences, up to ten: `date`, `prayer`, `table`, `computed`, `diff`.
  List<Map<String, dynamic>> get worst => (json['worst'] as List).cast();
}

/// A method and its main parameters, for a list of choices.
class MethodInfo {
  MethodInfo._(this.json);

  /// Everything, as JSON.
  final Map<String, dynamic> json;

  /// The name to give in `use`.
  String get name => json['name'] as String;

  /// `official` (depends on the place), `authority` or `preset`.
  String get kind => json['kind'] as String;

  /// Degrees at fajr; null when it depends on the place.
  double? get fajrAngle => (json['fajr_angle'] as num?)?.toDouble();

  /// Degrees at isha; null when it depends on the place or isha is an interval.
  double? get ishaAngle => (json['isha_angle'] as num?)?.toDouble();

  /// Minutes from maghrib to isha.
  double? get ishaInterval => (json['isha_interval'] as num?)?.toDouble();

  /// The same in Ramadan, when it differs.
  double? get ramadanIshaInterval =>
      (json['ramadan_isha_interval'] as num?)?.toDouble();
}

/// Direction of the Kaaba.
class Qibla {
  Qibla._(Map<String, dynamic> j)
      : bearingDeg = (j['bearing_deg'] as num).toDouble(),
        distanceKm = (j['distance_km'] as num).toDouble();

  /// Degrees clockwise from true north.
  final double bearingDeg;

  /// Distance in kilometres.
  final double distanceKm;
}

/// The sun at an instant.
class SolarPosition {
  SolarPosition._(Map<String, dynamic> j)
      : altitudeDeg = (j['altitude_deg'] as num).toDouble(),
        declinationDeg = (j['declination_deg'] as num).toDouble(),
        hourAngleDeg = (j['hour_angle_deg'] as num).toDouble();

  /// Degrees above the horizon (negative: below).
  final double altitudeDeg;

  /// Declination in degrees.
  final double declinationDeg;

  /// 0 at solar noon, positive after it.
  final double hourAngleDeg;
}

/// A place in a batch, with rules for it alone; without them it uses the engine's.
class Place {
  /// A place, and its own rules if it has any.
  const Place(this.location, [this.rules]);

  /// The place.
  final Location location;

  /// Its own rules, or null for the engine's.
  final Rules? rules;
}

/// Splits days into months: a list with one list of days per month, in order.
List<List<PrayerDay>> byMonth(List<PrayerDay> days) {
  final months = <List<PrayerDay>>[];
  for (final d in days) {
    if (months.isEmpty ||
        months.last.first.date.substring(0, 7) != d.date.substring(0, 7))
      months.add([]);
    months.last.add(d);
  }
  return months;
}

typedef _JsonFn = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _NoArgFn = Pointer<Utf8> Function();

/// The native library. Open it once, then make an [engine].
class MihrabPrayer {
  MihrabPrayer._(this._lib)
      : _free = _lib.lookupFunction<Void Function(Pointer<Utf8>),
            void Function(Pointer<Utf8>)>('mihrab_prayer_free_string');

  /// Loads the native library from [libraryPath].
  factory MihrabPrayer.open(String libraryPath) =>
      MihrabPrayer._(DynamicLibrary.open(libraryPath));

  /// For a library linked into the app, as on iOS.
  factory MihrabPrayer.process() => MihrabPrayer._(DynamicLibrary.process());

  final DynamicLibrary _lib;
  final void Function(Pointer<Utf8>) _free;
  final _calls = <String, _JsonFn>{};

  dynamic _read(Pointer<Utf8> out) {
    try {
      final j = jsonDecode(out.toDartString()) as Map<String, dynamic>;
      if (j['ok'] == true) return j['data'];
      throw MihrabPrayerException(j['error'].toString());
    } finally {
      _free(out);
    }
  }

  dynamic _json(String name, Map<String, dynamic> input) {
    final fn = _calls[name] ??= _lib.lookupFunction<_JsonFn, _JsonFn>(name);
    final ptr = jsonEncode(input).toNativeUtf8();
    try {
      return _read(fn(ptr));
    } finally {
      malloc.free(ptr);
    }
  }

  dynamic _noArg(String name) =>
      _read(_lib.lookupFunction<_NoArgFn, _NoArgFn>(name)());

  /// An engine with these default rules. Wrong rules throw here.
  PrayerEngine engine([Rules rules = const Rules()]) =>
      PrayerEngine._(this, _checked(rules));

  Rules _checked(Rules rules) {
    _json('mihrab_prayer_rules', {'rules': rules.toJson()});
    return rules;
  }

  /// The rule that [rules] put in effect at a place, without computing any time.
  Applied resolve(Rules rules, Location location) => Applied._(_map(_json(
      'mihrab_prayer_resolve',
      {'rules': rules.toJson(), 'location': location.toJson()})));

  /// The same for a country, e.g. `MA`; its regions that differ are in [Applied.exceptions].
  Applied resolveCountry(Rules rules, String countryCode) =>
      Applied._(_map(_json('mihrab_prayer_resolve',
          {'rules': rules.toJson(), 'country_code': countryCode})));

  /// Every method that `use` accepts, with its angles.
  List<MethodInfo> methods() => [
        for (final m in _noArg('mihrab_prayer_methods') as List)
          MethodInfo._(_map(m))
      ];

  /// Direction of the Kaaba and the distance to it.
  Qibla qibla(double latitude, double longitude) => Qibla._(_map(_json(
      'mihrab_prayer_qibla', {'latitude': latitude, 'longitude': longitude})));

  /// The sun at a [moment].
  SolarPosition solarPosition(
          DateTime moment, double latitude, double longitude) =>
      SolarPosition._(_map(_json('mihrab_prayer_solar_position', {
        'timestamp_ms': moment.millisecondsSinceEpoch,
        'latitude': latitude,
        'longitude': longitude,
      })));

  /// ISO codes of the countries with a calibrated official rule.
  List<String> calibratedCountries() =>
      (_noArg('mihrab_prayer_calibrated_countries') as List).cast<String>();

  /// Version of the engine.
  String engineVersion() => _noArg('mihrab_prayer_engine_version') as String;

  /// Date of the calibrated country rules, ISO 8601.
  String rulesVersion() => _noArg('mihrab_prayer_rules_version') as String;
}

/// Computes prayer times. Dates are `YYYY-MM-DD`.
class PrayerEngine {
  PrayerEngine._(this._lib, this.rules);

  final MihrabPrayer _lib;

  /// The rules used for a place that has none of its own.
  final Rules rules;

  /// A place with the rules to compute it: the engine's, or [rules] when given.
  PreparedLocation prepare(Location location, [Rules? rules]) {
    final r = rules ?? this.rules;
    _lib.resolve(r, location); // wrong input throws here, not at the first day
    return PreparedLocation._(_lib, location, r);
  }

  /// The times of one day at a place.
  PrayerDay day(Location location, String date) =>
      PreparedLocation._(_lib, location, rules).day(date);

  /// Every day of a month (1 to 12) at a place.
  List<PrayerDay> month(Location location, int year, int month) =>
      PreparedLocation._(_lib, location, rules).month(year, month);

  /// Every day of a year at a place.
  List<PrayerDay> year(Location location, int year) =>
      PreparedLocation._(_lib, location, rules).year(year);

  /// Every day from [start] to [end], both included.
  List<PrayerDay> range(Location location, String start, String end) =>
      PreparedLocation._(_lib, location, rules).range(start, end);

  List<Map<String, dynamic>> _batch(
      String name, List<Place> places, Map<String, dynamic> args) {
    final out = _lib._json(name, {
      'rules': rules.toJson(),
      'locations': [
        for (final p in places)
          {
            ...p.location.toJson(),
            if (p.rules != null) 'rules': p.rules!.toJson()
          }
      ],
      ...args,
    }) as List;
    return [
      for (final r in out)
        r['ok'] == true
            ? _map(r)
            : throw MihrabPrayerException(r['error'].toString()),
    ];
  }

  List<List<PrayerDay>> _batchDays(
          String name, List<Place> places, Map<String, dynamic> args) =>
      [
        for (final r in _batch(name, places, args)) _lib._days(r['days']),
      ];

  /// One day for many places, on all CPU cores, in their order. A place may have its own rules.
  List<PrayerDay> batchDay(List<Place> places, String date) => [
        for (final r
            in _batch('mihrab_prayer_batch_day', places, {'date': date}))
          PrayerDay._(_lib, _map(r['day'])),
      ];

  /// A month for many places: one list of days per place.
  List<List<PrayerDay>> batchMonth(List<Place> places, int year, int month) =>
      _batchDays(
          'mihrab_prayer_batch_month', places, {'year': year, 'month': month});

  /// A year for many places: one list of days per place.
  List<List<PrayerDay>> batchYear(List<Place> places, int year) =>
      _batchDays('mihrab_prayer_batch_year', places, {'year': year});

  /// Every day from [start] to [end] for many places: one list of days per place.
  List<List<PrayerDay>> batchRange(
          List<Place> places, String start, String end) =>
      _batchDays(
          'mihrab_prayer_batch_range', places, {'start': start, 'end': end});
}

/// A place and the rules to compute it. Made by [PrayerEngine.prepare]. It never changes: [withRules] gives another.
class PreparedLocation {
  PreparedLocation._(this._lib, this.location, this.rules);

  final MihrabPrayer _lib;

  /// The place.
  final Location location;

  /// The rules it is computed with.
  final Rules rules;

  dynamic _call(String name, Map<String, dynamic> args) => _lib._json(
      name, {'location': location.toJson(), 'rules': rules.toJson(), ...args});

  /// The rule in effect here: the method used, with your settings applied.
  Applied get applied => _lib.resolve(rules, location);

  /// The same place with other rules.
  PreparedLocation withRules(Rules rules) {
    _lib.resolve(rules, location);
    return PreparedLocation._(_lib, location, rules);
  }

  /// The times of one day.
  PrayerDay day(String date) =>
      PrayerDay._(_lib, _map(_call('mihrab_prayer_day', {'date': date})));

  /// Every day of a month (1 to 12).
  List<PrayerDay> month(int year, int month) =>
      _lib._days(_call('mihrab_prayer_month', {'year': year, 'month': month}));

  /// Every day of a year.
  List<PrayerDay> year(int year) =>
      _lib._days(_call('mihrab_prayer_year', {'year': year}));

  /// Every day from [start] to [end], both included.
  List<PrayerDay> range(String start, String end) =>
      _lib._days(_call('mihrab_prayer_range', {'start': start, 'end': end}));

  /// The night that begins at this day's maghrib: its middle and its last third.
  Night night(String date) =>
      Night._(_map(_call('mihrab_prayer_night', {'date': date})));

  /// The night in progress at a [moment], or the coming one during the day. After midnight it is the night that began
  /// the evening before.
  Night nightAt(DateTime moment) => Night._(_map(_call(
      'mihrab_prayer_night', {'timestamp_ms': moment.millisecondsSinceEpoch})));

  /// Compares these times with a published [table]: CSV text whose first line names the columns,
  /// `date,fajr,sunrise,dhuhr,asr,maghrib,isha` (dates `YYYY-MM-DD`, times 24-hour `HH:MM`).
  Comparison compare(String table) =>
      Comparison._(_map(_call('mihrab_prayer_compare', {'table': table})));
}

extension on MihrabPrayer {
  List<PrayerDay> _days(Object? list) =>
      [for (final d in list as List) PrayerDay._(this, _map(d))];
}
