class A:
    x = 1
    def __init__(self): self.y = 2
class B:
    def __getattr__(self, n):
        if n == "bad": raise ValueError(n)
        if n == "z": return 26
        raise AttributeError(n)
class C:
    @property
    def p(self): raise AttributeError("inner")
    @property
    def q(self): return "q"
class D(int): pass
def order(n, r): r.append(n); return n
for o in (A(), B(), C(), 5, "s", A, [1]):
    r = []
    print(type(o).__name__, getattr(o, "x", None), getattr(o, "y", 0), getattr(o, "z", "no"), getattr(o, "p", "dp"), getattr(o, "q", "dq"), getattr(o, "__class__", 0) is type(o))
try: getattr(B(), "bad", 1)
except ValueError as e: print("VE", e)
print(issubclass(D, int), issubclass(bool, (str, int)), issubclass(type(5), str), issubclass(D, D))
try: issubclass(5, int)
except TypeError as e: print(e)
