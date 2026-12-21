from typing import Optional
import json
Pos = int
def pick(i): return [json.loads('"abcabc"'), json.loads("5"), json.loads("2.5"), json.loads("null"), json.loads("true"), json.loads("[1]"), json.loads("12345678901234567890")][i]
def count(text: str, what: str = "a", start: Pos = 0) -> int:
    n = 0
    for i in range(start, len(text)):
        if text[i] == what: n += 1
    return n
def total(n: int) -> int:
    out = 0
    while n > 0:
        out += n
        n -= 1
    return out
def half(x: float, *, times: int = 1):
    for _ in range(times): x = x / 2
    return x
def maybe(x: Optional[str], y: "int | None" = None):
    out = []
    for c in (x or "none"): out.append(c)
    return "".join(out), x is None, y
def show(x: str):
    for _ in range(1): pass
    return type(x).__name__, x
def runs(x: str):
    return count(x) + 1
class A:
    def __init__(self, name: str): self.name = name
    def times(self, n: int, sep: str = ",") -> str:
        out = ""
        for i in range(n): out += self.name + sep
        return out
class B(A):
    def times(self, n: int, sep: str = ",") -> str:
        return "B" + super().times(n, sep)
def test(f):
    try: return f()
    except Exception as e: return type(e).__name__ + ": " + str(e)
print(count(pick(0)), count("banana"), test(lambda: count(pick(1))), count(pick(5) and ["a", "b", "a"]), count(pick(0), start=pick(1)), count(what="b", text=pick(0)))
print(total(pick(1)), total(4), total(pick(2)), total(pick(4)), test(lambda: total(pick(0))), test(lambda: total(pick(3))))
print(half(pick(2)), half(pick(1)), half(1.5, times=pick(1)), half(3), test(lambda: half(1.5, 2)))
print(maybe(pick(0)), maybe(pick(3)), maybe(None, pick(1)), maybe("x", pick(3)), maybe(pick(0), pick(2)), test(lambda: maybe(pick(1))))
print([show(pick(i)) for i in range(6)], runs(pick(0)))
for x in (A(pick(0)), B("q"), B(pick(0))): print(x.times(pick(1) - 3), x.times(2, sep=pick(0)))
f = count; print(f(pick(0)), f(["a"]), list(map(count, ["a", "b", "aa"])), f.__name__, f.__defaults__)
print(test(lambda: count()), test(lambda: count("a", "b", 0, 4)), test(lambda: count("a", nope=3)))
def rec(s: str, n: int):
    if n == 0: return s
    for _ in range(1): s = s + "!"
    return rec(s, n - 1)
print(rec(pick(0), pick(1)), rec("a", 2))
