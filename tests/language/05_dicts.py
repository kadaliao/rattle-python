d = {"a": 1, "b": 2}
d["c"] = 3
d["a"] += 10
print(d, len(d), d["a"], "b" in d, "z" in d, d.get("z", 0), d.get("a", 0))
for k in d:
    print(k, d[k], end=" ")
for k, v in d.items():
    print(k, v, end=" ")
print(sum(d.values()), list(d.keys()), list(d.values()), list(d.items()))
del d["b"]
d["b"] = 5
print(d, d.pop("a"), d.pop("q", -1), d, d == {"b": 5, "c": 3}, d != {"b": 5})
counts = {}
for w in "the cat and the dog and the bird".split():
    counts[w] = counts.get(w, 0) + 1
print(counts, sorted(counts.items(), key=lambda p: (-p[1], p[0])), max(counts, key=lambda w: counts[w]))
groups = {}
for n in range(10):
    if n % 3 not in groups:
        groups[n % 3] = []
    groups[n % 3].append(n)
print(groups)
for n in range(3):
    groups.setdefault(n * 2, []).append(100)
print(groups)
squares = {i: i * i for i in range(5) if i != 2}
print(squares, not squares, not {})
points = {(0, 1): "x", (2, 3): "y"}
points[(0, 1)] = "z"
print(points, (2, 3) in points, points[(2, 3)])
big = {}
for i in range(1000):
    big[i * 7919 % 1009] = i
for i in range(0, 1009, 2):
    if i in big:
        del big[i]
total = 0
for k, v in big.items():
    total += k * v
print(len(big), total)
names = {True: "yes", False: "no"}
print(names[1 > 0], names)
inner = {"x": {"y": 1}}
inner["x"]["z"] = 2
inner["x"]["y"] += 5
print(inner)
copy = d.copy()
copy.clear()
copy.update({"new": 1})
print(d, copy)
memo = {}
def fib(n):
    if n in memo:
        return memo[n]
    r = n if n < 2 else fib(n - 1) + fib(n - 2)
    memo[n] = r
    return r
print(fib(80), len(memo))
