import sys, warnings, pickle
def f():
    global C, g
    class C:
        def m(self):
            class D: pass
            return D
    def g(): pass
    class E: pass
    print(C.__qualname__, g.__qualname__, E.__qualname__, C.m.__qualname__, C().m().__qualname__)
f()
print(pickle.loads(pickle.dumps(C())).__class__ is C)
print(sys.modules["warnings"] is warnings, sys.modules["sys"].__name__)
with memoryview(b"abc") as m: print(m[0])
from collections import defaultdict
class D(defaultdict): pass
d = D(list); print(d.default_factory); d.default_factory = int; print(d.default_factory, d["x"], d)
from collections import deque, OrderedDict
class Q(deque): pass
q = Q([1, 2, 3], 2); print(q.maxlen, q, Q().maxlen, "maxlen" in dir(q))
class P(dict): pass
for C in (P, OrderedDict):
    try: C({}, {})
    except TypeError as e: print("TypeError")
