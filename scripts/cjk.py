"""Writes runtime/src/cjktables.rs, from the codecs of the Python that runs this: python3.13 scripts/cjk.py > runtime/src/cjktables.rs

A table has a cell for every pair of a first byte from 0x81 on and a second one from 0x40 to 0xfe. In its text, U+0001 to
U+007F stand for so many empty cells, U+F0000 + n for the n characters after the one before, and, in a table that is about
the differences from another one, U+F1000 + n for n cells that are the same. U+F2000 + n is an ASCII character."""

ROWS = [(a, b) for a in range(0x81, 0xff) for b in range(0x40, 0xff)]

def cell(data, codec):
    try:
        text = bytes(data).decode(codec)
    except UnicodeDecodeError:
        return None
    return text if len(text) == 1 else None

def cells(codec, fits=lambda a, b: True):
    return [cell((a, b), codec) if fits(a, b) and cell((a,), codec) is None else None for a, b in ROWS]

def packed(items, base=None):
    out = []
    i = 0
    while i < len(items):
        n = 1
        if base is not None and items[i] == base[i]:
            while i + n < len(items) and items[i + n] == base[i + n] and n < 0xfff:
                n += 1
            out.append(chr(0xf1000 + n))
        elif items[i] is None:
            while i + n < len(items) and items[i + n] is None and n < 0x7f and (base is None or base[i + n] is not None):
                n += 1
            out.append(chr(n))
        else:
            assert not 0xf0000 <= ord(items[i]) < 0xf3000
            out.append(items[i] if ord(items[i]) >= 128 else chr(0xf2000 + ord(items[i])))
            while (i + n < len(items) and items[i + n] is not None and ord(items[i + n]) == ord(items[i]) + n and n < 0xfff
                   and (base is None or items[i + n] != base[i + n])):
                n += 1
            if n > 2:
                out.append(chr(0xf0000 + n - 1))
            else:
                n = 1
        i += n
    return "".join(out)

def literal(text):
    return '"' + "".join([f"\\u{{{ord(c):x}}}" if ord(c) < 161 or ord(c) == 0xad or 0x2000 <= ord(c) < 0x2070 or 0xe000 <= ord(c) < 0xf900
                          or ord(c) >= 0xf0000 else c for c in text]) + '"'

def back(codec, items, more=()):
    """The characters whose bytes are not those of the first cell that has them"""
    first = {}
    for (a, b), c in list(zip(ROWS, items)) + list(more):
        if c is not None:
            first.setdefault(c, a << 8 | b)
    out = []
    for code in range(0x10000):
        if 0xd800 <= code < 0xe000:
            continue
        try:
            data = chr(code).encode(codec)
        except UnicodeEncodeError:
            data = b""
        if len(data) > 2:
            continue
        own = int.from_bytes(data, "big")
        if own != first.get(chr(code), 0) and not (len(data) == 1 and (code < 128 or cell(data, codec) == chr(code))):
            out.append((code, own))
    return out

gbk, cp950, cp949, cp932 = cells("gbk"), cells("cp950"), cells("cp949"), cells("cp932")
row = lambda a, b: ((a - 0x81) * 191 + b - 0x40)

def to_sjis(a, b):
    """The Shift JIS bytes of a cell that EUC-JP has at these"""
    r, c = a - 0xa1, b - 0xa1
    first = r // 2 + (0x81 if r < 62 else 0xc1)
    return first, c + 0x9f if r % 2 else c + (0x40 if c < 63 else 0x41)

sjis = cells("shift_jis")
half = lambda a, b: a >= 0xa1 and b >= 0xa1
moved = [cp932[row(*to_sjis(a, b))] if half(a, b) else None for a, b in ROWS]
jis212 = [cell((0x8f, a, b), "euc_jp") if half(a, b) else None for a, b in ROWS]
plans = [
    ("gbk", None, gbk), ("cp950", None, cp950), ("cp949", None, cp949), ("cp932", None, cp932), ("jisx0212", None, jis212),
    ("gb2312", "gbk", cells("gb2312")), ("gb18030", "gbk", cells("gb18030")), ("big5", "cp950", cells("big5")),
    ("euc_kr", "cp949", cells("euc_kr")), ("shift_jis", "cp932", sjis), ("euc_jp", "moved", cells("euc_jp")),
]
known = {"gbk": gbk, "cp950": cp950, "cp949": cp949, "cp932": cp932, "moved": moved}
print("// Written by scripts/cjk.py: the characters of the encodings of Chinese, Japanese and Korean text.\n")
# As bytes, since Rattle's prover would go through each character of a constant that is text.
for name, base, items in plans:
    print(f"static {name.upper()}: &[u8] = {literal(packed(items, known[base] if base else None))}.as_bytes();")
print("\n// A table by its name, in UTF-8, and the one that it tells the differences from")
print("pub fn wide_table(name: &str) -> (&'static str, &'static [u8]) {\n    match name {")
for name, base, items in plans:
    print(f'        "{name}" => ("{base or ""}", {name.upper()}),')
print('        _ => ("", &[]),\n    }\n}\n')
print("// The characters that become other bytes than those of the first cell that has them, or none")
print("pub static WIDE_BACK: &[(&str, &[(u16, u16)])] = &[")
for name, base, items in plans:
    if name != "jisx0212":
        found = back(name, items)
        print(f'    ("{name}", &[{", ".join([f"({a:#x}, {b:#x})" for a, b in found])}]),')
print("];")
