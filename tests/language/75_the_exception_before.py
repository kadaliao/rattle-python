def show(f):
    try: f()
    except Exception as e:
        out = []
        while e is not None and len(out) < 6:
            out.append((type(e).__name__, str(e))); e = e.__context__
        print(out)
def bad(x): raise ValueError(x)
def a():
    try: raise KeyError("k")
    except KeyError: raise TypeError("t")
def b():
    try: raise KeyError("k")
    except KeyError: bad(1)
def c():
    try: raise KeyError("k")
    except KeyError: [][1]
def d():
    try: raise KeyError("k")
    finally: raise TypeError("t")
def e():
    try: raise KeyError("k")
    finally: bad(2)
def f():
    try: raise KeyError("k")
    finally: 1 / 0
def g():
    try: raise KeyError("k")
    except KeyError:
        try: bad(3)
        except ValueError: raise TypeError("t")
def h():
    try: raise KeyError("k")
    except KeyError:
        try: bad(3)
        except ValueError: pass
        raise TypeError("t")
class R:
    def __enter__(self): return self
    def __exit__(self, *a): bad("exit")
def i():
    with R(): raise KeyError("k")
def j():
    try: raise KeyError("k")
    except KeyError as e:
        def inner(): bad(5)
        inner()
def k():
    try: raise KeyError("k")
    except KeyError:
        try: bad(1)
        finally: bad(2)
def l():
    try: raise KeyError("k")
    except TypeError: pass
    finally: bad(9)
def m():
    try:
        try: raise KeyError("k")
        except TypeError: pass
        finally: bad(9)
    except ValueError: bad(10)
def n():
    try: raise KeyError("k")
    except KeyError: raise
for x in (a, b, c, d, e, f, g, h, i, j, k, l, m, n): print(x.__name__, end=" "); show(x)
