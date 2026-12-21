import sys, os, io, random, heapq, bisect, string, textwrap, itertools, functools, collections, dataclasses, copy, pickle, struct, hashlib, base64, csv, configparser, logging, tempfile, pathlib, time, math, statistics, fractions, decimal, uuid, argparse, unittest, traceback, types, inspect
from dataclasses import dataclass, field, asdict, replace
from typing import NamedTuple, Protocol, runtime_checkable, Optional
@dataclass(order=True, frozen=True)
class P:
    x: int
    y: int = 0
    tags: list = field(default_factory=list, compare=False, repr=False)
p = P(1, 2); print(p, p < P(1, 3), replace(p, y=9), asdict(p), hash(p) == hash(P(1, 2)))
try: p.x = 3
except dataclasses.FrozenInstanceError as e: print(type(e).__name__, e)
class Pt(NamedTuple):
    a: int
    b: str = "z"
print(Pt(1), Pt(1)._replace(b="q"), Pt._fields, [*Pt(3)])
@runtime_checkable
class Closer(Protocol):
    def close(self): ...
print(isinstance(io.StringIO(), Closer), isinstance(3, Closer))
class Matrix:
    def __init__(self, rows): self.rows = rows
    def __matmul__(self, o): return Matrix([[sum(a * b for a, b in zip(r, c)) for c in zip(*o.rows)] for r in self.rows])
    def __getitem__(self, ij): i, j = ij; return self.rows[i][j]
    def __iter__(self): return iter(self.rows)
    def __contains__(self, v): return any(v in r for r in self.rows)
    def __repr__(self): return f"Matrix({self.rows})"
m = Matrix([[1, 2], [3, 4]]) @ Matrix([[0, 1], [1, 0]]); print(m, m[1, 0], 3 in m, list(m))
print(list(itertools.chain.from_iterable(itertools.groupby("aabbc")))[0::2], [list(g) for k, g in itertools.groupby("aabbc")])
print(list(itertools.permutations([1, 2, 3], 2))[:3], list(itertools.accumulate([1, 2, 3], lambda a, b: a * b)))
random.seed(42); print(random.random(), random.randint(1, 100), random.sample(range(10), 3), random.choice("abc"))
xs = list(range(10)); random.shuffle(xs); print(xs)
print(hashlib.sha256(b"hello").hexdigest()[:16], base64.b64encode(b"hi there"), struct.pack("<IhB", 1, -2, 3))
print(statistics.mean([1, 2, 3, 4]), statistics.stdev([1, 2, 3, 4]), fractions.Fraction(3, 6) + 1, decimal.Decimal("0.1") + decimal.Decimal("0.2"))
print(textwrap.fill("the quick brown fox jumps over the lazy dog", 20), string.capwords("a b"), "%-5s|%05.1f|%+d" % ("ab", 2.25, 3))
r = csv.DictReader(io.StringIO("a,b\n1,\"x,y\"\n")); print([dict(row) for row in r])
c = configparser.ConfigParser(); c.read_string("[s]\nk = 1\n"); print(c["s"].getint("k"))
with tempfile.TemporaryDirectory() as d:
    f = pathlib.Path(d) / "a.txt"; f.write_text("line1\nline2\n"); print([l.strip() for l in f.open()], f.suffix, f.stem, [q.name for q in pathlib.Path(d).iterdir()])
log = io.StringIO(); logging.basicConfig(stream=log, format="%(levelname)s:%(message)s", level=logging.INFO); logging.info("hi %s", 1); logging.debug("no"); print(log.getvalue())
class E1(Exception):
    def __init__(self, code): super().__init__(f"code {code}"); self.code = code
def fails():
    try: raise E1(5)
    finally: print("cleanup")
