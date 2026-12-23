import pickle, copy, operator, itertools, collections
class S:
    def __init__(self, n): self.n = n
    def __getitem__(self, i):
        if i >= self.n: raise IndexError
        return i * i
    def __len__(self): return self.n
def mk():
    d = {"a": 1, "b": 2, "c": 3}
    yield "list", iter([1, 2, 3, 4])
    yield "tuple", iter((1, "x", 3.5))
    yield "str", iter("h\xe9llo")
    yield "range", iter(range(0, 10, 3))
    yield "keys", iter(d); yield "vals", iter(d.values()); yield "items", iter(d.items())
    yield "bytes", iter(b"abc")
    yield "rev", reversed([1, 2, 3]); yield "revr", reversed(range(5)); yield "revd", reversed(d)
    yield "enum", enumerate("abcd", 5); yield "zip", zip([1, 2, 3], "abc"); yield "map", map(operator.neg, [1, 2, 3])
    yield "filter", filter(None, [0, 1, 2, 0, 3]); yield "seq", iter(S(5))
    yield "deque", iter(collections.deque([1, 2, 3]))
    yield "set", iter({1, 2, 3}); yield "bytearray", iter(bytearray(b"xyz"))
l = [1, 2]
it = iter(l)
list(it)
l.append(3)
print(list(it), next(it, "end"))
d = {1: 1}
it = iter(d)
list(it)
d[2] = 2
print(list(it))
s = {1}
it = iter(s)
list(it)
s.add(2)
print(list(it))
d = {1: 1, 2: 2}
it = iter(d)
next(it)
d[3] = 3
print(operator.length_hint(it))
try: next(it)
except RuntimeError as e: print(e)
it = reversed({1: 1, 2: 2}.items())
print(next(it), operator.length_hint(it), list(it))
print(operator.length_hint(itertools.repeat(1, 5)), operator.length_hint(iter(int, 1), 7))
print([1 for [a, b] in [[1, 2]]], f"{1+2 = # c
 }", OD := collections.OrderedDict.fromkeys("ab"))
try: print([1 for [l[0], l] in [[1, 2]]])
except UnboundLocalError as e: print("ule")
