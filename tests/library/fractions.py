from fractions import Fraction
from decimal import Decimal
import math, random

print(Fraction(), Fraction(3), Fraction(6, 4), Fraction(-6, 4), Fraction(6, -4), Fraction(0, 5), repr(Fraction(7, 21)))
print(Fraction("3/7"), Fraction(" -3/7 "), Fraction("1.25"), Fraction("-.5"), Fraction("1e3"), Fraction("2.5E-2"), Fraction("1_000/3"), Fraction("+7"), Fraction("3."), Fraction("12 / 8"))
print(Fraction(0.5), Fraction(1.1), Fraction(Decimal("1.47")), Fraction(True), Fraction(Fraction(3, 4)), Fraction(Fraction(1, 7), 5), Fraction(Fraction(1, 7), Fraction(2, 3)))
for bad in ["", "a", "1/", "/2", "1.2/3", "1/2.5", "1__0", "_1", "1_", ".", "1e", "e5", "--1", "1 2", "+ 1", "1/-2", "1/ 2 x", "1._5"]:
    try:
        print(bad, Fraction(bad))
    except ValueError as e:
        print(e)
for args in [(1, 0), (None,), (1.5, 2), ([1],), (1, "2"), ("1", 2)]:
    try:
        print(Fraction(*args))
    except (ZeroDivisionError, TypeError) as e:
        print(type(e).__name__, "x" if len(args) == 1 else e)
a, b = Fraction(3, 4), Fraction(-5, 6)
print(a + b, a - b, a * b, a / b, a // b, a % b, divmod(a, b), a ** 3, b ** -3, a ** 0, -a, +a, abs(b))
print(a + 1, 1 + a, a - 2, 2 - a, a * 3, 3 * a, a / 5, 5 / a, a // 1, 7 // a, a % 1, 7 % a, divmod(a, 2), divmod(2, a))
print(a + 0.5, 0.5 + a, a * 1.5, 2.0 / a, a - 0.25, 0.25 - a, a // 0.5, 5.0 % a, a + 1j, 1j * a, 2j - a, a / 2j)
print(a ** 0.5, a ** Fraction(1, 2), 2 ** Fraction(3), 2 ** Fraction(-3), 2.0 ** a, 4 ** Fraction(1, 2), Fraction(4) ** Fraction(1, 2), Fraction(-2, 3) ** -3)
print(a == Fraction(6, 8), a == 0.75, a != 0.75, Fraction(4, 2) == 2, 2 == Fraction(2), a == "x", a == None, a == Decimal("0.75"), Decimal("0.75") == a, a == 0.75 + 0j)
print(a < b, a > b, a <= 0.75, a >= 1, 1 > a, 0.5 < a, a < float("inf"), a > float("nan"), a < float("nan"), a > float("-inf"), a < Decimal(1) if False else "")
print(hash(a) == hash(0.75), hash(Fraction(5)) == hash(5), hash(Fraction(1, 3)), hash(Fraction(-7, 11)), hash(Fraction(10**5, 3)), {a: 1}[0.75], len({Fraction(1, 2), 0.5, Decimal("0.5")}))
print(int(Fraction(7, 2)), int(Fraction(-7, 2)), math.floor(Fraction(-7, 2)), math.ceil(Fraction(-7, 2)), math.trunc(Fraction(-7, 2)), float(Fraction(1, 3)), complex(a), bool(a), bool(Fraction(0)))
print([round(Fraction(n, 2)) for n in range(-5, 6)], round(Fraction(22, 7), 2), round(Fraction(12345, 1), -2), round(Fraction(22, 7), 0), repr(round(Fraction(5, 2), 0)))
pi = Fraction("3.141592653589793")
print(pi.limit_denominator(10), pi.limit_denominator(100), pi.limit_denominator(), Fraction(4321, 8765).limit_denominator(10000), Fraction(1.1).limit_denominator(), Fraction(math.pi).limit_denominator(1))
print(a.numerator, a.denominator, a.as_integer_ratio(), a.is_integer(), Fraction(2).is_integer(), a.real, a.imag, a.conjugate())
print(Fraction.from_float(0.25), Fraction.from_decimal(Decimal("0.1")), Fraction.from_float(3))
for f in [lambda: Fraction.from_float("x"), lambda: Fraction.from_decimal(1.5), lambda: a / 0, lambda: a // 0, lambda: a % 0, lambda: a + "x", lambda: "x" + a, lambda: a < "x", lambda: Fraction(0) ** -1, lambda: pi.limit_denominator(0), lambda: a + Decimal(1), lambda: Fraction(float("inf")), lambda: Fraction(float("nan")), lambda: a + None]:
    try:
        print(f())
    except Exception as e:
        print(type(e).__name__, e)
for spec in ["", ">10", "<10", "^10", "*^12", "+", " ", "#", ",", "_", "=+10", ".3f", "10.2f", "010.2f", "+.1e", ".3g", "g", "G", "%", ".1%", ",.2f", "020,.3f", "z.0f", "#.0f", ".0f", "E", "x>+15,.3f", "_.4f", "#.3g", ".10g", "0=10.1f", "^20.3e"]:
    print(spec, *(repr(format(x, spec)) for x in [a, b, Fraction(12345678, 7), Fraction(-1, 1000000), Fraction(0), Fraction(10**5)]))
for bad in ["d", "s", ".3", "010", "<010.2f", "q", ".f", "05,", "3.2.1f", "z"]:
    try:
        print(bad, format(a, bad))
    except ValueError as e:
        print(e)
print(sum([Fraction(1, n) for n in range(1, 30)]), max(a, b, 0), min([a, b]), sorted([a, b, 0.1, 5, Fraction(1, 9)]))
x = Fraction(1)
for i in range(1, 12):
    x = (x + Fraction(i, i + 1)) * Fraction(2 * i + 1, i + 3) - Fraction(1, i)
print(x)
class Half(Fraction):
    def twice(self):
        return self * 2
h = Half(1, 2)
print(h, repr(h), h.twice(), type(h + 1).__name__, isinstance(h, Fraction), h == Fraction(1, 2))
print("%s %.3f %d" % (a, a, Fraction(7, 2)), f"{a} {a:.2f} {a!r}", str(a) + "x")
