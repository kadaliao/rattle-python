a = 17
b = 5
print(a + b, a - b, a * b)
print(a / b)
print(a // b, a % b)
print(-a // b, -a % b, a // -b, a % -b)
print(a ** 2, 2 ** 10, 2.0 ** 3)
print(7 / 2, 7.0 // 2, 7.5 % 2, 6 / 3)
print(1 + 2 * 3, (1 + 2) * 3, 10 - 4 - 3, 2 ** 3 ** 2, -2 ** 2)
print(1.5 + 2, 3 * 0.5, 10 - 2.5, 1 + 2.0)
print(1 < 2, 2 <= 2, 3 > 4, 3 >= 4, 1 == 1, 1 != 1)
print(1 < 2 < 3, 1 < 3 < 2, 5 >= 5 > 4, 1 == 1.0)
print(True and False, True or False, not True, not 0)
print(0 or 5, 3 and 0, 2 and 7, None or "x")
x = 10
x += 5
print(x)
x -= 3
print(x)
x *= 2
print(x)
x //= 5
print(x)
x **= 2
print(x)
x %= 7
print(x)
x /= 2
print(x)
print(abs(-3), abs(2.5), abs(-0.5), min(3, 1, 2), max(3, 1, 2))
print(divmod(17, 5), round(3.7), round(2.3), round(3.14159, 2))
print(int("42") + 1, float("2.5") * 2, int(3.9), int(-3.9), str(12) + "3")
print(float(3), int(True), 1 + True)
print(bool(0), bool(1), bool(""), bool("a"), bool([]), bool([0]), bool(None), bool(0.0))
print(1 is None, None is None, 1 is not None)
print(10 if a > b else 20, "big" if a > 100 else "small")
print(type(1).__name__, type(1.5).__name__, type("s").__name__, type(True).__name__)
print(type(None).__name__, type([]).__name__, type(()).__name__, type({}).__name__)
print(f"{a / b:.2f} {1 / 3:.3f} {2.5:.1f} {a}")
print(100000 * 100000, 1000000007 % 1000, -7 // 2, -7 % 2, 7 // -2)
print(0.1 + 0.4, 1.0, 100.0, 2.5e0, 1 / 4)
