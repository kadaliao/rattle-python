import re
BAD = [
    "[", "[a", "[]", "[^", "[^]", "[a-", "[a-]", "[a-\\d]", "[\\w-a]", "[b-a]", "[\\x41-\\x40]", "[\\q]", "[\\8]", "[\\777]", "[\\x4]", "[\\u12]",
    "[\\U1234567]", "[\\U00110000]", "*", "+a", "?", "a|*", "(*a)", "{1}", "a{1}{2}", "a+*", "a???", "a{2,1}", "a{4294967295}", "a{99999999999999999999}",
    "^*", "$+", "\\b*", "(?:^)*", "(?:a*)*", "(", "(a", "(a|b", "((a)", ")", "a)b", "(?", "(?P", "(?P<", "(?P<>a)", "(?P<a", "(?P<a>", "(?P<1a>x)",
    "(?P<a b>x)", "(?P<a>x)(?P<a>y)", "(?P=a)", "(?P=", "(?P=a", "(?P=)", "(?P>a)", "(?Pa)", "(?P<a>(?P=a))", "(?P<é>x)", "(?P=é)", "(?#", "(?#a", "(?=", "(?=a", "(?!a", "(?<", "(?<a)", "(?<=",
    "(?<=a", "(?<=a+)b", "(?<!a|bc)", "(?<=(a)\\1)", "(?<=(a))\\1", "(a)(?<=\\1)", "(?<=a{2})", "(?<=(?(1)a|bb))", "(?(", "(?(1", "(?()a)", "(?(1)a", "(?(1)a|b|c)", "(?(0)a)", "(?(2)a)", "(?(a)b)", "(?(-1)b)", "(?(a b)c)", "(a)(?(1)", "(?(99999999999)a)", "(a)(?(1)b|c",
    "(?z)", "(?i", "(?i-", "(?i-)", "(?-i)", "(?-i:a", "(?i-i:a)", "(?-u:a)", "(?au:a)", "(?a-a:x)", "(?L:a)", "(?L)", "(?iz)", "(?i-z:a)", "(?i-s", "(?i:", "(?i1)", "(?-", "(?-:a)", "a(?i)b", "(a(?i))", "|(?i)", "(?i)(?m)a", " (?x)a", "(?x) (?i) a", "(?u)a", "(?a)a",
    "\\", "a\\", "\\1", "(a)\\2", "(a\\1)", "\\8", "\\400", "\\777", "\\x", "\\x1", "\\xg", "\\u", "\\u123", "\\U123", "\\U00110000", "\\N", "\\q", "\\Q", "\\_", "\\é", "\\g<1>", "\\c", "(?P<x>a)\\k",
    "a\nb\n(c", "a\n\nb**\n", "a{,}", "a{", "a{1", "a{1,", "a{x}", "a{}", "x{,3}", "a{1,2", "[[a]", "[a--b]", "(?>a", "(?>)*", "a**+", "a{1}?+", "()*", "(?:)*", "(?:)", "(?P<n>a)(?(n)b|c)d", "(?i:a)(?-i:b)", "\\Z\\z\\A",
]
for p in BAD:
    for flags in (0, re.X):
        try:
            r = re.compile(p, flags)
            print(repr(p), "ok", r.flags, r.groups, r.groupindex)
        except re.error as e:
            print(repr(p), type(e).__name__, str(e), "|", e.msg, e.pos, e.lineno, e.colno, e.pattern == p)
        except (OverflowError, ValueError) as e:
            print(repr(p), type(e).__name__, e)
for p in [b"[\\u1234]", b"\\u1234", b"\\N{a}", b"(?u)a", b"(?P<\xe9>a)", b"\\\xe9", b"(?P=\xe9)", b"(?L)a", b"(?aL:a)", b"[\\\xe9-a]", b"(?\xe9)", b"\xff", b"(", b"(?a)x", b"a\n(", b"(?a:x)"]:
    try:
        r = re.compile(p)
        print(p, "ok", r.flags, r)
    except re.error as e:
        print(p, type(e).__name__, str(e), "|", e.msg, e.pos, e.lineno, e.colno)
for p, f in [("a", re.L), ("a", re.A | re.U), (b"a", re.U), (b"a", re.A | re.L), ("(?a)a", re.U), ("(?u)a", re.A)]:
    try:
        print(re.compile(p, f))
    except ValueError as e:
        print(type(e).__name__, e)
r = re.compile("(a)(?P<name>b)?(c)?")
for t in ["\\1", "\\4", "\\g<1>", "\\g<name>", "\\g<4>", "\\g<other>", "\\g", "\\g<", "\\g<>", "\\g<1", "\\g<a b>", "\\g<-1>", "\\g<+1>", "\\g<01>", "\\q", "\\n\\t\\\\", "\\.", "\\0", "\\01", "\\012", "\\101", "\\400", "\\8", "\\99", "\\", "x\\", "\\g<0>\\g<2>", "\\11", "\\é", "\\x41", "\\N", "\\g<99999999999999>", "\\&"]:
    try:
        print(repr(t), repr(r.sub(t, "xacaby")))
    except (re.error, IndexError) as e:
        print(repr(t), type(e).__name__, e, getattr(e, "pos", None))
    try:
        print(repr(t), repr(r.search("xacaby").expand(t)))
    except (re.error, IndexError) as e:
        print(repr(t), type(e).__name__, e)
def attempt(f, *args):
    try:
        print(f(*args))
    except Exception as e:
        print(type(e).__name__, e)
attempt(re.match, "a", b"a")
attempt(re.match, b"a", "a")
attempt(re.match, "a", 1)
attempt(re.match, "a", None)
attempt(re.match, 1, "a")
attempt(re.match, None, "a")
attempt(re.compile, re.compile("a"), re.I)
attempt(re.compile, re.compile("a"))
attempt(re.match("(a)", "a").group, 2)
attempt(re.match("(a)", "a").group, "x")
attempt(re.match("(a)", "a").group, -1)
attempt(re.match("(a)", "a").start, 5)
attempt(re.match("(a)", "a").span, "x")
attempt(re.sub, "a", lambda m: 1, "a")
attempt(re.sub, "a", lambda m: None, "bab")
attempt(re.sub, b"a", b"\\0", b"bab")
attempt(re.sub, "a", "b", b"bab")
