import collections
P = collections.namedtuple("P", "x y")
class A:
    def __init__(self, v): self.v = v
class B(A): pass
a, b = B(1), B(1)
print(a == b, a == a, {a: 1}.get(b), bool(a))
A.__eq__ = lambda s, o: s.v == o.v
A.__hash__ = lambda s: hash(s.v)
print(a == b, {a: 1}.get(b), a != b)
A.__len__ = lambda s: 0
print(bool(a), len(a))
A.__getitem__ = lambda s, i: i * 2
print(a[4])
A.__iter__ = lambda s: iter([1, 2]); print(list(a))
A.__contains__ = lambda s, x: x == 7; print(7 in a, 1 in a)
A.__call__ = lambda s, x: x + 1; print(a(4), callable(a))
del A.__eq__; print(a == b, a == a)
p, q = P(1, 2), P(1, 2); print(p == q, p == (1, 2), (1, 2) == p, p != q, p == P(1, 3), hash(p) == hash((1, 2)), {p: 5}[(1, 2)], p < P(1, 3))
class D(dict):
    def __missing__(self, k): return k * 2
class E(dict): pass
class F(D): pass
print(D()["ab"], F()["c"], E(a=1) == {"a": 1}, E(a=1) == E(a=1), E(a=1) == E(a=2), E(a=1) != D(a=1))
c = collections.Counter("abcab"); c["z"] += 2; print(c, c["nope"], c == collections.Counter("aabbczz"))
class L(list):
    def __eq__(self, o): return "L"
print(L([1]) == L([1]), [1] == L([1]), L([1]) == [1])
print((1, "a") == (1, "a"), (1, b"x") == (1, b"x"), b"a" == "a", "a" == 1, 1 == "a", None == "a", (1, 2) == [1, 2], b"ab" == bytearray(b"ab"))
