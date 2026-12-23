import enum
class E(enum.Enum):
    A = 1; B = 2
    def f(self): pass
print(dir(E)); print(dir(E.A))
class D:
    def __dir__(self): return ["b", "a"]
print(dir(D()))
C = type("C", (), {"x": 1}); print(C.__module__, C().x, C)
try:
    class Bad(enum.Enum):
        def __new__(cls, value): return super().__new__(cls, value)
        x = 1
except Exception as e: print(type(e).__name__, e)
def f():
    class M(type):
        def __new__(m, n, b, d):
            c = super().__new__(m, n, b, d); 
            try: print(c.g(c()))
            except RuntimeError as e: print(e)
            return c
    class K(metaclass=M):
        def g(self): return super().__init__()
    print(K().g())
f()
import json.decoder
print(json.decoder.JSONDecoder.__module__)
