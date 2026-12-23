import dataclasses, enum, copy, pickle
from typing import NamedTuple
def show(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
class P:
    def __init__(self, a): self._Q__a = a; self.__a = a + 1
class Q:
    def m(self, x):
        match x:
            case P(_Q__a=1): return "one"
            case P(__a=__b): return __b
        return "none"
    def loc(self):
        global __g
        __g = 5
        def __in(): return __g
        import math as __m
        __l = [__i for __i in range(3)]
        try: raise KeyError(1)
        except KeyError as __e: r = repr(__e)
        with open("/dev/null") as __f: pass
        lam = lambda __z: __z + 1
        return __in(), __m.pi > 3, __l, r, __f.closed, lam(1), sorted(k for k in locals() if "__" in k and not k.endswith("__"))
    class __Inner:
        def f(self): self.__w = 1; return self.__dict__
    def inner(self): return self.__Inner().f(), type(self.__Inner()).__name__
show(lambda: Q().m(P(1))); show(lambda: Q().m(P(7))); show(lambda: Q().loc()[:6]); show(lambda: globals()["_Q__g"]); show(Q().inner)
@dataclasses.dataclass
class D:
    __x: int
    y: int = 2
    def x(self): return self.__x
show(lambda: D(1)); show(lambda: D(1).x()); show(lambda: D(_D__x=4)); show(lambda: [f.name for f in dataclasses.fields(D)])
class E(enum.Enum):
    __secret = 5
    A = 1
show(lambda: list(E))
class Sl:
    __slots__ = ("__p",)
    def __init__(self): self.__p = [1]
    def g(self): return self.__p
    def __eq__(self, o): return self.__p == o.__p
show(lambda: copy.copy(Sl()).g()); show(lambda: pickle.loads(pickle.dumps(Sl())).g()); show(lambda: Sl() == Sl())
class Prop:
    def __get(self): return 7
    v = property(__get)
    @property
    def __w(self): return 8
    def w(self): return self.__w
show(lambda: Prop().v); show(lambda: Prop().w())
class Base:
    def __init__(self): self.__v = "base"
    def base(self): return self.__v
class Kid(Base):
    def __init__(self): super().__init__(); self.__v = "kid"
    def kid(self): return self.__v
k = Kid(); print(k.base(), k.kid())
