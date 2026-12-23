import typing, collections, pickle, copy
from typing import *
from collections import namedtuple
def t(f, *a, **k):
    try: return f(*a, **k)
    except Exception as e: return type(e).__name__ + ": " + str(e)
P = namedtuple("P", "a b")
print(P.__module__, pickle.loads(pickle.dumps(P(1, 2))), pickle.loads(pickle.dumps(P)) is P)
T = TypeVar("T")
K = TypeVar("K")
Ts = TypeVarTuple("Ts")
Q = ParamSpec("Q")
print(T.__module__, List[int], Dict[str, None], Tuple[()], Tuple[int, ...], Callable[[], int], Callable[..., T], Callable[Q, int], Optional[int], Union[int, str])
def make():
    global Box, Pair, Many, Fn
    class Box(Generic[T]):
        def __init__(self, v): self.v = v
        def get(self) -> T: return self.v
    class Pair(Generic[K, T]): pass
    class Many(Generic[Unpack[Ts]]): pass
    class Fn(Generic[T, Q]): pass
make()
print(Many[int, str], Many[()], Fn[int, [str, bytes]], Fn[int, ...], Fn[T, Q][int, [str]], List[T][int], Dict[K, List[T]][str, int].__args__)
print(Annotated[int, 4, "x"], Annotated[Annotated[int, 1], 2], Annotated[List[T], 1][int], get_args(Annotated[int, 3]), Annotated[int, 1] == Annotated[int, 1], Annotated[int, 1].__metadata__)
print(Literal[1, 1, "a", Literal[2, 3]], Literal[0] == Literal[False], hash(Literal[1, 2]) == hash(Literal[2, 1]))
def bad1():
    class A(ClassVar): pass
def bad2():
    class A(Optional[int]): pass
def bad3():
    class A(Generic): pass
def bad4():
    class A(Generic[T], Generic[K]): pass
def bad5():
    class A(List[T], Generic[K]): pass
def bad6():
    class A(type(List)): pass
def bad7():
    class A(T): pass
U = NewType("U", int)
def bad8():
    class A(U): pass
def bad9():
    class A(TypeVar): pass
for f in (bad1, bad3, bad4, bad5, bad6, bad7, bad8): print(t(f))
class Anything(Any): pass
print(Anything(), isinstance(Anything(), Anything)) if 0 else print(repr(Any), isinstance(Anything(), Anything))
class ML(List[int]): pass
class MD(Dict[str, T]): pass
print(ML.__mro__, ML.__orig_bases__, MD.__parameters__, MD[int], ML([1]))
class NT(NamedTuple):
    x: int
    y: "str" = "a"
    def m(self): return self.x
class GNT(NamedTuple, Generic[T]):
    x: T
class TD(TypedDict, total=False):
    a: Required[int]
    b: ReadOnly[str]
class TD2(TD): c: int
print(TD(a=1), TD.__required_keys__, TD.__optional_keys__, TD2.__annotations__, TD2.__readonly_keys__, sorted(TD2.__mutable_keys__), TD2.__bases__, TD2.__orig_bases__, is_typeddict(TD), t(isinstance, 1, TD))
@final
class Fi:
    @override
    def m(self): pass
    @no_type_check
    def n(self, x: "zz"): pass
print(Fi.__final__, Fi.m.__override__, get_type_hints(Fi.n))
@overload
def ov(x: int) -> int: ...
@overload
def ov(x: str) -> str: ...
stub = ov
def ov(x): return x
print(ov(3), len(get_overloads(ov)), t(stub, 1))
class C:
    a: "List[C]"
    b: "Optional[int]"
    c: ClassVar["int"]
    d: "Annotated[int, 'm']"
    def f(self, x: "C", y: List["C"], *z: "int") -> "Dict[str, C]": pass
print(get_type_hints(C), get_type_hints(C, include_extras=True)["d"], get_type_hints(C.f))
class Proto(Protocol):
    x: int
    def m(self): ...
@runtime_checkable
class RP(Protocol):
    def m(self): ...
class HasM:
    def m(self): pass
print(isinstance(HasM(), RP), issubclass(HasM, RP), isinstance(1, RP), t(isinstance, 1, Proto), t(Proto), sorted(get_protocol_members(Proto)), is_protocol(RP), is_protocol(HasM), t(issubclass, 1, RP))
def bad10():
    class A(Protocol, HasM): pass
