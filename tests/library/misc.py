import contextlib, copy, pprint, textwrap, string, reprlib, io, sys
from contextlib import contextmanager, suppress, closing, nullcontext, redirect_stdout
@contextmanager
def cm(n):
    print("enter", n)
    try: yield n * 2
    except ValueError as e: print("caught", e)
    finally: print("exit", n)
with cm(1) as a, cm(2) as b: print(a, b)
with cm(3): raise ValueError("boo")
with suppress(KeyError, IndexError): [][1]
class R:
    def close(self): print("closed")
with closing(R()) as r: print(type(r).__name__)
with nullcontext(5) as n: print(n)
@cm(7)
def deco(): print("in deco")
deco()
buf = io.StringIO()
with redirect_stdout(buf): print("hidden")
print(repr(buf.getvalue()))
class Node:
    def __init__(self, v): self.v = v; self.kids = []
n = Node(1); n.kids.append(Node(2)); m = copy.deepcopy(n); m.kids[0].v = 9; print(n.kids[0].v, m.kids[0].v)
c = copy.copy(n); print(c.kids is n.kids, c is n)
l = [1, [2, 3], {"a": (4, [5])}]; l.append(l); d = copy.deepcopy(l); print(d[3] is d, d[1] is l[1], d[2], copy.copy([1, 2]), copy.copy({"a": 1}))
class Dc:
    def __init__(self): self.x = 1
    def __deepcopy__(self, memo): return "deep"
    def __copy__(self): return "shallow"
print(copy.copy(Dc()), copy.deepcopy([Dc()]))
pprint.pprint({"b": 1, "a": [1, 2, 3], "c": {"x": "y" * 30, "z": ["w" * 20] * 3}})
pprint.pprint(list(range(40)), width=60, compact=True)
print(pprint.pformat([1, {"k": (1, 2)}]), pprint.pformat({1, 3, 2}))
print(textwrap.fill("The quick brown fox jumps over the lazy dog. " * 3, 40))
print(textwrap.dedent("""
    a
      b
    c"""), textwrap.shorten("Hello  world this is long", 15), textwrap.indent("a\nb\n", "> "))
print(string.ascii_lowercase, string.digits, string.punctuation, string.capwords("hello big world"))
print(string.Template("$who likes ${what} $$5").substitute(who="tim", what="kung pao"))
print(reprlib.repr(list(range(100))), reprlib.repr("x" * 100))
