import weakref

# A float with a proxy gives what it gives with the object of the proxy.
class Money:
    def __init__(self, n):
        self.n = n

    def __mul__(self, other):
        return Money(self.n * other)

    __rmul__ = __mul__

    def __add__(self, other):
        return f"{self.n} + {other}"

    def __radd__(self, other):
        return f"{other} + {self.n}"

    def __sub__(self, other):
        return ("sub", self.n, other)

    def __rsub__(self, other):
        return ("rsub", other, self.n)

    def __truediv__(self, other):
        return ["div", self.n, other]

    def __rtruediv__(self, other):
        return ["rdiv", other, self.n]

class Weight(float):
    pass

class Plain:
    pass

def try_all(x, y):
    for f in (lambda: x * y, lambda: y * x, lambda: x + y, lambda: y + x,
              lambda: x - y, lambda: y - x, lambda: x / y, lambda: y / x):
        try:
            r = f()
            print(type(r).__name__, r.n if isinstance(r, Money) else r)
        except TypeError as e:
            print("TypeError")

def scaled(x):
    return 2.5 * x, x * 2.5, 0.5 + x, x + 0.5, 1.0 - x, x - 1.0, 1.0 / x, x / 2.0

m, w, p = Money(4), Weight(1.5), Plain()
for ob in (m, w, p):
    try_all(1.5, weakref.proxy(ob))
    try_all(3, weakref.proxy(ob))

for r in scaled(weakref.proxy(m)):
    print(type(r).__name__, r.n if isinstance(r, Money) else r)
print(scaled(weakref.proxy(w)))
print(scaled(4), scaled(0.25))
