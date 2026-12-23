def show(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
class O:
    def __format__(self, spec): return "*" if not spec else spec
o = O()
print(f"{o}", f"{o:x}", format(o), "{}".format(o), f"{o!r}"[:3])
class P:
    def __init__(self, n): self.n = n
    def __format__(self, spec): return f"P{self.n}{spec}"
    def __str__(self): return "str"
print([f"{p} {p!s} {p:>3}" for p in [P(1), P(2)]])
class Q(int):
    def __format__(self, s): return "Q" + s
print(f"{Q(3)}", f"{Q(3):5}", str(Q(3)))
print(format(-0.04, "z.1f"), format(0.04, "+.0f"), format(1e300*1e10, "010.2f"), format(float("nan"), "+010"))
print(format(3+4j, ">20"), format(3+4j, ".2f"), format(3+4j, "+.1e"), format(1.5j, "g"), format(-1-2.5j, "20.3"), format(1+1j, ","))
show(lambda: format(3+4j, "010"))
show(lambda: format(3+4j, "=10"))
show(lambda: format([], "3"))
show(lambda: format(None, "3"))
show(lambda: format(O, "3"))
for spec in ["#", "#.1", ".1", "#g", "#.0", "#.3", "010,.2f", "015,.1f", "0", "08_x"]:
    for v in [3.0, 1e5, 0.0, 12345.678, float("inf"), 100000]:
        def one(): return format(v, spec)
        show(one)
print("%010f|%-010f|%+.3e|%#.0f|%#x" % (float("inf"), float("nan"), 12.5, 3.0, 255))
