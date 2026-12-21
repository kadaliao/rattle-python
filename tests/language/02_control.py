def collatz(n):
    steps = 0
    while n != 1:
        if n % 2 == 0:
            n //= 2
        else:
            n = 3 * n + 1
        steps += 1
    return steps

def classify(n):
    if n < 0:
        return "negative"
    elif n == 0:
        return "zero"
    elif n < 10:
        return "small"
    else:
        return "large"

def find(n, limit):
    for i in range(2, limit):
        if n % i == 0:
            print(n, "is divisible by", i)
            break
    else:
        print(n, "has no divisor below", limit)
    i = 0
    while i < 5:
        i += 1
        if i == 3:
            continue
        if i == n:
            break
    else:
        print("no break")
    return i

print([collatz(n) for n in range(1, 20)])
for n in [-5, 0, 7, 70]:
    print(n, classify(n))
print(find(9, 5), find(4, 3), find(11, 5))

for i in range(3):
    for j in range(i, 3):
        if j == 2:
            continue
        print(i, j, end=" ")
print()
for i in range(10, 0, -3):
    print(i, end=",")
print("done")
print("last i is", i)
for i in range(5):
    i = i * 2
    print(i, end=" ")
print(i)
for i in range(0, -10, 4):
    print("never")
for i in reversed(range(1, 10, 4)):
    print(i, end=" ")
for i in reversed(range(3)):
    print(i, end=" ")
print()

count = 0
while True:
    count += 1
    if count > 10:
        break
    if count % 2:
        continue
print(count)

def last(n):
    for k in range(n):
        square = k * k
    return square

print(last(5))
total = 0
for a, b in [(1, 2), (3, 4)]:
    total += a * b
print(total)
_, second = 1, 2
print(second)
for _ in range(2):
    for _ in range(2):
        print("x", end="")
print()
if 0:
    print("no")
elif "":
    print("no")
elif [] or 0.0:
    print("no")
elif not [0] or not "a":
    print("no")
else:
    print("yes")
x = 5 if total > 3 else 6
print(x, "odd" if x % 2 else "even")
print(0 or 3, 2 and 3, 0 and 3, "" or "default", "a" and "b", [] or [1], 0.0 or 1.5)
pass
