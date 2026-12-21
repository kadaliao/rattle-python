#!/usr/bin/env python3
"""Takes modules over from CPython's own library, and lists all modules for the compiler.

usage: library.py [CPYTHON_LIB_DIR]

With a folder, copies the modules named here to lib/cpython, with the changes that they need. Always writes
src/library.rs, which puts all modules of lib/ and lib/cpython/ into the compiler."""
import pathlib
import sys

ROOT = pathlib.Path(__file__).parent.parent

# The modules that are taken over, with the text that is replaced in each.
TAKEN = {
    "_collections_abc": [
        ("GenericAlias = type(list[int])\nEllipsisType = type(...)\ndef _f(): pass\nFunctionType = type(_f)\ndel _f\n",
         "GenericAlias = type(list[int])\nEllipsisType = type(...)\nFunctionType = type(lambda: None)\n"),
        ("longrange_iterator = type(iter(range(1 << 1000)))", "longrange_iterator = type(iter(range(0)))"),
        ("return type(sys._getframe().f_locals)", "return dict"),
    ],
    "contextlib": [],
    "enum": [],
    "copyreg": [
        ("dispatch_table = {}\n", "from _rt import copy_table\n\ndispatch_table = {}\ncopy_table(dispatch_table)\n"),
    ],
    "keyword": [],
    "pprint": [],
    "reprlib": [],
    "string": [],
    "textwrap": [],
}

def take(folder):
    out = ROOT / "lib/cpython"
    out.mkdir(exist_ok=True)
    for name, changes in TAKEN.items():
        path = name.replace(".", "/")
        source = folder / f"{path}.py"
        if not source.exists():
            source = folder / path / "__init__.py"
        text = source.read_text()
        for old, new in changes:
            assert text.count(old) == 1, f"{name}: {text.count(old)} times: {old!r}"
            text = text.replace(old, new)
        if changes:
            text = "# Taken from CPython 3.13 with changes: see scripts/library.py.\n" + text
        (out / f"{name}.py").write_text(text)

def write_list():
    found = {}
    for folder in ("lib/cpython", "lib"):
        for path in (ROOT / folder).glob("*.py"):
            found[path.stem] = f"../{folder}/{path.name}"
    lines = ["// Written by scripts/library.py: the modules that come with the compiler.", "",
             f"pub const LIBRARY: [(&str, &str); {len(found)}] = ["]
    lines += [f'    ("{name}", include_str!("{path}")),' for name, path in sorted(found.items())]
    lines.append("];")
    (ROOT / "src/library.rs").write_text("\n".join(lines) + "\n")

if len(sys.argv) > 1:
    take(pathlib.Path(sys.argv[1]))
write_list()
