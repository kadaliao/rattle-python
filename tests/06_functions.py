def greet(name, greeting="Hello"):
    return greeting + ", " + name + "!"

print(greet("Ann"), greet("Bob", "Hi"), greet(greeting="Yo", name="Cy"), greet("Di", greeting="Hey"))

def total(*args):
    s = 0
    for a in args:
        s += a
    return s

print(total(), total(1), total(1, 2, 3))

def first_rest(first, *rest):
    return first, len(rest), rest

print(first_rest(1), first_rest(1, 2, 3))

def fact(n):
    if n <= 1:
        return 1
    return n * fact(n - 1)

def fib(n):
    return n if n < 2 else fib(n - 1) + fib(n - 2)

print(fact(0), fact(5), fact(15), [fib(i) for i in range(12)])

def no_return():
    pass

print(no_return())

def min_max(xs):
    return min(xs), max(xs)

lo, hi = min_max([3, 1, 2])
print(lo, hi)
counter = 0

def bump(by=1):
    global counter
    counter += by
    return counter

bump()
bump(by=5)
print(counter, bump(2))

def power(base, exp=2):
    return base ** exp

print(power(3), power(2, 5), power(exp=3, base=2))

def is_even(n):
    return True if n == 0 else is_odd(n - 1)

def is_odd(n):
    return False if n == 0 else is_even(n - 1)

print(is_even(10), is_odd(7), is_even(3))

def hanoi(n, src, dst, via, moves):
    if n == 0:
        return
    hanoi(n - 1, src, via, dst, moves)
    moves.append(src + "->" + dst)
    hanoi(n - 1, via, dst, src, moves)

moves = []
hanoi(3, "A", "C", "B", moves)
print(len(moves), moves)

def ack(m, n):
    if m == 0:
        return n + 1
    if n == 0:
        return ack(m - 1, 1)
    return ack(m - 1, ack(m, n - 1))

print(ack(2, 3), ack(1, 5))

def describe(x, label="value", sep=": "):
    """Docstring is allowed."""
    return label + sep + str(x)

print(describe(3), describe(2.5, sep="="), describe(None, "nothing"))
