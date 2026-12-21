# Python works out arguments and operands from left to right, before it uses any of them.
trace = []

def f(x):
    trace.append(x)
    print("f", x)
    return x

def push(items, x):
    items.append(x)
    return x

xs = [1]
print(xs, push(xs, 2), xs, len(xs), push(xs, 3), len(xs))
print("%s %d %s" % (xs, push(xs, 4), xs))
print("{} {} {}".format(xs, push(xs, 5), xs))
print(f"{xs} {push(xs, 6)} {xs}")
print(f(1) + f(2) * f(3), f(4) - (f(5) - f(6)))
print(f(1) < f(2) < f(3), f(3) < f(2) < f(1), f(0) and f(1), f(2) or f(3))
print([f(7), f(8)], (f(9), f(10)), {f(11): f(12)}, f(13) if f(0) else f(14))
ys = [0, 0, 0]
ys[f(1)] = f(5)
ys[f(2)] += f(6)
print(ys)
grid = [[0, 0], [0, 0]]
grid[f(1)][f(0)] = f(9)
grid[f(1)][f(0)] += f(1)
print(grid)
a, b = f(1), f(2)
a, b = b, a
print(a, b)
ys[a], ys[b] = ys[b], ys[a]
print(ys)
i = 0
i, ys[i] = 2, 50
print(i, ys)
p = q = [1]
p.append(2)
print(p, q)
d = {}
d[f(1)] = f(2)
d[f(1)] += 1
print(d)
count = 0

def bump():
    global count
    count += 1
    return count

count = count + bump() + count
print(count)
count += bump() * 10
print(count)
print(count, bump(), count)
print(any(f(x) > 1 for x in range(5)), all(f(x) < 1 for x in range(5)))
print([f(x) for x in range(3) if f(x + 10) != 11])
s = "a"
t = s
s += "b"
s += s
print(s, t)
print(trace)
