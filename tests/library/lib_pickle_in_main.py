import pickle
def f(x): return x + 1
class A:
    def m(self): return 5
    class B: pass
k = lambda: 3
def t(f, *a, **k):
    try: return f(*a, **k)
    except Exception as e: return type(e).__name__ + ": " + str(e)
