nums = [5, 3, 8, 1]
nums.append(9)
print(nums, len(nums))
print(nums.pop(), nums.pop(0), nums)
nums.extend([7, 2])
nums.insert(1, 4)
print(nums)
nums.sort()
print(nums)
nums.sort(reverse=True)
print(nums)
nums.reverse()
print(nums, nums.index(4), nums.count(3))
nums.remove(4)
print(nums)
print(nums[0], nums[-1], nums[1:3], nums[:2], nums[2:], nums[::2], nums[::-1])
print([1, 2] + [3], 3 in nums, 99 not in nums, [] + [])
nums[0] = 100
nums[-1] += 1
print(nums, sum(nums), min(nums), max(nums))
words = ["pear", "fig", "banana"]
words.sort(key=lambda w: len(w))
print(words, sorted(words), sorted(words, key=lambda w: len(w), reverse=True))
print(list(reversed([1, 2, 3])), list(range(5)), list(range(2, 10, 3)), list(range(5, 0, -1)))
t = (1, "two", 3.0)
print(t, t[1], t[-1], len(t), tuple([1, 2]), list("abc"), list((1, 2)))
print((1,), (), [], [[]], [None, True, 2.5, "s"])
a, b = 1, 2
a, b = b, a
print(a, b)
p, q, r = [10, 20, 30]
print(p + q + r)
grid = [[1, 2], [3, 4]]
grid[1][0] = 30
print(grid, grid[1][0], len(grid))
for i, w in enumerate(words):
    print(i, w)
for x, y in zip([1, 2, 3], ["a", "b", "c"]):
    print(x, y)
print([1, 2] == [1, 2], [1, 2] == [2, 1], (1, 2) == (1, 2), [1, 2] != [1, 2])
m = nums
m.append(1)
print(nums is m, len(nums))
copy = nums[:]
copy.append(5)
print(len(nums), len(copy), copy is nums)
stack = []
for i in range(4):
    stack.append(i * i)
while len(stack) > 0:
    print(stack.pop(), end=" ")
print()
matrix = [[1, 2, 3], [4, 5, 6]]
for row in matrix:
    line = ""
    for v in row:
        line += str(v) + " "
    print(line.strip())
print(sorted([3, 1, 2], reverse=True), sorted("cab"), sum([0.5, 1.5]), any([0, 1]), all([1, 0]))
print(list(zip([1, 2], [3, 4])), list(enumerate(["a", "b"])), tuple(range(3)))
