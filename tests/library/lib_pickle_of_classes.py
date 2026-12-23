import pickle, copy, collections, configparser, itertools
class MyList(list): sample = [1]
class MyTuple(tuple): pass
class MyDict(dict): pass
class MyFrozen(frozenset): pass
class MyInt(int): pass
class K: pass
class CM:
    @classmethod
    def make(cls, x): return (cls, x)
    def inst(self): return 5
    @staticmethod
    def st(): return 6
def t(name, f):
    try: print(name, f())
    except BaseException as e: print(name, type(e).__name__, str(e)[:100])
def rt(x):
    out = []
    for p in range(6):
        y = pickle.loads(pickle.dumps(x, p)); out.append(y)
    return out
def f():
    x = MyList([1, 2, 3]); x.foo = 42
    r = rt(x); return [(list(a), a.__dict__) for a in r]
t("list", f)
def f():
    x = MyTuple([1, 2, 3]); x.foo = 42
    r = rt(x); return [(tuple(a), a.__dict__) for a in r]
t("tuple", f)
def f():
    i = K(); y = MyTuple([i]); i.attr = y
    return [(len(a), a[0].attr is a) for a in rt(y)]
t("rec tuple", f)
def f():
    i = K(); y = MyList([i]); i.attr = y
    return [(len(a), a[0].attr is a) for a in rt(y)]
t("rec list", f)
t("ellipsis", lambda: rt(...)[0] is ...)
t("notimpl", lambda: rt(NotImplemented)[0] is NotImplemented)
t("type(None)", lambda: rt(type(None)))
t("cm", lambda: [m(1) for m in rt(CM.make)])
t("bm", lambda: [m() for m in rt(CM().inst)])
t("st", lambda: [m() for m in rt(CM.st)])
t("str.join", lambda: [m([1 and "a"]) for m in rt("x".join)])
t("list.append", lambda: rt(list.append)[0] is list.append)
t("base", lambda: (MyList.__base__, K.__base__, object.__base__, bool.__base__, type.__base__))
t("err", lambda: [repr(e) for e in rt(configparser.Error("v"))])
t("err2", lambda: [repr(e) for e in rt(configparser.NoOptionError("o", "s"))])
t("iter", lambda: [list(i) for i in rt(iter([1, 2]))])
t("iter2", lambda: [list(i) for i in rt(iter({1: 2}))])
t("range", lambda: rt(range(3)))
t("slice", lambda: rt(slice(1, 2)))
t("frozen", lambda: rt(MyFrozen([1])))
t("eg", lambda: rt(ExceptionGroup("a", [ValueError(1)])))
t("bytearray", lambda: rt(bytearray(b"ab")))
t("complex", lambda: rt(1j))
t("od", lambda: rt(collections.OrderedDict(a=1)))
t("dd", lambda: rt(collections.defaultdict(list, a=[1])))
t("dq", lambda: rt(collections.deque([1, 2], 5)))
t("ctr", lambda: rt(collections.Counter("aab")))
t("cm2", lambda: rt(collections.ChainMap({1: 2})))
t("int", lambda: [(a, type(a)) for a in rt(MyInt(4))][:1])
t("big", lambda: rt(2 ** 62)[:1])
t("uni", lambda: rt("a\u20ac\n\\u1234\x00")[:1])
class Slot:
    __slots__ = ("a", "b")
    def __init__(s): s.a = 1
class NewEx(int):
    def __new__(cls, *, v=0): return int.__new__(cls, v)
    def __getnewargs_ex__(self): return (), {"v": int(self)}
t("newex", lambda: rt(NewEx(v=5)))
class St:
    def __getstate__(self): return {"z": 1}
    def __setstate__(self, s): self.q = s
t("state", lambda: [x.q for x in rt(St())])
t("copy", lambda: (copy.copy(...), copy.deepcopy(NotImplemented), copy.copy(iter([1])) and 1))
import os
t("stat", lambda: tuple(rt(os.stat("/"))[2])[0] == os.stat("/").st_mode)
