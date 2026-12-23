import builtins, gettext, pickle, enum, array, datetime, io, gc
def show(n, f):
    try: print(n, f())
    except Exception as e: print(n, type(e).__name__, e)
gettext.install("nothing")
show(1, lambda: _("hello"))
builtins.shout = lambda s: s.upper()
def g(): return shout("abc")
show(2, g)
show(3, lambda: nowhere)
import inspect
def h():
    a = 5
    return eval("inspect.isfunction(h), a", None, {"a": 6})
show(4, h)
show(5, lambda: pickle.loads(pickle.dumps(enumerate("ab"))).__next__())
r = reversed([1, 2, 3]); next(r)
show(6, lambda: list(pickle.loads(pickle.dumps(r))))
show(7, lambda: list(pickle.loads(pickle.dumps(reversed((1, 2))))))
show(8, lambda: list(pickle.loads(pickle.dumps(reversed(array.array("i", [1, 2]))))))
class E(enum.IntEnum):
    A = 1
    def __str__(self): return self.name.lower()
class F(enum.IntFlag):
    A = 1; B = 2
    def __str__(self): return self.name.lower()
show(9, lambda: (str(E.A), f"{E.A}", format(E.A), "{}".format(E.A), "%s" % E.A, f"{E.A:>3}", f"{E.A!s}", E.A + 1, "%d" % E.A))
show(10, lambda: (str(F.A), f"{F.B}", format(F.A)))
class G(enum.IntEnum): A = 1
show(11, lambda: (str(G.A), f"{G.A}", format(G.A, "03"), repr(G.A)))
a = array.array("i", [1, 2])
show(13, lambda: setattr(a, "typecode", "b")); show(14, lambda: a.foo)
class A(array.array): pass
b = A("i", [1]); b.foo = 3; show(15, lambda: b.foo)
show(16, lambda: datetime.date.fromtimestamp(1e200)); show(17, lambda: datetime.datetime.fromtimestamp(-1e200))
show(20, lambda: datetime.datetime.fromtimestamp(float("inf")))
d = {1: 2, "a": 3}
def loop(it, change):
    n = 0
    for x in it:
        n += 1; change()
        if n > 5: return "ran on"
    return n
e = {0: 0}
def swap(): del e[0]; e[0] = 0
for it in (lambda: e, e.items, e.values, e.keys): show(24, lambda: loop(it(), swap))
def grow(): e[len(e)] = 1
show(25, lambda: loop(e, grow))
type X = int
def tp[T](x: T) -> T: return x
class TC[Q]: pass
show(26, lambda: (X.__module__, tp.__type_params__, TC.__type_params__, show.__type_params__))
log = []
class IO(io.IOBase):
    def __del__(self):
        log.append(1)
        try: f = super().__del__
        except AttributeError: pass
        else: f()
    def close(self): log.append(2); super().close()
    def flush(self): log.append(3); super().flush()
i = IO(); del i; print(log)
class R(io.RawIOBase):
    def close(self):
        if not self.closed: print("closing")
        super().close()
i = R(); del i
show(27, lambda: super(int, "a"))
class S(list): pass
show(28, lambda: super(S, [1]))
show(29, lambda: super(int, 1, 2)); show(30, lambda: super(1, 2))
