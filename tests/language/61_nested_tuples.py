def first(*rest, key=None, **more):
    return (key,)
print(first(key=first()))
print(first(key=first(key=first(key=3))))
def nest(n, inner=None):
    return inner if n == 0 else nest(n - 1, (inner, n))
print(nest(12))
link = None
for i in range(12):
    link = (i, link)
total = 0
while link:
    i, link = link
    total += i
print(total)
