import copy
from collections import deque, defaultdict, OrderedDict
class S:
    def __init__(self, a, b): self.a = a; self.b = b
    def __eq__(self, o): return self.a == o.a and self.b == o.b
s = S([1, 2], "x"); t = copy.copy(s); u = copy.deepcopy(s); print(t.a is s.a, u.a is s.a, u.a, t == s, u == s, u.b)
u.a.append(3); print(s.a, u.a)
class Tree:
    def __init__(self, v, kids=()): self.v = v; self.kids = list(kids); self.up = None
    def add(self, k): self.kids.append(k); k.up = self
r = Tree(1); r.add(Tree(2)); r.kids[0].add(Tree(3)); c = copy.deepcopy(r); print(c.kids[0].up is c, c.kids[0].kids[0].v, c.kids[0].up is r)
class L(list):
    def __init__(self, *a): super().__init__(*a); self.tag = "t"
l = L([1, [2]]); m = copy.deepcopy(l); print(m, type(m).__name__, m.tag, m[1] is l[1]); n = copy.copy(l); print(n[1] is l[1], n.tag)
class D(dict): pass
d = D(a=[1]); d.z = 5; e = copy.deepcopy(d); print(e, e.z, e["a"] is d["a"])
dd = defaultdict(list, {"a": [1]}); ee = copy.deepcopy(dd); ee["b"].append(1); print(ee, dd)
print(copy.deepcopy(OrderedDict(a=1)), copy.deepcopy(deque([1, [2]], maxlen=3)), copy.deepcopy({1, 2}), copy.deepcopy(frozenset([(1, 2)])))
class G:
    def __init__(self): self.x = 1
    def __getstate__(self): return {"x": 42}
    def __setstate__(self, st): self.__dict__.update(st); self.y = "set"
g = copy.copy(G()); print(g.x, g.y)
class Red:
    def __init__(self, n): self.n = n
    def __reduce__(self): return (Red, (self.n + 1,))
print(copy.copy(Red(1)).n, copy.deepcopy([Red(1)])[0].n)
class Sl:
    __slots__ = ("p", "q")
    def __init__(self): self.p = [1]
z = Sl(); y = copy.deepcopy(z); print(y.p, y.p is z.p, hasattr(y, "q"))
class M:
    def __init__(self, v): self.v = v
    def __deepcopy__(self, memo):
        new = M(copy.deepcopy(self.v, memo)); memo[id(self)] = new; return new
a = M([1]); q = copy.deepcopy([a, a]); print(q[0] is q[1], q[0].v, q[0].v is a.v)
t = (1, [2]); print(copy.deepcopy(t)[1] is t[1], copy.deepcopy((1, 2)) is not None)
er = ValueError("a", 3); er2 = copy.copy(er); print(repr(er2), er2.args)
x = [1, 2]; both = copy.deepcopy([x, x]); print(both[0] is both[1])
print(copy.deepcopy(len) is len, copy.copy(S) is S)
