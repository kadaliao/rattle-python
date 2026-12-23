import functools, copy, pickle
def cap(*a, **k): return a, k
p = functools.partial(cap, 1, x=2)
print(p.__dict__, p.func is cap, p.args, p.keywords)
p.z = 5
print(p.__dict__)
q = copy.copy(p)
print(q.args is p.args, q.z, q(3), repr(q)[:26], q.keywords)
q = functools.partial(p, 4, y=1)
class M:
    def m(self, *a, **k): return type(self).__name__, a, k
    pm = functools.partialmethod(m, 1, b=2)
    pm2 = functools.partialmethod(pm, 5)
    @classmethod
    def c(cls, *a): return cls.__name__, a
    pc = functools.partialmethod(c, 7)
    @staticmethod
    def s(*a): return a
    ps = functools.partialmethod(s, 8)
    pp = functools.partialmethod(functools.partial(cap, 0), 9)
o = M()
print(o.pm(3), o.pm2(6), o.pc(1), M.pc(2), o.ps(1), M.ps(1), M.pm(o, 4), o.pp(1)[0][2:], repr(M.__dict__["ps"])[:35])
print(functools.reduce(lambda a, b: a + b, [1, 2, 3], 10))
k = functools.cmp_to_key(mycmp=lambda a, b: b - a)
print(sorted([3, 1, 2], key=k), k(3).obj, k(obj=1) > k(2))
class K:
    r = functools.reduce; ck = functools.cmp_to_key
print(K().r(lambda a, b: a * b, [2, 3]))
@functools.lru_cache(maxsize=3)
def f(x): return x
f(1)
f(1)
print(f.cache_info(), f.cache_clear(), f.cache_info(), f.cache_parameters())
class C:
    @functools.cached_property
    def v(self): "doc"; print("run"); return 3
c = C()
print(c.v, c.v, C.v.__doc__, C.v.__module__)
class S:
    __slots__ = ()
    @functools.cached_property
    def v(self): return 1
try: S().v
except TypeError as e: print(e)
class D:
    @functools.singledispatchmethod
    def g(self, a): return "base"
    @g.register(int)
    @classmethod
    def _(cls, a): return cls.__name__, a
    @g.register(str)
    @staticmethod
    def _(a): return a
print(D().g(1), D().g("a"), D().g(1.5))
w = functools.wraps(type)(lambda: 1)
print(w.__name__)
class W: d = {"a": 1}
class V: d = {"b": 2}
functools.update_wrapper(W, V, (), ("d",))
print(W.d)
