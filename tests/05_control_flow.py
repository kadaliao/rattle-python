for i in range(1, 16):
    if i % 15 == 0:
        print("FizzBuzz")
    elif i % 3 == 0:
        print("Fizz")
    elif i % 5 == 0:
        print("Buzz")
    else:
        print(i)
n = 0
while True:
    n += 1
    if n % 2 == 0:
        continue
    if n > 9:
        break
    print(n, end=" ")
print()
total = 0
i = 10
while i > 0:
    total += i
    i -= 3
print(total, i)
for i in range(3):
    for j in range(3):
        if j == i:
            continue
        if i + j == 3:
            break
        print(i, j)
n = 27
steps = 0
while n != 1:
    if n % 2 == 0:
        n = n // 2
    else:
        n = 3 * n + 1
    steps += 1
print("collatz steps", steps)
found = None
for x in [4, 9, 15, 22, 31]:
    if x % 11 == 0:
        found = x
        break
print(found)
for i in range(0):
    print("never")
for i in range(10, 0, -3):
    print(i, end=",")
print()
x = 7
if x > 5 and x < 10:
    print("mid")
if not (x == 7):
    print("no")
elif x in [1, 7, 9]:
    print("in list")
else:
    pass
for ch in "a-b":
    if ch == "-":
        continue
    print(ch)
for a, b in [(1, 2), (3, 4)]:
    print(a * b)
for row in range(1, 5):
    print("*" * row + " " + str(row))
count = 0
for i in range(100):
    if i % 7 == 0 or i % 11 == 0:
        count += 1
print(count)
