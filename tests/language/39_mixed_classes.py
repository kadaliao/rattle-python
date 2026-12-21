class P:
    kind = "p"
    def __init__(self, x, y):
        self.x = x
        self.y = y
    def area(self): return self.x * self.y
    def __repr__(self): return f"P({self.x}, {self.y})"
class C:
    kind = "c"
    def __init__(self, r):
        self.r = r
    def area(self): return self.r * self.r * 3.0
    def __eq__(self, other): return isinstance(other, C) and other.r == self.r
    def __hash__(self): return hash(self.r)
    def __len__(self): return int(self.r)
class E:
    def __init__(self): self.name = "e"
    def area(self): return 0
    def only(self): return "only"
    def __add__(self, o): return ("E+", o)
    def __radd__(self, o): return ("+E", o)

shapes = [P(1, 2), C(3.0), E(), C(0.0)]
total = 0
for s in shapes:
    total += s.area()
    print(s.kind if not isinstance(s, E) else "-", type(s).__name__, s.area(), bool(s))
print(total)
for s in shapes:
    for t in shapes:
        print(s == t, s != t, s is t, end=" ")
print()
for s in shapes:
    try:
        print(s.r)
    except AttributeError as e:
        print("err", e)
    try:
        print(s.name)
    except AttributeError as e:
        print("err", e)
    try:
        print(s.only())
    except AttributeError as e:
        print("err", e)
    try:
        print(s.nothing)
    except AttributeError as e:
        print("err", e)
    try:
        print(len(s))
    except TypeError as e:
        print("err", e)
    try:
        print(s + 1)
    except TypeError as e:
        print("err", e)
    try:
        print((1 + s)[0])
    except TypeError as e:
        print("err", e)
    try:
        print(s.x)
    except AttributeError as e:
        print("err", e)
print(shapes[0], repr(shapes[0]), str(shapes[1])[:12], hash(shapes[1]) == hash(3.0))
d = {shapes[1]: 1, shapes[2]: 2}
print(d[C(3.0)], shapes[2] in d, C(5.0) in d)
class Q(P):
    def area(self): return -super().area()
shapes.append(Q(5, 6))
print(shapes[-1].area(), Q.__mro__[1].__name__, [c.__name__ for c in Q.__mro__], P.__bases__, isinstance(shapes[-1], P), isinstance(shapes[1], (P, E)))
shapes[0].tag = 5
try:
    print(shapes[0].tag, shapes[1].tag)
except AttributeError as e:
    print(e)
print([x.__class__.__name__ for x in shapes])
print(sorted(shapes, key=lambda s: s.area())[0])
