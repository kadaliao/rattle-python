# Attributes that a program sets, replaces and deletes from outside of the class
class A:
    def __init__(self, x):
        self.x = x
    def get(self): return self.x
class C:
    def __init__(self, items):
        self.items = items
class D(C):
    def more(self): return 1
def show(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
def put(a, name, v):
    setattr(a, name, v)
    return sorted(vars(a).items(), key=str)
def method(a):
    a.get = lambda: 7
    return a.get()
def many(a):
    a.parent = "p"
    return a.parent, hasattr(a, "x"), vars(a)
class P:
    def __init__(self): self.parent = None
print(P().parent)
objs = [A(1), C(2), D(3)]
for o in objs: show(lambda: many(o))
for o in objs: show(lambda: method(o))
def late(a):
    a.x = 5
    return a.x
for o in objs: show(lambda: late(o))
c = C(1)
show(lambda: c.x)
late(c)
show(lambda: c.x)
del c.x
show(lambda: c.x)
show(lambda: late("s"))
