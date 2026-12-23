import typing
class P:
    def __init__(s, o): s.o = o
    def __getattribute__(s, n):
        if n == "o": return object.__getattribute__(s, n)
        return getattr(object.__getattribute__(s, "o"), n)
class C: pass
class Q:
    @property
    def __class__(self): return int
class B:
    def __init__(s, *b): s.__bases__ = b
a, b = B(), B(C)
c = B(a, b)
print(issubclass(c, a), issubclass(b, C), issubclass(c, C), issubclass(c, int), issubclass(C, a), issubclass(b, (int, a)))
for f in (lambda: isinstance(1, 5), lambda: issubclass(1, int), lambda: issubclass(int, 1), lambda: isinstance(1, list[int] | str), lambda: isinstance(1, a), lambda: isinstance(1, (str, 5))):
    try: print(f())
    except TypeError as e: print(e)
