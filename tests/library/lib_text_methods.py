def t(f, *a, **k):
    try: return repr(f(*a, **k))
    except Exception as e: return type(e).__name__ + ": " + str(e)
b = b" aB\x1c\xe9 c\x85 "
a = bytearray(b"abc")
q = a
a *= 2
print(q, a is q)
a += b"z"
print(q)
a %= ()
print(a is q)
for f in (lambda: q.append(300), lambda: q.append("a"), lambda: q.remove(98), lambda: q.remove(1), lambda: q.insert(1, 65), lambda: q.extend([1, 2]), lambda: q.extend("ab"), lambda: q.extend(5), lambda: q.pop(), lambda: q.pop(100), lambda: bytearray().pop(), lambda: q.__init__(b"new"), lambda: q["a"], lambda: q.reverse(), lambda: q.copy(), lambda: q.clear()): print(t(f), q)
it = iter(bytearray(b"abcd"))
next(it)
print(it.__length_hint__(), list(it))
z = bytearray(b"ab")
for c in z:
    if len(z) < 6: z.append(c + 1)
print(z)
for s in ("\ufb01nnish \ufb01x", "\u0391\u0399\u03a3 \u03a3\u0391\u03a3", "\u01c6a \u01c4b", "stra\xdfe", "\u1f80x", "I\u0130\u0131", "\u0149a", "o'neil 3a", "\u10d0\u10d1"):
    print(ascii(s.title()), ascii(s.capitalize()), ascii(s.swapcase()), ascii(s.casefold()), ascii(s.lower()), s.istitle(), s.title().istitle())
import builtins
l = [1, 2, 3]
l.__init__()
print(l)
l.__init__([4])
print(l)
s = {1}
s.__init__([2])
print(s)
d = {1: 2}
d.__init__(a=1)
print(d)
print(t(set, [], 2), t(list, 1, 2), t(list, sequence=[]), t(max, 1, 2, default=None), t(max, [], default=3), t(max, key=3), t(iter, 1, 2), t(len), t(len, [], []), t(getattr, 1), t(isinstance, 1), t(str, b"a", errors="strict"), t(str, object=5), t(str, "a", "ascii"), t(str, 1, 2, 3, 4), t(int, base=3), t(int, x=1), t(bool, 1, 2), t(sum, ["a"], ""), t(sum, [b""], b""))
print({1} in {frozenset({1})}, type("FS", (set,), {})([1]) in {frozenset({1})})
import collections
o = collections.OrderedDict(a=1, b=2, c=3)
print(t(o.popitem, False), t(o.popitem, last=True), t(o.setdefault, "x", default=9), t(o.pop, "q", default=7), t(o.pop, key="b"), t(o.pop, "nope"), o, t(collections.OrderedDict.fromkeys, "ab", value=0))
