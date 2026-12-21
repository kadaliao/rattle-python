import re
# every character against classes and without case
blocks = [(0, 0x600), (0x600, 0x1000), (0x1000, 0x2500), (0x2c00, 0x3100), (0xa600, 0xac00), (0xf900, 0x10000), (0x10400, 0x10500), (0x118a0, 0x11900), (0x1d400, 0x1d800), (0x1f100, 0x1f200)]
# letters of a newer Unicode than CPython's
NEW = {0x558, 0x58b, 0x58c, 0x5c8, 0x5c9, 0x208f, 0x209d, 0x209e, 0x209f, 0xa7dd, 0xa7e2, 0xab6c, 0xab6d, 0x1d6a6}
alls = ["".join([chr(i) for i in range(a, b) if not 0xd800 <= i < 0xe000 and i not in NEW]) for a, b in blocks]
def total(pattern, flags=0):
    out = []
    for s in alls:
        found = re.findall(pattern, s, flags)
        out.append((len(found), sum([ord(c[0]) for c in found if c]) % 100003))
    return out
for p in [r"\w", r"\d", r"\s", r"\W", r"[^\w\s]", r"[\D\S]", r"[\d\s]", r"\b", r"\w+", r"[a-zà-ÿ]", r"[^a-z]", r"[\u0400-\u04ff]+", "[\U00010400-\U0001044f]"]:
    print(p, total(p), total(p, re.A), total(p, re.I))
def same(c):
    return [hex(ord(x)) for s in alls for x in re.findall(re.escape(c), s, re.I)]
for c in "aikszµßéÅÿıİſKΩσςΣβϐθιͅжвᲀЯdžDžDŽꙋfiſtstẞẛṡᾳᾼ𐐀𐐨𑢠":
    print(repr(c), same(c), len(re.findall("[" + c + "]", alls[0], re.I)), len(re.findall("[^" + c + "x]", alls[0], re.I)))
print(re.findall(r"(.)\1", "aAbbKksSſsßẞ", re.I), re.findall(r"(.)\1", "aAbbéÉ", re.I | re.A))
print(re.findall("straße", "STRASSE STRAßE straße", re.I), re.findall("ELİF", "elif ELIF elıf", re.I))
print(re.findall(r"\bпривет\b", "Привет, мир! привет", re.I), re.sub(r"\w+", lambda m: m[0].upper(), "héllo wörld — ça va"))
print(re.findall(r"[а-яё]+", "Съешь ещё этих мягких", re.I), re.split(r"[、。]", "一、二。三"))
print(re.findall(r"\w+", "हिन्दी भाषा ไทย עברית العربية 中文字符"), re.findall(r"\d+", "٣٤٥ १२३ 42 ²³"))
m = re.search(r"(?P<x>ж+)(y)?", "абвжжж" * 3)
print(m, m.span("x"), m.span(2), m.regs, m.group("x"), m.string[m.start():m.end()])
print(re.compile("ж").sub("<\\g<0>>", "ажбж"), re.compile("a").sub("é", "banana"), re.sub("é", "\\\\", "éa"))
print([m.span() for m in re.finditer(r"(?<=é)\w|$", "éaébc")])
print(re.match(r"\u0416\U0001F600\x41\101\0", "Ж😀AA\0"), re.match("[\\u0400-\\u04ff\\x20]+", "Привет мир!"))
