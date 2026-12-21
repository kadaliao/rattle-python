from dataclasses import dataclass
from typing import List
@dataclass
class W:
    a: int
    b: List[int]
    c: str = "x"
@dataclass(frozen=True)
class F:
    a: int
    b: float
class P:
    def __init__(self, v): self.v = v
    def __eq__(self, o):
        if not isinstance(o, P) or self.v < 0: return NotImplemented
        return self.v == o.v
class N:
    def __init__(self, v): self.v = v
    def __eq__(self, o): return NotImplemented
def make(): return [W(i, [i, i + 1]) for i in range(4)]
ws = make(); xs = make()
print(ws == xs, ws[0] == xs[0], ws[0] == xs[1], ws[0] != xs[0], xs[2] in ws, ws.index(xs[3]))
print(F(1, 2.0) == F(1, 2.0), {F(1, 2.0): 5}[F(1, 2.0)], F(1, 2.0) == F(2, 2.0))
p, q, r = P(1), P(1), P(-1)
print(p == q, p == r, r == p, r == r, r == P(-1), p != q, r != P(-1))
n = N(1); print(n == n, n == N(1), [n] == [n], [n] == [N(1)])
