# small programs of the kind that people write to try a compiler
import sys, re, json, collections, itertools, functools, math, random, datetime, string, operator
from abc import ABC, abstractmethod
from typing import Callable, Iterator, Any
class Shape(ABC):
    @abstractmethod
    def area(self) -> float: ...
    def describe(self): return f"{type(self).__name__} {self.area():.2f}"
class Sq(Shape):
    def __init__(self, s): self.s = s
    def area(self): return self.s ** 2
class Ci(Shape):
    def __init__(self, r): self.r = r
    def area(self): return math.pi * self.r ** 2
print([s.describe() for s in (Sq(2), Ci(1))])
try: Shape()
except TypeError as e: print(e)
class LinkedList:
    class Node:
        def __init__(self, v, n=None): self.v, self.n = v, n
    def __init__(self, it=()):
        self.head = None; self.size = 0
        for x in it: self.push(x)
    def push(self, v): self.head = self.Node(v, self.head); self.size += 1
    def __iter__(self):
        n = self.head
        while n: yield n.v; n = n.n
    def __len__(self): return self.size
    def __reversed__(self): return reversed(list(self))
    def __bool__(self): return self.head is not None
l = LinkedList("abc"); print(list(l), len(l), list(reversed(l)), bool(LinkedList()))
def primes() -> Iterator[int]:
    found = {}; q = 2
    while True:
        if q not in found: yield q; found[q * q] = [q]
        else:
            for p in found.pop(q): found.setdefault(p + q, []).append(p)
        q += 1
print(list(itertools.islice(primes(), 15)))
def lev(a, b):
    row = range(len(b) + 1)
    for i, x in enumerate(a, 1):
        prev, row = row, [i]
        for j, y in enumerate(b, 1): row.append(min(row[-1] + 1, prev[j] + 1, prev[j - 1] + (x != y)))
    return row[-1]
print(lev("kitten", "sitting"))
TOKEN = re.compile(r"\s*(?:(\d+\.?\d*)|(.))")
def tokens(s):
    for num, op in TOKEN.findall(s): yield float(num) if num else op
class Calc:
    def __init__(self, s): self.t = [*tokens(s), None]; self.i = 0
    def take(self): x = self.t[self.i]; self.i += 1; return x
    def expr(self):
        v = self.term()
        while self.t[self.i] in ("+", "-"): v = {"+": operator.add, "-": operator.sub}[self.take()](v, self.term())
        return v
    def term(self):
        v = self.atom()
        while self.t[self.i] in ("*", "/"): v = v * self.atom() if self.take() == "*" else v / self.atom()
        return v
    def atom(self):
        x = self.take()
        if x == "(": v = self.expr(); self.take(); return v
        return -self.atom() if x == "-" else x
print(Calc("2 * (3 + 4) - 10 / 4").expr())
words = "the cat sat on the mat the end".split(); c = collections.Counter(words); print(c.most_common(2), dict(sorted(c.items())))
grid = [[0] * 5 for _ in range(5)]
for x, y in ((1, 2), (2, 2), (3, 2)): grid[y][x] = 1
def step(g): return [[int((n := sum(g[(y + dy) % 5][(x + dx) % 5] for dx in (-1, 0, 1) for dy in (-1, 0, 1) if dx or dy)) == 3 or g[y][x] and n == 2) for x in range(5)] for y in range(5)]
for r in step(grid): print("".join(".#"[c] for c in r))
class Vec:
    __slots__ = ("x", "y")
    def __init__(self, x, y): self.x = x; self.y = y
    def __add__(s, o): return Vec(s.x + o.x, s.y + o.y)
    def __mul__(s, k): return Vec(s.x * k, s.y * k)
    __rmul__ = __mul__
    def __eq__(s, o): return isinstance(o, Vec) and (s.x, s.y) == (o.x, o.y)
    def __repr__(s): return f"Vec({s.x!r}, {s.y!r})"
    def __abs__(s): return math.hypot(s.x, s.y)
