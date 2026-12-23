import copy, pickle
from collections import OrderedDict, defaultdict
class O(OrderedDict): pass
class D(defaultdict): pass
class P(dict): pass
class W(OrderedDict):
    def __init__(self, *a, **k): self.tag = "t"; super().__init__(*a, **k)
def show(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
for C in (defaultdict, D):
    a = C(list, {"a": 1}); b = {"b": 5}
    print(type(a.copy()).__name__, a.copy(), type(a | b).__name__, a | b, type(b | a).__name__, b | a)
    a["k"].append(1); print(a, (a | b)["zz"]); a["me"] = a; print(a)
    print(copy.copy(a).default_factory, type(copy.copy(a)).__name__)
print(type(P(a=1) | {}).__name__, type(P(a=1).copy()).__name__)
show(lambda: {}.update({}, {}))
show(lambda: dict.update())
d = {}
d["v"] = d.values()
print(d)
d = {}
d["v"] = d.items()
print(d)
print({1: 2}.keys(), {1: 2}.items())
print(OrderedDict(a=1, b=2) == OrderedDict(b=2, a=1), OrderedDict(a=1, b=2) == dict(b=2, a=1), OrderedDict(a=1) != OrderedDict(a=2))
