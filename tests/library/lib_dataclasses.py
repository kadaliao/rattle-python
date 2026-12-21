from dataclasses import dataclass, field, asdict, astuple, replace, fields, is_dataclass, FrozenInstanceError, make_dataclass, KW_ONLY, InitVar
from typing import List, Optional
@dataclass
class P:
    x: int
    y: int = 0
    tags: list = field(default_factory=list)
p = P(1); q = P(1, 0); print(p, p == q, p != P(2)); p.tags.append(3); print(p, q)
print([f.name for f in fields(p)], asdict(p), astuple(p), replace(p, x=9), is_dataclass(p), is_dataclass(int))
@dataclass(order=True, frozen=True)
class V:
    a: int
    b: str = "z"
print(sorted([V(3), V(1, "b"), V(1, "a")]), hash(V(1)) == hash(V(1)), {V(1): 2}[V(1)], V(1) < V(2))
try:
    V(1).a = 3
except FrozenInstanceError as e:
    print(type(e).__name__, e)
@dataclass
class B:
    n: int
    def __post_init__(self): self.m = self.n * 2
@dataclass
class C(B):
    k: float = 1.5
    hidden: int = field(default=7, repr=False, compare=False)
    s: InitVar[int] = 3
    def __post_init__(self, s): super().__post_init__(); self.extra = s
c = C(4); print(c, c.m, c.hidden, c.extra, c == C(4, hidden=8))
@dataclass
class K:
    a: int
    _: KW_ONLY
    b: int = 2
print(K(1, b=5))
try:
    K(1, 5)
except TypeError as e: print(e)
D = make_dataclass("D", [("u", int), ("v", int, field(default=5))]); print(D(1), D(1, 2) == D(1, 2))
@dataclass
class Tree:
    left: Optional["Tree"] = None
    right: Optional["Tree"] = None
    val: int = 0
t = Tree(Tree(val=1), Tree(None, Tree(val=5)), 3); print(t); print(asdict(t))
@dataclass(slots=True)
class Sl:
    a: int = 1
print(Sl(), Sl(3).a)
@dataclass(eq=False)
class E: a: int = 1
print(E() == E(), P.__match_args__)
match P(1, 2):
    case P(x, y): print("matched", x, y)
