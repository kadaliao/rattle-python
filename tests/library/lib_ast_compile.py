import ast
src = '''
import os.path as p, sys
from math import *
from math import floor as fl
@dec
def f(a, /, b: int = 2, *rest, c=3, d, **kw) -> str:
    "doc"
    x = [i * 2 for i in range(b) if i % 2 == 0]
    y = {k: v for k, v in kw.items()}
    z = {*rest, 1}
    try:
        a[b] /= 0
    except (ZeroDivisionError, TypeError) as e:
        x.append(type(e).__name__)
    else:
        pass
    finally:
        x.append("fin")
    while b > 0:
        b -= 1
        if b == 1: continue
        elif b < -5: break
    for q in x[::2]: del q
    with open("/dev/null") as fh, ctx(): pass
    lam = lambda u, *v, w=1: (u, v, w)
    assert a, "msg"
    match a:
        case [1, *others] if others: r = others
        case {"k": v, **more}: r = (v, more)
        case str() | None: r = "s"
        case _: r = "other"
    global G
    G = f"{b!r:>4}|{a}" + b"x".decode()
    return a, b, rest, c, d, kw, x, y, sorted(z), lam(1, 2, w=3), r, (n := 5) + n, -1 ** 2, not a, 1 < b < 3 or a and b
class K(Base, metaclass=type):
    v: int = 3
    async def co(self): return 1
    def gen(self): yield from (1, 2); yield 3
'''
class Ctx:
    def __enter__(self): return 1
    def __exit__(self, *a): return False
tree = ast.parse(src)
names = {"dec": lambda f: f, "ctx": Ctx, "Base": object, "__name__": "t"}
exec(compile(tree, "<t>", "exec"), names)
print(names["f"]([1, 2, 3, 4, 5], 3, 4, 5, d=6, e=7), names["G"], names["K"]().v, list(names["K"]().gen()), names["fl"](2.5), names["f"].__doc__)
e = ast.parse("a + b * 2", mode="eval")
print(eval(compile(e, "<e>", "eval"), {"a": 1, "b": 2}))
fn = ast.parse("def _(): pass").body[0]
fn.name = "<odd 'name'>"
fn.args.args.append(ast.arg(".self", None)); fn.args.args.append(ast.arg("x", None))
fn.body = [ast.Return(ast.JoinedStr([ast.Constant("a-"), ast.Call(ast.Name("str", ast.Load()), [ast.Name("x", ast.Load())], []), ast.Name(".self", ast.Load())]))]
m = ast.parse(""); m.body = [fn]
for node in ast.walk(m):
    for a in ("lineno", "end_lineno"):
        if a in node._attributes: setattr(node, a, 1)
    for a in ("col_offset", "end_col_offset"):
        if a in node._attributes: setattr(node, a, 0)
l = {}
exec(compile(m, "<r>", "exec"), {}, l)
print(l["<odd 'name'>"]("S", 5), list(l))
class Twice(ast.NodeTransformer):
    def visit_Constant(self, node):
        if isinstance(node.value, int): return ast.copy_location(ast.Constant(node.value * 2), node)
        return node
t = Twice().visit(ast.parse("[1, 2, (3, 'x')]", mode="eval"))
print(eval(compile(ast.fix_missing_locations(t), "", "eval")))
for bad in (lambda: compile(ast.Expression(ast.Name("None", ast.Load(), lineno=1, col_offset=0)), "", "eval"), lambda: compile(ast.parse("1"), "", "eval"), lambda: compile(ast.Expression(ast.Constant(object(), lineno=1, col_offset=0)), "", "eval")):
    try: bad()
    except (TypeError, ValueError) as e: print(type(e).__name__, e)
