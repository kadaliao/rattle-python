def f(a, b=None):
    try: return a < b, a >= b
    except TypeError as e: return str(e)
def g(a=None, b=2.5):
    try: return a < b
    except TypeError as e: return str(e)
def h(a=None):
    try: return "x" > a
    except TypeError as e: return str(e)
print(f(1, 2), f(3), g(1), g(), h("a"), h())
import bisect
print(bisect.bisect([1, 2, 3], 2), bisect.bisect_left(["a", "c"], "b"))
xs = [1, 2, 3]; print(2.0 in xs, 2.5 in xs, xs, {1: "a"}.get(1.0), 1.0 in {1, 2})
d = {1: "x"}; print(1.0 in d, d, 3.5 in d)
