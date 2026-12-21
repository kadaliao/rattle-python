import sys
exec("x = 5\nprint(x)")
print(x)
ns = {}
exec("""
import math
def fact(n, *, k=1, **kw):
    'doc of fact'
    if n < 2:
        return k
    return n * fact(n - 1)
class A:
    y: int = 3
    def __init__(self, a, b=2):
        self.a, self.b = a, b
    def total(self):
        return self.a + self.b + self.y
    @property
    def p(self): return f"{self.a!r:>5}|{self.b:{self.y}}"
class B(A):
    def __init__(self, a):
        super().__init__(a, 7)
    def __repr__(self): return "B(%d)" % self.a
def gen(n):
    try:
        for i in range(n):
            got = yield i
            if got: print("got", got)
    finally:
        print("closed")
    return "end"
def outer():
    c = 0
    def inc():
        nonlocal c
        c += 1
        return c
    return inc
sq = [i * j for i in range(3) for j in range(3) if i != j]
""", ns)
print(sorted(k for k in ns if k != "__builtins__"))
print(ns["fact"](10), ns["fact"].__name__, ns["fact"].__doc__, ns["fact"](1, k=9))
B = ns["B"]
b = B(4)
print(b, b.total(), b.p, B.__mro__, B.__annotations__ if "__annotations__" in B.__dict__ else ns["A"].__annotations__)
g = ns["gen"](3)
print(next(g), g.send("hi"), next(g))
try:
    next(g)
except StopIteration as e:
    print("stop", e.value)
i = ns["outer"]()
print(i(), i(), i(), ns["sq"])
def f(a, b):
    c = a * b
    print(eval("a + b + c"), sorted(locals()))
    exec("print(a, b, c)")
    try:
        eval("d")
    except NameError as e:
        print(type(e).__name__, e)
    d = 1
    return eval("[a for _ in range(b)]", {"a": a, "b": b})
print(f(2, 3))
code = compile("1 + 2 * 3", "<expr>", "eval")
print(eval(code), code.co_filename)
for bad in ["1 +", "x = = 2", "def f(:\n  pass", "return 3", "break"]:
    try:
        exec(bad)
    except SyntaxError as e:
        print("SyntaxError", e.lineno, e.filename)
exec("""
def t():
    for i in range(5):
        try:
            if i == 1: continue
            if i == 3: break
            print('body', i)
        except ValueError:
            pass
        else:
            print('else', i)
        finally:
            print('fin', i)
    try:
        raise KeyError('k')
    except (ValueError, KeyError) as e:
        print('caught', repr(e))
        try:
            1 / 0
        except ZeroDivisionError as z:
            print(repr(z.__context__))
    try:
        return 'r'
    finally:
        print('last')
class Ctx:
    def __enter__(self): print('enter'); return self
    def __exit__(self, *a): print('exit', a[0]); return a[0] is ValueError
print(t())
with Ctx() as c, Ctx():
    raise ValueError(1)
def m(v):
    match v:
        case [1, *rest]: return 'list', rest
        case {'k': x, **more}: return 'map', x, more
        case str() | bytes() as s: return 'text', s
        case int(n) if n > 5: return 'big', n
        case None: return 'none'
        case _: return 'other'
print([m(v) for v in ([1, 2, 3], {'k': 1, 'z': 2}, 'a', 9, 3, None)])
a, (b, *c), d = 1, (2, 3, 4), 5
print(a, b, c, d, 1 < a + 1 < 3, not a, a if b else c, {**{'q': 1}, 'w': 2}, [*c, 9], {i % 2 for i in range(5)})
lam = lambda x, *y, z=3: (x, y, z)
print(lam(1, 2, 3, z=4), lam(*[1, 2]), lam(**{'x': 1}))
x = [1, 2, 3]; x[1] += 5; x[0:1] = [7, 8]; del x[-1]
print(x, x[::-1])
assert x, 'no'
if (n := len(x)) > 2: print('n', n)
""")
