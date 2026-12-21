import functools

class Doubled:
    def __set_name__(self, owner, name):
        self.name = "_" + name
    def __get__(self, obj, owner=None):
        return self if obj is None else getattr(obj, self.name, "unset")
    def __set__(self, obj, value):
        setattr(obj, self.name, value * 2)

class D:
    x = Doubled()
    def __init__(self, y):
        self.y = y

d = D(1)
print(d.x, d.y)
d.x = 4
print(d.x, vars(d), D.x.name)

class Typed:
    def __init__(self, kind):
        self.kind = kind
    def __set_name__(self, owner, name):
        self.name = name
    def __get__(self, obj, owner):
        if obj is None:
            return self
        return obj.__dict__[self.name]
    def __set__(self, obj, value):
        if not isinstance(value, self.kind):
            raise TypeError(f"{self.name} must be {self.kind.__name__}")
        obj.__dict__[self.name] = value

class Account:
    owner = Typed(str)
    amount = Typed(int)
    def __init__(self, owner, amount):
        self.owner = owner
        self.amount = amount
    def total(self):
        return self.amount + 1

a = Account("ann", 3)
print(a.total(), a.owner)
try:
    a.amount = "many"
except TypeError as e:
    print(e)

def shared(self, n=1):
    return self.v + n

class M:
    act = shared
    def __init__(self):
        self.v = 10

print(M().act(), M().act(5), M.act(M(), 2))

class Late:
    def __init__(self):
        self.v = 1
Late.more = shared
print(Late().more(2))

class Sub(Account):
    limit = Typed(int)
s = Sub("bob", 5)
s.limit = 9
print(s.limit, s.total())

class Cached:
    calls = 0
    @functools.cached_property
    def big(self):
        Cached.calls += 1
        return [1, 2]
c = Cached()
print(c.big, c.big is c.big, Cached.calls)

class Partial:
    def set(self, state, value):
        return state, value
    on = functools.partialmethod(set, "on")
print(Partial().on(3))
