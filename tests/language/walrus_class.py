class A:
    t = (d := 5) and f"[{d}]" or ""
    u = [y := 2, y + 1]
print(A.t, A.d, A.u, A.y)
def f():
    if (n := len("abc")) > 2:
        return n
print(f())
class M(type):
    pass
class A(metaclass=M):
    t = (d := 5) and f"[{d}]" or ""
    u = [y := 2, y + 1]
    (z := 9)
setattr(A, "w", getattr(A, "d") + 1)
print(A.t, A.d, A.u, A.y, A.z, A.w, sorted(k for k in vars(A) if not k.startswith("_")))
