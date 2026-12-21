class C:
    def __init__(self, items):
        self.items = items
        self.k = 1
c = C(3)
del c.k
print(hasattr(c, "k"), vars(c))
c.k = 4
print(c.k)
def drop(o): del o.k
drop(c)
try: print(c.k)
except AttributeError as e: print(e)
try: drop(c)
except AttributeError as e: print(e)
class D(C):
    z = 3
    def forget(self):
        del self.items
        try: del self.items
        except AttributeError as e: print("again", e)
d = D(1); d.forget(); print(vars(d))
d.z = 5; del d.z; print(d.z)
class E:
    def __init__(self): self.a = 1; self.b = 2
def strip(o, names):
    for n in names: delattr(o, n)
    return vars(o)
print(strip(E(), ["a"]))
class F:
    def __init__(self): self.q = 1
f = F(); delattr(f, "q"); print(hasattr(f, "q"))
