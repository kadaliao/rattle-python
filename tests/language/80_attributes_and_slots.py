def t(f, *a):
    try: return f(*a)
    except Exception as e: return type(e).__name__ + ": " + str(e)
class A:
    __slots__ = ("x", "y")
    def f(self): return super().__repr__()[:3]
a = A()
a.x = 1
print(t(setattr, a, "z", 1), t(lambda: a.y), t(lambda: a.__dict__), hasattr(A, "x"), A.__slots__)
class B(A): pass
b = B()
b.z = 1
print(b.__dict__, "x" in A.__dict__, type(A.__dict__["x"]))
class C: pass
C.__slots__ = ("q",)
c = C()
c.r = 1
print(c.r)
class D(A):
    __slots__ = ("w",)
d = D()
print(t(setattr, d, "z", 1), t(setattr, d, "x", 1), d.x, t(lambda: d.w))
print(A.x, A.x.__get__(a), t(A.y.__get__, a))
def mk(v): return v
E1 = type("E1", (), {"__slots__": mk(("a",)), "k": 1})
e = E1()
print(t(setattr, e, "z", 1), e.k, t(setattr, e, "k", 3))
import types, copy, pickle, weakref, inspect
print(types.MemberDescriptorType, type(A.x) is types.MemberDescriptorType, A.x.__name__, A.x.__qualname__, inspect.ismemberdescriptor(A.x))
class F:
    __slots__ = ("a", "__p")
    def __init__(self): self.a = 1; self.__p = [2]
    def p(self): return self.__p
f = F()
g = copy.copy(f)
h = copy.deepcopy(f)
q = pickle.loads(pickle.dumps(f))
print(q.a, q.p())
class G:
    __slots__ = ("a", "__dict__", "__weakref__")
g = G()
g.a = 1
g.b = 2
print(g.__dict__, vars(g), weakref.ref(g)() is g)
g.__dict__ = {"c": 3}
print(g.a, g.c, t(lambda: g.b))
g.d = 1
print(g.__dict__, g.a)
class H(Exception): __slots__ = ("m",)
h = H(1)
h.m = 2
h.n = 3
class I:
    __slots__ = "one"
i = I()
i.one = 1
class J:
    __slots__ = {"d": "doc of d"}
j = J()
j.d = 1
class K2(A):
    x = 5
k = K2()
k.x = 6
print(k.x, k.__dict__, K2.x)
class L:
    __slots__ = ("a",)
    def __getattr__(self, n): return "got " + n
l = L()
print(l.a, l.b)
l.a = 1
print(l.a)
class M2:
    __slots__ = ("v",)
    @property
    def w(self): return self.v * 2
    @w.setter
    def w(self, x): self.v = x
m = M2()
m.w = 4
class N(M2):
    __slots__ = ()
n = N()
n.v = 1
class Lst(list): __slots__ = ("z",)
x = Lst([1])
x.z = 2
print(x, x.z, t(setattr, x, "u", 1))
