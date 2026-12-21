def bubble_sort(xs):
    xs = xs[:]
    n = len(xs)
    for i in range(n):
        swapped = False
        for j in range(n - 1 - i):
            if xs[j] > xs[j + 1]:
                xs[j], xs[j + 1] = xs[j + 1], xs[j]
                swapped = True
        if not swapped:
            break
    return xs

def binary_search(xs, target):
    lo = 0
    hi = len(xs) - 1
    while lo <= hi:
        mid = (lo + hi) // 2
        if xs[mid] == target:
            return mid
        elif xs[mid] < target:
            lo = mid + 1
        else:
            hi = mid - 1
    return -1

def sieve(n):
    flags = [True for i in range(n + 1)]
    flags[0] = False
    flags[1] = False
    i = 2
    while i * i <= n:
        if flags[i]:
            for j in range(i * i, n + 1, i):
                flags[j] = False
        i += 1
    return [i for i in range(n + 1) if flags[i]]

def gcd(a, b):
    while b != 0:
        a, b = b, a % b
    return a

memo = {}

def fib(n):
    if n in memo:
        return memo[n]
    r = n if n < 2 else fib(n - 1) + fib(n - 2)
    memo[n] = r
    return r

def quicksort(xs):
    if len(xs) <= 1:
        return xs
    pivot = xs[0]
    rest = xs[1:]
    return quicksort([x for x in rest if x < pivot]) + [pivot] + quicksort([x for x in rest if x >= pivot])

def to_binary(n):
    digits = ""
    while n > 0:
        digits = str(n % 2) + digits
        n //= 2
    return digits if digits else "0"

data = [34, 7, 23, 32, 5, 62, 32, 7, -1]
s = bubble_sort(data)
print(s, data, s == sorted(data), quicksort(data) == s)
print(binary_search(s, 23), binary_search(s, 62), binary_search(s, 100))
print(sieve(50), len(sieve(1000)))
print(gcd(48, 18), gcd(17, 5), gcd(100, 75), 48 * 18 // gcd(48, 18))
print(fib(50), fib(80), len(memo))
print(to_binary(0), to_binary(10), to_binary(255))
print(sum(int(c) for c in str(2 ** 40)), [n for n in range(1, 500) if sum([d for d in range(1, n) if n % d == 0]) == n])
