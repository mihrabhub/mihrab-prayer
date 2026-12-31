"""The Python face of the rules: settings, reading them back, `resolve`, and the objects around them. That each
setting is applied by every engine is tested in Rust (tests/rules.rs)."""
import io
import json
from datetime import datetime, timedelta, timezone

import pytest

import mihrab_prayer as mp

RABAT = mp.Location(34.0209, -6.8416, "Africa/Casablanca", country_code="MA")
PARIS = mp.Location(48.8566, 2.3522, "Europe/Paris", country_code="FR")
PRAYERS = ["fajr", "sunrise", "dhuhr", "asr", "maghrib", "isha"]


def minutes(rules, place=RABAT, date=(2026, 12, 22)):
    return [t.minutes for t in mp.PrayerEngine(rules).day(place, *date).times]


def test_defaults():
    assert mp.Rules() == mp.PrayerEngine().rules == mp.Rules(use=["calibrated", "mwl"])
    r = mp.Rules()
    assert r.use == ["calibrated", "mwl"] and r.countries == []
    assert all(getattr(r, k) is None for k in ("fajr_angle", "asr", "offsets", "rounding", "method_offsets"))


def test_what_you_set_you_can_read_and_it_applies_on_official_rules():
    r = mp.Rules(fajr_angle=15, asr="Hanafi", offsets={"isha": -2}, rounding="ceil", method_offsets=False, isha_interval=90)
    assert (r.fajr_angle, r.asr, r.offsets, r.method_offsets, r.isha_interval) == (15.0, "hanafi", {"isha": -2.0}, False, 90.0)
    assert r.rounding == dict.fromkeys(PRAYERS, "ceil")
    base = minutes(mp.Rules())
    assert minutes(mp.Rules(fajr_angle=15))[0] > base[0] + 15
    assert minutes(mp.Rules(fajr_angle=15))[1:] == base[1:]
    assert minutes(mp.Rules(offsets=3)) == [m + 3 for m in base]
    # dhuhr in Rabat: 12:31, of which the ministry's 5 minutes
    dhuhr = lambda **k: mp.PrayerEngine(mp.Rules(**k)).day(RABAT, 2026, 12, 22).dhuhr.time24
    assert dhuhr() == "12:31"
    assert dhuhr(offsets={"dhuhr": 2}) == "12:33"
    assert dhuhr(method_offsets=False) == "12:26"
    assert dhuhr(method_offsets=False, offsets={"dhuhr": 2}) == "12:28"


def test_change_replaces_the_named_setting_only():
    r = mp.Rules(use="isna", asr="hanafi", offsets={"fajr": 2, "isha": 1})
    c = r.change(offsets={"isha": 5}, fajr_angle=16)
    assert (c.use, c.asr, c.offsets, c.fajr_angle) == (["isna"], "hanafi", {"isha": 5.0}, 16.0)
    assert r.offsets == {"fajr": 2.0, "isha": 1.0}  # unchanged
    assert c.change(offsets=r.offsets, fajr_angle=None) == r
    assert r.change() == r
    assert r.change(use=None).use == ["calibrated", "mwl"]


def test_countries():
    r = mp.Rules(asr="hanafi", countries=[
        {"code": "FR", "use": "france"},
        {"code": ["US", "ca"], "use": "isna", "asr": "shafii"},
    ])
    assert r.countries == [{"code": "FR", "use": ["france"]}, {"code": ["US", "CA"], "use": ["isna"], "asr": "shafii"}]
    assert (r.resolve("FR").method, r.resolve("FR").asr) == ("france", "hanafi")
    assert (r.resolve("CA").method, r.resolve("CA").asr) == ("isna", "shafii")
    assert mp.Rules(countries={"code": "FR", "use": "france"}).resolve(PARIS).method == "france"
    assert minutes(r, PARIS) == minutes(mp.Rules(use="france", asr="hanafi"), PARIS)
    assert minutes(r) == minutes(mp.Rules(asr="hanafi"))


