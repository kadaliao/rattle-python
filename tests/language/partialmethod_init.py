from functools import partialmethod, partial

def deco(f):
    return partialmethod(f, extra=5)

class A:
    @deco
    def __init__(self, x, extra=0):
        self.v = x + extra
    @deco
    def get(self, y, extra=0):
        return self.v + y + extra
    __call__ = partialmethod(lambda self, z, k=1: (self.v, z, k), k=7)

a = A(1)
print(a.v, a.get(2), a(3))
class B(A):
    pass
print(B(10).get(1))
