class A:
    __k = 5
    def __init__(self): self.__x = 1
    def get(self): return self.__x, self.__k, A.__k
    def __hidden(self, __arg=3): return __arg
    def call(self): return self.__hidden(), self.__hidden(__arg=4)
class B(A):
    def __init__(self): super().__init__(); self.__x = 2
    def both(self): return self.__x, self._A__x, self.get()
    def __hidden(self): return "b"
    def h(self): return self.__hidden(), self.call()
def show(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
a = A()
b = B()
show(lambda: a._A__x)
show(b.both)
show(lambda: a.__dict__)
show(lambda: sorted(b.__dict__))
show(lambda: a.__x)
show(lambda: [n for n in dir(a) if "_A" in n])
show(lambda: getattr(a, "_A__k"))
show(lambda: A._A__k)
class S:
    __slots__ = ("__p", "q")
    def __init__(self): self.__p = 1; self.q = 2
    def get(self): return self.__p
s = S()
show(s.get)
show(lambda: s._S__p)
class _C:
    def m(self): self.__y = 1; return self._C__y
show(_C().m)
class D(dict):
    def __init__(self): self.__z = 9
    def g(self): return self.__z, self.__dict__
show(D().g)
