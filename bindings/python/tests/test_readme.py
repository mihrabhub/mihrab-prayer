"""The README's Python examples run as written, in order, in one namespace."""
import pathlib
import re
import textwrap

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


@pytest.mark.parametrize("readme, lang, source", [
    ("README.md", "rust", "tests/readme.rs"),
    ("bindings/dart/README.md", "dart", "bindings/dart/test/readme_test.dart"),
    ("bindings/mobile/README.md", "kotlin", "bindings/mobile/tests/KotlinCheck.kt"),
    ("bindings/mobile/README.md", "swift", "bindings/mobile/tests/main.swift"),
])
def test_other_readmes_show_code_that_is_tested(readme, lang, source):
    root = HERE.parent.parent.parent
    if not (root / source).exists():
        pytest.skip("not in the source tree")
    code = textwrap.dedent((root / source).read_text(encoding="utf-8").split("README-BEGIN\n")[1].split("// README-END")[0].rstrip(" "))
    assert code in (root / readme).read_text(encoding="utf-8"), f"copy the example of {source} into {readme}"
