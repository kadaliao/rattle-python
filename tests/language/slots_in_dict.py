# A class's __dict__ has its slots, which a class decorator may take out to make the class again, as six does.
class Meta(type):
    pass

def add_metaclass(metaclass):
    def wrapper(cls):
        names = cls.__dict__.copy()
        for slot in names.get("__slots__", ()):
            names.pop(slot)
        names.pop("__dict__", None)
        names.pop("__weakref__", None)
        return metaclass(cls.__name__, cls.__bases__, names)
    return wrapper

@add_metaclass(Meta)
class Point:
    __slots__ = ["x", "y"]

    def __init__(self, x, y):
        self.x, self.y = x, y

    def total(self):
        return self.x + self.y

p = Point(2, 3)
print(type(Point).__name__, p.total(), sorted(k for k in Point.__dict__ if not k.startswith("__")))
