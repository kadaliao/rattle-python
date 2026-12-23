import sys, contextlib
class A:
    def __del__(self): raise ValueError("in del")
got = []
def hook(u): got.append((u.exc_type.__name__, str(u.exc_value), u.err_msg, u.object is A.__del__, u.exc_traceback is not None))
sys.unraisablehook = hook
a = A()
del a
import traceback
def show(e, **k):
    print("".join(traceback.format_exception_only(e, **k)), end="")
def full(e, **k): print("".join(l for l in "".join(traceback.format_exception(e, **k)).splitlines(True) if "File" not in l and "^^" not in l and "~~" not in l and "raise " not in l and "show(" not in l), end="")
show(ValueError("a\nb"))
show(ValueError())
show(None)
show(KeyError("k"))
full(ExceptionGroup("g", [ValueError(1), ExceptionGroup("h", [TypeError("x"), KeyError("y")])]))
show(ExceptionGroup("g", [ValueError(1), ExceptionGroup("h", [TypeError("x"), KeyError("y")])]), show_group=True)
full(ValueError(3))
def f():
    try:
        try: raise ValueError("one")
        except ValueError as e: raise KeyError("two")
    except KeyError as e: raise RuntimeError("three") from e
class X:
    blech = 1
s = SyntaxError("bad", ("f.py", 3, 5, "  a = $ b\n", 3, 6))
show(s)
e = ValueError("n")
e.add_note("one\ntwo")
e.add_note("three")
show(e)
e.__notes__ = 5
show(e)
e.__notes__ = "abc"
show(e)
s = traceback.StackSummary.from_list([("nofile", 1, "f", "x = 1"), ("nofile", 2, "g", None)] + [("nofile", 3, "h", "h()")] * 6)
print("".join(s.format()), end="")
print(s[0], tuple(s[0]), len(s[0]), s[0] == ("nofile", 1, "f", "x = 1"), s[0][3])
try: raise ExceptionGroup("eg", [ValueError(i) for i in range(20)])
except ExceptionGroup as e: full(e)
print(traceback.format_exc())
traceback.print_exception(ValueError("p"), file=sys.stdout)
class B(Exception):
    def __str__(self): raise KeyError
show(B())
