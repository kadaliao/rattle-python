import re

class I(int):
    pass

class S(str):
    pass

m = re.match(r"(?P<a>é+)(?P<b>x)?(y)(?P<c>z)(w)?", "ééyz!")
def ask(f):
    try:
        return f()
    except Exception as e:
        return type(e).__name__ + ": " + str(e)

for key in [0, 1, 2, 3, 4, 5, 6, -1, True, False, None, 1.5, "a", "b", "c", "d", "", I(3), S("c"), b"a", 1 << 62, (1,)]:
    print(repr(key), ask(lambda: m.group(key)), ask(lambda: m[key]), ask(lambda: m.start(key)), ask(lambda: m.end(key)), ask(lambda: m.span(key)))
print(m.group(), m.group("a", 2, "c"), ask(lambda: m.group(1, 9)), m.groups(), m.groups("-"), m.groupdict(), m.groupdict("?"))
print(m.lastindex, m.lastgroup, m.pos, m.endpos, m.string, m.regs, m.start(), m.end(), m.span())
print(m.expand(r"\1\2-\g<c>-\g<0>\n"), ask(lambda: m.expand(r"\7")), ask(lambda: m.expand(r"\g<zz>")))

# Values of several texts at the same time
texts = ["один два три", "one two three", "一二三 四五六 七八九", "ä b", "plain ascii text that is longer than a short one", "längerer Text mit Umlauten: äöü"]
found = [list(re.finditer(r"(\w)(\w*)", s)) for s in texts]
for k in range(8):
    print([ms[k].group() + "/" + ms[k].group(2) if k < len(ms) else None for ms in found])
print([[m.span() for m in ms] for ms in found])

# pos and endpos
p = re.compile(r"(?<=a)b*$|^c|\bd")
for s in ["abbb", "cab", "a d", "éabb"]:
    for pos in [-1, 0, 1, 2, 5]:
        for endpos in [-2, 0, 2, 3, 9]:
            m = p.search(s, pos, endpos)
            print(m and (m.span(), m.pos, m.endpos), [x.span() for x in p.finditer(s, pos, endpos)], p.findall(s, pos, endpos), end=" ")
    print()
it = re.compile("a").finditer("a" * 20, 3, 18)
print([(m.pos, m.endpos, m.start()) for m in it][-2:], next(it, None))

# Functions that replace
print(re.sub(r"\w+", lambda m: m.group().title() + str(m.start()), "aa bé cc"), re.sub("x*", lambda m: "-", "axb"), re.sub("a", lambda m: "", "aaa"))
print(re.subn("(a)|b", lambda m: str(m.lastindex), "abcab", count=3), re.sub(b"a", lambda m: m.group() * 2, b"aba"))
def nested(m):
    return re.sub(r"\d", lambda k: str(int(k.group()) + 1), m.group())
print(re.sub(r"\[[^]]*\]", nested, "1 [2 3] 4 [59]"))
def fails(m):
    raise KeyError(m.group())
print(ask(lambda: re.sub("b", fails, "abc")))

# Patterns in containers
rules = [("num", re.compile(r"\d+")), ("word", re.compile(r"[a-z]+", re.I)), ("space", re.compile(r"\s+"))]
def scan(text):
    pos = 0
    out = []
    while pos < len(text):
        for name, rule in rules:
            m = rule.match(text, pos)
            if m:
                out.append((name, m.group(), *m.span()))
                pos = m.end()
                break
        else:
            out.append(("other", text[pos]))
            pos += 1
    return out
print(scan("abc 123, Def?"))
table = {re.compile("a+"): 1, re.compile("a+"): 2, re.compile("a+", re.I): 3}
print(len(table), sorted(table.values()), re.compile("ЖA", re.A | re.I).search("_aЖa"))
if (m := re.search(r"(\d+)", "ab 42")) and int(m[1]) == 42:
    print("found", m[1])
print(ask(lambda: re.finditer("a", 5)), ask(lambda: re.finditer(b"a", "x")))
