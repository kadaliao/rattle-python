class A:
    def __init__(self, x):
        self.x = x
    def get(self): return self.x
    def twice(self): return self.get() * 2
def method(a):
    a.get = lambda: 7
    return a.get()
a = A(1)
print(method(a), a.get(), a.twice(), A(2).get())
print(method("s") if False else "ok")
class O:
    def __init__(self): self.n = 1
print(method(O()))
b = A(3)
b.get = lambda: 9
print(b.get(), b.twice())
class Q:
    def __init__(self, fast):
        if fast: self.run = self.quick
    def run(self): return "slow"
    def quick(self): return "quick"
print(Q(True).run(), Q(False).run())
class R:
    def go(self): return 1
    @staticmethod
    def st(): return 2
r = R(); r.st = lambda: 5; print(r.st(), R.st(), R().st())
R.go = lambda self: 8
print(r.go())

def seen(a):
    a.get = lambda: 7
    return sorted(vars(a)), a.get()
print(seen(A(1)))
