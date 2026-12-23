import inspect
def f(a, b=2): return a
print(inspect.signature(f), inspect.isfunction(f))
