# things that people do to objects and classes from outside
import types
class Node:
    kind = "node"
    def __init__(self, name): self.name = name; self.kids = []
    def add(self, k): self.kids.append(k); k.parent = self; return k
    def path(self):
        p = getattr(self, "parent", None)
        return (p.path() + "/" if p else "") + self.name
root = Node("root"); leaf = root.add(Node("a")).add(Node("b"))
print(leaf.path(), hasattr(root, "parent"), leaf.parent.name)
class Leaf(Node):
    def __init__(self, name, v): super().__init__(name); self.v = v
x = root.add(Leaf("x", 3)); x.note = "hi"; print(x.path(), x.note, sorted(vars(x)))
Node.kind = "changed"; print(leaf.kind, x.kind); x.kind = "own"; print(x.kind, Node.kind, leaf.kind)
class Plain: pass
p = Plain(); p.a = 1; p.b = "two"; p.a += 5; print(p.a, p.b, vars(p))
q = Plain(); print(hasattr(q, "a"), getattr(q, "a", "none"))
for i, name in enumerate(["u", "v"]): setattr(q, name, i)
print(q.u, q.v, q.__dict__)
q.__dict__["w"] = 9; print(q.w); q.__dict__.update(z=1); print(q.z)
class Conf:
    def __init__(self, **kw): self.__dict__.update(kw)
    def __eq__(self, o): return self.__dict__ == o.__dict__
c = Conf(host="h", port=1); print(c.host, c.port, c == Conf(host="h", port=1))
class Bound:
    def __init__(self): self.n = 0
    def hit(self): self.n += 1; return self.n
b = Bound(); h = b.hit; h(); h(); print(b.n)
def extra(self): return self.n * 10
b.extra = types.MethodType(extra, b); print(b.extra())
Bound.twice = lambda self: self.n * 2; print(b.twice(), Bound().twice())
class State:
    def __init__(self): self.step = self.first
    def first(self): self.step = self.second; return "first"
    def second(self): return "second"
s = State(); print(s.step(), s.step())
class Cache:
    def value(self):
        if not hasattr(self, "_v"): self._v = 42
        return self._v
k = Cache(); print(k.value(), k.value(), k._v); del k._v; print(hasattr(k, "_v"), k.value())
class Shared:
    items = []
    count = 0
    def add(self, x): self.items.append(x); self.count += 1
m, n = Shared(), Shared(); m.add(1); n.add(2); print(Shared.items, m.count, Shared.count, m.items is n.items)
class Slots:
    __slots__ = ("a", "b")
    def __init__(self): self.a = 1
t = Slots(); print(hasattr(t, "b"), t.a); t.b = 2; print(t.b)
class Meta(type):
    def __call__(cls, *a):
        if not hasattr(cls, "one"): cls.one = super().__call__(*a)
        return cls.one
class Single(metaclass=Meta):
    def __init__(self, v): self.v = v
print(Single(1) is Single(2), Single(3).v)
class New:
    seen = {}
    def __new__(cls, v):
        if v not in cls.seen: cls.seen[v] = super().__new__(cls)
        return cls.seen[v]
    def __init__(self, v): self.v = v
print(New(1) is New(1), New(1) is New(2))
class Num:
    def __init__(self, v): self.v = v
    def __getattr__(self, name):
        if name.startswith("plus"): return self.v + int(name[4:])
        raise AttributeError(name)
print(Num(3).plus4, getattr(Num(1), "zzz", None))
def swap(o): o.__class__ = Other; return o.hello()
class One:
    def hello(self): return "one"
class Other:
    def hello(self): return "other"
print(One().hello(), swap(One()))
