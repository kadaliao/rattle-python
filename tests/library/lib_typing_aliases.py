from typing import Union, Callable
Number = Union[int, float]
Fn = Callable[[int], int]
def g(f: Fn, x: Number) -> Number: return f(x)
print(g(lambda q: q + 1, 2))
