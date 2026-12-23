import threading

import pytest
import mihrab_prayer as mp


def loc(lat, lng, tz, cc):
    return mp.Location(lat, lng, tz, country_code=cc)


KAZAN = (55.7963, 49.1088, "Europe/Moscow", "RU")
BERLIN = (52.52, 13.405, "Europe/Berlin", "DE")


def test_off_by_default():
    e = mp.PrayerEngine()
    d = e.day(loc(*KAZAN), 2026, 6, 1)
    assert d.source == "astronomical" and d.authority is None


def test_chain_only_official_bodies():
    e = mp.PrayerEngine(mp.Rules(use=["calibrated", "local_authority", "mwl"]))
    assert e.day(loc(*KAZAN), 2026, 6, 1).authority == "dum-rt"
    assert e.day(loc(43.8486, 18.3564, "Europe/Sarajevo", "BA"), 2026, 6, 1).authority == "takvim-izbih"
    assert e.day(loc(*BERLIN), 2026, 6, 1).authority is None  # Diyanet extended: not auto
    assert e.day(loc(34.0209, -6.8416, "Africa/Casablanca", "MA"), 2026, 6, 1).source == "calibrated"
    assert mp.PrayerEngine(mp.Rules(use="diyanet")).day(loc(*BERLIN), 2026, 6, 1).authority == "diyanet"


def test_fixed_city_time_and_errors():
    d = mp.PrayerEngine(mp.Rules(use="dum-rt")).day(loc(55.6379, 51.815, "Europe/Moscow", "RU"), 2026, 6, 1)
    assert d.dhuhr.time24 == "11:50" and d.source == "authority"
    with pytest.raises(ValueError):
        mp.Rules(use="nope")
    with pytest.raises(ValueError):
        mp.PrayerEngine(mp.Rules(use="dum-rt")).prepare(loc(55.7558, 37.6173, "Europe/Moscow", "RU"))


def test_one_engine_rules_per_place():
    e = mp.PrayerEngine()
    isna = mp.Rules(use="isna", asr="hanafi", offsets={"fajr": 2})
    b = loc(*BERLIN)
    want = mp.PrayerEngine(isna).day(b, 2026, 6, 1).to_dict()
    assert e.prepare(b, isna).day(2026, 6, 1).to_dict() == want
    out = e.batch_day([loc(*KAZAN), (b, isna), (b, mp.Rules(use="diyanet")), (b, None)], 2026, 6, 1)
    assert out[1].to_dict() == want and out[2].authority == "diyanet"
    assert out[3].to_dict() == e.day(b, 2026, 6, 1).to_dict()
    with pytest.raises(ValueError):
        e.batch_day([42], 2026, 6, 1)


def test_change_rules_after_setup():
    e = mp.PrayerEngine()
    b = loc(*BERLIN)
    p = e.prepare(b)
    assert e.is_current(p)
    e.set_rules(mp.Rules())  # equal rules: still current
    assert e.is_current(p)
    isna = mp.Rules(use="isna")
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


def test_every_batch_matches_single_calls():
    e = mp.PrayerEngine(mp.Rules(use=["calibrated", "local_authority", "mwl"]))
    k, r = loc(*KAZAN), loc(34.0209, -6.8416, "Africa/Casablanca", "MA")
    isna = mp.Rules(use="isna", offsets={"fajr": 2})
    items = [k, (r, isna), (k, mp.Rules(use="dum-rt")), (r, None)]
    prep = [e.prepare(k), e.prepare(r, isna), e.prepare(k, mp.Rules(use="dum-rt")), e.prepare(r)]
    dd = lambda days: [d.to_dict() for d in days]
    for got, p in zip(e.batch_month(items, 2026, 2), prep):
        assert dd(got) == dd(p.month(2026, 2))
    for got, p in zip(e.batch_year(items, 2026), prep):
        assert dd(got) == dd(p.year(2026))
    for got, p in zip(e.batch_range(items, "2026-03-01", "2026-03-09"), prep):
        assert dd(got) == dd(p.range("2026-03-01", "2026-03-09"))
    assert [x.to_dict() for x in e.batch_day(items, 2026, 3, 1)] == [p.day(2026, 3, 1).to_dict() for p in prep]
    with pytest.raises(ValueError):  # an error in one place raises, like batch_day
        e.batch_day([(r, mp.Rules(use="dum-rt"))], 2026, 3, 1)
