import sys, pickle, copy
def show(f):
    try: print(f())
    except BaseException as e: print(type(e).__name__, e)
show(lambda: eval("1 +"))
show(lambda: sorted({1: 2, 3: 4}.keys() - [1]))
show(lambda: sorted({1: 2}.keys() | [5]))
show(lambda: {1: 2}.items() & [(1, 2)])
show(lambda: {1: 2}.keys() ^ (1, 3))
show(lambda: [1, 5] - {1: 2}.keys())
show(lambda: {1, 2} - {1: 2}.keys())
show(lambda: {1: 2}.keys() - 5)
def again(): raise
def f():
    try: raise ValueError("a")
    except ValueError: again()
show(f)
show(again)
def g():
    try: raise KeyError("k")
    except KeyError:
        try: again()
        except KeyError as e: print("inner", e, sys.exc_info()[0]); raise
show(g)
class Cx(complex): pass
class I(int): pass
class Fl(float): pass
for v in (Cx(1, 2), I(4), Fl(1.5), Cx(3 + 4j)):
    for p in range(6): show(lambda: (pickle.loads(pickle.dumps(v, p)), type(pickle.loads(pickle.dumps(v, p))).__name__))
type X = int
print(X.__module__)
class Meta(type): pass
class UM(metaclass=Meta): pass
print(type(pickle.loads(pickle.dumps(UM))).__name__, copy.copy(UM()).__class__)
