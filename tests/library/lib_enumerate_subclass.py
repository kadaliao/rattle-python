class M(enumerate): pass
print(list(M("ab")), isinstance(M("a"), enumerate), type(M("a")).__name__)
class R(reversed):
    def __init__(self, x): self.k = 5
r = R([1, 2]); print(list(r))
class Z(zip): pass
print(list(Z("ab", [1, 2])))
class P(map): pass
print(list(P(str, [1, 2])))
class F(filter): pass
print(list(F(None, [0, 1])))
