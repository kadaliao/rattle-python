import gc
import weakref
from dataclasses import dataclass

class Node:
    def __init__(self, name):
        self.name = name
        self.parent = None
        self.children = []

    def add(self, child):
        child.parent = weakref.ref(self)
        self.children.append(child)
        return child

    def shout(self):
        return self.name.upper()

    def __repr__(self):
        return f"Node({self.name!r})"

@dataclass(eq=False)
class Point:
    x: int
    y: int

def told(r):
    print("told", r() is None, type(r).__name__)

root = Node("root")
leaf = root.add(Node("leaf"))
print(leaf.parent().name, leaf.parent() is root)
del root
print(leaf.parent())

p = Point(1, 2)
r = weakref.ref(p, told)
print(r().x, r() is p, r.__callback__ is told)
print(weakref.getweakrefcount(p), weakref.getweakrefs(p) == [r])
plain = weakref.ref(p)
print(weakref.ref(p) is plain, plain == r, hash(plain) == hash(p), weakref.getweakrefcount(p))
q = p
del p
print(r() is q)
q = None
print(r(), plain(), plain == r, plain == plain, hash(plain) == hash(r) if False else "no hash")
try:
    hash(r)
except TypeError as e:
    print(e)

# Several callbacks: the last one comes first.
n = Node("n")
keep = [weakref.ref(n, lambda r, i=i: print("callback", i)) for i in range(3)]
dropped = weakref.ref(n, lambda r: print("never"))
del dropped
del n

# A callback that fails
def bad(r):
    raise ValueError("ignored")

for wrong in (3, "s", [1], {}, (1,), None, 2.5):
    try:
        weakref.ref(wrong)
    except TypeError as e:
        print(e)

print(weakref.ref(leaf.shout)())
m = weakref.WeakMethod(leaf.shout)
print(m()(), m == weakref.WeakMethod(leaf.shout))
other = Node("other")
gone = weakref.WeakMethod(other.shout, lambda r: print("the method is gone"))
del other
print(gone())

values = weakref.WeakValueDictionary()
a, b = Node("a"), Node("b")
values["a"] = a
values["b"] = b
values["c"] = Node("c")
print(sorted(values), len(values), "c" in values, values["a"], values.get("c", "none"))
del a
print(list(values.items()))
try:
    values["a"]
except KeyError as e:
    print("KeyError", e)

keys = weakref.WeakKeyDictionary()
c, d = Point(3, 4), Point(5, 6)
keys[c] = "c"
keys[d] = "d"
print(len(keys), keys[c], d in keys, sorted(keys.values()))
del c
print(len(keys), list(keys.values()))

live = weakref.WeakSet([b, d])
print(len(live), b in live, d in live)
del b
print(len(live), d in live)
live.add(leaf)
print(sorted(type(x).__name__ for x in live))
live.discard(d)
print(len(live))

x = weakref.proxy(d)
print(x.x, x.y)
x.x = 50
print(d.x, isinstance(x, weakref.ProxyType))
del d
try:
    x.x
except ReferenceError as e:
    print(e)

e = Node("e")
f = weakref.finalize(e, print, "finalized", 1, sep="-")
print(f.alive, f.peek()[2:])
del e
print(f.alive, f.peek(), f())
g = Node("g")
f = weakref.finalize(g, print, "by hand")
f()
print(f.alive)
f = weakref.finalize(g, print, "never")
print(f.detach()[0] is g)
at_exit = Node("at exit")
weakref.finalize(at_exit, print, "finalized at exit")

class Closing:
    def __init__(self):
        self.done = False

    def __del__(self):
        print("del")

z = Closing()
w = weakref.ref(z, lambda r: print("after del"))
del z
print(w())

def outer():
    def inner():
        return 1
    return weakref.ref(inner), inner

r, inner = outer()
print(r() is inner)
del inner
print(r())

class Sub(weakref.ref):
    def __new__(cls, ob, callback=None, tag=None):
        self = super().__new__(cls, ob, callback)
        self.tag = tag
        return self

    def __init__(self, ob, callback=None, tag=None):
        super().__init__(ob, callback)

s = Sub(leaf, None, "tag")
print(s.tag, s() is leaf, isinstance(s, weakref.ref), Sub(leaf) is Sub(leaf))
cycle = Node("cycle")
cycle.me = weakref.ref(cycle)
w = weakref.ref(cycle)
del cycle
print(w())
print("end")