def test_store_and_read_back():
    r = mp.Rules(use=["diyanet"], asr=1.5, rounding={"fajr": "none"}, countries={"code": "FR", "offsets": 2})
    assert mp.Rules.from_json(r.to_json()) == r
    assert mp.Rules(**r.to_dict()) == r
    assert eval(repr(r), {"Rules": mp.Rules}) == r
    assert json.loads(r.to_json()) == r.to_dict()
    for bad in ("", "[1]", "null", '{"use": 3}', json.dumps(r.resolve("FR").to_dict())):
        with pytest.raises(ValueError):
            mp.Rules.from_json(bad)


def test_resolve():
    a = mp.Rules(offsets={"fajr": 2}).resolve("YE")
    assert (a.method, a.country, a.fajr_angle, a.offsets["fajr"], a.custom) == ("calibrated", "YE", 16.5, 2.0, ["offsets"])
    marib = next(e for e in a.exceptions if e.name == "Marib")
    assert marib.changes["fajr_angle"] == 17.0 and marib.name_ar == "مأرب" and marib.method is None
    place = mp.Rules().resolve(mp.Location(15.4625, 45.3258, "Asia/Aden", country_code="YE"))
    assert place.fajr_angle == 17.0 and [e.name for e in place.exceptions] == ["Marib"]
    assert a.to_dict() == json.loads(a.to_json())
    assert set(a.to_dict()) == {m for m in vars(mp.Applied) if not m.startswith(("_", "to_"))}
    assert "Marib" in str(a) and "fajr_angle: 16.5" in str(a)
    calc = mp.PrayerEngine().prepare(RABAT)
    assert calc.applied == mp.Rules().resolve(RABAT) and calc.applied.method_offsets["dhuhr"] == 5.0
    for bad in ("XX", "", "Turkey", 5, None):
        with pytest.raises(ValueError):
            mp.Rules().resolve(bad)


def test_input_that_means_nothing_is_an_error():
    nan = float("nan")
    for kw in ({"fajr_angle": 5}, {"fajr_angle": nan}, {"offsets": {"fajr": nan}}, {"offsets": {"zuhr": 1}}, {"asr": "hanfi"},
               {"use": []}, {"use": ["mwl", "isna"]}, {"countries": {"use": "isna"}}, {"countries": {"code": "UK"}},
               {"isha_angle": 17, "isha_interval": 90}, {"method_offsets": {"dhuhr": 2}}, {"asr": object()}):
        with pytest.raises(ValueError):
            mp.Rules(**kw)
    with pytest.raises(TypeError):
        mp.Rules(fajr_angel=15)
    with pytest.raises(ValueError, match="fajr_angel"):
        mp.Rules().change(fajr_angel=15)
    for cc in ("Turkey", "TX", ""):
        with pytest.raises(ValueError, match="country code"):
            mp.Location(41.0, 29.0, "Europe/Istanbul", country_code=cc)
    with pytest.raises(ValueError):
        mp.Location(95.0, 0.0, "UTC")
    with pytest.raises(ValueError, match="mwl"):
        mp.PrayerEngine(mp.Rules(use="calibrated")).prepare(PARIS)
    e = mp.PrayerEngine()
    for call in (lambda: e.batch_day([], 2026, 1, 1), lambda: e.batch_month([], 2026, 1), lambda: e.batch_year([], 2026),
                 lambda: e.day_str(RABAT, "01/02/2026"), lambda: e.range(RABAT, "2026-01-01", "2026-02-30"), lambda: mp.by_month([])):
        with pytest.raises(ValueError):
            call()


