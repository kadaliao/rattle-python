from enum import Enum, IntEnum, Flag, IntFlag, auto, unique, StrEnum
class Color(Enum):
    RED = 1
    GREEN = 2
    BLUE = 3
    CRIMSON = 1
print(Color.RED, repr(Color.RED), Color.RED.name, Color.RED.value, Color(2), Color["BLUE"], Color.CRIMSON is Color.RED)
print(list(Color), len(Color), Color.RED in Color, Color.RED == Color.GREEN, Color.RED != Color.GREEN, isinstance(Color.RED, Color))
print({Color.RED: "r"}[Color.RED], hash(Color.RED) == hash(Color.RED), Color.__members__.keys())
try:
    Color(9)
except ValueError as e: print(e)
try:
    Color["NOPE"]
except KeyError as e: print("KeyError", e)
try:
    Color.RED = 5
except AttributeError as e: print("AttributeError", e)
class N(IntEnum):
    A = 1
    B = auto()
    C = auto()
print(N.A + 1, N.B, repr(N.C), N.A < N.B, sorted([N.C, N.A]), N(3), int(N.B), f"{N.B}", N.B == 2, [10, 20, 30][N.B])
class S(StrEnum):
    X = auto()
    Y = "yy"
print(S.X, S.Y, S.Y == "yy", S.X.upper(), repr(S.X))
class F(Flag):
    R = auto()
    W = auto()
    X = auto()
    RW = R | W
print(F.R | F.X, F.RW, F.R in F.RW, F.R & F.W, bool(F.R & F.W), ~F.R, F.RW.value, repr(F.R | F.X), F(0))
class IF(IntFlag):
    A = 1
    B = 2
print(IF.A | IF.B, IF.A | 8, IF.A + 1, repr(IF.A | IF.B), IF.A & 3)
class Planet(Enum):
    EARTH = (5.97, 6.37)
    MARS = (0.64, 3.39)
    def __init__(self, mass, radius): self.mass = mass; self.radius = radius
    @property
    def ratio(self): return round(self.mass / self.radius, 3)
    @classmethod
    def first(cls): return next(iter(cls))
    @staticmethod
    def hi(): return "hi"
    def __str__(self): return "P:" + self.name
print(Planet.EARTH.mass, Planet.MARS.ratio, Planet.first(), Planet.hi(), Planet.EARTH)
try:
    @unique
    class Dup(Enum): A = 1; B = 1
except ValueError as e: print(e)
Animal = Enum("Animal", "CAT DOG"); print(Animal.DOG, list(Animal), Animal.CAT.value)
class T(Enum):
    def _generate_next_value_(name, start, count, last): return name.lower()
    ONE = auto()
    TWO = auto()
print([m.value for m in T])
class Op(Enum):
    PLUS = "+"
    @classmethod
    def _missing_(cls, value): return cls.PLUS
print(Op("zzz"))
