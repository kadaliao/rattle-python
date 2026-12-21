import inspect, functools, sys
def f(a, b=1, /, c: int = 2, *args, d, e="x", **kw) -> str: "Doc."; return ""
s = inspect.signature(f); print(s, repr(s)); print([(p.name, p.kind.name, p.default is p.empty) for p in s.parameters.values()])
a = inspect.getfullargspec(f); print(a[:6], sorted(a.annotations)); print(f.__code__.co_varnames, f.__code__.co_argcount, f.__defaults__, f.__kwdefaults__, f.__code__.co_name)
class A:
    "A doc\n    more\n    lines"
    def __init__(self, x, *, y=3): pass
    def m(self, z): pass
    @classmethod
    def c(cls, q): pass
    @staticmethod
    def s(r=0): pass
    def __call__(self, v): pass
print(inspect.signature(A), inspect.signature(A(1).m), inspect.signature(A.m), inspect.signature(A.c), inspect.signature(A.s), inspect.signature(A(1)))
b = s.bind(1, 2, 3, 4, d=5, z=6); print(b.args, b.kwargs, b.arguments); b = s.bind(1, d=2); b.apply_defaults(); print(b.arguments)
for args, kw in [((), {}), ((1,), {}), ((1,), {"d": 1, "a": 2})]:
    try: print(s.bind(*args, **kw))
    except TypeError as e: print("TypeError", e)
print(inspect.signature(functools.partial(f, 1, d=4)))
def deco(fn):
    @functools.wraps(fn)
    def w(*a, **k): return fn(*a, **k)
    return w
@deco
def g(x, y=[]): "G"; return x
print(inspect.signature(g), inspect.unwrap(g) is not g, inspect.getdoc(g), inspect.getdoc(A))
def gen(): yield
async def co(): pass
async def ag(): yield
print([fn(x) for x in (gen, co, ag, f) for fn in (inspect.isgeneratorfunction, inspect.iscoroutinefunction, inspect.isasyncgenfunction)])
print(inspect.isfunction(f), inspect.isfunction(len), inspect.isbuiltin(len), inspect.isclass(A), inspect.ismethod(A(1).m), inspect.ismodule(sys), inspect.isroutine(len))
print([n for n, v in inspect.getmembers(A, inspect.isfunction) if n[0] != "_"])
def h():
    try: raise KeyError("k")
    except KeyError:
        print(sys.exc_info()[0].__name__, repr(sys.exception()))
        try: raise ValueError("v")
        except ValueError as e: print(repr(e.__context__), repr(sys.exc_info()[1]))
        print(repr(sys.exception()))
        try: raise RuntimeError("r") from None
        except RuntimeError as e: print(e.__cause__, e.__suppress_context__)
    print(sys.exc_info())
h()
print(sys.version_info >= (3, 8), sys.version_info.major, sys.byteorder, sys.flags.optimize, sys.float_info.epsilon)
