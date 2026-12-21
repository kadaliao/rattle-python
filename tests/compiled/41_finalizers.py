# `__del__`, and what a generator does when nobody asks for the rest

class D:
    def __init__(self, n): self.n = n
    def __del__(self): print("del", self.n)
class E(D):
    def __del__(self):
        super().__del__(); print("E too")
def f():
    d = D("local"); e = E("sub")
    print("in f")
f()
d = {"a": D(1), "b": D(2)}
d["a"] = 0; del d["b"]; print(d)
xs = [D(i) for i in range(3)]
xs.pop(); xs[0] = None; xs.clear(); print("cleared")
s = {D("set")}; s.clear()
t = (D("t1"), 2); t = None
class Keep:
    kept = []
    def __del__(self): Keep.kept.append(self)
k = Keep(); k = None; print(len(Keep.kept))
o = D("attr"); o.child = D("child"); del o
class Slot:
    __slots__ = ("x",)
    def __init__(self): self.x = D("slot")
z = Slot(); z = None
end1 = D("end1"); end2 = [D("end2")]
print("bye")

def g():
    try:
        yield 1
        yield 2
    finally:
        print("closed")
def once():
    x = g(); next(x); print("a")
once()
for v in g():
    print(v); break
print("b")
y = g(); next(y); y = None; print("c")
def h():
    with open("/dev/null") as f:
        yield f
        yield 2
z = h(); q = next(z); del z; print(q.closed)

def many(n):
    try:
        for i in range(n): yield i
    except GeneratorExit:
        print("exit"); raise
    finally: print("fin", n)
def outer(n):
    with ctx():
        yield from many(n)
class ctx:
    def __enter__(self): print("enter")
    def __exit__(self, *a): print("leave", a[0])
for x in outer(3):
    print(x)
    if x == 1: break
print("next")
print(next(many(5)))
print(any(x > 1 for x in many(4)))
def bad():
    try: yield 1
    finally: yield 2
z = bad(); next(z); del z; print("ok")
def multi():
    it = many(9); next(it)
    return 7
print(multi())

class Looks:
    def __init__(self, n): self.n = n
    def __del__(self): print("del", self.n, len(xs))
xs = [Looks(1), Looks(2), Looks(3)]
xs[0] = Looks(9)
xs.pop()
del xs[0]
print(len(xs))
xs.clear()
