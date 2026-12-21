def f(e, *kinds):
    try:
        raise e
    except* ValueError as g: print("value", repr(g), g.exceptions)
    except* (TypeError, KeyError) as g: print("type/key", g)
    else: print("else")
    finally: print("finally")
f(ValueError("a"))
f(ExceptionGroup("g", [ValueError(1), TypeError(2), ValueError(3)]))
try: f(ExceptionGroup("g", [ValueError(1), OSError(2), ExceptionGroup("in", [KeyError(4), IndexError(5)])]))
except ExceptionGroup as e: print("left", repr(e), str(e))
try: f(OSError("x"))
except OSError as e: print("naked", repr(e))
try:
    try: raise ExceptionGroup("g", [ValueError(1), TypeError(2)])
    except* ValueError: raise KeyError("new")
except ExceptionGroup as e: print(repr(e), [type(x).__name__ for x in e.exceptions])
g = ExceptionGroup("top", [ValueError(1), ExceptionGroup("sub", [TypeError(2), ValueError(3)])])
print(g.split(ValueError), g.subgroup(TypeError), g.subgroup(lambda e: isinstance(e, OSError)), isinstance(g, Exception))
print(type(BaseExceptionGroup("b", [ValueError()])).__name__, type(BaseExceptionGroup("b", [KeyboardInterrupt()])).__name__, ExceptionGroup)
try: ExceptionGroup("x", [])
except ValueError as e: print(e)
try:
    try: raise ExceptionGroup("g", [ValueError(1), TypeError(2)])
    except* ValueError as e: raise
except ExceptionGroup as e: print(repr(e))
