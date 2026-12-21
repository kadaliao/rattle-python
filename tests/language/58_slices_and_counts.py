class A:
    def __init__(self, x): self.x = x
def f(a):
    for g in (lambda: a[1:], lambda: a[1], lambda: a[1:2:3], lambda: a[:]):
        try:
            print(g())
        except TypeError as e:
            print(e)
f(A(1))
a = A(2)
try:
    print(a[1:])
except TypeError as e:
    print(e)
try:
    print(a[1])
except TypeError as e:
    print(e)
try:
    a[1:] = 2
except TypeError as e:
    print(e)
try:
    del a[1:]
except TypeError as e:
    print(e)
try:
    print({}[[1]:])
except (KeyError, TypeError) as e:
    print(type(e).__name__)
for m, args in ({}.items, (1,)), ([].append, ()), ("a".upper, (2,)), ([].pop, (1, 2)), ("a".join, ()), ({}.get, ()), ([].clear, (1,)), (set().add, ()), ("a".split, (1, 2, 3)), (b"a".hex, (1, 2, 3)), ([].sort, (1,)), ({}.keys, (1, 2)), ([].index, ()), ("".startswith, ()), ("a".strip, ("a", "b")):
    try:
        print(m(*args))
    except TypeError as e:
        print("TypeError")
