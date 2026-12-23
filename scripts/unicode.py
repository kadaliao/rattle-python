#!/usr/bin/env python3.13
"""usage: scripts/unicode.py > lib/unicodedata.py

Writes the module unicodedata, with the tables that CPython 3.13 has: run it with that version. Writes
lib/characters.txt as well, the names that the compiler looks up for \\N{..}.
"""
import inspect
import itertools
import pathlib
import sys
import unicodedata as u

from test import test_ucn

ALIASES = {"NULL": 0, "ALERT": 7, "BACKSPACE": 8, "CHARACTER TABULATION": 9, "TAB": 9, "HORIZONTAL TABULATION": 9, "LINE FEED": 10,
    "NEW LINE": 10, "LF": 10, "LINE TABULATION": 11, "FORM FEED": 12, "CARRIAGE RETURN": 13, "CR": 13, "ESCAPE": 27, "ESC": 27, "DELETE": 127,
    "NEXT LINE": 133, "NBSP": 160, "ZWSP": 0x200b, "ZWJ": 0x200d, "ZWNJ": 0x200c, "LRM": 0x200e, "RLM": 0x200f, "BOM": 0xfeff,
    "BYTE ORDER MARK": 0xfeff}
# The other names of characters have no list in the module, but it finds them.
LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
others = ["".join(p) for size in (2, 3, 4) for p in itertools.product(LETTERS, repeat=size)] + ["NNBSP", "ZWNBSP"]
others += [f"{kind}{i}" for kind in ("VS", "FVS", "DC", "SS", "PU") for i in range(300)]
others += [line.split("'")[1] for line in inspect.getsource(test_ucn.UnicodeNamesTest.test_aliases).splitlines() if "', 0x" in line]
for name in others:
    try:
        ALIASES.setdefault(name, ord(u.lookup(name)))
    except (KeyError, TypeError):
        pass
names = [(code, name) for name, code in ALIASES.items() if u.lookup(name) == chr(code)]
names += [(c, u.name(chr(c))) for c in range(0x110000) if u.name(chr(c), "")[:8] not in ("", "CJK UNIF", "HANGUL S")]
(pathlib.Path(__file__).parent.parent / "lib/characters.txt").write_text("".join(f"{c:x} {n}\n" for c, n in names))

DIGITS = "0123456789abcdefghijklmnopqrstuvwxyz"
PART = 6000


def number(n):
    out = ""
    while True:
        out = DIGITS[n % 36] + out
        n //= 36
        if not n:
            return out


def table(name, text):
    # Long literals can't be proved, so each is cut into parts.
    parts = [text[i:i + PART] for i in range(0, len(text), PART)]
    print(f"{name} = (")
    for part in parts:
        print(f"    {part!r},")
    print(")")


def runs(name, of):
    """Pieces like "a3.Lu", which say how many characters in a row have the same value."""
    out, last, count = [], of(0), 0
    for c in range(sys.maxunicode + 2):
        value = of(c) if c <= sys.maxunicode else None
        if value != last:
            out.append(f"{number(count)}.{last}")
            last, count = value, 0
        count += 1
    table(name, " ".join(out))


HANGUL = range(0xAC00, 0xAC00 + 11172)
decompositions, exclusions, numbers = [], [], []
at = num_at = ex_at = 0
for c in range(sys.maxunicode + 1):
    ch = chr(c)
    d = u.decomposition(ch)
    if d and c not in HANGUL:
        tag, codes = "", d.split()
        if codes[0].startswith("<"):
            tag, codes = codes[0][1:-1], codes[1:]
        decompositions.append(f"{number(c - at)}:{tag}:{','.join(number(int(x, 16)) for x in codes)}")
        at = c
        if not tag and len(codes) == 2 and u.normalize("NFC", ch) != ch:
            exclusions.append(number(c - ex_at))
            ex_at = c
    n = u.numeric(ch, None)
    if n is not None:
        kind = "" if u.decimal(ch, None) is not None else "d" if u.digit(ch, None) is not None else "n"
        for bottom in (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12, 16, 20, 32, 40, 64, 80, 160, 320):
            if (n * bottom).is_integer() and int(n * bottom) / bottom == n:
                break
        else:
            raise SystemExit(f"a number that isn't simple: {n}")
        numbers.append(f"{number(c - num_at)}:{kind}:{int(n * bottom)}" + (f"/{bottom}" if bottom > 1 else ""))
        num_at = c

