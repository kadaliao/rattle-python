import functools
def w(): pass
functools.update_wrapper(w, type)
print(w.__name__, w.__qualname__)
class A:
    @classmethod
    def c(cls, x): return (cls.__name__, x)
    @staticmethod
    def s(x): return x
print(A.__dict__["c"].__get__(None, A)(1), A.__dict__["c"].__get__(A())(1), A.__dict__["s"].__get__(None, A)(1), type(A.__dict__["c"]).__name__)
t = (1, 2)
