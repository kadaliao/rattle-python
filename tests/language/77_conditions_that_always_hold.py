def few(v):
    if v is None: raise ValueError("nothing")
    return v
def t(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
def a(c):
    if [i for i in few(None) if i != c] or 1: return "a"
    return "b"
def b(c):
    if few(c) or 1: return "a"
def d(c):
    if few(c) and 0: return "a"
    return "z"
def e(c):
    while few(c) or True: return "a"
def f(c):
    return 5 if [i for i in few(c)] or 1 else 6
def g(c):
    assert few(c) or 1
    return "fine"
def h(c):
    return not (few(c) or 1)
def i(c):
    return bool([1, few(c)]), bool((few(c),))
def j(c):
    if (few(c),): return 1
def k(c):
    if [few(c)]: return 1
def l(c):
    if f"a{few(c)}": return 1
def m(c):
    if (1 / c,): return 1
def n(c):
    if not (c[1], 2): return 1
    return 2
def o(c: list[int]):
    if (c[5], 1): return 1
def p(c: list[int]):
    return bool((c[5], 1)), 3
def q(c: int):
    if (1 // c) or 1: return 1
for x in (a, b, d, e, f, g, h, i, j, k, l): t(lambda: x(None)); t(lambda: x([3]))
t(lambda: m(0)); t(lambda: n([])); t(lambda: o([1])); t(lambda: p([1])); t(lambda: q(0))
class Room:
    def __enter__(self): return self
    def __exit__(self, *a): print("out", a[0].__name__ if a[0] else None)
def gen():
    with Room(): yield 1; yield 2
print(next(gen()))
print(next(gen(), 5), "x")
z = gen(); print(next(z)); z = None; print("end")
def log(x): print("log", x)
log(next(gen())); log(next(gen(), 3)); log(next(iter([1, 2]))); log(next(iter([]), None))
print([next(gen()), next(gen())])
