class Animal:
    count = 0
    kind = "animal"

    def __init__(self, name, sound="..."):
        self.name = name
        self.sound = sound
        Animal.count += 1

    def speak(self):
        return self.name + " says " + self.sound

    def __str__(self):
        return "Animal(" + self.name + ")"

class Dog(Animal):
    kind = "dog"

    def __init__(self, name):
        super().__init__(name, "Woof")
        self.tricks = []

    def add_trick(self, trick):
        self.tricks.append(trick)
        return self

class Vec:
    def __init__(self, x, y):
        self.x = x
        self.y = y

    def __add__(self, other):
        return Vec(self.x + other.x, self.y + other.y)

    def __eq__(self, other):
        return self.x == other.x and self.y == other.y

    def __repr__(self):
        return f"Vec({self.x}, {self.y})"

    def __len__(self):
        return 2

    def __getitem__(self, i):
        return self.x if i == 0 else self.y

class Stack:
    def __init__(self):
        self.items = []

    def push(self, v):
        self.items.append(v)

    def pop(self):
        return self.items.pop()

    def __len__(self):
        return len(self.items)

    def __str__(self):
        return "Stack" + str(self.items)

a = Animal("Cat", "Meow")
d = Dog("Rex")
print(a.speak(), d.speak(), a, d)
print(str(a), a.kind, d.kind, Animal.kind, Dog.kind, Animal.count, d.count)
d.add_trick("sit").add_trick("roll")
d.name = "Max"
print(d.tricks, d.name, d.speak())
print(isinstance(d, Dog), isinstance(d, Animal), isinstance(a, Dog), isinstance(1, int), isinstance("s", str))
print(type(d).__name__, type(a).__name__)
v = Vec(1, 2) + Vec(3, 4)
print(v, repr(v), str(v), [v, Vec(0, 0)], v == Vec(4, 6), v == Vec(0, 0))
print(len(v), v[0], v[1], v.x * v.y)
s = Stack()
for i in range(3):
    s.push(i * 10)
print(len(s), s.pop(), len(s), s)
