def tell(f, *a):
    try:
        print(f(*a))
    except Exception as e:
        print(type(e).__name__, e)
def f1(a, b): ('' >= ())(k=c)
def f2(a, b): return ('' >= ())(k=1)
def f3(a, b): return (1 < 2)(3)
def f4(a, b): return None(a)
def f5(a, b): return (a + "x")(b)
def f6(a, b): return nothere(b)
def f7(a, b): return nothere.x(b)
def f8(a, b): return a.x.y(b)
def f9(a, b): return [1](b)
for f in (f1, f2, f3, f4, f5, f6, f7, f8, f9): tell(f, -7, 2.5)
