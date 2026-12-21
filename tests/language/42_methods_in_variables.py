# Methods that are kept with their objects, and slices of lists

class P:
    def __init__(self, x): self.x = x
    def add(self, y): self.x += y; return self.x
class Q(P):
    def add(self, y): return super().add(y * 2)
def f(xs):
    add = xs.append
    pop = xs.pop
    ins = xs.insert
    for i in range(5): add(i)
    ins(0, pop(0) + 10)
    print(xs, pop(), pop(0), xs)
f([]); f([7])
def g(d, words):
    get = d.get; put = d.setdefault
    for w in words:
        d[w] = get(w, 0) + 1
    put("zz", 5)
    print(sorted(d.items()), get("nope"), get("a"))
g({}, ["a", "b", "a"])
def h(s):
    seen = s.add
    for x in [1, 2, 1]: seen(x)
    print(sorted(s))
h(set())
j = ", ".join
print(j(["a", "b"]), j(str(i) for i in range(3)))
sw = "hello".startswith
print(sw("he"), sw("x"), sw(("a", "h")))
for o in [P(1), Q(2)]:
    a = o.add
    print(a(3), a(4), o.x)
m = P(5).add
print(m(1), m(1), callable(m), bool(m), m == m, m.__name__)
fs = [P(1).add, Q(1).add]
print([f(2) for f in fs])
z = [3, 1, 2]
s = z.sort
s(); print(z); s(reverse=True); print(z); s(key=lambda v: v % 3); print(z)
def opt(flag):
    k = None
    if flag: k = z.append
    if k is not None: k(9)
    return z
print(opt(False), opt(True))
def cond(c):
    xs, ys = [], []
    add = xs.append if c else ys.append
    add(1); add(2)
    return xs, ys
print(cond(True), cond(False))
def clo():
    out = []
    add = out.append
    def inner(n):
        if n: add(n); inner(n - 1)
    inner(3)
    return out
print(clo())
xs = [1]
app = xs.append
xs = [5]
app(2); print(xs)
r = map("{:>4}".format, [1, 22]); print(list(r))
print(list(map([10, 20, 30].index, [20, 30])))
print(sorted(["b", "A"], key=str.lower), max({"a": 1, "b": 3}, key={"a": 1, "b": 3}.get))
try: [].pop.foo
except AttributeError as e: print(e)
q = [1].pop
try: q(); q()
except IndexError as e: print(e)
def dflt(x, add=[].append): return add(x)
print(dflt(1))
d = {"k": 1}
it = d.items; ks = d.keys; vs = d.values
d["j"] = 2
print(list(it()), list(ks()), sum(vs()))
print(str("a").upper is None, type("a".upper).__name__, repr(P.add)[:15])

a = list(range(10))
for f in [None, 0, 3, -2, 12, -12]:
    for t in [None, 0, 5, -1, 12, -12]:
        for s in [1, -1, 2, -3, 5]:
            b = a[:]
            print(b[f:t:s], end=" ")
            try:
                b[f:t:s] = b[f:t:s][::-1]; print(b, end=" ")
                b[f:t:s] = [7] * 3; print(b)
            except ValueError as e: print(e)
c = a[:]; c[2:5] = c; print(c); c[:3] = c[2::-1]; print(c); c[:] = c; print(c == c[:]); c[1:4] = []; print(c)
s = ["a", "b", "c"]; s[1:] = s[:-1]; print(s); s[:0] = "xy"; print(s)
