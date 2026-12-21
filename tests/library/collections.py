from collections import deque, defaultdict, OrderedDict, Counter, namedtuple, ChainMap, UserDict, UserList, UserString
import collections
d = deque([1, 2, 3], maxlen=4)
d.append(4); d.append(5); d.appendleft(0)
print(d, len(d), d.maxlen, d[0], d[-1], list(reversed(d)))
d.rotate(1); print(d); d.rotate(-2); print(d)
print(d.pop(), d.popleft(), d)
try:
    deque().pop()
except IndexError as e:
    print("IndexError", e)
d = deque("abc"); d.extend("de"); d.extendleft("xy"); print(d, "a" in d, d.index("a"), d.count("a"))
d.insert(2, "Q"); d.remove("b"); print(d, d == deque(d), d + deque("z"), d * 2)
del d[0]; d[0] = "zz"; print(d); d.reverse(); print(d); d.clear(); print(d, bool(d))
for x in deque([1, 2, 3]): print(x, end=" ")
print()
dd = defaultdict(list)
for k, v in [("a", 1), ("b", 2), ("a", 3)]: dd[k].append(v)
print(dd, dict(dd), dd["zz"], len(dd), isinstance(dd, dict), isinstance(dd, defaultdict), type(dd))
cnt = defaultdict(int)
for c in "hello world": cnt[c] += 1
print(sorted(cnt.items()), cnt.get("q"), "q" in cnt)
nested = defaultdict(lambda: defaultdict(int))
nested["a"]["b"] += 2; nested["a"]["c"] += 1
print({k: dict(v) for k, v in nested.items()})
try:
    defaultdict(None)["x"]
except KeyError as e:
    print("KeyError", e)
od = OrderedDict([("a", 1), ("b", 2), ("c", 3)])
od.move_to_end("a"); print(od, list(od)); od.move_to_end("c", last=False); print(od)
print(od.popitem(last=False), od.popitem(), od, OrderedDict(a=1) == {"a": 1}, OrderedDict([("a", 1), ("b", 2)]) == OrderedDict([("b", 2), ("a", 1)]))
c = Counter("abracadabra")
print(c, c.most_common(2), c["z"], c.total(), sorted(c.elements()))
c.update("aaa"); c.subtract({"b": 5}); print(c, +c, -c, c + Counter("ab"), c - Counter("a"), c & Counter("abc"), c | Counter("zzz"))
print(Counter(a=3, b=1) == Counter(b=1, a=3), Counter(), Counter([3, 1, 3]).most_common())
P = namedtuple("P", "x y")
p = P(1, y=2)
print(p, p.x, p.y, p[0], p == (1, 2), p._asdict(), p._replace(x=5), P._fields, P._make([7, 8]), len(p), tuple(p), hash(p) == hash((1, 2)))
x, y = p; print(x, y, isinstance(p, tuple), sorted([P(2, 1), P(1, 5)]))
try:
    P(1)
except TypeError as e:
    print(e)
try:
    P(1, 2, 3)
except TypeError as e:
    print(e)
try:
    p.x = 3
except AttributeError as e:
    print("AttributeError")
Q = namedtuple("Q", ["a", "b", "c"], defaults=[0, None]); print(Q(1), Q(1, 2), Q._field_defaults)
class R(namedtuple("R", "w h")):
    __slots__ = ()
    @property
    def area(self): return self.w * self.h
    def __str__(self): return f"R<{self.w}x{self.h}>"
r = R(3, 4); print(r, repr(r), r.area, r + (5,))
cm = ChainMap({"a": 1}, {"a": 2, "b": 3}); print(cm["a"], cm["b"], dict(cm), len(cm), cm); cm["c"] = 9; print(cm.maps)
class U(UserDict):
    def __setitem__(self, k, v): super().__setitem__(k, v * 2)
u = U(a=1); u["b"] = 2; print(u, len(u), "a" in u, list(u.items()))
print(UserList([1, 2]) + [3], UserString("abc").upper(), collections.abc.Mapping.__name__)
