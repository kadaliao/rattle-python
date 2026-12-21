# flags: --big-ints
import functools, itertools, collections, contextlib, enum, abc, typing, operator, re, json, datetime
class Meta(type):
    registry = {}
    def __new__(m, name, bases, ns, **kw):
        c = super().__new__(m, name, bases, ns); m.registry[name] = kw; return c
class Base(metaclass=Meta, tag=1): pass
class Kid(Base, tag=2): pass
print(Meta.registry)
class Desc:
    def __set_name__(self, o, n): self.n = "_" + n
    def __get__(self, o, t=None): return self if o is None else getattr(o, self.n, "unset")
    def __set__(self, o, v): setattr(o, self.n, v * 2)
class D:
    x = Desc()
d = D(); print(d.x); d.x = 4; print(d.x, vars(d))
@functools.total_ordering
class V:
    def __init__(s, *p): s.p = p
    def __eq__(s, o): return s.p == o.p
    def __lt__(s, o): return s.p < o.p
    def __hash__(s): return hash(s.p)
print(V(1, 2) >= V(1), max(V(3), V(2, 9)).p, len({V(1), V(1)}))
def deco(n):
    def w(f):
        @functools.wraps(f)
        def g(*a, **k): return [f(*a, **k)] * n
        return g
    return w
@deco(2)
def hi(name, *, end="!"): "doc"; return f"hi {name}{end}"
print(hi("x", end="?"), hi.__name__, hi.__doc__)
@contextlib.contextmanager
def ctx():
    print("in")
    try: yield 5
    except KeyError as e: print("swallowed", e)
    finally: print("out")
with ctx() as c: print(c); raise KeyError("k")
def gen():
    r = yield 1
    while r: r = yield r * 2
    return "done"
g = gen(); print(next(g), g.send(3), g.send(4))
try: g.send(0)
except StopIteration as e: print(e.value)
def deleg(): v = yield from gen(); print("got", v)
print(list(deleg()))
class Color(enum.Flag): R = 1; G = 2; B = 4
print(Color.R | Color.B, list(Color), Color(3))
print(2 ** 200 % 1000007, (-7) // 2, divmod(-7, 2), 0.1 + 0.2, 1e22, 5 / 2)
a, *b, (c, d2) = [1, 2, 3, (4, 5)]; print(a, b, c, d2)
print({**{"a": 1}, "b": 2} | {"c": 3}, [*range(3), *"ab"], {1, 2} ^ {2, 3})
print(re.sub(r"(\w+) (\w+)", r"\2 \1", "hello world"), json.dumps({"a": [1, None, True, 1.5]}, indent=1))
def matcher(x):
    match x:
        case int() | float() if x > 10: return "big"
        case [1, *rest]: return rest
        case {"k": v, **o}: return v, o
        case V(p=(q,)): return q
        case str(s): return s.upper()
        case _: return None
print([matcher(x) for x in (11, [1, 2, 3], {"k": 1, "z": 2}, V(8), "s", 3)])
try:
    try: 1 / 0
    except ZeroDivisionError as e: raise ValueError("v") from e
except ValueError as e: print(repr(e.__cause__), e.__context__ is e.__cause__)
print(datetime.date(2024, 2, 29) + datetime.timedelta(days=366), f"{3.14159:>10.2f}|{1234567:,}|{255:#x}|{'a':*^5}")
T = typing.TypeVar("T")
class Stack(typing.Generic[T]):
    def __init__(self) -> None: self.items: list[T] = []
    def push(self, x: T) -> None: self.items.append(x)
s = Stack[int](); s.push(1); print(s.items)
print(sorted("banana", key=lambda ch: (-"banana".count(ch), ch)), collections.Counter("banana").most_common(1))
def counter():
    n = 0
    def inc():
        nonlocal n; n += 1; return n
    return inc
i = counter(); i(); print(i(), (lambda *a, **k: (a, k))(1, z=2))
import asyncio
async def work(n): await asyncio.sleep(0.001 * n); return n
async def main():
    print(await asyncio.gather(work(3), work(1)))
    async with asyncio.timeout(1): print(await work(2))
    print([x async for x in agen()])
async def agen():
    for i in range(3): yield i; await asyncio.sleep(0)
asyncio.run(main())
