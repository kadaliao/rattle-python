t = tuple([3, 1, 2]); print(t, len(t), t[0], t[-1], t[1:], t[::-1], 2 in t, 9 in t, t.index(2), t.count(1), hash(t) == hash((3, 1, 2)))
u = tuple(x * 2 for x in range(4)); print(u, u + t, t * 2, u == (0, 2, 4, 6), u < t, sorted(u + t), sum(u), min(t), max(t))
a, b, c = t; print(a, b, c)
a, *r = u; print(a, r)
try: a, b = t
except ValueError as e: print(e)
try: t[7]
except IndexError as e: print(e)
try: t.index(77)
except ValueError as e: print(e)
print(tuple("abc"), tuple(["x"]), tuple([]), tuple(()), bool(tuple([])), str(tuple([1.5])))
s = {tuple([1, 2]), tuple([1, 2]), tuple([2, 1])}; print(len(s), (1, 2) in s)
d = {}
for i in range(5): d[tuple(sorted([i % 2, 1]))] = i
print(d)
print(isinstance(t, tuple), type(t), type(t) is tuple, isinstance(t, list))
def f(*a): return a
print(f(*t), f(1, *u), "%s %s %s" % t, "%s" % (t,))
def g(x): return x
print(g(t) == t, [g(v) for v in t], list(t), set(t) == {1, 2, 3}, list(enumerate(t)), list(zip(t, u)))
for i, x in enumerate(reversed(t)): print(i, x, end=" ")
print()
w = [t, u]; w.sort(); print(w, max(w))
n = tuple([[1], [2]]); n[0].append(5); print(n)
nn = tuple({"a": i} for i in range(2)); nn[0]["b"] = 1; print(nn)
fz = frozenset([3, 1, 3]); print(fz, len(fz), 3 in fz, sorted(fz), hash(fz) == hash(frozenset({1, 3})), min(fz))
g2 = frozenset(range(5)); print(g2 - fz, g2 & fz, g2 | fz, g2 ^ fz, fz <= g2, fz < fz, g2 >= fz, fz == frozenset([1, 3]), fz == {1, 3}, fz != g2)
st = {1, 9}; print(sorted(g2 | st), sorted(st | g2), type(st | g2).__name__, type(g2 | st).__name__, g2.issuperset(fz), fz.issubset(g2), fz.isdisjoint(st), fz.union(st) == {1, 3, 9})
print({fz: 1}[frozenset([1, 3])], frozenset(), frozenset("aab") == frozenset("ab"), {frozenset([1]), frozenset([1])})
print(repr(frozenset(["a"])), [x for x in frozenset([5])], bool(frozenset()), fz.copy() is fz)
def pick(b):
    if b: return tuple([1, 2])
    return (1, 2)
print(pick(True), pick(False), pick(True) == pick(False))
def opt(b):
    x = None
    if b: x = tuple([1])
    return x
print(opt(True), opt(False))
class P:
    def __init__(self, xs): self.xs = tuple(xs)
    def __eq__(self, o): return self.xs == o.xs
    def __hash__(self): return hash(self.xs)
print(P([1]) == P([1]), len({P([1]), P([1])}), P([1, 2]).xs[1])
def rng(n=None):
    try: return list(range(n))
    except TypeError as e: return str(e)
print(rng(3), rng(), [i for i in reversed(range(3))])
x = tuple([1, 2]); x += (3,); print(x); y = tuple([1, 2]); y += tuple([4]); print(y)
import itertools
print(list(itertools.permutations(tuple([1, 2, 3]), 2))[:3], dict([tuple(["a", "b"])]))
print("a.b".startswith(tuple(["x", "a"])), isinstance(1, tuple([int, str])), tuple(map(str, t)), tuple(sorted({3: 1, 2: 5}.items())))
mixed = tuple([1, "a", None, 2.5]); print(mixed, mixed[1])
print(sorted([tuple([2, 1]), tuple([1, 9])]), tuple([1, 2]) < tuple([1, 3]), tuple([True]), tuple([1, 2.5]))
