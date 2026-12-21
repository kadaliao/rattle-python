print([x * x for x in range(6)])
print([x for x in range(20) if x % 3 == 0])
print([x * y for x in [1, 2, 3] for y in [10, 100]])
print([(x, y) for x in range(3) for y in range(3) if x < y])
print([c.upper() for c in "abc"], [len(w) for w in ["a", "bb", "ccc"]])
print(["even" if x % 2 == 0 else "odd" for x in range(4)])
matrix = [[1, 2, 3], [4, 5, 6]]
print([v for row in matrix for v in row])
print([[row[i] for row in matrix] for i in range(3)])
print([[0 for j in range(3)] for i in range(2)])
squares = {x: x * x for x in range(5)}
print(squares)
print({k: v for k, v in squares.items() if v % 2 == 0})
print({w: len(w) for w in ["one", "three", "five"]})
print({v: k for k, v in {"a": 1, "b": 2}.items()})
print(sum(x * x for x in range(5)), min(abs(x - 3) for x in [1, 5, 9]), max(len(w) for w in ["a", "abc"]))
print(any(x > 3 for x in [1, 2, 5]), all(x > 3 for x in [1, 2, 5]), any(x > 9 for x in [1, 2]))
print(list(x + 1 for x in range(3)), sorted(-x for x in [3, 1, 2]))
print(", ".join(str(x) for x in range(4)), "".join([c * 2 for c in "abc"]))
names = ["ann", "bob", "cy"]
ages = [30, 25, 41]
print([f"{n}:{a}" for n, a in zip(names, ages)])
print([i for i, n in enumerate(names) if "b" in n or "c" in n])
print({n: a for n, a in zip(names, ages)})
print([x for x in [[1, 2], [], [3]] if x], [n for n in range(2, 30) if all(n % d != 0 for d in range(2, n))])
print(sum([1 for w in names if len(w) == 3]), [round(x / 2, 1) for x in range(4)])
offset = 100
print([x + offset for x in range(3)], [[x, y] for x in range(2) for y in range(x + 1)])
