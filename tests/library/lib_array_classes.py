import array, copy, pickle, weakref
class A(array.array): pass
class B(array.array):
    def __init__(self, typecode, newarg=None):
        array.array.__init__(self)
a = A('i', [1, 2, 3])
a.x = 5
print(a, a[1], len(a), a.typecode, type(a).__name__, a + array.array('i', [9]))
b = B('b', newarg=1)
print(len(b), b.typecode)
for p in (1, 2, 4):
    c = pickle.loads(pickle.dumps(a, p)); print(type(c).__name__, list(c), c.x)
c = copy.copy(a)
print(list(c), c == a)
q = array.array('d', [1.5])
w = weakref.proxy(q)
print(len(w))
del q
try: len(w)
except ReferenceError as e: print(e)
i = iter(a)
next(i)
d = pickle.dumps((i, a))
it, l = pickle.loads(d)
l.append(7)
r = reversed(a)
next(r)
l[0] = 8
print(list(it))
print(iter([1, 2]).__reduce__()[1:], array.array[int])
try: array.array('i', array.array('u', 'ab'))
except TypeError as e: print(e)
try: raise TabError("x")
except IndentationError as e: print(type(e), e)
