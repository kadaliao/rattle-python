import inspect
class A:
    "doc"
    x = 1
    @property
    def p(self): "pd"; return 1
    @classmethod
    def c(cls): pass
    @staticmethod
    def s(): pass
    def m(self): "md"
class B(A):
    def m(self): pass
print(inspect.getdoc(B.m), inspect.getdoc(B), inspect.getclasstree([A, B]), list(inspect.walktree({object: [A], A: [B]}, "", object)))
def g(): yield 1
x = g()
print(inspect.getgeneratorstate(x))
next(x)
print(inspect.getgeneratorstate(x))
x.close()
print(inspect.getgeneratorstate(x), inspect.indentsize("  \ta"))
print(inspect.ismethodwrapper((1).__add__), inspect.ismethodwrapper(len))
def f(a, *b, c=1, **k): pass
print(inspect.getargs(f.__code__) if 0 else inspect.getfullargspec(f))
