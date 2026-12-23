from dataclasses import *
import dataclasses, inspect, pickle, copy, collections
from typing import *
def t(f, *a, **k):
    try: return f(*a, **k)
    except Exception as e: return type(e).__name__ + ": " + str(e)
def mk():
    @dataclass(slots=True)
    class P:
        x: int
        y: int = 2
        z: list = field(default_factory=list)
        w: int = field(default=7, init=False)
    @dataclass(frozen=True, slots=True, weakref_slot=True, order=True)
    class Q:
        a: int
        b: "str" = "q"
    @dataclass
    class R:
        a: List[int]
        b: collections.deque = None
        _: KW_ONLY
        c: Optional[int] = 3
        d: InitVar[int] = 4
        def __post_init__(self, d): self.e = d
    return P, Q, R
P, Q, R = mk()
p = P(1)
print(p, P.__slots__, t(setattr, p, "u", 1), p.w, p.y, P.__doc__, inspect.signature(P), t(lambda: p.__dict__))
q = Q(1)
print(q, Q.__slots__, t(setattr, q, "a", 1), t(setattr, q, "u", 1), Q.__doc__, q < Q(2), hash(q) == hash(Q(1)), copy.copy(q), replace(q, a=5))
r = R([1])
print(r, r.e, R.__doc__, inspect.signature(R), R.__init__.__annotations__, R.__match_args__)
M = make_dataclass("M", ["x", ("y", int), ("z", int, 5)], namespace={"f": lambda self: self.x})
class S1: 
    __slots__ = ("k",)
@dataclass(slots=True)
class S2(S1):
    k: int
    m: int
print(S2.__slots__, S2(1, 2))
@dataclass
class U:
    d: dict
print(astuple(U(collections.defaultdict(int, {1: [2]}))), asdict(U({1: U({})})))
def bad():
    @dataclass
    class V:
        a: list = []
print(t(bad))
def bad2():
    @dataclass(weakref_slot=True)
    class V:
        a: int
print(t(bad2))
def bad3():
    @dataclass(frozen=True)
    class V:
        a: int
        def __setattr__(self, n, v): pass
print(t(bad3))
def bad4():
    @dataclass(slots=True)
    class V:
        __slots__ = ("a",)
        a: int
print(t(bad4))
@dataclass(frozen=True, slots=True)
class W:
    a: int
    b: list
w = pickle.loads(pickle.dumps(W(1, [2])))
print(w, w == W(1, [2]), W.__slots__)
@dataclass(slots=True)
class A1:
    a: int
    def f(self): return super().__repr__()[:3]
@dataclass(slots=True)
class A2(A1):
    b: int
    def f(self): return super().f() + "!"
print(A2(1, 2), A2(1, 2).f(), t(setattr, A2(1, 2), "zz", 1))
