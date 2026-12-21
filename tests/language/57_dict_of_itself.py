# Keys whose hash, comparison or message looks at the dict that they are for
d = {1: 1}
for step in (lambda: d.__delitem__(d), lambda: d.__setitem__(d, 1), lambda: d.pop(d), lambda: d.pop(d, 1), lambda: d.setdefault(d, 1), lambda: {1, 2}.discard(d)):
    try:
        step()
    except TypeError as e:
        print("TypeError")
try:
    del d[d]
except TypeError as e:
    print("TypeError")
class Key:
    def __init__(self, x):
        self.x = x
    def __hash__(self):
        return len(known) * 0 + 5
    def __eq__(self, other):
        return len(known) >= 0 and self.x == other.x
known = {}
for i in range(5):
    known[Key(i % 3)] = i
print([k.x for k in known], list(known.values()), known.pop(Key(1)), Key(2) in known, known.get(Key(7)))
del known[Key(2)]
known.setdefault(Key(9), 4)
print([(k.x, v) for k, v in known.items()])
s = set()
class Item(Key):
    def __hash__(self):
        return len(s) * 0 + 3
for i in range(4):
    s.add(Item(i % 2))
print(len(s), Item(1) in s)
