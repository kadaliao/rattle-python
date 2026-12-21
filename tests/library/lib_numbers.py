import numbers
from numbers import Number, Complex, Real, Rational, Integral
from decimal import Decimal
def kinds(x):
    return [c.__name__ for c in (Number, Complex, Real, Rational, Integral) if isinstance(x, c)]
for x in [1, True, 1.5, 1j, Decimal(1), "a", None, [1], 2**63 if False else 5]:
    print(x, kinds(x))
i = 5
f = 2.5
print(isinstance(i, Number), isinstance(f, Integral), isinstance(f, numbers.Real), isinstance(1j, Real), isinstance("s", Number))
print(issubclass(int, Integral), issubclass(int, Real), issubclass(float, Rational), issubclass(bool, Integral), issubclass(str, Number), issubclass(Integral, Real), issubclass(Real, Integral))
def area(x):
    if not isinstance(x, numbers.Number):
        raise TypeError("not a number")
    return x * 2
print(area(3), area(2.5), area(Decimal("1.5")))
try:
    area("x")
except TypeError as e:
    print(e)
class Mod7(Number):
    def __init__(self, v):
        self.v = v % 7
    def __add__(self, o):
        return Mod7(self.v + o.v)
    def __repr__(self):
        return f"Mod7({self.v})"
m = Mod7(10)
print(m + m, isinstance(m, Number), isinstance(m, Real), kinds(m), isinstance(m, Mod7), isinstance(3, Mod7))
class Meters:
    pass
Real.register(Meters)
print(kinds(Meters()), issubclass(Meters, Number))
print(isinstance(3, (str, numbers.Integral)), isinstance(3.0, (str, numbers.Integral)))
print(Number.__name__, Integral.__mro__[1].__name__, Integral.__module__)
