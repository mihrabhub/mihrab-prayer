import json
import threading

import pytest
import mihrab_prayer as mp


def loc(lat, lng, tz, cc):
    return mp.Location(lat, lng, tz, country_code=cc)


KAZAN = (55.7963, 49.1088, "Europe/Moscow", "RU")
BERLIN = (52.52, 13.405, "Europe/Berlin", "DE")


def test_off_by_default():
    e = mp.PrayerEngine()
    assert e.rules.authorities == "off"
    d = e.day(loc(*KAZAN), 2026, 6, 1)
    assert d.source == "astronomical" and d.authority is None


def test_chain_only_official_bodies():
    e = mp.PrayerEngine(mp.Rules(authorities="auto"))
    assert e.day(loc(*KAZAN), 2026, 6, 1).authority == "dum-rt"
    assert e.day(loc(43.8486, 18.3564, "Europe/Sarajevo", "BA"), 2026, 6, 1).authority == "takvim-izbih"
    assert e.day(loc(*BERLIN), 2026, 6, 1).authority is None  # Diyanet extended: not auto
    assert e.day(loc(34.0209, -6.8416, "Africa/Casablanca", "MA"), 2026, 6, 1).source == "calibrated"
    assert mp.PrayerEngine(mp.Rules.authority("diyanet")).day(loc(*BERLIN), 2026, 6, 1).authority == "diyanet"


def test_fixed_city_time_and_errors():
    d = mp.PrayerEngine(mp.Rules.authority("dum-rt")).day(loc(55.6379, 51.815, "Europe/Moscow", "RU"), 2026, 6, 1)
    assert d.dhuhr.time24 == "11:50" and d.source == "authority"
    with pytest.raises(ValueError):
        mp.Rules.authority("nope")
    with pytest.raises(ValueError):
        mp.PrayerEngine(mp.Rules.authority("dum-rt")).prepare(loc(55.7558, 37.6173, "Europe/Moscow", "RU"))


def test_one_engine_rules_per_place():
    e = mp.PrayerEngine()
    isna = mp.Rules.preset("isna").with_asr_madhhab("hanafi").with_offsets(fajr=2)
    b = loc(*BERLIN)
    want = mp.PrayerEngine(isna).day(b, 2026, 6, 1).to_dict()
    assert e.prepare_with(b, isna).day(2026, 6, 1).to_dict() == want
    out = e.batch_day_with([loc(*KAZAN), (b, isna), (b, mp.Rules.authority("diyanet")), (b, None)], 2026, 6, 1)
    assert out[1].to_dict() == want and out[2].authority == "diyanet"
    assert out[3].to_dict() == e.day(b, 2026, 6, 1).to_dict()
    with pytest.raises(ValueError):
        e.batch_day_with([42], 2026, 6, 1)


def test_change_rules_after_setup():
    e = mp.PrayerEngine()
    b = loc(*BERLIN)
    p = e.prepare(b)
    assert e.is_current(p)
    e.set_rules(mp.Rules())  # equal rules: still current
    assert e.is_current(p)
    isna = mp.Rules.preset("isna")
    e.set_rules(isna)
    assert not e.is_current(p) and p.rules == mp.Rules() and e.rules == isna
    assert e.day(b, 2026, 6, 1).to_dict() == mp.PrayerEngine(isna).day(b, 2026, 6, 1).to_dict()

    def work():
        for _ in range(30):
            e.day(b, 2026, 6, 1)

    ts = [threading.Thread(target=work) for _ in range(4)]
    for t in ts:
        t.start()
    for i in range(30):
        e.set_rules(isna if i % 2 else mp.Rules())
    for t in ts:
        t.join()


