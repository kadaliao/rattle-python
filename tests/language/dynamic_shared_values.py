# Tuples that are shared, given away, or keep their hash; calls that pass references to their arguments
import sys
from decimal import Decimal
from fractions import Fraction
from unittest import mock
class M(type):
    def __eq__(cls, o): return True
    def __hash__(cls): return 1
class A(metaclass=M): pass
class B: pass
b = B()
print(b == A, A == b, b != A, A != b, B == A, A == B, B != A)
print(b == mock.ANY, mock.ANY == b, b != mock.ANY)
print(hash((1, 2)) == hash((1.0, True + 1)), (1, 2) == (1.0, 2 + 0j), hash((Decimal(1), 2)) == hash((Fraction(1), 2)))
a1, a2 = (1, "x", None), (1.0, "x", None)
print(hash(a1) == hash(a2), a1 == a2, {a1: 5}[a2])
class H:
    def __init__(self, v): self.v = v
    def __hash__(self): return self.v
    def __eq__(self, o): return isinstance(o, H) and self.v == o.v
h = H(1); th = (h, 2); print(th == (H(1), 2), th == (H(7), 2), hash(th) == hash((H(1), 2)), {th: 3}[(H(1), 2)])
class E(Exception): pass
def swap(p):
    q, r = p
    return r, q
p = ([1], [2]); q, r = p; q.append(5); print(p, swap(p), p)
def mk(i): return (i, [i]) if i % 2 else [i, i]
for i in range(4):
    a, c = mk(i); print(a, c)
for bad in [(1,), (1, 2, 3), [1], "abc", 5, {1: 2}, {1: 2, 3: 4}, iter([1, 2]), iter([1, 2, 3])]:
    try:
        a, c = (lambda v=bad: v)(); print(a, c)
    except (TypeError, ValueError) as e: print(type(e).__name__, e)
    try:
        a, c, d = (lambda v=bad: v)(); print(a, c, d)
    except (TypeError, ValueError) as e: print(type(e).__name__, e)
a, b2, a = (lambda: (1, 2, 3))(); print(a, b2)
class T2(tuple): pass
a, c = T2((4, 5)); print(a, c, T2((4, 5)) == (4, 5), hash(T2((4, 5))) == hash((4, 5)))
class IT:
    def __iter__(self): yield 1; yield 2
a, c = IT(); print(a, c)
class D:
    def __init__(self, n): self.n = n
    def __del__(self): print("del", self.n)
def last(d):
    try: return d
    finally: print("fin", d.n)
def plain(d): return d, d.n
k = last(D(1)); print("got", k.n); k = None
k, n = plain(D(2)); print("got", n); k = None
def g(a, b=2, *c, d=4, **e): return a, b, c, d, e
z = g
print(z(1), z(1, 3), z(1, 3, 5, 6), z(1, d=9), z(*[1, 2, 3], q=1), z(b=1, a=0))
for args, kw in [((), {}), ((1,), {"a": 2}), ((1,), {"z": 2})]:
    try: print(z(*args, **kw))
    except TypeError as e: print(e)
class C:
    def m(self, x, *, y=1): return (x, y)
    __call__ = m
    def __eq__(self, o): return NotImplemented
    __hash__ = None
c = C()
for f in (c.m, c, lambda x, y=0: (x, y)):
    try: print(f(1), f(1, y=2), f(1, 2))
    except TypeError as e: print(e)
print(c == c, c == C(), c != c, c != 3)
class N: __slots__ = ("a",)
o = N(); print(hasattr(o, "a"), hasattr(o, "zz")); o.a = 1; print(hasattr(o, "a"))
class P2:
    @property
    def bad(self): raise ValueError("no")
    @property
    def gone(self): raise AttributeError("x")
for o in (P2(), 5, "s"):
    for name in ("bad", "gone", "real"):
        try: print(hasattr(o, name), end=" ")
        except ValueError as e: print("raised", e, end=" ")
    try: print(hasattr(o, "bad"), hasattr(o, "gone"), hasattr(o, "real"), hasattr(o, "upper"))
    except ValueError as e: print("raised", e)
class S:
    def __str__(self): return "S!"
    def __format__(self, spec): return "F" + spec
s = S(); print(f"{s}|{s!s}|{s:>3}|{1.5}|{None}|{(1, s.__str__())}|" + "%s %d %r %5.1f%%" % (s, 3, "q", 2.25) + "{} {:x} {!r}".format(s, 255, "é" * 40))
L = ["a", "bb", "é" * 30]; print("-".join(L), "".join(L), "é".join(L), ",".join([]), ",".join(["x"]) )
for bad in (["a", 1], [b"a"]):
    try: print(",".join(bad))
    except TypeError as e: print(e)
class Str(str): pass
L2 = [Str("p"), "q"]; print("+".join(L2), type("+".join(L2)).__name__, type("+".join([Str("p")])).__name__)
