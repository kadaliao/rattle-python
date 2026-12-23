from codeop import compile_command as c
import collections, copy, pickle
def t(s, sym="single"):
    try: r = c(s, "<i>", sym); print(repr(s), sym, r is not None)
    except SyntaxError as e: print(repr(s), sym, type(e).__name__)
class S(collections.deque): pass
s = S([1, 2], 3)
s.x = 5
for r in (s.copy(), copy.copy(s), copy.deepcopy(s), pickle.loads(pickle.dumps(s))): print(type(r).__name__, r, r.maxlen, getattr(r, "x", None))
