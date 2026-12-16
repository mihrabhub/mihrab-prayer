import 'dart:convert';
import 'dart:ffi';
import 'package:ffi/ffi.dart';

typedef _JsonFnNative = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _JsonFnDart = Pointer<Utf8> Function(Pointer<Utf8>);
typedef _NoArgFnNative = Pointer<Utf8> Function();
typedef _NoArgFnDart = Pointer<Utf8> Function();
typedef _FreeNative = Void Function(Pointer<Utf8>);
typedef _FreeDart = void Function(Pointer<Utf8>);

/// Thin Dart/Flutter FFI wrapper over `libmihrab_prayer` (Rust core).
class MihrabPrayer {
  MihrabPrayer._(DynamicLibrary lib)
      : _day = lib.lookupFunction<_JsonFnNative, _JsonFnDart>('mihrab_prayer_day'),
        _month = lib.lookupFunction<_JsonFnNative, _JsonFnDart>('mihrab_prayer_month'),
        _year = lib.lookupFunction<_JsonFnNative, _JsonFnDart>('mihrab_prayer_year'),
        _range = lib.lookupFunction<_JsonFnNative, _JsonFnDart>('mihrab_prayer_range'),
        _batchDay = lib.lookupFunction<_JsonFnNative, _JsonFnDart>('mihrab_prayer_batch_day'),
        _qibla = lib.lookupFunction<_JsonFnNative, _JsonFnDart>('mihrab_prayer_qibla'),
        _solar = lib.lookupFunction<_JsonFnNative, _JsonFnDart>('mihrab_prayer_solar_position'),
        _countries = lib.lookupFunction<_NoArgFnNative, _NoArgFnDart>('mihrab_prayer_calibrated_countries'),
        _engineVersion = lib.lookupFunction<_NoArgFnNative, _NoArgFnDart>('mihrab_prayer_engine_version'),
        _rulesVersion = lib.lookupFunction<_NoArgFnNative, _NoArgFnDart>('mihrab_prayer_rules_version'),
        _free = lib.lookupFunction<_FreeNative, _FreeDart>('mihrab_prayer_free_string');

  factory MihrabPrayer.open(String libraryPath) =>
      MihrabPrayer._(DynamicLibrary.open(libraryPath));

  final _JsonFnDart _day;
  final _JsonFnDart _month;
  final _JsonFnDart _year;
  final _JsonFnDart _range;
  final _JsonFnDart _batchDay;
  final _JsonFnDart _qibla;
  final _JsonFnDart _solar;
  final _NoArgFnDart _countries;
  final _NoArgFnDart _engineVersion;
  final _NoArgFnDart _rulesVersion;
  final _FreeDart _free;

  dynamic _call(_JsonFnDart fn, Map<String, dynamic> payload) {
    final inPtr = jsonEncode(payload).toNativeUtf8();
    try {
      final outPtr = fn(inPtr);
      try {
        final decoded = jsonDecode(outPtr.toDartString()) as Map<String, dynamic>;
        if (decoded['ok'] == true) return decoded['data'];
        throw StateError(decoded['error']?.toString() ?? 'Unknown mihrab_prayer error');
      } finally {
        _free(outPtr);
      }
    } finally {
      malloc.free(inPtr);
    }
  }

  Map<String, dynamic> day({
    required Map<String, dynamic> location,
    required String date,
    Map<String, dynamic>? config,
  }) =>
      _call(_day, {'location': location, 'date': date, if (config != null) 'config': config})
          as Map<String, dynamic>;

  List<dynamic> month({
    required Map<String, dynamic> location,
    required int year,
    required int month,
    Map<String, dynamic>? config,
  }) =>
      _call(_month, {'location': location, 'year': year, 'month': month, if (config != null) 'config': config})
          as List<dynamic>;

  List<dynamic> year({
    required Map<String, dynamic> location,
    required int year,
    Map<String, dynamic>? config,
  }) =>
      _call(_year, {'location': location, 'year': year, if (config != null) 'config': config})
          as List<dynamic>;

  List<dynamic> range({
    required Map<String, dynamic> location,
    required String start,
    required String end,
    Map<String, dynamic>? config,
  }) =>
      _call(_range, {'location': location, 'start': start, 'end': end, if (config != null) 'config': config})
          as List<dynamic>;

  List<dynamic> batchDay({
    required List<Map<String, dynamic>> locations,
    required String date,
    Map<String, dynamic>? config,
  }) =>
      _call(_batchDay, {'locations': locations, 'date': date, if (config != null) 'config': config})
          as List<dynamic>;

  Map<String, dynamic> qibla(double latitude, double longitude) =>
      _call(_qibla, {'latitude': latitude, 'longitude': longitude}) as Map<String, dynamic>;

  Map<String, dynamic> solarPosition(double timestampMs, double latitude, double longitude) =>
      _call(_solar, {'timestamp_ms': timestampMs, 'latitude': latitude, 'longitude': longitude})
          as Map<String, dynamic>;

  List<String> calibratedCountries() {
    final outPtr = _countries();
    try {
      final decoded = jsonDecode(outPtr.toDartString()) as Map<String, dynamic>;
      return (decoded['data'] as List<dynamic>).cast<String>();
    } finally {
      _free(outPtr);
    }
  }

  String engineVersion() {
    final outPtr = _engineVersion();
    try {
      final decoded = jsonDecode(outPtr.toDartString()) as Map<String, dynamic>;
      return decoded['data'] as String;
    } finally {
      _free(outPtr);
    }
  }

  String rulesVersion() {
    final outPtr = _rulesVersion();
    try {
      final decoded = jsonDecode(outPtr.toDartString()) as Map<String, dynamic>;
      return decoded['data'] as String;
    } finally {
      _free(outPtr);
    }
  }
}
