import random, functools
def t(f, *a, **k):
    try: return f(*a, **k)
    except Exception as e: return type(e).__name__ + ": " + str(e)
data = list(range(10))
def k(x):
    del data[:]; data[:] = range(20); return x
print(t(data.sort, key=k), len(data))
L = [1, 2]
def cmp(x, y):
    L.append(3); L.pop(); return (x > y) - (x < y)
print(t(L.sort, key=functools.cmp_to_key(cmp)), L)
M = [3, 1, 2]; M.sort(key=lambda v: (len(M), v)); print(M)
M.sort(key=str); print(M); M.sort(); print(M)
