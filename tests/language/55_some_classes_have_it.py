# The base class and a class below it both have objects, and only the class below has the method.
class A:
    def __init__(self, x):
        self.x = x

class Equal(A):
    def __eq__(self, other):
        return isinstance(other, A) and self.x == other.x
    def __hash__(self):
        return hash(self.x)

class Sized(A):
    def __len__(self):
        return self.x

class Ordered(Sized):
    def __lt__(self, other):
        return self.x < other.x
    def __add__(self, other):
        return Ordered(self.x + other.x)
    def __contains__(self, x):
        return x == self.x
    def __getitem__(self, i):
        return self.x * i
    def __call__(self):
        return -self.x
    def __neg__(self):
        return Ordered(-self.x)
    def __iter__(self):
        return iter([self.x])

def show(a, b):
    out = []
    for f in (lambda: a == b, lambda: a != b, lambda: bool(a), lambda: a < b, lambda: b > a, lambda: (a + b).x, lambda: 3 in a, lambda: a[2],
              lambda: a(), lambda: (-a).x, lambda: len(a), lambda: list(a), lambda: hash(a) == hash(b), lambda: not a, lambda: 1 if a and b else 2):
        try:
            out.append(f())
        except TypeError as e:
            out.append(str(e))
    print(type(a).__name__, type(b).__name__, out)

def straight(a, b):
    try:
        print(a == b, a != b, "yes" if a else "no", not b, a in [b], [a].count(b))
        print(a < b)
        print((a + b).x, 3 in a, a[2], a(), (-a).x, len(a), list(a))
    except TypeError as e:
        print(e)

items = [A(3), A(0), Equal(3), Sized(0), Sized(2), Ordered(3), Ordered(4)]
for a in items:
    for b in items:
        show(a, b)
        straight(a, b)
print({Equal(1): 2}[Equal(1)], len({A(1), A(1)}), len({Equal(1), Equal(1)}), sorted([Ordered(3), Ordered(1)])[0].x)
