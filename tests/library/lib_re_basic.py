import re
m = re.match(r"(\w+) (?P<b>\w+)", "hello world")
print(m)
print(m.group(), m.group(1), m.group("b"), m.groups(), m.groupdict(), m.span(), m.span(2), m.lastindex, m.lastgroup)
print(m[0], m["b"], m.start(), m.end("b"), m.pos, m.endpos, m.string, m.regs)
print(re.findall(r"\d+", "a1b22c333"), re.findall(r"(\w)(\d)", "a1b2"), re.findall("(a)|b", "ab"))
print(re.sub(r"(\w)(\d)", r"\2\1-\g<1>", "a1b2 c3"), re.subn("x*", "-", "abxd"))
print(re.split(r"(,)|;", "a,b;c"), re.split("x*", "axbc"), re.split(",", "a,b,c", maxsplit=1))
print([m.span() for m in re.finditer("a*", "baac")])
print(re.sub("b+", lambda m: str(len(m[0])), "abbbcb"))
print(re.compile("x", re.I), re.compile("x", re.I).flags, re.I | re.M, re.compile(b"x", re.M | re.S))
print(re.escape("a.b*c d\n"), re.escape(b"a.b"))
print(re.search("PYTHON|perl", "xx Python", re.I))
for bad in ["[a", "*a", "(a", "a)", "a**", "(?P<1>a)", "\\", "(?z)", "a{3,2}", "(?<=a*)b", "[z-a]", "\\1", "(?P=x)", "\\q"]:
    try:
        re.compile(bad)
        print("no error", bad)
    except re.error as e:
        print(repr(e), e, e.msg, e.pattern, e.pos, e.lineno, e.colno)
