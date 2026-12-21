#!/usr/bin/env python3
"""Takes modules over from CPython's own library, and lists all modules for the compiler.

usage: library.py [CPYTHON_LIB_DIR]

With a folder, copies the modules named here to src/lib/cpython, with the changes that they need. Always writes
src/library.rs, which puts all modules of src/lib/ and src/lib/cpython/ into the compiler."""
import pathlib
import sys

ROOT = pathlib.Path(__file__).parent.parent

# The modules that are taken over, with the text that is replaced in each. Two texts are where it begins and what
# comes after it.
TAKEN = {
    "_collections_abc": [
        ("GenericAlias = type(list[int])\nEllipsisType = type(...)\ndef _f(): pass\nFunctionType = type(_f)\ndel _f\n",
         "GenericAlias = type(list[int])\nEllipsisType = type(...)\nFunctionType = type(lambda: None)\n"),
        ("longrange_iterator = type(iter(range(1 << 1000)))", "longrange_iterator = type(iter(range(0)))"),
        ("return type(sys._getframe().f_locals)", "return dict"),
        (("class _CallableGenericAlias(GenericAlias):\n", "def _is_param_expr(obj):\n"),
         "def _CallableGenericAlias(origin, args):\n"
         "    if not (isinstance(args, tuple) and len(args) == 2):\n"
         "        raise TypeError(\"Callable must be used as Callable[[arg, ...], result].\")\n"
         "    t_args, t_result = args\n"
         "    if isinstance(t_args, (tuple, list)):\n"
         "        args = (*t_args, t_result)\n"
         "    elif not _is_param_expr(t_args):\n"
         "        raise TypeError(f\"Expected a list of types, an ellipsis, ParamSpec, or Concatenate. Got {t_args}\")\n"
         "    return GenericAlias(origin, args)\n\n"),
    ],
    "contextlib": [],
    "enum": [],
    "copyreg": [("dispatch_table = {}\n", "from _rt import copy_table\n\ndispatch_table = {}\ncopy_table(dispatch_table)\n"),
        ("        if hasattr(base, '__flags__') and not base.__flags__ & _HEAPTYPE:\n            break\n"
         "        new = base.__new__\n        if isinstance(new, _new_type) and new.__self__ is base:\n            break\n",
         "        if base.__module__ == 'builtins':\n            break\n")],
    "keyword": [],
    "pprint": [],
    "reprlib": [],
    "string": [],
    "textwrap": [],
    "logging": [
        ("_srcfile = os.path.normcase(addLevelName.__code__.co_filename)", "_srcfile = None"),
    ],
    "_pydatetime": [
        ("'year must be in %d..%d' % (MINYEAR, MAXYEAR), year", "f'year must be in {MINYEAR}..{MAXYEAR}, not {year}'"),
        ("'month must be in 1..12', month", "f'month must be in 1..12, not {month}'"),
        ("'day must be in 1..%d' % dim, day", "f'day {day} must be in range 1..{dim} for month {month} in year {year}'"),
        ("'hour must be in 0..23', hour", "f'hour must be in 0..23, not {hour}'"),
        ("'minute must be in 0..59', minute", "f'minute must be in 0..59, not {minute}'"),
        ("'second must be in 0..59', second", "f'second must be in 0..59, not {second}'"),
        ("'microsecond must be in 0..999999', microsecond", "f'microsecond must be in 0..999999, not {microsecond}'"),
        ("'fold must be either 0 or 1', fold", "f'fold must be either 0 or 1, not {fold}'"),
        ('"timedelta # of days is too large: %d" % d', 'f"days={d}; must have magnitude <= 999999999"'),
        ("cannot compare naive and aware times", "can't compare offset-naive and offset-aware times"),
        ("cannot compare naive and aware datetimes", "can't compare offset-naive and offset-aware datetimes"),
        ("cannot mix naive and timezone-aware time", "can't subtract offset-naive and offset-aware datetimes"),
        ('raise OverflowError("result out of range")', 'raise OverflowError("date value out of range")'),
        ("(f'{self.__class__.__name__}'", "(f'datetime.{self.__class__.__name__}'"),
    ],
    "_strptime": [],
    "calendar": [
        ("    DECEMBER = 12\n", "    DECEMBER = 12\n\n(JANUARY, FEBRUARY, MARCH, APRIL, MAY, JUNE, JULY, AUGUST, SEPTEMBER, OCTOBER, "
                                "NOVEMBER, DECEMBER) = Month\n"),
        ("    SUNDAY = 6\n", "    SUNDAY = 6\n\nMONDAY, TUESDAY, WEDNESDAY, THURSDAY, FRIDAY, SATURDAY, SUNDAY = Day\n"),
        ("@global_enum\nclass Month(IntEnum):\n", "class Month(IntEnum):\n    def __repr__(self):\n"
                                                "        return f'calendar.{self._name_}'\n\n"),
        ("@global_enum\nclass Day(IntEnum):\n", "class Day(IntEnum):\n    def __repr__(self):\n"
                                              "        return f'calendar.{self._name_}'\n\n"),
    ],
    "argparse": [],
    "fnmatch": [],
    "glob": [],
    "csv": [],
    "configparser": [],
    "urllib.parse": [],
    "html": [],
    "html.entities": [],
    "html.parser": [],
    "_markupbase": [],
    "difflib": [],
    "shlex": [],
    "queue": [],
    "secrets": [],
    "ipaddress": [],
    "stat": [],
    "sched": [],
    "graphlib": [],
    "colorsys": [],
    "token": [],
    "optparse": [],
    "getopt": [],
    "ntpath": [],
    "genericpath": [],
    "pathlib": [],
    "pathlib._abc": [],
    "pathlib._local": [("os._walk_symlinks_as_files", "False")],
    "tempfile": [],
    "uuid": [],
    "pickle": [
        ("def whichmodule(obj, name):", "_functions = {}\n\ndef _find(module, name):\n"
         "    found = _functions.get((module, name))\n"
         "    if found is None:\n        found = find_class(module, name)\n"
         "    if found is None:\n        raise AttributeError(f\"Can't get attribute {name!r} on module {module!r}\")\n"
         "    return found\n\ndef whichmodule(obj, name):"),
        ("            __import__(module_name, level=0)\n            module = sys.modules[module_name]\n"
         "            obj2, parent = _getattribute(module, name)\n",
         "            if type(obj) in (FunctionType, type(len)) and '<' not in name:\n                _functions[module_name, name] = obj\n"
         "            obj2 = _find(module_name, name)\n            module = parent = None\n"),
        ("        if parent is module:\n            name = lastname\n", ""),
        ("rv = reduce(self.proto)", "rv = (copyreg._reduce_ex(obj, self.proto) if self.proto < 2 and _is_plain(type(obj))\n"
         "                      else reduce(self.proto))"),
        ("def whichmodule(obj, name):", "def _is_plain(cls):\n"
         "    if cls.__module__ in ('builtins', 'collections'):\n        return False\n"
         "    for c in cls.__mro__:\n        if '__reduce_ex__' in c.__dict__ or '__reduce__' in c.__dict__:\n"
         "            return c is object\n    return True\n\ndef whichmodule(obj, name):"),
        ("from copyreg import dispatch_table\n", "import copyreg\nfrom copyreg import dispatch_table\n"),
        ("        __import__(module, level=0)\n", ""),
        ("_getattribute(sys.modules[module], name)[0]", "_find(module, name)"),
        ("getattr(sys.modules[module], name)", "_find(module, name)"),
        ("import _compat_pickle\n", "import _compat_pickle\nfrom _rt import find_class\n"),
    ],
    "_compat_pickle": [],
    "concurrent.futures": [
        ("def __getattr__(name):", "from .thread import ThreadPoolExecutor\n\ndef _none(name):"),
    ],
    "concurrent.futures._base": [],
    "unittest": [],
    "unittest.case": [],
    "unittest.loader": [],
    "unittest.main": [],
    "unittest.result": [],
    "unittest.runner": [],
    "unittest.signals": [],
    "unittest.suite": [],
    "unittest.util": [],
    "unittest.mock": [],
    "tomllib": [],
    "tomllib._parser": [],
    "tomllib._re": [],
    "tomllib._types": [],
    "http": [],
    "http.cookies": [],
    "mimetypes": [],
    "timeit": [],
    "cmd": [],
    "filecmp": [],
    "fileinput": [],
}