def test_rules_builders_and_json():
    r = (mp.Rules.preset("jordan").with_precaution(maghrib=5).with_horizon(use_elevation=False)
         .with_twilight("moonsighting", shafaq="ahmer").with_midnight_rule("maghrib_to_sunrise")
         .with_ramadan_isha_interval(120).with_imsak(10).with_sunnah_times(True).with_authorities("auto"))
    assert mp.Rules.from_json(r.to_json()) == r
    assert mp.Rules.from_json('{"preset": "umm_al_qura", "fajr_angle": 19}') == mp.Rules.preset("umm_al_qura").with_fajr_angle(19)
    for p in ["jakim", "kemenag", "tunisia", "algeria", "morocco", "portugal", "jordan"]:
        mp.Rules.preset(p)


def test_every_batch_with_matches_single_calls():
    e = mp.PrayerEngine(mp.Rules(authorities="auto"))
    k, r = loc(*KAZAN), loc(34.0209, -6.8416, "Africa/Casablanca", "MA")
    isna = mp.Rules.preset("isna").with_offsets(fajr=2)
    items = [k, (r, isna), (k, mp.Rules.authority("dum-rt")), (r, None)]
    prep = [e.prepare(k), e.prepare_with(r, isna), e.prepare_with(k, mp.Rules.authority("dum-rt")), e.prepare(r)]
    dd = lambda days: [d.to_dict() for d in days]
    for got, p in zip(e.batch_month_with(items, 2026, 2), prep):
        assert dd(got) == dd(p.month(2026, 2))
    for got, p in zip(e.batch_year_with(items, 2026), prep):
        assert dd(got) == dd(p.year(2026))
    for got, p in zip(e.batch_range_with(items, "2026-03-01", "2026-03-09"), prep):
        assert dd(got) == dd(p.range("2026-03-01", "2026-03-09"))
    assert [x.to_dict() for x in e.batch_day_with(items, 2026, 3, 1)] == [p.day(2026, 3, 1).to_dict() for p in prep]
    with pytest.raises(ValueError):  # an error in one place raises, like batch_day
        e.batch_day_with([(r, mp.Rules.authority("dum-rt"))], 2026, 3, 1)


def test_rules_defaults_and_builders_change_results():
    assert mp.Rules() == mp.PrayerEngine().rules
    b = loc(*BERLIN)
    base = mp.PrayerEngine(mp.Rules.preset("mwl")).day(b, 2026, 6, 1)
    off = mp.PrayerEngine(mp.Rules.preset("mwl").with_offsets(fajr=3, isha=-2)).day(b, 2026, 6, 1)
    assert off.fajr.minutes == base.fajr.minutes + 3 and off.isha.minutes == base.isha.minutes - 2
    han = mp.PrayerEngine(mp.Rules.preset("mwl").with_asr_madhhab("hanafi")).day(b, 2026, 6, 1)
    assert han.asr.minutes > base.asr.minutes
    hz = mp.Rules.preset("mwl").with_horizon(sunrise_dip_deg=1.0, use_elevation=False)
    j = json.loads(hz.to_json())["horizon"]
    assert j["sunrise_dip_deg"] == 1.0 and j["use_elevation"] is False and j["sunset_dip_deg"] == 0.8333
    acc = mp.PrayerEngine(mp.Rules.preset("mwl").accurate()).day(b, 2026, 6, 1)
    assert acc.fajr.minutes != int(acc.fajr.minutes)
    sun = mp.PrayerEngine(mp.Rules.preset("mwl").with_imsak(10)).day(b, 2026, 6, 1)
    assert sun.imsak.minutes == sun.fajr.minutes - 10
    assert mp.Rules.from_json('{"asr_madhhab": "hanafi", "offsets": {"fajr": 2}}') == mp.Rules().with_asr_madhhab("hanafi").with_offsets(fajr=2)


def test_json_functions_take_rules():
    lj = json.dumps({"latitude": 55.7963, "longitude": 49.1088, "time_zone": "Europe/Moscow", "country_code": "RU"})
    d = json.loads(mp.calculate_day(lj, "2026-06-01", json.dumps({"authorities": "auto"})))
    assert d["source"] == {"Authority": {"id": "dum-rt"}}
    assert json.loads(mp.calculate_day(lj, "2026-06-01"))["source"] == "Astronomical"
