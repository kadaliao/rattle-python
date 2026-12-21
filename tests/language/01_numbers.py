import math

def show(a, b):
    print(a + b, a - b, a * b, a // b, a % b, a / b)

show(7, 3)
show(-7, 3)
show(7, -3)
show(-7, -3)
show(0, 5)
show(9007199254740993, 3)

def show_floats(a, b):
    print(a + b, a - b, a * b, a // b, a % b, a / b)

show_floats(7.5, 2.0)
show_floats(-7.5, 2.0)
show_floats(7.5, -2.0)
show_floats(1.0, 0.1)
show_floats(1e300, 1e-10)
show_floats(-0.0, 3.0)

print(2 ** 10, 2 ** 62, (-3) ** 3, 2 ** -2, 2.0 ** 0.5, 1.5 ** 2, 10 ** 0)
print(7 & 3, 7 | 8, 6 ^ 3, ~5, 1 << 40, -17 >> 2, 1 << 0, 255 >> 70)
print(True + True, True & False, True | False, True ^ True, True & 3, -True, 3 * False)
print(1 < 2 < 3, 1 < 3 < 2, 3 > 2 >= 2, 1 == 1.0, 9007199254740993 == 9007199254740992.0, 2 < 2.5, 2.5 < 2)
print(9007199254740993 > 9007199254740992.0, 0.5 >= True, True == 1, False < True)
print(abs(-5), abs(-2.5), abs(5 - 9), min(3, 1, 2), max(3, 1, 2), min(2.5, 1.5), max(1, 2))
print(int(3.99), int(-3.99), int("42"), int(" -1_000 "), int(True), float(3), float("2.5"), float("1e3"))
print(round(2.5), round(3.5), round(-2.5), round(2.675, 2), round(1.005, 2), round(1234.5678, 1), round(7))
print(divmod(17, 5), divmod(-17, 5), divmod(7.5, 2.0), pow(3, 4), pow(3, 200, 1000007), pow(-3, 3, 7))
print(math.sqrt(2), math.pi, math.floor(-2.5), math.ceil(2.1), math.floor(7), math.gcd(12, 18), math.isqrt(99))
print(math.factorial(10), math.fabs(-3), math.hypot(3, 4), math.trunc(-2.7), math.inf, -math.inf)
print(math.sin(0.0), math.cos(0.0), math.exp(0), math.log(1), math.log2(8), math.log10(1000), math.atan2(0.0, 1.0))
print(1e16, 1e15, 123456789012345680.0, 0.0001, 0.00001, 1.5e-7, 1e100, 100.0, 0.1 + 0.2, 1 / 3)
print(5 % 3 * 2 + 1 - 4 // 3, (1 + 2) * 3, 2 * (3 + 4) * 5, 10 - (3 - 2), 10 - 3 - 2, 100 / 10 / 2, 100 / (10 / 2))
print(-2 ** 2, (-2) ** 2, 2 ** 3 ** 2, -7 // 2, -(7 // 2), not 1 == 2, not (1 == 1))
x = 10
x += 5
x -= 3
x *= 2
x //= 5
x %= 3
x **= 4
x <<= 3
x >>= 1
x |= 1
x &= 7
x ^= 2
print(x)
y = 10.0
y /= 4
y += 1
y -= 0.5
y *= 2
y //= 1
y **= 2
print(y)
print(9007199254740993 / 10, 900719925474099.25, 1.0 // 0.1, 4503599627370497.5, 0.1 + 0.7, 5e-324, 1.7976931348623157e308)
print(f"{0.125:.2f} {2.5:.0f} {3.5:.0f} {0.375:.2f} {1e22:.1f} {-0.001:.1f}", round(0.125, 2), round(0.375, 2), round(-0.4))
