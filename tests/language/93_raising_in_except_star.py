def show(f):
    try: f(); print("nothing")
    except BaseException as e: print(repr(e), repr(e.__context__), repr(e.__cause__))
def a():
    try: raise ValueError(1)
    except* ValueError as e: raise SyntaxError(2)
def b():
    try: raise ValueError(1)
    except* ValueError as e: raise e
def c():
    try: raise ExceptionGroup("g", [ValueError(1), TypeError(2)])
    except* ValueError as e: raise e
def d():
    try: raise ExceptionGroup("g", [ValueError(1), TypeError(2)])
    except* ValueError as e: raise
def f():
    try: raise ExceptionGroup("g", [ValueError(1), TypeError(2)])
    except* TypeError as e: raise KeyError(3) from e
    except* ValueError as e: pass
def g():
    try: raise ExceptionGroup("g", [ValueError(1), TypeError(2)])
    except* TypeError as e: raise KeyError(3)
def h():
    try: raise ValueError(1)
    except* TypeError: pass
def i():
    try: raise ExceptionGroup("g", [ValueError(1)])
    except* int: pass
def j():
    try: raise ExceptionGroup("g", [ValueError(1)])
    except* ValueError as e:
        import sys
        print(sys.exception() is e, repr(e), e.__context__)
        try: raise KeyError(5)
        except KeyError as k: print(repr(k.__context__))
def k():
    try: raise ExceptionGroup("g", [ValueError(1), OSError(2)])
    except* ValueError: 
        for x in range(3):
            if x: break
    finally: print("last")
for x in (a, b, c, d, f, g, h, i, j, k): print(x.__name__, end=" "); show(x)
class EG(ExceptionGroup):
    def __new__(cls, m, e, code): o = super().__new__(cls, m, e); o.code = code; return o
    def derive(self, excs): return EG(self.message, excs, self.code)
x = EG("m", [ValueError(1), TypeError(2)], 42); y, z = x.split(ValueError); print(repr(y), y.code, repr(z), x.args)
for bad in (lambda: ExceptionGroup("a"), lambda: ExceptionGroup(None, [ValueError()]), lambda: ExceptionGroup("a", 5), lambda: ExceptionGroup("a", []), lambda: ExceptionGroup("a", [5]),
            lambda: ExceptionGroup("a", [KeyboardInterrupt()]), lambda: EG("a", [KeyboardInterrupt()], 1), lambda: x.split(5), lambda: setattr(x, "message", "q"), lambda: setattr(x, "exceptions", ())):
    try: bad(); print("ok")
    except Exception as e: print(type(e).__name__, e)
w = ExceptionGroup("a", [ValueError(1)]); p, q = w.split(ValueError); print(p is w, repr(p), q, w.subgroup(TypeError), w.subgroup(lambda e: True) is w, ExceptionGroup[int])
for s in ("for x in y:\n try: pass\n except* E: break", "def f():\n try: pass\n except* E: return 1", "try: pass\nexcept* A: pass\nexcept B: pass", "for x in y:\n try: pass\n except* E:\n  for z in y: break\n  def g(): return 1", "for x in y:\n try: pass\n except* E: continue", "try: pass\nexcept*: pass"):
    try: compile(s, "s", "exec"); print("fine")
    except SyntaxError as e: print(e.msg)
