def t(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
class A:
    def __init__(self): self.v = 1
class B(A): pass
class C:
    here = 1
def setup(n):
    if n:
        A.z = n
        A.act = lambda self, k=1: (self.v, k)
a, b = A(), B()
for f in (lambda: A.z, lambda: a.z, lambda: b.z, lambda: B.z, lambda: a.act(), lambda: b.act(3), lambda: hasattr(a, "z"), lambda: hasattr(A, "z"),
          lambda: getattr(a, "z", "none"), lambda: getattr(B, "act", "none"), lambda: "z" in vars(A), lambda: "z" in dir(a), lambda: A.act):
    t(f)
setup(0); t(lambda: a.z)
setup(5)
for f in (lambda: A.z, lambda: a.z, lambda: b.z, lambda: B.z, lambda: a.act(), lambda: b.act(3), lambda: hasattr(a, "z"), lambda: hasattr(A, "z"),
          lambda: getattr(a, "z", "none"), lambda: "z" in vars(A), lambda: "z" in dir(a)):
    t(f)
C.there = 2
C.fn = lambda self: self.there + self.here
print(C.there, C().there, C().fn())
