import itertools as it
from itertools import *
print(list(chain([1], "ab", (2, 3))), list(chain.from_iterable([[1, 2], [3]])))
print(list(islice(count(5), 3)), list(islice(count(1, 2.5), 3)), list(islice("abcdefg", 2, None, 2)), list(islice("abcdefg", 1, 4)))
print(list(islice(cycle("ab"), 5)), list(repeat(7, 3)), list(accumulate([1, 2, 3, 4])), list(accumulate([1, 2, 3], lambda a, b: a * b, initial=10)))
print(list(takewhile(lambda x: x < 3, [1, 2, 3, 1])), list(dropwhile(lambda x: x < 3, [1, 2, 3, 1])), list(filterfalse(lambda x: x % 2, range(6))))
print(list(compress("abcd", [1, 0, 1, 1])), list(starmap(pow, [(2, 3), (3, 2)])), list(zip_longest("ab", "xyz", fillvalue="-")))
print([(k, list(g)) for k, g in groupby("aaabbca")], [(k, list(g)) for k, g in groupby([1, 3, 2, 4, 5], key=lambda x: x % 2)])
print(list(product("ab", [1, 2])), list(product([0, 1], repeat=2)), list(product()), list(product([], [1])))
print(list(permutations([1, 2, 3])), list(permutations("abc", 2)), list(permutations([1], 2)))
print(list(combinations("abcd", 2)), list(combinations_with_replacement("abc", 2)), list(combinations([1, 2], 3)))
print(list(pairwise([1, 2, 3])), list(batched("abcdefg", 3)))
a, b = tee([1, 2, 3]); print(next(a), list(b), list(a))
c = count(); print(next(c), next(c), sum(islice(c, 10)))
g = groupby([1, 1, 2]); k, first = next(g); k2, second = next(g); print(k, k2, list(first), list(second))
try:
    islice([1], -1)
except ValueError as e: print(e)
total = 0
for i, j in it.product(range(3), range(4)): total += i * j
print(total, len(list(it.permutations(range(6)))), max(it.combinations(range(5), 3)))
