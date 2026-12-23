class M:
    def __init__(self, n): self.n = n
    def __enter__(self): print("enter", self.n); return self
    def __exit__(self, *a): print("exit", self.n, a[0]); return self.n == 2
with (M(1) as a, M(2) as b): print(a.n, b.n)
with (M(1), M(3)): pass
with (M(4)) as c: print(c.n)
with (M(1), M(2),): raise ValueError
def f():
    m = M(5)
    with m as m: print(m.n)
    with m: return m.n
print(f())
def g():
    foo = M(2)
    foo2 = M(3)
    with foo, foo2: raise KeyError(1)
    return foo
print(g().n)
for i in range(2):
    m = M(i)
    with m as (z): continue
class N:
    def __enter__(self): return (1, (2, 3))
    def __exit__(self, *a): pass
with N() as (a, (b, c)): print(a, b, c)
with N() as [a, d]: print(a, d)
t = {}
with N() as t["x"]: print(t)
