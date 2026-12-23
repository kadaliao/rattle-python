import copy, pickle
def show(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
show(lambda: ImportError("a", "b").msg)
show(lambda: ImportError("a", bad=1))
show(lambda: BaseException(a=1))
show(lambda: AttributeError("x", name="q", obj=1).name)
show(lambda: ImportError().msg)
show(lambda: SyntaxError("a", (1, 2)))
show(lambda: SyntaxError("a", ("f", 1, 2, "text", 1)))
e = ImportError("q", name="n", path="p")
show(lambda: copy.copy(e).name)
show(lambda: pickle.loads(pickle.dumps(e)).path)
def nt(x): e.__notes__ = x
show(lambda: e.add_note("x"))
show(lambda: e.__notes__)
show(lambda: setattr(e, "args", 3))
show(lambda: setattr(e, "__traceback__", 3))
show(lambda: setattr(e, "__cause__", 3))
show(lambda: setattr(e, "__context__", 3))
show(lambda: delattr(e, "args"))
show(lambda: delattr(e, "__cause__"))
show(lambda: delattr(e, "__traceback__"))
show(lambda: delattr(e, "__context__"))
show(lambda: e.__setstate__(42))
show(lambda: (e.__setstate__({"a": 1}), e.a))
show(lambda: e.with_traceback(5))
e.__cause__ = ValueError(3)
print(e.__suppress_context__, repr(e.__cause__))
e.__suppress_context__ = False
e.__cause__ = None
print(e.__suppress_context__)
u = UnicodeDecodeError("a", b"b", 0, 1, "c")
print(u.reason, u.object, u.start, u.end, u.encoding)
show(lambda: UnicodeDecodeError())
show(lambda: UnicodeEncodeError("a"))
def cyc():
    a = ValueError("a")
    try:
        try: raise a
        except ValueError as x: raise KeyError("b") from None
    except KeyError as y:
        try: raise a
        except ValueError as z: print(repr(z.__context__), repr(y.__context__))
cyc()