def test_day_times_and_datetime():
    d = mp.PrayerEngine().day(PARIS, 2026, 3, 29)  # the clocks change this night
    fajr, sunrise, dhuhr, asr, maghrib, isha = d.time24
    assert (fajr, isha) == (d.fajr.time24, d.isha.time24)
    assert [str(t) for t in d.times] == list(d.time24) == [d.to_dict()[p] for p in PRAYERS]
    assert [t[:5] for t in d.time_hms] == list(d.time24)
    for t in d.times:
        assert t.datetime.strftime("%H:%M") == t.time24 and t.datetime.utcoffset() == timedelta(hours=2)
        assert round(t.datetime.timestamp() * 1000) == t.timestamp_ms
    tromso = mp.PrayerEngine(mp.Rules(high_latitude="none")).day(mp.Location(69.65, 18.96, "Europe/Oslo"), 2026, 6, 21)
    assert tromso.fajr.datetime is None and tromso.fajr.time24 == "--:--"


def test_imsak():
    d = mp.PrayerEngine().day(RABAT, 2026, 3, 1)
    assert d.fajr.datetime - d.imsak(10).datetime == timedelta(minutes=10) == d.fajr.datetime - d.imsak(-10).datetime
    for n in (20.5, float("nan")):
        with pytest.raises(ValueError):
            d.imsak(n)
    with pytest.raises(TypeError):
        d.imsak()


def test_nights():
    calc = mp.PrayerEngine().prepare(RABAT)
    n = calc.night(2026, 12, 21)
    third = n.last_third.datetime
    assert n.date == "2026-12-21" and third.date().isoformat() == "2026-12-22"
    for moment in (third, third.astimezone(timezone.utc), n.last_third.timestamp_ms):  # after midnight: still that night
        assert calc.night_at(moment).date == "2026-12-21"
    assert calc.night_at(third + timedelta(hours=8)).date == "2026-12-22"
    assert (n.end.datetime - n.start.datetime).total_seconds() / 60 == pytest.approx(n.duration_minutes, abs=0.1)
    with pytest.raises(ValueError, match="time zone"):
        calc.night_at(datetime(2026, 12, 22, 1, 0))