try: fails()
except (KeyError, E1) as e: print(e, e.code, e.args)
print(copy.deepcopy({"a": [P(1)]}), pickle.loads(pickle.dumps({"k": (1, 2.5, None, "é")})))
ap = argparse.ArgumentParser(prog="x"); ap.add_argument("-n", type=int, default=1); ap.add_argument("files", nargs="*"); print(ap.parse_args(["-n", "3", "a", "b"]))
@functools.lru_cache(maxsize=None)
def fib(n): return n if n < 2 else fib(n - 1) + fib(n - 2)
print(fib(80), fib.cache_info())
@functools.singledispatch
def show(x): return "object"
@show.register
def _(x: int): return "int"
@show.register(list)
def _(x): return "list"
print(show(1), show([]), show(""))
print(inspect.signature(lambda a, b=2, *c, d, **e: 0), [n for n, _ in inspect.getmembers(Matrix, inspect.isfunction)][:2])
print(sys.version_info[:2] >= (3, 13), type(None).__name__, int.__name__, (lambda: 0).__name__, Matrix.__iter__.__qualname__)
print("".join(chr(ord(ch) + 1) for ch in "HAL"), "straße".upper(), "ß".casefold(), "a\tb".expandtabs(4), "x".center(5, "."), b"ab".hex(), bytes.fromhex("6162"))
print(round(2.5), round(-3.567, 2), 7 // -2, 7 % -2, -7 % 2, 2 ** -1, 10 ** 20, 0b101, 0o17, 1_000, 3 + 4j, abs(3 + 4j), complex("1+2j"))
print(math.gcd(12, 18), math.comb(5, 2), math.isclose(0.1 + 0.2, 0.3), math.inf > 1, math.factorial(20), math.prod([1, 2, 3]))
q = collections.deque([1, 2, 3], maxlen=3); q.append(4); q.rotate(1); print(q, collections.OrderedDict(a=1), collections.defaultdict(int, a=1), collections.ChainMap({"a": 1}, {"b": 2})["b"])
h = [5, 1, 4]; heapq.heapify(h); print(heapq.heappop(h), heapq.nlargest(2, [1, 5, 3]), bisect.insort(h, 2), h)
def outer():
    x = 1
    class In:
        y = x + 1
        def get(self): return x + self.y
    return In
print(outer()().get(), [i for i in range(3) if i % 2 == 0 or not i], {k: v for k, v in zip("ab", range(2))}, (i * i for i in range(3)).__next__())
for i in range(3):
    if i == 5: break
else: print("no break")
while True:
    try: break
    finally: print("fin")
print(sum(x if x > 1 else -x for x in range(4)), any([]), all([]), [*map(str.upper, "ab")], sorted({3: 1, 1: 2}), min("b", "a"), max([1, 5], key=lambda v: -v))
print(*[1, 2], sep="-", end="!\n", file=sys.stdout); print(repr("it's \"q\" \n"), ascii("é"), str(b"x"), [1.0, True, None])
print(eval("1") if False else "ok", __name__, bool([]), isinstance(True, int), issubclass(bool, int), callable(print), id(p) == id(p))
class Ctx:
    def __enter__(self): print("enter"); return self
    def __exit__(self, *a): print("exit", a[0].__name__ if a[0] else None); return True
with Ctx() as a, Ctx(): raise ValueError
class Temp:
    def __init__(self): self._c = 0
    @property
    def f(self): return self._c * 9 / 5 + 32
    @f.setter
    def f(self, v): self._c = (v - 32) * 5 / 9
t = Temp(); t.f = 212; print(t._c, t.f); print(type("Dyn", (Temp,), {"z": 1})().z, getattr(t, "nope", "dflt"), hasattr(t, "f"))
class T1(unittest.TestCase):
    def test_a(self): self.assertEqual(1 + 1, 2)
    def test_b(self):
        with self.assertRaises(ZeroDivisionError): 1 / 0
res = unittest.TextTestRunner(stream=io.StringIO()).run(unittest.defaultTestLoader.loadTestsFromTestCase(T1)); print(res.testsRun, res.wasSuccessful())
def f(a, /, b, *, c=3): return a, b, c
print(f(1, b=2), f.__kwdefaults__, f.__code__.co_varnames)
try: f(a=1, b=2)
except TypeError as e: print(e)
try: f(1)
except TypeError as e: print(e)
try: [].nope
except AttributeError as e: print(e)
try: {}["zz"]
except KeyError as e: print(repr(e))
try: int("x1")
except ValueError as e: print(e)
