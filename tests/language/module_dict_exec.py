import builtins
print(builtins.__dict__.get("sum"), builtins.__dict__.get("len"), "zip" in builtins.__dict__)
import types
m = types.ModuleType("mm")
exec("def f(x):\n    return x + 1\ny = f(1)\n", m.__dict__)
print(m.y, m.f(5), m.f.__globals__["__name__"], sorted(k for k in m.__dict__ if not k.startswith("__")))
m.z = 3
print(m.__dict__["z"])
del m.y
print(hasattr(m, "y"))
