import functools, operator, heapq, bisect, random
from functools import *
from operator import itemgetter, attrgetter, methodcaller
@lru_cache(maxsize=None)
def fib(n): return n if n < 2 else fib(n - 1) + fib(n - 2)
print(fib(80), fib.cache_info(), fib.__name__); fib.cache_clear(); print(fib.cache_info())
@lru_cache(maxsize=2)
def sq(x, k=1): print("call", x, k); return x * x * k
sq(1); sq(2); sq(1); sq(3); sq(2); sq(1, k=2); print(sq.cache_info())
@cache
def g(a, b): return a + b
print(g(1, 2), g("a", "b"), g.cache_info())
print(reduce(operator.add, [1, 2, 3]), reduce(lambda a, b: a * b, [1, 2, 3], 10), reduce(max, [3, 9, 2]))
p = partial(int, base=2); print(p("101"), p.args, p.keywords); print(partial(print, "a", sep="-")("b", "c"), partial(partial(max, 3), 5)(4))
def deco(f):
    @wraps(f)
    def inner(*a, **k):
        "inner doc"
        return ("in", f(*a, **k))
    return inner
@deco
def named(x):
    "the doc"
    return x + 1
print(named(3), named.__name__, named.__doc__, named.__wrapped__(1))
@total_ordering
class T:
    def __init__(self, v): self.v = v
    def __eq__(self, o): return self.v == o.v
    def __lt__(self, o): return self.v < o.v
print(T(1) <= T(1), T(2) > T(1), T(1) >= T(2), sorted([T(3), T(1)])[0].v)
class C:
    def __init__(self): self.n = 0
    @cached_property
    def big(self): self.n += 1; return self.n * 100
c = C(); print(c.big, c.big, c.n)
print(sorted([3, 1, 2], key=cmp_to_key(lambda a, b: b - a)))
@singledispatch
def show(x): return "any " + str(x)
@show.register
def _(x: int): return "int " + str(x)
@show.register(list)
def _(x): return "list " + str(len(x))
print(show(1), show("s"), show([1, 2]), show(2.5), show(True))
rows = [("b", 2), ("a", 3), ("c", 1)]
print(sorted(rows, key=itemgetter(1)), sorted(rows, key=itemgetter(1, 0)), max(rows, key=itemgetter(0)), itemgetter(1, 0)(rows[0]))
print(attrgetter("v")(T(7)), methodcaller("split", ",")("a,b"), operator.mul(3, 4), operator.contains([1], 1), operator.truediv(1, 4))
h = []
for x in [5, 1, 4, 1, 3]: heapq.heappush(h, x)
print(h, [heapq.heappop(h) for _ in range(len(h))])
h = [9, 7, 5, 3, 1]; heapq.heapify(h); print(h, heapq.heapreplace(h, 4), heapq.heappushpop(h, 0), h)
print(heapq.nlargest(2, [4, 8, 1, 9]), heapq.nsmallest(2, "hello", key=lambda c: -ord(c)), list(heapq.merge([1, 4, 7], [2, 3], [0, 9])))
q = []; heapq.heappush(q, (2.5, "b")); heapq.heappush(q, (1.5, "z")); heapq.heappush(q, (1.5, "a")); print(heapq.heappop(q), q)
a = [1, 3, 3, 5]; print(bisect.bisect_left(a, 3), bisect.bisect_right(a, 3), bisect.bisect(a, 9)); bisect.insort(a, 4); print(a)
print(bisect.bisect_left([("a", 1), ("c", 2)], "b", key=lambda r: r[0]))