print(f'''# Written by scripts/unicode.py, from the tables of CPython.
from bisect import bisect_right

unidata_version = "{u.unidata_version}"
''')
runs("_CATEGORY", lambda c: u.category(chr(c)))
runs("_BIDIRECTIONAL", lambda c: u.bidirectional(chr(c)))
runs("_COMBINING", lambda c: str(u.combining(chr(c))))
runs("_WIDTH", lambda c: u.east_asian_width(chr(c)))
runs("_MIRRORED", lambda c: str(u.mirrored(chr(c))))
table("_DECOMPOSITION", " ".join(decompositions))
table("_EXCLUDED", " ".join(exclusions))
table("_NUMBERS", " ".join(numbers))

# How the characters of Unicode 3.2 differ, which the names of the internet need
old = u.ucd_3_2_0
for name, of in (("CATEGORY", "category"), ("BIDIRECTIONAL", "bidirectional"), ("COMBINING", "combining"), ("WIDTH", "east_asian_width"),
        ("MIRRORED", "mirrored")):
    then, now = getattr(old, of), getattr(u, of)
    runs("_OLD_" + name, lambda c: "=" if then(chr(c)) == now(chr(c)) else str(then(chr(c))))
table("_OLD_PARTS", " ".join(f"{number(c)}:{','.join(number(ord(x)) for x in old.normalize('NFD', chr(c)))}" for c in range(sys.maxunicode + 1)
    if old.normalize("NFD", chr(c)) != u.normalize("NFD", chr(c)) and old.category(chr(c)) != "Cn"))
table("_OLD_NUMBERS", " ".join(f"{number(c)}:{'' if old.numeric(chr(c), None) is None else int(old.numeric(chr(c)))}" for c in range(sys.maxunicode + 1)
    if old.numeric(chr(c), None) != u.numeric(chr(c), None) and old.category(chr(c)) != "Cn"))
