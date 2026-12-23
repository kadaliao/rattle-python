import math, io, weakref, collections, re, gc, sys, copy
def show(n, f):
    try: print(n, f())
    except Exception as e: print(n, type(e).__name__, e)
class O:
    def __init__(s, n): s.n = n
    def __del__(s): print("gone", s.n)
def make(): return O(1), O(2)
def f():
    a, b = make()
    del a; print("after a")
    del b; print("after b")
f()
def g():
    l, d = [O(3)], {}
    for x in l: pass
    del l, x; print("after l")
g()
def h():
    [p, *q] = [O(4), O(5)]
    del p; print("after p"); del q; print("after q")
h()
def make2(): return [O(6)], 7
def k():
    objs, n = make2()
    w = weakref.ref(objs[0]); print(w() is not None)
    del objs; print("dead", w() is None)
k()
class M(dict):
    def __missing__(s, k): return "<" + k + ">"
show(1, lambda: "{a} {b}".format_map(M(a=1)))
class N:
    def __getitem__(s, k): return k * 2
show(2, lambda: "{ab}".format_map(N())); show(3, lambda: "{x}{y[0]}".format_map(re.match("(?P<x>a)(?P<y>b)", "ab")))
show(4, lambda: "{a}".format_map(collections.ChainMap({"a": 5}))); show(5, lambda: "{hello}".format_map({})); show(6, lambda: "{0}".format_map({"0": 1})); show(7, lambda: "{}".format_map({}))
for i, s in enumerate(["{}{1}", "{1}{}", "{:{1}}", "{0:{}}", "{0}{0}", "{}{}"]): show((8, i), lambda: s.format("a", "3"))
class Ix:
    def __index__(s): return 98
show(9, lambda: (Ix() in b"abc", Ix() in bytearray(b"xyz"), b"abc".find(Ix()), b"abc".count(Ix()), b"abc".index(Ix())))
show(10, lambda: bytearray(b"ab").hex()); show(11, lambda: bytes.hex())
class C1:
    def __ceil__(s): return 42
    def __floor__(s): return 43
    def __trunc__(s): return 44
class C2(float):
    def __ceil__(s): return 45
    def __floor__(s): return 46
    def __trunc__(s): return 47
show(13, lambda: (math.ceil(C1()), math.floor(C1()), math.trunc(C1()), math.ceil(1.5)))
show(14, lambda: math.trunc("a")); show(15, lambda: math.ceil("a"))
show(16, lambda: (round(-123.456, -700), round(123.456, -700), round(-0.0, 1), round(-1.4, -1), round(5e15 + 1, 300)))
show(17, lambda: float.fromhex("")); show(18, lambda: float.fromhex(" 0x1.8p1\n")); show(19, lambda: float.fromhex("0x.8")); show(20, lambda: float.fromhex("-0x1p-1074")); show(21, lambda: float.fromhex("1.p2"))
show(22, lambda: float.fromhex("0x1p99999999999")); show(23, lambda: float.fromhex("inFinity")); show(24, lambda: round(1.6e308, -308))
for cls, t in ((io.StringIO, str), (io.BytesIO, str.encode)):
    m = cls(t("1234567890\n") * 3)
    show(25, lambda: (m.readline(5), m.readline(5), m.readline(5), m.readline(0), m.readline(-1), m.readline(None), m.readline(3), m.tell()))
    m.seek(0); show(26, lambda: (m.readlines(15), m.readlines(1), m.readlines(0))); m.seek(0); show(27, lambda: len(m.readlines(None)))
    m = cls(t("a\nb")); show(28, lambda: (list(m), m.readline(), m.readlines()))
def gen():
    try: yield 1
    except GeneratorExit: return 5
x = gen(); next(x); show(29, lambda: (x.close(), x.close())); show(30, lambda: gen().close())
show(31, lambda: sys.displayhook is sys.__displayhook__); show(32, lambda: sys.displayhook([1])); show(33, lambda: sys.displayhook(None))
d = weakref.WeakKeyDictionary(); a, b = Ix(), Ix(); d[a] = 1; d[b] = 2
e = copy.copy(d); print(len(e), len(d)); del a; print(len(e), len(d)); e2 = copy.deepcopy(d); print(len(e2)); del b; print(len(d), len(e))
v = weakref.WeakValueDictionary(); a = Ix(); v[1] = a; u = copy.copy(v); print(len(u)); del a; print(len(u), len(v))
class B:
    def m(s): pass
bo = B(); wm = weakref.WeakMethod(bo.m); print(wm() is not None); del bo; print(wm())
print({"a": 1} == {"a": 1.0}, [float("nan")] == [float("nan")])
def ctx2():
    try: yield 1
    finally: print("fin")
c = ctx2(); next(c); del c; print("end")
