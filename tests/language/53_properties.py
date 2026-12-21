class A:
    def __init__(self): self._n = 1
    def get_n(self): return self._n
    def set_n(self, v): self._n = v * 2
    n = property(get_n, set_n)
    m = property(get_n)
class B(A):
    def get_n(self): return 100
    def twice(self): return self.n * 2
a = A(); a.n = 5; print(a.n, a.m, a.get_n())
b = B(); b.n = 7; print(b.n, b.get_n(), b.twice(), b.m)
for x in [a, b]: x.n += 1; print(x.n)
try: a.m = 3
except AttributeError as e: print("no", type(e).__name__)
import copy, pickle
class P:
    def __init__(self, x): self.x = x; self.how = "init"
    def __reduce__(self): return P, (self.x + 1,)
class Q:
    def __init__(self, x): self.x = x
    def __copy__(self): return Q(self.x * 10)
    def __deepcopy__(self, memo): return Q(self.x * 100)
class R:
    def __init__(self, x): self.x = x; self.y = [x]
    def __getstate__(self): return {"x": self.x, "y": "gone"}
p = P(3); print(copy.copy(p).x, copy.deepcopy(p).x, pickle.loads(pickle.dumps(p)).x)
q = Q(3); print(copy.copy(q).x, copy.deepcopy(q).x, copy.deepcopy([q])[0].x)
r = R(3); print(copy.copy(r).y, r.y)
from types import GenericAlias
class Box:
    def __init__(self, v): self.v = v
    __class_getitem__ = classmethod(GenericAlias)
print(Box(3).v, Box[int](4).v)
import sys
class H:
    def __init__(self, s=None):
        self.stream = s or "base"
    def set(self, s):
        old = self.stream
        self.stream = s
        return old
class E(H):
    def __init__(self): self.k = 1
    @property
    def stream(self): return "err%d" % self.k
class F(H):
    def __init__(self): H.__init__(self, "f"); self.log = []
    @property
    def stream(self): return self._s
    @stream.setter
    def stream(self, v): self._s = v + "!"
for x in [H(), H("q"), E(), F()]:
    try: print(x.stream, x.set("new"), x.stream)
    except AttributeError as e: print("AttributeError")
