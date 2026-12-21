LIMIT = 10
SCALE = -2.5
counter = 0
log = []
table = [1, 2, 3]
label = "start"

def bump(by=1, times=2):
    global counter
    counter += by * times
    log.append(counter)
    return counter

def relabel(text):
    global label
    label = label + "/" + text

def scaled(n):
    return n * SCALE + LIMIT

def lookup(i):
    return table[i % len(table)]

def change(items, x):
    items.append(x)
    items = [0]
    items.append(x)
    return items

def clamp(x: float, lo: float = 0.0, hi: float = 1.0) -> float:
    """Keeps x between lo and hi."""
    return max(lo, min(hi, x))

def is_even(n):
    return True if n == 0 else is_odd(n - 1)

def is_odd(n):
    return False if n == 0 else is_even(n - 1)

def ackermann(m, n):
    if m == 0:
        return n + 1
    if n == 0:
        return ackermann(m - 1, 1)
    return ackermann(m - 1, ackermann(m, n - 1))

def swap(pair):
    a, b = pair
    return b, a

def nothing(x):
    if x > 1:
        return
    print("one or less")

def gcd(a, b):
    while b:
        a, b = b, a % b
    return a

def hanoi(n, a, b, c):
    if n == 0:
        return 0
    return hanoi(n - 1, a, c, b) + 1 + hanoi(n - 1, c, b, a)

def unused(x):
    return x.whatever

print(bump(), bump(3), bump(times=5), bump(2, times=1), counter, log)
relabel("a")
relabel("b")
print(label, scaled(4), LIMIT, lookup(5), lookup(-1))
mine = [1]
print(change(mine, 7), mine)
print(clamp(2.0), clamp(-1.0), clamp(0.5), clamp(5.0, hi=9.0), clamp(x=0.25, lo=0.1))
print(is_even(100), is_odd(7), ackermann(2, 3), swap((1, "x")), gcd(48, 36), hanoi(5, "a", "b", "c"))
nothing(1)
nothing(2)
table.append(9)
print(lookup(3))

def main():
    total = 0
    for i in range(LIMIT):
        total += i
    print("main", total)

if __name__ == "__main__":
    main()
