class T(tuple):
    def __new__(cls, a): return tuple.__new__(cls, a)
    def __repr__(self): return "T!"
c = T((1, 2)); print(c); print(str(c), repr(c), f"{c}", "{}".format(c), [c])
class G(tuple):
    def __getattribute__(self, a):
        if a == "bad": raise AttributeError("no")
        return tuple.__getattribute__(self, a)
    def __getattr__(self, a): return "from getattr " + a
g = G((1,)); print(g.bad, g.foo, g.count(1))
class H:
    def __getattribute__(self, a): return object.__getattribute__(self, a)
    def __getattr__(self, a):
        if a == "z": raise AttributeError(a)
        return a
h = H(); h.q = 1; print(h.q, h.w, hasattr(h, "z"), getattr(h, "z", 5))
