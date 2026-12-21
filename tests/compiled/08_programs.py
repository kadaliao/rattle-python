import math
from math import sqrt, pi as PI

def sieve(n):
    prime = [True] * (n + 1)
    prime[0] = prime[1] = False
    i = 2
    while i * i <= n:
        if prime[i]:
            for j in range(i * i, n + 1, i):
                prime[j] = False
        i += 1
    return [i for i, p in enumerate(prime) if p]

def matmul(a, b):
    n, m, k = len(a), len(b[0]), len(b)
    out = [[0.0] * m for _ in range(n)]
    for i in range(n):
        for j in range(m):
            s = 0.0
            for x in range(k):
                s += a[i][x] * b[x][j]
            out[i][j] = s
    return out

def quicksort(items):
    if len(items) <= 1:
        return items
    pivot = items[len(items) // 2]
    left = [x for x in items if x < pivot]
    middle = [x for x in items if x == pivot]
    right = [x for x in items if x > pivot]
    return quicksort(left) + middle + quicksort(right)

def heap_push(heap, x):
    heap.append(x)
    i = len(heap) - 1
    while i > 0:
        parent = (i - 1) // 2
        if heap[parent] <= heap[i]:
            break
        heap[parent], heap[i] = heap[i], heap[parent]
        i = parent

def heap_pop(heap):
    top = heap[0]
    x = heap.pop()
    if heap:
        heap[0] = x
        i = 0
        while True:
            child = 2 * i + 1
            if child >= len(heap):
                break
            if child + 1 < len(heap) and heap[child + 1] < heap[child]:
                child += 1
            if heap[i] <= heap[child]:
                break
            heap[i], heap[child] = heap[child], heap[i]
            i = child
    return top

def dijkstra(graph, start):
    dist = {start: 0}
    heap = [(0, start)]
    while heap:
        d, node = heap_pop(heap)
        if d > dist[node]:
            continue
        for other, w in graph[node]:
            if other not in dist or d + w < dist[other]:
                dist[other] = d + w
                heap_push(heap, (d + w, other))
    return dist

def queens(n, row, cols, d1, d2):
    if row == n:
        return 1
    found = 0
    for c in range(n):
        if not cols[c] and not d1[row + c] and not d2[row - c + n]:
            cols[c] = d1[row + c] = d2[row - c + n] = True
            found += queens(n, row + 1, cols, d1, d2)
            cols[c] = d1[row + c] = d2[row - c + n] = False
    return found

def edit_distance(a, b):
    prev = list(range(len(b) + 1))
    for i, x in enumerate(a, 1):
        cur = [i]
        for j, y in enumerate(b, 1):
            cur.append(min(prev[j] + 1, cur[j - 1] + 1, prev[j - 1] + (x != y)))
        prev = cur
    return prev[-1]

def newton(x):
    guess = x
    while abs(guess * guess - x) > 1e-12 * x:
        guess = (guess + x / guess) / 2
    return guess

def roman(n):
    out = ""
    for value, letters in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")]:
        while n >= value:
            out += letters
            n -= value
    return out

def life(cells, w, h):
    new = []
    for y in range(h):
        row = []
        for x in range(w):
            n = 0
            for dy in (-1, 0, 1):
                for dx in (-1, 0, 1):
                    if (dx, dy) != (0, 0):
                        n += cells[(y + dy) % h][(x + dx) % w]
            row.append(1 if n == 3 or (n == 2 and cells[y][x]) else 0)
        new.append(row)
    return new

primes = sieve(100)
print(primes, sum(primes))
print(matmul([[1.0, 2.0], [3.0, 4.0]], [[0.5, 1.5], [2.5, 3.5]]))
seed = 42
numbers = []
for _ in range(50):
    seed = (seed * 1103515245 + 12345) % 2147483648
    numbers.append(seed % 1000)
print(quicksort(numbers) == sorted(numbers), quicksort(numbers)[:10])
graph = {"a": [("b", 7), ("c", 3)], "b": [("d", 2)], "c": [("b", 1), ("d", 8)], "d": []}
print(dijkstra(graph, "a"))
print([queens(n, 0, [False] * n, [False] * (2 * n), [False] * (2 * n + 1)) for n in range(1, 8)])
print(edit_distance("kitten", "sitting"), newton(2.0), sqrt(2), PI * 2, math.sqrt(16))
print(roman(1994), roman(2026))
cells = [[0] * 6 for _ in range(6)]
for x, y in [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)]:
    cells[y][x] = 1
for _ in range(4):
    cells = life(cells, 6, 6)
for row in cells:
    print("".join("#" if c else "." for c in row))
mean = sum(numbers) / len(numbers)
var = sum((x - mean) ** 2 for x in numbers) / len(numbers)
print(f"mean {mean:.3f} deviation {sqrt(var):.3f}")