def test_by_month():
    calc = mp.PrayerEngine().prepare(RABAT)
    year = mp.by_month(calc.year(2026))
    assert [len(m) for m in year] == [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    assert [len(m) for m in mp.by_month(calc.range("2026-12-30", "2027-01-03"))] == [2, 3]
    assert [len(m) for m in mp.by_month(calc.range("2026-01-15", "2027-01-02"))][-1] == 2
    assert len(mp.by_month([calc.day(2026, 5, 1)])) == 1
    days = calc.month(2026, 5)
    assert mp.by_month(days)[0][0] is days[0]


def test_prepared_place():
    calc = mp.PrayerEngine().prepare(RABAT)
    other = calc.with_rules(mp.Rules(fajr_angle=15))
    assert other.rules.fajr_angle == 15.0 and calc.rules == mp.Rules()
    assert other.day(2026, 1, 1).fajr.minutes > calc.day(2026, 1, 1).fajr.minutes
    assert (calc.location.latitude, calc.location.country_code) == (34.0209, "MA")


def test_compare(tmp_path):
    calc = mp.PrayerEngine().prepare(RABAT)
    table = "date,fajr,dhuhr\n" + "".join(f"{d.date},{d.fajr},{d.dhuhr}\n" for d in calc.month(2026, 12))
    f = tmp_path / "table.csv"
    f.write_text(table.replace("2026-12-22,", "2026-12-22,").replace("12:31\n", "12:29\n", 1), encoding="utf-8-sig")
    for source in (f, str(f)):
        r = calc.compare(source)
        assert (r.days, r.times, r.max_diff) == (31, 62, 2) and r.worst[0]["prayer"] == "dhuhr" and r.worst[0]["diff"] == 2
    assert calc.compare(io.StringIO(table)).exact == 100.0
    assert "exact" in str(r) and r.to_dict()["prayers"] == r.prayers
    with pytest.raises(ValueError, match="line 2"):
        calc.compare(io.StringIO("date,fajr\n2026-01-01,5h\n"))
    with pytest.raises(FileNotFoundError):
        calc.compare(tmp_path / "none.csv")


def test_qibla_and_sun():
    q = RABAT.qibla()
    assert q.bearing_deg == mp.qibla(34.0209, -6.8416).bearing_deg == pytest.approx(94.6, abs=1)
    assert 4500 < q.distance_km < 5500
    noon = datetime(2026, 6, 21, 12, 30, tzinfo=timezone.utc)
    s = mp.solar_position(noon, 34.0209, -6.8416)
    assert s.altitude_deg == mp.solar_position(noon.timestamp() * 1000, 34.0209, -6.8416).altitude_deg == pytest.approx(79.4, abs=0.5)
    assert s.declination_deg == pytest.approx(23.44, abs=0.01)


def test_own_isha_interval_holds_in_ramadan_too():
    makkah = mp.Location(21.4225, 39.8262, "Asia/Riyadh", country_code="SA")
    e = mp.PrayerEngine()

    def gap(month, day, **settings):
        d = e.prepare(makkah, mp.Rules(**settings)).day(2026, month, day)
        return round((d.isha.datetime - d.maghrib.datetime).total_seconds() / 60)

    for use in ("calibrated", "umm_al_qura"):
        assert (gap(2, 25, use=use), gap(12, 22, use=use)) == (120, 90)
        assert (gap(2, 25, use=use, isha_interval=80), gap(12, 22, use=use, isha_interval=80)) == (80, 80)
        both = dict(use=use, isha_interval=80, ramadan_isha_interval=110)
        assert (gap(2, 25, **both), gap(12, 22, **both)) == (110, 80)


def test_place_with_its_own_rules():
    e, isna = mp.PrayerEngine(), mp.Rules(use="isna")
    want = mp.PrayerEngine(isna).day(PARIS, 2026, 3, 1).to_dict()
    assert e.prepare(PARIS, isna).day(2026, 3, 1).to_dict() == want
    assert e.prepare(PARIS, rules=None).rules == e.rules
    for places in ([(PARIS, isna), PARIS], ((PARIS, isna), (PARIS, None))):  # a list or a tuple of places
        own, default = e.batch_day(places, 2026, 3, 1)
        assert own.to_dict() == want and default.to_dict() == e.day(PARIS, 2026, 3, 1).to_dict()
    with pytest.raises(ValueError, match=r"\(Location, Rules\)"):
        e.batch_day([(PARIS, "isna")], 2026, 3, 1)


def test_instants_subtract_and_compare():
    e = mp.PrayerEngine()
    day, again, other = e.day(PARIS, 2026, 3, 1), e.day(PARIS, 2026, 3, 1), e.day(PARIS, 2026, 3, 2)
    assert day.isha - day.maghrib == day.isha.datetime - day.maghrib.datetime
    assert (day.maghrib - day.isha).total_seconds() < 0
    assert day.fajr < day.isha and day.isha > day.fajr and day.fajr <= again.fajr and day.fajr >= again.fajr
    assert day.fajr == again.fajr and hash(day.fajr) == hash(again.fajr) and day.fajr != other.fajr
    assert sorted(day.times, reverse=True)[0] == day.isha and max(day.times) == day.isha
    # The same moment in another time zone.
    london = mp.Location(48.8566, 2.3522, "Europe/London", country_code="FR")
    assert e.day(london, 2026, 3, 1).maghrib == day.maghrib
    # Other types, and days without a time.
    assert day.fajr != "05:00"
    for f in (lambda: day.fajr - 5, lambda: day.fajr < "05:00"):
        with pytest.raises(TypeError):
            f()
    none = e.day(mp.Location(78.22, 15.65, "Arctic/Longyearbyen"), 2026, 12, 22)
    assert none.sunrise.minutes is None and none.sunrise == none.maghrib != day.maghrib
    for f in (lambda: none.sunrise - day.fajr, lambda: day.fajr < none.sunrise):
        with pytest.raises(ValueError, match="no time"):
            f()
