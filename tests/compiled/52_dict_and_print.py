def pick(i): return [{"year": 1}, 2, "x", [("a", 1), ("b", 2)], {"q": {"r": 1}}.items()][i]
for i in range(5):
    try: print(dict(pick(i)))
    except (TypeError, ValueError) as e: print(type(e).__name__, e)
d = pick(0); e = dict(d); e["z"] = 1; print(d, e, dict(d, k=5), dict(**d))
class M:
    def keys(self): return ["a", "b"]
    def __getitem__(self, k): return k * 2
print(dict(M()), {**M()})
class W:
    def __init__(self): self.got = []
    def write(self, s): self.got.append(s)
w = W(); print("hi", 5, file=w); print(w.got)
import sys, contextlib, io
class Tee:
    def __init__(self, to): self.to, self.n = to, 0
    def write(self, s): self.n += 1; self.to.write(s.upper())
    def flush(self): self.to.flush()
old = sys.stdout; t = sys.stdout = Tee(old)
print("a", 1, [2]); print(); print("x", end="", flush=True)
sys.stdout = old; print(); print(t.n)
b = io.StringIO()
with contextlib.redirect_stdout(b): print("in", 5)
print(repr(b.getvalue()))
