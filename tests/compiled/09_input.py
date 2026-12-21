n = int(input())
total = 0
for _ in range(n):
    a, b = map(int, input().split())
    total += a * b
print(total)
names = input().strip().split(",")
print(names, len(names))
xs = list(map(float, input().split()))
print(sum(xs) / len(xs), max(xs))
x = float(input("number? "))
print(x)
