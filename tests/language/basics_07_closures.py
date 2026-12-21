def make_counter(start=0):
    count = start
    def inc(step=1):
        nonlocal count
        count += step
        return count
    return inc

c1 = make_counter()
c2 = make_counter(10)
print(c1(), c1(), c1(5), c2(), c1())

def make_adder(n):
    return lambda x: x + n

add3 = make_adder(3)
add10 = make_adder(10)
print(add3(4), add10(4), make_adder(1)(1))
square = lambda x: x * x
print(square(7), (lambda a, b: a * b)(3, 4), (lambda: 42)())
nums = [1, 2, 3, 4, 5, 6]
print(list(map(square, nums)))
print(list(filter(lambda x: x % 2 == 0, nums)))
print(list(map(lambda x: x + 0.5, [1, 2])))
print(sorted(["bb", "a", "dddd", "ccc"], key=lambda s: len(s), reverse=True))
pairs = [(2, "b"), (1, "c"), (3, "a")]
print(sorted(pairs, key=lambda p: p[0]), sorted(pairs, key=lambda p: p[1]))

def compose(f, g):
    def h(x):
        return f(g(x))
    return h

inc_then_sq = compose(square, add3)
print(inc_then_sq(2), compose(add3, square)(2))

def apply_n(f, n, x):
    for i in range(n):
        x = f(x)
    return x

print(apply_n(lambda v: v * 2, 10, 1), apply_n(add3, 3, 0))

def make_account(balance):
    def deposit(amount):
        nonlocal balance
        balance += amount
        return balance
    def get():
        return balance
    return deposit, get

dep, get = make_account(100)
dep(50)
dep(25)
print(get())
fns = []
for i in range(3):
    fns.append(make_adder(i))
print([f(10) for f in fns])

def reduce(f, xs, init):
    acc = init
    for x in xs:
        acc = f(acc, x)
    return acc

print(reduce(lambda a, b: a + b, nums, 0), reduce(lambda a, b: a * b, nums, 1))
print(reduce(lambda a, b: a if a > b else b, [3, 9, 2], 0))
ops = {"add": lambda a, b: a + b, "sub": lambda a, b: a - b}
print(ops["add"](5, 3), ops["sub"](5, 3))
print(list(map(str, [1, 2, 3])), sum(map(lambda x: x * x, [1, 2, 3])))
