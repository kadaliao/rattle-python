import decimal
from decimal import Decimal, getcontext, setcontext, localcontext, Context, ROUND_HALF_UP
import math

class Money(Decimal):
    def __new__(cls, value="0", currency="EUR"):
        self = super().__new__(cls, value)
        self.currency = currency
        return self
    def show(self):
        return f"{self:.2f} {self.currency}"

m = Money("12.345", "USD")
print(m, repr(m), m.show(), m + 1, type(m + 1).__name__, isinstance(m, Decimal), m.currency)
print(m == Decimal("12.345"), m < 13, 13 > m, m * m, -m, abs(m), hash(m) == hash(Decimal("12.345")), Decimal(m), float(m), int(m))
print(m.quantize(Decimal("0.1")), m.sqrt(), m.as_tuple(), round(m, 1), round(m), sorted([m, Decimal(3), Money(5)]))
print(type(m) is Money, type(Decimal(m)) is Decimal, type(Decimal(1)))

class Plain(Decimal):
    pass
p = Plain("1.5")
print(p, type(p).__name__, p + p, Plain.from_float(2.5), type(Plain.from_float(2.5)).__name__)

d = Decimal("3.7")
print(math.floor(d), math.ceil(d), math.trunc(d), math.sqrt(Decimal(4)), divmod(d, 1), d.__floor__())
f = d.quantize
print(f(Decimal(1)), Decimal.quantize(d, Decimal(1)), Decimal.sqrt(Decimal(9)), Decimal.__add__(d, d))
print(d.real, d.imag, d.conjugate(), complex(d), d.as_integer_ratio(), d.numerator if hasattr(d, "numerator") else "none")
print([str(x) for x in map(Decimal, ["1", "2.50", "-0", "NaN"])], sum(map(Decimal, range(5))))
s = {Decimal(1), Decimal("1.0"), 1, 1.0, Decimal(2)}
print(len(s), Decimal("1.0") in s, 2 in s, {Decimal("0.5"): "half"}[0.5])

ctx = getcontext()
ctx.prec = 6
print(ctx.prec, getcontext() is ctx, Decimal(1) / 7)
c2 = Context(prec=4, rounding=ROUND_HALF_UP)
print(c2.divide(Decimal(1), Decimal(7)), c2.create_decimal("3.14159"), c2)
with localcontext(c2) as c3:
    print(c3 is c2, Decimal(2) / 3, getcontext() is c3)
    c3.prec = 2
print(Decimal(2) / 3, c2.prec)
setcontext(c2)
print(getcontext() is c2, Decimal(2) / 3)
setcontext(decimal.DefaultContext)
print(getcontext() is decimal.DefaultContext, getcontext())
ctx = getcontext()
ctx.clear_flags()
print(ctx.flags[decimal.Inexact], Decimal(1) / 3, ctx.flags[decimal.Inexact])
ctx.traps[decimal.Inexact] = True
try:
    Decimal(1) / 3
except decimal.Inexact as e:
    print("inexact", e, type(e).__mro__[1].__name__)
ctx.traps[decimal.Inexact] = False
for text, kind in [("abc", decimal.InvalidOperation), ("1", decimal.DivisionByZero)]:
    try:
        Decimal(text) / 0
    except kind as e:
        print(type(e).__name__, e.args)
try:
    Decimal(1) / 0
except ArithmeticError as e:
    print(isinstance(e, ZeroDivisionError), isinstance(e, decimal.DecimalException))
print([k.__name__ for k, v in ctx.traps.items() if v], len(ctx.flags), decimal.Inexact in ctx.flags)
print(ctx.flags)
ctx.prec += 5
print(ctx, ctx.copy().prec, ctx.Etiny(), ctx.Etop())
t = Decimal("-1.20").as_tuple()
print(t.sign, t.digits, t.exponent, t[1], len(t), t == (1, (1, 2, 0), -2), Decimal(t), t._replace(sign=0))
sign, digits, exp = Decimal("5e3").as_tuple()
print(sign, digits, exp)
print("%s %.3f %d %r" % (Decimal("1.5"), Decimal("1.5"), Decimal("7.9"), Decimal("1")))
print("{:>10}|{:<10}|{:^10}|{:010.3f}|{:,}".format(Decimal("1.5"), Decimal("1.5"), Decimal("1.5"), Decimal("1.5"), Decimal("1234567.891")))
print(min(Decimal(1), 2, Decimal("0.5")), max([Decimal(1), 3, 2.5]), Decimal("Infinity") > 10 ** 18, Decimal("-inf") < 0)
print(bool(Decimal(0)), bool(Decimal("0.1")), not Decimal("0.00"), Decimal(5) if Decimal(5) else 0)
x = Decimal(10)
x += 1; x -= Decimal("0.5"); x *= 2; x /= 3; x //= 2; x **= 2; x %= 4
print(x)
print(Decimal(2) ** 100, Decimal(2) ** -3, 2 ** Decimal(3), Decimal(2) ** Decimal("0.5"), pow(Decimal(3), 4, 5))
print(Decimal.from_float(0.1), Decimal(0.5), Decimal((0, (1, 2, 3), -2)), Decimal([1, [4, 5], 1]), Decimal(True))
print(decimal.MAX_PREC, decimal.MIN_ETINY, decimal.__version__, decimal.ROUND_DOWN)
