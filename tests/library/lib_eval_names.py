import inspect
def h(): return 1
def t(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
t(lambda: eval("inspect.isfunction(h)"))
t(lambda: eval("inspect.isfunction(h)", None, {"a": 6}))
def k(s): return eval(s, None, {"a": 6})
t(lambda: k("inspect.isfunction(h), a"))
t(lambda: eval("inspect.isfunction(h)", globals()))
import math, os.path, collections as co
t(lambda: eval("math.sqrt(16) + co.Counter('aab')['a']"))
def calc(s): return eval(s, {"__builtins__": {}}, {"math": math})
t(lambda: calc("math.floor(2.5)"))
ns = {}
exec("import math\nx = math.pi", ns); print(ns["x"])
exec("y = os.path.join('a', 'b')"); print(y)
for name in ("isclass", "isfunction"): print(getattr(inspect, name)(t))
