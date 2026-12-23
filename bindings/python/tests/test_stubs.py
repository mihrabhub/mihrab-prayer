"""The type stub (what editors show) matches the compiled module: same names, arguments, defaults and texts, and
every value it offers is accepted. The constants are the same values."""
import ast
import inspect
import pathlib

import pytest

import mihrab_prayer as mp

HERE = pathlib.Path(mp.__file__).resolve().parent
TREE = ast.parse((HERE / "mihrab_prayer.pyi").read_text(encoding="utf-8"))
CLASSES = {n.name: n for n in TREE.body if isinstance(n, ast.ClassDef) and not n.name.startswith("_")}
FUNCS = {n.name: n for n in TREE.body if isinstance(n, ast.FunctionDef)}
LITERALS = {
    n.targets[0].id: [e.value for e in ast.walk(n.value) if isinstance(e, ast.Constant)]
    for n in TREE.body
    if isinstance(n, ast.Assign) and ast.unparse(n.value).startswith("Literal")
}


def params(fn):
    a = fn.args
    empty = inspect.Parameter.empty
    pad = [None] * (len(a.args) - len(a.defaults))
    out = [(x.arg, ast.literal_eval(d) if d is not None else empty) for x, d in zip(a.args, pad + a.defaults)]
    out += [(x.arg, ast.literal_eval(d) if d is not None else empty) for x, d in zip(a.kwonlyargs, a.kw_defaults)]
    return [x for x in out if x[0] not in ("self", "cls")]


def real_params(obj):
    return [(p.name, p.default) for p in inspect.signature(obj).parameters.values() if p.name != "self"]


def test_marker_and_names():
    assert (HERE / "py.typed").exists()
    native = {n for n in dir(mp.mihrab_prayer) if not n.startswith("_")}
    assert native == set(CLASSES) | set(FUNCS)


@pytest.mark.parametrize("name", sorted(FUNCS))
def test_function(name):
    real = getattr(mp, name)
    assert params(FUNCS[name]) == real_params(real)
    assert ast.get_docstring(FUNCS[name]) == inspect.getdoc(real)


@pytest.mark.parametrize("name", sorted(CLASSES))
def test_class(name):
    real, node = getattr(mp, name), CLASSES[name]
    assert ast.get_docstring(node) == inspect.getdoc(real)
    members = {f.name: f for f in node.body if isinstance(f, ast.FunctionDef)}
    assert {m for m in vars(real) if not m.startswith("_")} == {m for m in members if not m.startswith("_")}
    for m, f in members.items():
        if m == "__init__":
            assert params(f) == real_params(real)
        elif not m.startswith("_"):
            obj = getattr(real, m)
            assert ast.get_docstring(f) == inspect.getdoc(obj), m
            if m == "change":  # takes the names `Rules(...)` takes; "not given" is not None there
                assert [p[0] for p in params(f)] == [p[0] for p in real_params(mp.Rules)]
            elif callable(obj):
                assert params(f) == real_params(obj), m


def constants(cls):
    return {k: v for k, v in vars(cls).items() if k.isupper() and k != "ALL"}


SETTING = {
    "_Method": (mp.Method, "use"), "_Madhhab": (mp.Madhhab, "asr"), "_HighLatitude": (mp.HighLatitude, "high_latitude"),
    "_Rounding": (mp.Rounding, "rounding"), "_Shafaq": (mp.Shafaq, "shafaq"), "_Midnight": (mp.Midnight, "midnight_rule"),
}


@pytest.mark.parametrize("alias", sorted(SETTING))
def test_every_offered_value_is_accepted_and_errors_list_them(alias):
    cls, setting = SETTING[alias]
    assert set(LITERALS) == set(SETTING)
    values = LITERALS[alias]
    assert list(constants(cls).values()) == values and all(type(v) is str for v in values)
    assert all(k == v.upper().replace("-", "_") for k, v in constants(cls).items())
    base = {"use": "moonsighting"} if setting == "shafaq" else {}
    for v in values:
        got = getattr(mp.Rules(**base, **{setting: v}), setting)
        want = {"use": [v], "rounding": dict.fromkeys(mp.PrayerEngine().rules.resolve("MA").rounding, v)}.get(setting, v)
        assert got == ("shafii" if v in ("maliki", "hanbali") else want)
    with pytest.raises(ValueError) as e:
        mp.Rules(**base, **{setting: "nope"})
    assert all(v in str(e.value) for v in values)


def test_methods_and_the_constants_are_the_same_list():
    assert mp.Method.ALL == tuple(m["name"] for m in mp.methods()) == tuple(constants(mp.Method).values())
    assert [m["name"] for m in mp.methods() if m["kind"] == "authority"] == mp.authority_ids()
    by = {m["name"]: m for m in mp.methods()}
    assert (by["isna"]["fajr_angle"], by["isna"]["isha_angle"]) == (15.0, 15.0)
    assert (by["umm_al_qura"]["isha_angle"], by["umm_al_qura"]["isha_interval"]) == (None, 90.0)
    assert by["calibrated"]["fajr_angle"] is None and (by["diyanet"]["fajr_angle"], by["diyanet"]["isha_angle"]) == (18.0, None)
    for m in mp.methods():  # what the list says is what is used
        if m["kind"] == "preset":
            a = mp.Rules(use=m["name"]).resolve("DE")
            assert all(getattr(a, k) == m[k] for k in ("fajr_angle", "isha_angle", "isha_interval", "ramadan_isha_interval"))
