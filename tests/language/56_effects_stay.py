# What a value is may be known without working it out, but the program still has to do that.
class A:
    kind = "a"
    @staticmethod
    def hello():
        return "hello"
    @classmethod
    def named(cls):
        return cls.__name__
class B:
    pass
def make():
    print("made")
    return A()
def number():
    print("number")
    return 1
def nothing():
    print("nothing")
def the_class():
    print("the class")
    return A
def the_function():
    print("the function")
    return number
print(type(make()).__name__)
print(type(make()) is A, type(make()) == B)
print(type(number()).__name__, type(number()) is int)
print(isinstance(make(), A), isinstance(number(), int), isinstance(number(), str), isinstance(make(), B))
print(callable(make()), callable(number()), callable(the_class()))
print(nothing() is None, nothing() == None, nothing() is not None)
print(make().kind, make().hello(), make().named(), make().__class__.__name__)
print(the_class().kind, the_class()().kind, the_class().hello(), the_class().__name__)
print(the_function()())
print([nothing(), nothing()], (nothing(), 1), bool(nothing()), str(nothing()), not nothing())
x = nothing() or number()
y = nothing() and number()
print(x, y, len((number(), number())), hasattr(make(), "kind"), hasattr(number(), "x"), hash(nothing()) == hash(None))
def unpack():
    try:
        a, b = (number(), number(), number())
    except ValueError as e:
        print(e)
    try:
        a, b = make()
    except TypeError as e:
        print(e)
    try:
        number()()
    except TypeError as e:
        print(e)
    try:
        number()[number()]
    except TypeError as e:
        print(e)
    try:
        number().x
    except AttributeError as e:
        print(e)
    try:
        for i in number():
            pass
    except TypeError as e:
        print(e)
    try:
        number() + "a"
    except TypeError as e:
        print(e)
    try:
        number() < nothing()
    except TypeError as e:
        print(e)
    try:
        -nothing()
    except TypeError as e:
        print(e)
    try:
        len(number())
    except TypeError as e:
        print(e)
    try:
        number() in number()
    except TypeError as e:
        print(e)
unpack()
