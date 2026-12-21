shared = []
def f(p):
    global shared
    shared = [p]
    return p
shared.insert(0, None if f(6) else None)
print(shared)
names = {}
def g():
    global names
    names = {"new": 1}
    return True
names["a"] = 1 if g() else 2
print(names)
names.setdefault("b", 1 if g() and g() else 2)
print(names)
xs = [1, 2, 3]
def h():
    xs.append(9)
    return 0
xs[0] = 5 if h() else 6
print(xs, xs[1 if h() else 2], xs.index(9 if not h() else 1))
class T:
    def __bool__(self):
        global xs
        xs = [7]
        return True
t = T()
xs.append(1 if t else 2)
print(xs)
xs.extend([3] if t else [])
print(xs)
