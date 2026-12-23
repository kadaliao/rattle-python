from __future__ import annotations
import dataclasses, functools, inspect, sys, typing
from dataclasses import dataclass, field, KW_ONLY, InitVar
from typing import ClassVar, NamedTuple

def f(a: int, b: "str" = 1, *c: list[int | None], d: 1 + 2) -> undefined_name: pass
print(f.__annotations__)
class A:
    x: int = 3
    y: nothing.here
print(A.__annotations__)

# How each kind of expression is written
def many(
    a: 1e309, b: {**a, 'b': [x for x in y if x], 2: ()}, c: lambda x, *y, z=1, **k: x, d: lambda p, /, q=2, *, r: (p, q), e: (1, 2),
    f: (3,), g: t[1:2, ::3, ...], h: t[1:2], i: -x ** -y, j: (-x) ** y, k: (a ** b) ** c, l: a ** b ** c, m: a - (b - c) - d,
    n: (a or b) and not c, o: not (a and b), p: a < b <= c is not d not in e, q: (a < b) == c, r: a if b else c, s: (a if b else c) if d else e,
    t: f(x for x in y), u: f(1, *a, b=2, **c), v: f'{a!r:>{w}} {{x}} {b + 1}', w: b'\x00\xff"', x: 'it\'s\n', y: 0x10, z: 12345678901234567890123,
) -> {a: b for a, b in c for d in e if f if g}: pass
for name, text in many.__annotations__.items(): print(name, text)
def more(a: 1j, b: 1.5, c: 1e100, d: 1e-7, e: a.b.c[d](e), f: (1).real, g: (a + b).c, h: (lambda: 0)(), i: {1, 2}, j: ~a & b | c ^ d << 2, k: [*a, b], l: None, m: a @ b // c % d): pass
print(list(more.__annotations__.values()))

src = '''from __future__ import annotations
def f(a: int, b: "str" = 1, *c: list[int | None], d: 1 + 2) -> undefined_name: pass
class A:
    x: int = 3
    y: nothing.here
'''
ns = {}
exec(src, ns)
print(ns['f'].__annotations__, ns['A'].__annotations__)
for s in ["from __future__ import annotations\nx: (yield)", "from __future__ import annotations\ndef f():\n  x: (y := 3)",
          "from __future__ import annotations\ndef f(x: (await y)): pass", "from __future__ import nope", "x = 1\nfrom __future__ import division",
          "from __future__ import annotations\nx: [y := 1 for z in w]", "'doc'\nfrom __future__ import division, annotations\nfrom __future__ import generators"]:
    try: exec(s, {}); print("ok")
    except SyntaxError as e: print(e)

# What typing.get_type_hints() and others make of the texts
class B:
    n: B
    def g(self, other: list[B], k: "B" = None) -> B: ...
def h(x: B, y: typing.Optional[int] = None) -> dict[str, B]: ...
hints = typing.get_type_hints(h)
print(hints['x'], hints['y'] == typing.Optional[int], hints['return'])
print(typing.get_type_hints(B), typing.get_type_hints(B.g))
@functools.singledispatch
def show(x): return "any"
@show.register
def _(x: int): return "int"
@show.register
def _(x: list): return "list"
print(show(1), show([]), show("s"))
@dataclass
class P:
    x: int
    y: list[int] = field(default_factory=list)
    z: ClassVar[int] = 3
    w: InitVar[int] = 5
    _: KW_ONLY
    k: str = "a"
    def __post_init__(self, w): self.y.append(w)
print(P(1), [(f.name, f.type) for f in dataclasses.fields(P)], P.__annotations__)
