from typing import *
import typing
from abc import ABC, abstractmethod
T = TypeVar("T")
class Stack(Generic[T]):
    def __init__(self) -> None: self.items: List[T] = []
    def push(self, x: T) -> None: self.items.append(x)
    def pop(self) -> T: return self.items.pop()
s = Stack[int](); s.push(3); s.push(4); print(s.pop(), s.items)
class Pt(NamedTuple):
    x: int
    y: int = 5
    def total(self) -> int: return self.x + self.y
p = Pt(1); print(p, p.total(), p._fields, p == (1, 5), Pt._field_defaults)
@runtime_checkable
class Sized2(Protocol):
    def size(self) -> int: ...
class Has:
    def size(self): return 1
print(isinstance(Has(), Sized2), isinstance(3, Sized2), issubclass(Has, Sized2))
class TD(TypedDict):
    a: int
    b: str
d: TD = {"a": 1, "b": "x"}; print(d, TD(a=1, b="q"))
print(List[int], Dict[str, List[int]], Callable[[int], str], Any, Tuple[int, ...], Literal["a", 1])
print(cast(int, "x"), get_origin(List[int]), get_args(Dict[str, int]), Union[int, None] == Optional[int], T)
UserId = NewType("UserId", int); print(UserId(5))
class Shape(ABC):
    @abstractmethod
    def area(self): ...
    @property
    @abstractmethod
    def name(self): ...
    def show(self): return f"{self.name}: {self.area()}"
class Sq(Shape):
    def __init__(self, a): self.a = a
    def area(self): return self.a ** 2
    @property
    def name(self): return "sq"
print(Sq(3).show())
try:
    Shape()
except TypeError as e: print(e)
class Half(Shape):
    def area(self): return 0
try:
    Half()
except TypeError as e: print(e)
class V(ABC): pass
V.register(int); print(isinstance(3, V), issubclass(bool, V), isinstance("", V))
@overload
def f(x: int) -> int: ...
@overload
def f(x: str) -> str: ...
def f(x): return x
print(f(1), f("a"), TYPE_CHECKING)
@final
class Z: pass
print(Z.__name__)
def g(a: int, b: "str" = "") -> List[int]: ...
print(get_type_hints(g))
