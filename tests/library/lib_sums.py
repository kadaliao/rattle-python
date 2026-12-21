f: list[float] = [0.5, -1.5, 1e-7]
g: list[float] = [0.1] * 7
print(sum(f), sum(f, 0.0), sum(f, 0), sum(sorted(f)), sum(sorted(f), 0.0), sum(g), sum(g, 0.0), sum(g, 1), sum(g, 1.5), sum(tuple(g)))
print(sum(x for x in g), sum([x for x in g], 0.0), sum((x for x in g), 0.0), sum(x * 2 for x in f))
def h(x):
    print(sum(x), sum(x, 0.0), sum(x, 1), sum(sorted(x)), sum(sorted(x), 0.0), sum(v for v in x), sum((v for v in x), 0.5))
h(f); h(g); h([1, 0.1, 0.1, 0.1, 2]); h([0.1, True, 3, 0.1, 0.1, 1e100, 1, -1e100]); h((0.1,) * 10)
