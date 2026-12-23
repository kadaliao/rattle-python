import enum, functools, operator, collections, statistics, unittest
od = collections.OrderedDict.fromkeys("abc", 1)
print(od, type(od))
class D(collections.OrderedDict): pass
print(type(D.fromkeys("ab")).__name__, dict.fromkeys("ab", 2))
p = functools.partial(int, base=2)
p.__setstate__((int, ("101",), {"base": 2}, {}))
@functools.lru_cache(maxsize=4)
def f(x): return x
f(1)
f(1)
print(f.cache_info(), f.cache_parameters(), f.cache_info()._replace(hits=9))
print(bool.from_bytes(b"\1", "big"))
for t in ("bool(x=1)", "int(b=1)"):
    try: eval(t)
    except Exception as e: print(type(e).__name__, e)
try:
    class C(bool): pass
except TypeError as e: print(e)
print(operator.index(True), (10**30).__index__() == 10**30)
try: [1][10**30]
except IndexError as e: print(e)
try: "a"[10**30]
except IndexError as e: print(e)
print([1, 2][:10**30], (1, 2)[-10**30:])
import sys
m = memoryview(__import__("array").array("i", [1, 2]))
print(m.format, m.itemsize, m.tolist(), m.nbytes)
