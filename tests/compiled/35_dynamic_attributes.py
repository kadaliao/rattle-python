class Bag:
    def __init__(self):
        self.a = 1
class Other:
    def __init__(self):
        self.b = {"k": [1]}
        self.t = ({"x": 1}, 2)
def fill(o, names):
    for i, n in enumerate(names):
        setattr(o, n, i * 10)
b = Bag(); o = Other()
things = [b, o]
for t in things:
    fill(t, ["p", "q", "a"])
print(b.p, b.q, b.a, o.p, sorted(vars(o)))
o.b["z"] = [2]
d = getattr(o, "b"); d["new"] = 3
print(o.b, len(o.b), hasattr(o, "zz"), hasattr(o, "q"))
print(things[1].t, getattr(things[1], "t")[0] is o.t[0])
try:
    print(b.nothing)
except AttributeError as e:
    print(e)
