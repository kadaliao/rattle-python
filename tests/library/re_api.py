import re
p = re.compile(r"(?P<year>\d{4})-(?P<month>\d\d)(-(\d\d))?")
m = p.search("on 2024-05 and 2025-06-07")
print(m, m.groups(), m.groups("?"), m.groupdict(), m.groupdict(0), m.lastindex, m.lastgroup, m.regs)
print(m.group(1, 2), m.group("year", 0, 4), m["month"], m.start("year"), m.end(4), m.span(3), m.span("month"))
print(m.expand(r"\g<month>/\1\4"), m.re is p, m.string, m.pos, m.endpos)
print(p.pattern, p.flags, p.groups, sorted(p.groupindex.items()), p)
print(bool(m))
q = re.compile("a+")
s = "baaabaa"
print(q.search(s, 2), q.search(s, 2).pos, q.search(s, 0, 3), q.search(s, 0, 3).endpos, q.match(s), q.match(s, 1), q.fullmatch(s, 1, 4), q.fullmatch(s, 1, 5))
print(q.search(s, -5), q.search(s, 100), q.search(s, 3, 1), q.findall(s, 2), q.findall(s, 2, 6), [x.span() for x in q.finditer(s, 2, 6)])
e = re.compile("")
print(e.search("abc", 2, 1), e.match("abc", 5), e.match("abc", 5) and e.match("abc", 5).span(), e.findall("abc", 2, 1), e.findall("ab", 1), e.split("ab"), e.sub("-", "ab"))
print(re.compile("^a").search("ba", 1), re.compile("(?m)^a").search("b\na", 2), re.compile(r"\ba").search("ba", 1), re.compile(r"(?<=b)a").search("ba", 1), re.compile("b$").search("abc", 0, 2))
for fl in [0, re.I, re.M, re.I | re.M, re.X | re.S, re.A, re.NOFLAG, re.IGNORECASE | re.ASCII | re.DOTALL]:
    print(repr(fl), int(fl), re.compile("a", fl), re.compile("a", fl).flags, bool(fl))
print(re.I & re.M, re.I | 8, (re.I | re.M) & re.I == re.I, re.I == 2, re.I in (2, 3), re.I.name, re.I.value, isinstance(re.I, int))
print(re.compile(b"ab", re.I), re.compile("(?i)ab"), re.compile("(?im)ab").flags, re.compile("a'b"), re.compile('a\n"' + "x" * 300))
print(re.match("x*", "x" * 100), re.match("(?s).*", "'\n\\" + "é" * 60), re.match(b"a.", b"a\xff"))
print(re.split(r"\s*,\s*", " a , b,c ,d"), re.split(r"(\s)*,(\s)*", "a , b,c"), re.split("(?=b)", "abab"), re.split(r"\b", "hi there"), re.split(",", "a,b,c", 1), re.split(",", "a,b,c", -1), re.split(",", ""), re.split("", ""))
print(re.sub("a", "b", "aaaa", count=2), re.sub("a", "b", "aaaa", 0), re.sub("a", "b", "aaaa", -1), re.subn("(a)(b)?", r"[\1\2]", "aabab"), re.sub("", "-", "abc"), re.sub("$", "!", "a\nb\n"), re.sub("(?m)$", "!", "a\nb\n"))
print(re.sub(r"(?P<a>x)|y", lambda m: "<%s %s>" % (m.group("a"), m.lastgroup), "xyz"), re.sub("a", lambda m: r"\1", "a"), re.sub("a|b*", lambda m: "[%s]" % m[0], "abbc"))
print(re.sub(b"a", b"\\g<0>\\n", b"bab"), re.sub(b"(a)", lambda m: m[1].upper(), b"bab"), re.findall(b"[\x80-\xff]+", b"a\x80\xffb"), re.split(b"b", b"abc"), re.escape(b"a+\xff"))
print(re.escape("^[a-z]+$ #&~%\t\r\x0b\x0c\0é_!\"'/,:;<=>@`"), re.escape(""))
print(re.findall("a|(b)", "ab"), re.findall("(a)|(b)", "ab"), re.findall("(?:a)(b)?", "aab"), re.findall("", "ab"), re.findall("((a)|b)", "ab"))
print(re.fullmatch("a|ab", "ab"), re.fullmatch("a*?", "aaa"), re.fullmatch("(a|ab)(c|bcd)(d*)", "abcd").groups(), re.fullmatch("", ""), re.fullmatch("", "a"))
print(re.compile("a") == re.compile("a"), re.compile("a") == re.compile("a", re.I), re.compile("a") == re.compile("b"), re.compile("a") == 1, hash(re.compile("a")) == hash(re.compile("a")), re.compile("a") is re.compile("a"))
print(len({re.compile("a"), re.compile("a"), re.compile("b")}))
re.purge()
it = re.finditer(r"\w", "ab c")
print(next(it), next(it)[0], [m[0] for m in it], next(it, "end"))
print(isinstance(p, re.Pattern), isinstance(m, re.Match), isinstance("a", re.Pattern), type(p).__name__, type(m).__name__, type(p).__module__)
class S(str):
    pass
print(re.match(S("a+"), S("aab")), type(re.match("a+", S("aab")).group()).__name__, type(re.match("a+", S("aab")).string).__name__)
print(re.match(b"a", bytearray(b"abc")).group(), re.sub(b"a", b"b", bytearray(b"abc")), re.sub(b"x", b"b", bytearray(b"abc")), re.findall(b"b", bytearray(b"abc")))
def tokens(code):
    spec = [("NUMBER", r"\d+(\.\d*)?"), ("ASSIGN", r":="), ("END", r";"), ("ID", r"[A-Za-z]+"), ("OP", r"[+\-*/]"), ("NEWLINE", r"\n"), ("SKIP", r"[ \t]+"), ("MISMATCH", r".")]
    line = 1
    start = 0
    for mo in re.finditer("|".join("(?P<%s>%s)" % pair for pair in spec), code):
        kind = mo.lastgroup
        value = mo.group()
        if kind == "NUMBER":
            value = float(value) if "." in value else int(value)
        elif kind == "NEWLINE":
            start = mo.end()
            line += 1
            continue
        elif kind == "SKIP":
            continue
        yield kind, value, line, mo.start() - start
for t in tokens("IF quantity THEN\n    total := total + price * quantity;\n    tax := price * 0.05;\nENDIF;\n?"):
    print(t)
try:
    re.compile("(")
except re.PatternError as e:
    print(isinstance(e, re.error), isinstance(e, Exception), re.error is re.PatternError, e.args)
