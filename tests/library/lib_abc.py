import collections.abc as abc, collections, array
m = memoryview(b"")
print(type(m), type(m) is memoryview, issubclass(memoryview, abc.Sequence), isinstance(m, abc.Sequence), abc.Sequence in type(m).__mro__)
print(m.__class__ is memoryview, issubclass(type(m), abc.Sequence))
print(issubclass(array.array, abc.MutableSequence), isinstance(array.array("i"), abc.MutableSequence), issubclass(collections.deque, abc.MutableSequence))
print([].__hash__, list.__hash__, {}.__hash__, "__hash__" in list.__dict__, list.__dict__["__hash__"], hasattr([], "__hash__"))
class L(list): pass
class M(list):
    def __hash__(self): return 5
class N(tuple): pass
for x in (L(), M(), N(), {1}.copy(), {}.keys(), {}.values(), slice(1), range(2), type, None):
    try: print(type(x).__name__, hash(x) is not None, isinstance(x, abc.Hashable))
    except TypeError as e: print(type(x).__name__, e, isinstance(x, abc.Hashable))
def f(a, b=2): return a, b
class K:
    def m(self, x): return x
print(type(f).__call__(f, 1), type(f).__get__(f, 5)(), type(len).__call__(len, [1]), type(K().m).__call__(K().m, 3), f.__call__(1, b=3), type(f).__dict__["__call__"] is not None)
print(callable(f), callable(len), callable(K().m), callable(5), isinstance(K, abc.Callable), isinstance(K(), abc.Callable))
import inspect, typing
print(isinstance(f, typing.Callable), isinstance([], typing.Hashable), isinstance((x for x in ()), abc.Generator), isinstance(iter([]), abc.Iterator), isinstance({}.items(), abc.ItemsView), isinstance({}, abc.MutableMapping))
