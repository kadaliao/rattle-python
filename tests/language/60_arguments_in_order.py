def first(a, b, key=None):
    return a
def tell(f):
    try:
        f()
    except Exception as e:
        print(type(e).__name__, e)
def a(): return first([][-1], 2.5.upper())
def b(): return first([1][5], 2.5.upper())
def c(): return first({}["k"], (3).foo, key=1)
def d(): return ([][-1], 2.5.upper())
def e(): return [[][-1]] + 2.5.upper()
def f(): return len([][-1], 2.5.upper())
def g(): return max([][0], 2.5.upper())
def h(): return [[][0], 2.5.upper()]
def i(): return {[][0]: 2.5.upper()}
def j(): return [].pop() + 2.5.upper()
def k(): return first([].pop(), 2.5.upper())
def l(): return print([][0], 2.5.upper())
def m(): return f"{[][0]}{2.5.upper()}"
for x in (a, b, c, d, e, f, g, h, i, j, k, l, m): tell(x)