print(2 * Vec(1, 2) + Vec(0.5, 0), abs(Vec(3, 4)), Vec(1, 1) == Vec(1, 1), sum([Vec(1, 1), Vec(2, 2)], Vec(0, 0)))
class Stack(list):
    def peek(self): return self[-1]
s = Stack([1, 2]); s.append(3); print(s.peek(), s, len(s), isinstance(s, list), s[::-1])
class Tree(dict):
    def __missing__(self, k): v = self[k] = Tree(); return v
t = Tree(); t["a"]["b"]["c"] = 1; print(t, json.dumps(t))
def retry(times, exceptions=(Exception,)):
    def deco(f):
        @functools.wraps(f)
        def g(*a, **k):
            for n in range(times):
                try: return f(*a, **k)
                except exceptions as e: print("try", n + 1, e)
            raise RuntimeError("gave up")
        return g
    return deco
tries = 0
@retry(3, (ValueError,))
def flaky():
    global tries; tries += 1
    if tries < 3: raise ValueError(f"bad {tries}")
    return "ok"
print(flaky())
class Event:
    handlers: dict[str, list[Callable[..., Any]]] = collections.defaultdict(list)
    @classmethod
    def on(cls, n): return lambda f: cls.handlers[n].append(f) or f
    @classmethod
    def fire(cls, n, *a): return [f(*a) for f in cls.handlers[n]]
@Event.on("x")
def h1(a): return a + 1
@Event.on("x")
def h2(a): return a * 2
print(Event.fire("x", 5), Event.fire("none"))
def compose(*fs): return functools.reduce(lambda f, g: lambda x: f(g(x)), fs, lambda x: x)
print(compose(str, lambda x: x + 1, int)("41"))
mat = [[1, 2, 3], [4, 5, 6]]; print([*zip(*mat)], [list(map(sum, zip(*mat)))], [x for r in mat for x in r if x % 2])
print(datetime.datetime(2024, 1, 31, 12, 30).isoformat(), (datetime.date(2024, 3, 1) - datetime.date(2024, 2, 1)).days, f"{datetime.date(2024, 5, 17):%A %d %B %Y}")
print({n: "Fizz" * (n % 3 == 0) + "Buzz" * (n % 5 == 0) or n for n in range(1, 16)})
def hanoi(n, a="A", b="B", c="C"): return 0 if n == 0 else hanoi(n - 1, a, c, b) + 1 + hanoi(n - 1, c, b, a)
print(hanoi(10), "%s has %d items costing %.2f" % ("cart", 3, 9.99), "{:>8}|{:<8}|{:^8}".format("r", "l", "c"), "{0}{1}{0}".format("a", "b"))
text = """one
two  three
"""; print(text.splitlines(), text.split(), " x ".strip(), "a,b,,c".split(","), "abc".partition("b"), "Hello"[1:-1:2], "x" in "xyz", "a" < "b")
print(max(range(10), key=lambda i: -(i - 6) ** 2), sorted([("b", 2), ("a", 2), ("c", 1)], key=lambda p: (-p[1], p[0])), list(filter(None, [0, 1, "", "a"])))
class Bank:
    class Broke(Exception): pass
    def __init__(self): self.b = collections.defaultdict(float)
    def move(self, a, b, n):
        if self.b[a] < n: raise self.Broke(f"{a} has {self.b[a]:.2f}, needs {n:.2f}")
        self.b[a] -= n; self.b[b] += n
b = Bank(); b.b["x"] = 10; b.move("x", "y", 4)
try: b.move("x", "y", 40)
except Bank.Broke as e: print(e, dict(b.b))
print(sys.maxsize, float("nan") != float("nan"), [1, 2] < [1, 3], (1,) + (2,), [0] * 3, 3 in {1: 2, 3: 4}, not None, 5 // 3 * 2.0, 7 & 3 | 8 ^ 2, ~5, 1 << 10, 1 < 2 < 3)