print(f"_OLD_DECIMALS = {''.join(chr(c) for c in range(sys.maxunicode + 1) if old.decimal(chr(c), None) is not None and u.decimal(chr(c), None) is None)!a}")
print('''
class _Runs:
    def __init__(self, parts):
        self.parts = parts
        self.starts = None

    def find(self, c):
        if type(c) is not str:
            raise TypeError(f"argument must be a unicode character, not {type(c).__name__}")
        if len(c) != 1:
            raise TypeError("argument must be a unicode character: not a str of length " + str(len(c)))
        if self.starts is None:
            starts, values, at = [], [], 0
            for piece in "".join(self.parts).split(" "):
                count, _, value = piece.partition(".")
                starts.append(at)
                values.append(value)
                at += int(count, 36)
            self.starts, self.values = starts, values
        return self.values[bisect_right(self.starts, ord(c)) - 1]

_category = _Runs(_CATEGORY)
_bidirectional = _Runs(_BIDIRECTIONAL)
_combining = _Runs(_COMBINING)
_width = _Runs(_WIDTH)
_mirrored = _Runs(_MIRRORED)

def category(chr, /):
    return _category.find(chr)

def bidirectional(chr, /):
    return _bidirectional.find(chr)

def combining(chr, /):
    return int(_combining.find(chr))

def east_asian_width(chr, /):
    return _width.find(chr)

def mirrored(chr, /):
    return int(_mirrored.find(chr))

_numbers = {}

def _number(chr):
    if not _numbers:
        at = 0
        for piece in "".join(_NUMBERS).split(" "):
            step, kind, value = piece.split(":")
            at += int(step, 36)
            top, _, bottom = value.partition("/")
            _numbers[at] = (kind, int(top) / int(bottom) if bottom else float(top))
    return _numbers.get(ord(chr))

_NONE = object()

def decimal(chr, default=_NONE, /):
    n = _number(chr)
    if n is not None and n[0] == "":
        return int(n[1])
    if default is _NONE:
        raise ValueError("not a decimal")
    return default

def digit(chr, default=_NONE, /):
    n = _number(chr)
    if n is not None and n[0] != "n":
        return int(n[1])
    if default is _NONE:
        raise ValueError("not a digit")
    return default

def numeric(chr, default=_NONE, /):
    n = _number(chr)
    if n is not None:
        return n[1]
    if default is _NONE:
        raise ValueError("not a numeric character")
    return default

# The parts of each character that has some, and whether they are the same text
_parts = {}
_joined = {}

def _load():
    at = 0
    excluded = set()
    for step in "".join(_EXCLUDED).split(" "):
        at += int(step, 36)
        excluded.add(at)
    at = 0
    for piece in "".join(_DECOMPOSITION).split(" "):
        step, tag, codes = piece.split(":")
        at += int(step, 36)
        parts = "".join([chr(int(x, 36)) for x in codes.split(",")])
        _parts[chr(at)] = (tag, parts)
        if not tag and len(parts) == 2 and at not in excluded:
            _joined[parts] = chr(at)

def decomposition(chr, /):
    if "\uac00" <= chr <= "\ud7a3":
        out = []
        _take_apart(chr, False, out, _parts)
        return " ".join([f"{ord(x):04X}" for x in out])
    if not _parts:
        _load()
    if chr not in _parts:
        return ""
    tag, parts = _parts[chr]
    codes = " ".join([f"{ord(x):04X}" for x in parts])
    return f"<{tag}> {codes}" if tag else codes

def _take_apart(c, compatible, out, table):
    n = ord(c)
    if 0xAC00 <= n < 0xD7A4:
        n -= 0xAC00
        out.append(chr(0x1100 + n // 588))
        out.append(chr(0x1161 + n % 588 // 28))
        if n % 28:
            out.append(chr(0x11A7 + n % 28))
        return
    if c in table:
        tag, parts = table[c]
        if compatible or not tag:
            for x in parts:
                _take_apart(x, compatible, out, table)
            return
    out.append(c)

def _decomposed(text, compatible, table):
    out = []
    for c in text:
        if c < "\\x80":
            out.append(c)
        else:
            _take_apart(c, compatible, out, table)
    # Marks that follow a character go in the order of their classes.
    i = 0
    while i < len(out):
        if out[i] < "\\u0300" or not combining(out[i]):
            i += 1
            continue
        end = i
        while end < len(out) and combining(out[end]):
            end += 1
        if end - i > 1:
            out[i:end] = sorted(out[i:end], key=combining)
        i = end
    return out

def _pair(a, b, joined):
    x, y = ord(a), ord(b)
    if 0x1100 <= x < 0x1113 and 0x1161 <= y < 0x1176:
        return chr(0xAC00 + ((x - 0x1100) * 21 + (y - 0x1161)) * 28)
    if 0xAC00 <= x < 0xD7A4 and (x - 0xAC00) % 28 == 0 and 0x11A7 < y < 0x11C3:
        return chr(x + y - 0x11A7)
    return joined.get(a + b)

def _composed(chars, joined):
    out = []
    start = -1
    last = 0
    for c in chars:
        kind = 0 if c < "\\u0300" else combining(c)
        if start >= 0 and (last < kind or last == 0 and start == len(out) - 1):
            both = _pair(out[start], c, joined)
            if both is not None:
                out[start] = both
                continue
        if kind == 0:
            start = len(out)
        last = kind
        out.append(c)
    return "".join(out)

def normalize(form, unistr, /):
    if form not in ("NFC", "NFD", "NFKC", "NFKD"):
        raise ValueError("invalid normalization form")
    if unistr.isascii():
        return unistr
    if not _parts:
        _load()
    chars = _decomposed(unistr, "K" in form, _parts)
    return "".join(chars) if form[-1] == "D" else _composed(chars, _joined)

def is_normalized(form, unistr, /):
    return normalize(form, unistr) == unistr

def name(chr, default=_NONE, /):
    """The names aren't here, except those that say the number of the character."""
    c = ord(chr)
    if 0x4E00 <= c < 0xA000 or 0x3400 <= c < 0x4DC0 or 0x20000 <= c < 0x2A6E0:
        return f"CJK UNIFIED IDEOGRAPH-{c:04X}"
    if default is _NONE:
        raise ValueError("the names of characters are not in this module")
    return default

def lookup(name, /):
    raise KeyError(f"undefined character name '{name}'")

class UCD:
    """The characters as they were in Unicode 3.2"""
    unidata_version = "3.2.0"

    def __init__(self, made=False):
        if not made:
            raise TypeError("cannot create 'unicodedata.UCD' instances")
        self._category = _Runs(_OLD_CATEGORY)
        self._bidirectional = _Runs(_OLD_BIDIRECTIONAL)
        self._combining = _Runs(_OLD_COMBINING)
        self._width = _Runs(_OLD_WIDTH)
        self._mirrored = _Runs(_OLD_MIRRORED)
        self._parts = None
        self._joined = None
        self._numbers = None

    def category(self, chr, /):
        old = self._category.find(chr)
        return category(chr) if old == "=" else old

    def bidirectional(self, chr, /):
        old = self._bidirectional.find(chr)
        return bidirectional(chr) if old == "=" else old

    def combining(self, chr, /):
        old = self._combining.find(chr)
        return combining(chr) if old == "=" else int(old)

    def east_asian_width(self, chr, /):
        old = self._width.find(chr)
        return east_asian_width(chr) if old == "=" else old

    def mirrored(self, chr, /):
        old = self._mirrored.find(chr)
        return mirrored(chr) if old == "=" else int(old)

    def _load(self):
        if not _parts:
            _load()
        changed = {}
        for piece in "".join(_OLD_PARTS).split(" "):
            c, _, codes = piece.partition(":")
            changed[chr(int(c, 36))] = "".join([chr(int(x, 36)) for x in codes.split(",")])
        parts = {}
        for c, (tag, text) in _parts.items():
            if self.category(c) != "Cn":
                parts[c] = (tag, changed.get(c, text))
        self._joined = {text: c for text, c in _joined.items() if self.category(c) != "Cn"}
        self._parts = parts

    def decomposition(self, chr, /):
        return "" if self.category(chr) == "Cn" else decomposition(chr)

    def normalize(self, form, unistr, /):
        if form not in ("NFC", "NFD", "NFKC", "NFKD"):
            raise ValueError("invalid normalization form")
        if unistr.isascii():
            return unistr
        if self._parts is None:
            self._load()
        chars = _decomposed(unistr, "K" in form, self._parts)
        return "".join(chars) if form[-1] == "D" else _composed(chars, self._joined)

    def is_normalized(self, form, unistr, /):
        return self.normalize(form, unistr) == unistr

    def _known(self, chr):
        if self._numbers is None:
            self._numbers = {}
            for piece in "".join(_OLD_NUMBERS).split(" "):
                c, _, value = piece.partition(":")
                self._numbers[int(c, 36)] = value
        return self._numbers.get(ord(chr))

    def numeric(self, chr, default=_NONE, /):
        old = self._known(chr)
        if old:
            return float(old)
        if old is None and self.category(chr) != "Cn":
            return numeric(chr, default)
        if default is _NONE:
            raise ValueError("not a numeric character")
        return default

    def decimal(self, chr, default=_NONE, /):
        if chr in _OLD_DECIMALS:
            return digit(chr)
        if self._known(chr) is None and self.category(chr) != "Cn":
            return decimal(chr, default)
        if default is _NONE:
            raise ValueError("not a decimal")
        return default

    def digit(self, chr, default=_NONE, /):
        # CPython takes this one from the new characters.
        return digit(chr, default)

    def name(self, chr, default=_NONE, /):
        if self.category(chr) != "Cn":
            return name(chr, default)
        if default is _NONE:
            raise ValueError("no such name")
        return default

    def lookup(self, name, /):
        return lookup(name)

ucd_3_2_0 = UCD(True)''')
