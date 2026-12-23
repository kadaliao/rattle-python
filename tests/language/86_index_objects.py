import operator, warnings, sys
def t(f, *a, **k):
    try: return repr(f(*a, **k))
    except Exception as e: return type(e).__name__ + ": " + str(e)
class A:
    @property
    def foo(self): return 1
    @foo.setter
    def oof(self, v): pass
    bar = property(lambda self: 2)
    baz = property(None, lambda s, v: None)
    none = property()
a = A()
print(A.foo.__name__, A.oof.__name__, A.bar.__name__, A.baz.__name__, a.bar, t(getattr, a, "baz"), t(getattr, a, "none"), t(setattr, a, "foo", 1), t(delattr, a, "foo"))
p = property(doc="d")
print(p.__doc__, p.getter(lambda s: 1).__doc__, t(p.__set_name__), t(p.__set_name__, 1, 2), p.__name__, t(getattr, property(None, len), "__name__"))
class PS(property): "sub"
def g(self): "getter doc"
q = PS(g)
A.quux = property(g)
print(A.quux.__name__)
A.quux.__name__ = "mine"
print(A.quux.__name__, t(getattr, a, "none"))
class E(enumerate): pass
class N:
    def __iter__(self): return self
class I:
    def __init__(self, i): self.i = i
    def __index__(self): return self.i
l = [1]
l *= I(3)
print(l)
class T(int):
    def __index__(self): return int(self)
class B(int):
    def __index__(self): return True
    def __int__(self): return True
class J:
    def __index__(self): return True
class R:
    def __del__(self): X.nothing = 1; getattr(X, "other", None)
class X: pass
for i in range(100):
    X.v = R(); X.v; del X.v; getattr(X, "v", None)
print("cache ok")
for v in ("\u1fff", "\U0001d121", "'\0\"\n\r\t abcd\x85\xe9\U00012fff\ud800\U0001D121xxx."): print(ascii(v), repr(v) == repr(v))
exec("print(1)", None)
print(t(eval, "a", {"a": 3}, None))
def f(): pass
f.__name__ = "g"
print(f.__name__, t(setattr, f, "__name__", 7), t(setattr, f, "__qualname__", 7), t(setattr, f, "__dict__", None))
f.__dict__ = {"k": 1}
print(f.k, f.__dict__)
import random
