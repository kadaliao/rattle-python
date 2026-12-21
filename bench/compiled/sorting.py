# list.sort(), which CPython has in C, and a quicksort in Python.
def numbers(n):
    seed = 12345
    out = []
    for _ in range(n):
        seed = (seed * 1103515245 + 12345) % 2147483648
        out.append(seed % 1000000)
    return out

def quicksort(items, low, high):
    while low < high:
        pivot = items[(low + high) // 2]
        i = low
        j = high
        while i <= j:
            while items[i] < pivot:
                i += 1
            while items[j] > pivot:
                j -= 1
            if i <= j:
                items[i], items[j] = items[j], items[i]
                i += 1
                j -= 1
        quicksort(items, low, j)
        low = i

xs = numbers(500000)
ys = sorted(xs)
quicksort(xs, 0, len(xs) - 1)
print(xs == ys, ys[0], ys[250000], ys[-1])
