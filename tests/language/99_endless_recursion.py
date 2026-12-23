import sys
def f(n): return f(n + 1) + 1
try: f(0)
except RecursionError as e: print("f", type(e).__name__)
x = []; x.append(x); y = []; y.append(y)
try: print(x == y)
except RecursionError as e: print("eq", type(e).__name__)
class A: pass
A.__call__ = A()
try: A()()
except RecursionError as e: print("call", type(e).__name__)
x = {}; x['a'] = x; y = {}; y['a'] = y
try: print(x == y)
except RecursionError as e: print("eq", type(e).__name__)
x = ([],); x[0].append(x); y = ([],); y[0].append(y)
try: print(x == y)
except RecursionError as e: print("eq", type(e).__name__)
try: print(x < y)
except RecursionError as e: print("lt", type(e).__name__)
class B:
    def __repr__(self): return str(self)
    __str__ = __repr__
try: repr(B())
except RecursionError as e: print("repr", type(e).__name__)
