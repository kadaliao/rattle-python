import math

numbers = [0.0, -0.0, 1.0, -1.0, 0.1, 2.0, 1024.0, 1e300, 1.7976931348623157e308, 5e-324, 2.2250738585072014e-308, -3.75,
           2.225073858507201e-308, math.inf, -math.inf, math.nan]
for x in numbers:
    print(x, math.ulp(x), math.nextafter(x, math.inf), math.nextafter(x, -math.inf), math.nextafter(x, 0.0))
print(math.nextafter(1.0, 2.0, steps=3), math.nextafter(1, 1), math.nextafter(1.0, math.nan))
for x, y in ((5, 3), (4, 3), (-5, 3), (5.5, 2), (1e300, 7), (3, math.inf), (1.5, 1), (2.5, 1), (0.0, 1), (-0.0, 1)):
    print(x, y, math.remainder(x, y))
for x, y in ((1, 0), (math.inf, 1)):
    try:
        print(math.remainder(x, y))
    except ValueError as e:
        print(type(e).__name__)
print([math.exp2(x) for x in (0, 1, 10, -1, 0.5, -1074, 1023, math.inf, -math.inf)])
try:
    math.exp2(1024)
except OverflowError as e:
    print(e)
