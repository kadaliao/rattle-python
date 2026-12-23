# What comes out of an operator with a number and a value that isn't known, while the program has classes with
# operators of their own
import fractions, pathlib, random

def half(x):
    return 1.0 / x

def times(x):
    return 2.0 * x

def under(a, b):
    return a / b

print(half(4), half(True), half(fractions.Fraction(1, 3)))
print(times(3), times(fractions.Fraction(1, 2)))
print(under(pathlib.PurePosixPath("a"), "b"), under("a", pathlib.PurePosixPath("b")), under(7, 2), under(fractions.Fraction(1, 2), 3))
for f, args in ((half, (pathlib.PurePosixPath("a"),)), (half, ("x",)), (times, ([1],)), (under, (2, "a"))):
    try:
        print(f(*args))
    except TypeError as e:
        print(e)

class Meters:
    def __init__(self, n):
        self.n = n
    def __rmul__(self, other):
        return f"{other * self.n} m"
    def __rtruediv__(self, other):
        return f"{other / self.n} per m"

print(times(Meters(4)), half(Meters(4)))

# After a branch that always leaves, nothing counts any more.
def pick(n, stop=None):
    if stop is None:
        return n + 1
    n = str(stop)
    return n

print(pick(3), pick(4) * 2)
random.seed(5)
numbers = [random.randrange(100) for _ in range(5)]
print(numbers, sum(numbers), random.randrange(5, 10), random.randrange(0, 100, 7), random.randrange(10, None))
