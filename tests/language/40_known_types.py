# Types that stay known where a part of an expression is only known when the program runs
import sys


class V:
    def __init__(self, x, *rest, scale=1, **more):
        self.x = x * scale
        self.rest = rest
        self.more = more

    def __repr__(self):
        return f"V({self.x}, {self.rest}, {sorted(self.more.items())})"


V.ORIGIN = V(0)
V.count = 0


def pick(i):
    return [1, 2.5, "s", [1, 2], None, 10**30, True][i]


def kinds(*args, **kwargs):
    return V(*args, **kwargs)


def show(f, *args, **kw):
    try:
        print(f(*args, **kw))
    except (TypeError, ZeroDivisionError, IndexError, OverflowError) as e:
        print(type(e).__name__, e)


def two(a, b=5, /, c=6, *, d=7):
    return a, b, c, d


print(V.ORIGIN, V.count)
V.count += 3
print(V.count, V(1).count)
print(kinds(1, 2, 3, scale=2, z=1))
show(kinds)
show(kinds, 1, x=2)
show(two, 1, 2, 3, 4)
show(two, *[1, 2], **{"c": 3, "d": 4})
show(two, *[1, 2], **{"b": 3})
show(two, **{"c": 3})
t = [1, 2]
print(two(0, *t), two(*t, d=8), two(*t, *t[:1]))

xs = [1.5, 2.5, 3.5]
for i in range(7):
    show(lambda i: 2.0 * pick(i), i)
    show(lambda i: pick(i) - 0.5, i)
    show(lambda i: 1.0 / pick(i), i)
    show(lambda i: pick(i) / 4, i)
    show(lambda i: 7 / pick(i), i)
    show(lambda i: pick(i) / pick(i), i)
    show(lambda i: xs[pick(i)], i)
    show(lambda i: "abc"[pick(i)], i)
print(1.5 / pick(0) + pick(1), pick(5) / 3.0 > 1e29)
try:
    print(1.0 / (pick(0) - 1))
except ZeroDivisionError as e:
    print(e)


def fill(i, v):
    ys = [0, 0, 0]
    ys[pick(i)] = v
    ys.pop(pick(i))
    return ys


show(fill, 0, 9)
show(fill, 6, 9)
show(fill, 2, 9)
last = None


class Node:
    def __init__(self, v):
        self.v = v
        self.next = None

    def tail(self):
        n = self
        while n.next:
            n = n.next
        return n


head = Node(1)
for i in range(3):
    head.tail().next = Node(i * 2)
total = 0
n = head
while n is not None:
    total += n.v
    last = n
    n = n.next
print(total, last.v, list({"a": 1, "b": 2}.values()), list({"a": [1.0]}.items()))
