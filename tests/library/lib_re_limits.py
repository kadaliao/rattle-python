import re

# Long texts, which must not use up the stack
n = 300000
s = "ab" * n
print(len(re.match(r"(?:a|b)*", s).group()), len(re.match(r"(?:ab|cd)*", s).group()))
print(len(re.match(r"(?:(a)|(b))*", s).group()), re.match(r"(?:(a)|(b))*$", s).span(2))
print(len(re.match(r"(?:a.)*?$", s).group()), re.match(r"(?:(a)(b))*c", s))
print(len(re.match(r"(?:(?=a)ab)+", s).group()), len(re.match(r"(?:(?>ab|a))+", s).group()))
print(len(re.match(r"(?:ab)*+", s).group()), re.match(r"(?:ab)*+a", s))
print(re.search(r"(a.*)(b.*)(a.*)(b.*)b$", s).span(3), len(re.findall("ab", s)), len(re.sub("a", "xy", s)))
print(re.search("c", s), re.search(r"[^ab]", s), re.search(r"b\Z", s).span())
print(len("".join(re.split("(b)", s))))
t = "é" * n + "x"
print(re.search("x", t).span(), re.match(r"\w*x", t).end(), len(re.sub("é", "e", t)), len(re.findall(".", t)))

# Many alternatives
words = ["w%d" % i for i in range(3000)]
big = re.compile("|".join(words))
print(big.match("w2999").group(), big.fullmatch("w2999").group(), big.search("xx w17 w").span())
big = re.compile("|".join("(?P<n%d>%s)" % (i, w) for i, w in enumerate(words)))
m = big.fullmatch("w2999")
print(m.lastgroup, m.lastindex, len(m.groups()), big.groups)
big = re.compile(r"\b(?:" + "|".join(sorted(words, reverse=True)) + r")\b", re.I)
print(big.findall("W12 w2998 w3000 aw1 W0"))
print(re.compile("[" + "".join(chr(c) for c in range(0x100, 0x3000, 2)) + "]+").findall("ĀāĂ中\u2ffe\u2fff"))

# Large counts
print(re.match(r"a{65535}", "a" * 65536).end(), re.match(r"(?:ab){1000,2000}", s).end(), re.match(r"(?:a|b){3,}?$", "abab").end())
print(re.match(r"(?:a{1,3}){1,3}", "a" * 20).end(), re.match(r"(?:(?:a{2}){2}){2}", "a" * 20).end())
for p in ["a{99999999999}", "a{2,1}", "a{,5}", "a{4294967295}", "a{4294967294}", "(?:a{2}){4294967294,}"]:
    try:
        print(p, re.compile(p).match("aaa"))
    except (re.error, OverflowError) as e:
        print(p, type(e).__name__, e)

# Deep nesting
def nested(k, a, b, text):
    try:
        m = re.compile(a * k + "x" + b * k).match(text)
        return m and m.span()
    except RecursionError:
        return "RecursionError"

for a, b in [("(", ")"), ("(?:", ")"), ("(?:", ")*"), ("(?=", ")"), ("(?>", ")"), ("(?:a|", ")"), ("(", ")?")]:
    print(a, nested(20, a, b, "x"), nested(100, a, b, "x"))
    print(nested(100000, a, b, "x") in ("RecursionError", (0, 1), (0, 0)))

# Patterns that would take forever if every way were tried twice
print(re.match(r"(?:a*)*b", "a" * 20), re.match(r"(?:a?){20}a{20}", "a" * 20).end())
print(re.match(r"(\w+\s?)+:", "one two three four"))
