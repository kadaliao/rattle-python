from collections.abc import Sequence, Mapping, Callable, Iterable
import typing as t
print(Iterable[int], Sequence[int], Mapping[str, int])
print(Sequence[t.Any], Callable[[int], str], Callable[..., t.Any])
print(t.Sequence[int], t.Mapping[str, t.Any], t.Callable[[int], str])
import types
a = list[int]
print(a, type(a), a.__origin__, a.__args__, a([1, 2]), a == list[int], hash(a) == hash(list[int]), dict[str, list[int]], tuple[int, ...], type[int])
print(isinstance(a, types.GenericAlias), types.GenericAlias(list, (int,)), types.GenericAlias(dict, (str, int)).__args__)
class L(list[int]): pass
print(L.__bases__, L([1]), L.__orig_bases__)
print(int | None, list[int] | None, type(int | str), (int | str).__args__, isinstance(3, int | str))
try: isinstance([], list[int])
except TypeError as e: print(e)
