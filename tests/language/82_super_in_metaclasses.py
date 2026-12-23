class M(type):
    def __new__(m, n, b, d):
        c = super().__new__(m, n, b, d)
        print(n, c.g(c()), "__classcell__" in c.__dict__)
        return c
    def __init__(c, *a): super().__init__(*a); print("init", c.g(c()))
class Bad(metaclass=M):
    def g(self): return super().__init__(), __class__
class Base:
    def __init_subclass__(cls, **kw):
        super().__init_subclass__(**kw)
        print("sub", cls().name())
    def name(self): return "base"
class D(Base):
    def name(self): return "D" + super().name()
class E(D):
    def name(self): return "E" + super().name()
def local():
    class F(E):
        def name(self): return "F" + super().name()
        @classmethod
        def cm(cls): return super().name
        @staticmethod
        def st(): return __class__
    print(F.st() is F, F.cm()(F()))
    class G(metaclass=M):
        def g(self): return super().__repr__()[:3], __class__ is type(self)
local()
class Desc:
    def __set_name__(self, owner, name): print("set", name, owner().hi())
class H:
    d = Desc()
    def hi(self): return super().__hash__() == hash(self)
print(list.__init__ != object.__init__, list.__init__ == object.__init__, dict.__init__ == list.__init__, list.__init__ == list.__init__)
import builtins
print(builtins.Ellipsis, builtins.NotImplemented, getattr(builtins, "Ellipsis"))
exec('''
class X(Base):
    def name(self): return "X" + super().name()
class Y(metaclass=M):
    def g(self): return super().__init__(), __class__
''')
try:
    class Meta2(type):
        def __new__(m, n, b, d): return type.__new__(type, n, b, {})
    class Z(metaclass=Meta2):
        def f(self): return super()
except Exception as e: print(type(e).__name__, e)
