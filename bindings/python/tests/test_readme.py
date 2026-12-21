"""The README's Python examples run as written, in order, in one namespace."""
import pathlib
import re

import pytest

HERE = pathlib.Path(__file__).resolve().parent
READMES = [HERE.parent / "README.md", HERE.parent.parent.parent / "README.md"]


@pytest.mark.parametrize("readme", [p for p in READMES if p.exists()], ids=lambda p: p.parent.name)
def test_readme_python_blocks_run(readme):
    blocks = re.findall(r"```python\n(.*?)```", readme.read_text(encoding="utf-8"), re.S)
    assert blocks
    ns = {}
    for i, code in enumerate(blocks):
        try:
            exec(compile(code, f"{readme.name} block {i + 1}", "exec"), ns)
        except Exception as e:  # name the block that broke
            raise AssertionError(f"{readme} python block {i + 1} failed: {e!r}\n{code}") from e
    if "auto" in ns and "kazan" in ns:  # the authorities example says what it prints
        assert ns["auto"].day(ns["kazan"], 2026, 12, 15).authority == "dum-rt"
        assert ns["diyanet"].day(ns["berlin"], 2026, 12, 15).source == "authority"