def take(folder):
    out = ROOT / "src/lib/cpython"
    out.mkdir(exist_ok=True)
    for name, changes in TAKEN.items():
        path = name.replace(".", "/")
        source = folder / f"{path}.py"
        if not source.exists():
            source = folder / path / "__init__.py"
        text = source.read_text()
        for old, new in changes:
            start, end = old if isinstance(old, tuple) else (old, None)
            assert start in text, f"{name}: no {start!r}"
            if end is None:
                text = text.replace(start, new)
            else:
                at = text.index(start)
                text = text[:at] + new + text[text.index(end, at):]
        if changes:
            text = "# Taken from CPython 3.13 with changes: see scripts/library.py.\n" + text
        (out / f"{name}.py").write_text(text)

def write_list():
    found = {}
    for folder in ("lib/cpython", "lib"):
        for path in (ROOT / "src" / folder).glob("*.py"):
            found[path.stem] = f"{folder}/{path.name}"
    lines = ["// Written by scripts/library.py: the modules that come with the compiler.", "",
             f"pub const LIBRARY: [(&str, &str); {len(found)}] = ["]
    lines += [f'    ("{name}", include_str!("{path}")),' for name, path in sorted(found.items())]
    lines.append("];")
    (ROOT / "src/library.rs").write_text("\n".join(lines) + "\n")

if len(sys.argv) > 1:
    take(pathlib.Path(sys.argv[1]))
write_list()
