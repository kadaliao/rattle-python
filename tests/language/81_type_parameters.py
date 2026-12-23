import typing
from typing import Generic, TypeVar, get_type_hints
def first[T](xs: list[T]) -> T: return xs[0]
class Stack[T]:
    """doc"""
    def __init__(self) -> None: self.items: list[T] = []
    def push(self, x: T) -> None: self.items.append(x)
    def pop(self) -> T: return self.items.pop()
    def kind(self): return T
class Pair[K: int, V: (str, bytes) = str](Stack[K]):
    def both[Z](self, z: Z): return (K, V, Z)
type Num = int | float
type Tree[T] = dict[str, Tree[T]] | T
s = Stack[int]()
s.push(3)
print(s.pop(), first([4, 5]), Stack.__doc__)
print(first.__type_params__, Stack.__type_params__, Pair.__type_params__, first.__annotations__)
print(Stack.__bases__, Stack.__orig_bases__, Pair.__orig_bases__, Pair.__parameters__, Pair.__mro__)
K, V = Pair.__type_params__
print(K.__bound__, V.__constraints__, V.__default__, K.__default__, K.__infer_variance__, V.has_default(), K.has_default())
print(Pair().both(1), s.kind() is Stack.__type_params__[0], Pair().both.__type_params__)
def shadow[A](A): return A
print(shadow(5), shadow.__type_params__)
def deco[**P, R](f: typing.Callable[P, R]) -> typing.Callable[P, R]:
    def inner(*a: P.args, **k: P.kwargs) -> R: return f(*a, **k)
    return inner
print(deco(max)(1, 2), deco.__type_params__)
def many[*Ts](*a: *Ts): return Ts
print(many(1, 2).__name__, many.__type_params__)
class V2[*Ts, T]: pass
print(V2.__type_params__, V2.__orig_bases__)
ns = {}
exec("def g[T: int](x: T) -> T: return T\nclass C[U]: pass\ntype A[X] = list[X]", ns)
print(ns['g'].__type_params__, ns['g'](1).__bound__, ns['C'].__type_params__, ns['A'].__value__, ns['g'].__annotations__)
for bad in ("def f[T, T](): pass", "class A[]: pass", "def f[*Ts: int](): pass", "def f[T=int, U](): pass"):
    try: exec(bad)
    except SyntaxError as e: print(e.msg)
from dataclasses import dataclass
@dataclass
class Box[T]:
    item: T
print(Box(1), Box[int](2), Box.__type_params__)
