from fractions import Fraction
def fib(n):
    a, b = Fraction(0), Fraction(1)
    for _ in range(n):
        a, b = b, a + b
    return a, b
for n in [10, 50, 90, 92, 93, 95, 150, 200, 1000, 3000]:
    a, b = fib(n)
    x = a / b
    print(n, x == a / b, str(x)[:30], str(a * 12345678901 / (b * 98765432109))[-30:])
two = Fraction(2)
for i in range(30, 200, 7):
    for j in range(30, 200, 11):
        x = (two ** i - 1) / (two ** j - 1)
        y = (two ** i * Fraction(3) ** 40) / (two ** j * Fraction(3) ** 20 + two ** 30)
        print(i, j, x if (i + j) % 5 == 0 else x.denominator, y)
