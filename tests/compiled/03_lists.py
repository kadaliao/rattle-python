a = [3, 1, 2]
b = a
b.append(4)
print(a, len(a), a == b, a[0], a[-1], a[1:3], a[:-1], a[::-1], a[::2], a[5:], a[-100:2])
c = a[:]
c.sort()
print(a, c, sorted(a, reverse=True), sorted(a, key=lambda x: -x))
a[0] = 10
a[-1] += 5
print(a, sum(a), min(a), max(a), 10 in a, 11 in a, 11 not in a, a.index(2), a.count(1))
a.insert(1, 99)
a.insert(-1, 98)
a.insert(100, 97)
print(a, a.pop(), a.pop(0), a)
a.remove(99)
del a[0]
a.extend([5, 6])
a += [7]
a += range(2)
a.reverse()
print(a, a + [1], a * 2, [0] * 3, 2 * [1, 2])
grid = [[0] * 3 for _ in range(2)]
grid[0][1] = 5
grid[1][2] += 7
row = grid[1]
row[0] = 1
print(grid, len(grid), len(grid[0]), grid[-1][-1])
same = [[0] * 2] * 2
same[0][0] = 1
print(same)
empty = []
print(empty, len(empty), not empty)
names = ["bob", "Alice", "eve"]
names.sort()
print(names)
names.sort(key=len, reverse=True)
print(names, sorted(names, key=lambda s: s.lower()))
pairs = [(2, "b"), (1, "z"), (2, "a")]
pairs.sort()
print(pairs, pairs[0][1], max(pairs), min(pairs, key=lambda p: p[1]))
print([1, 2] < [1, 3], [1, 2] < [1], [1.0] == [1.0], [] == [], [[1], [2]] == [[1], [2]], (1, 2) < (1, 3))
for i, name in enumerate(names):
    print(i, name)
for i, name in enumerate(names, 1):
    print(i, name, end=" ")
for p, q in zip([1, 2, 3], "ab"):
    print(p, q, end=" ")
for i, (n, f) in enumerate(zip([1, 2], [3.5, 4.5])):
    print(i, n + f, end=" ")
print()
for x in reversed([1, 2, 3]):
    print(x, end=" ")
print()
grow = [1]
for x in grow:
    if len(grow) < 5:
        grow.append(x + 1)
print(grow)
x, y, z = [1, 2, 3]
x, y = y, x
print(x, y, z)
nums = [5, 6, 7, 8]
nums[0], nums[1] = nums[1], nums[0]
print(nums, nums.copy())
print([x * x for x in range(6) if x % 2], [(i, j) for i in range(3) for j in range(i)], [len(w) for w in names])
print(sum(x * 0.5 for x in range(4)), sum([0.1] * 10), sum(1 for x in nums if x > 5), sum([True, False, True]))
print(any(x > 7 for x in nums), all(x > 7 for x in nums), any([0, 0]), all([]), any([[], [1]]))
print(list(range(5)), list("abc"), list(zip([1], [2])), list(reversed(nums)), list(map(str, nums)))
flat = [k for r in [[1, 2], [3]] for k in r]
print(flat, max(flat), [[]] * 2 == [[], []])
print(*flat)
print(*flat, sep=", ")
nested = [[[1, 2], [3]], [[4]]]
nested[0][1][0] = 9
nested[0][0][1] += 1
print(nested, nested[0][0][1])
flat.clear()
print(flat)
t = (1, 2.5, "x")
print(t, t[0], t[-1], t[1] * 2)
u, v, w = t
print(u, v, w)
