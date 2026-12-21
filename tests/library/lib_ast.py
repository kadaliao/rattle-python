import ast
print(ast.literal_eval("{'a': [1, 2.5, -3], 'b': (None, True, b'x'), 'c': {1, 2}} "), ast.literal_eval("-1+2j"))
# Later versions of Python leave out what has the usual value.
def dump(tree, **options):
    text = ast.dump(tree, **options)
    for usual in ["ctx=Load()", "is_lazy=0"]:
        text = text.replace(", " + usual, "").replace(usual, "")
    return "".join(line.strip() for line in text.split("\n")).replace(",)", ")")
for bad in ["f(1)", "a", "1 +"]:
    try:
        ast.literal_eval(bad)
    except (ValueError, SyntaxError) as e:
        print(type(e).__name__, str(e).split(":")[0] if isinstance(e, ValueError) and not isinstance(e, SyntaxError) else "")
src = '''
import os, sys as s
from a.b import (c as d, e)
@dec(1)
def f(a, /, b: int, *c, d=4, **e) -> str:
    """doc"""
    x: int = a if b else -c[1:2, ::3]
    for i, (j, *k) in enumerate(y):
        x += i ** 2 // 3
        if not i < j <= 3 and k or m is not None: continue
        elif x: break
        else: del a.b, c[0]
    else:
        raise ValueError(f"{x!r:>{w}} and {y}") from None
    while (n := g()): pass
    try:
        with open(p) as q, r: yield q
    except (A, B) as z: return
    else: yield from x
    finally: global gg
    return [a for a in b if a for c in d], {a: b for a in c}, {*a, 1}, (x for x in y), lambda x, *y: x + y
class C(B, metaclass=M):
    a = b = {'k': 1, **z}
    async def h(self):
        async with a: await b
        async for i in c: print(*a, **b, sep='')
match v:
    case [1, *rest] | {'k': x, **more} if x: pass
    case P(1, y=2) as z: pass
    case None | -1 | 'a': pass
    case _: assert x, 'm'
'''
tree = ast.parse(src)
print(dump(tree))
print(ast.unparse(tree))
class V(ast.NodeVisitor):
    def visit_Name(self, node):
        names.append(node.id)
        self.generic_visit(node)
    def visit_FunctionDef(self, node):
        print("def", node.name, node.lineno, ast.get_docstring(node), [a.arg for a in node.args.args])
        self.generic_visit(node)
names = []
V().visit(tree)
print(len(names), sorted(set(names)))
class T(ast.NodeTransformer):
    def visit_Constant(self, node):
        if isinstance(node.value, int):
            return ast.copy_location(ast.Constant(node.value * 2), node)
        return node
t = T().visit(ast.parse("print(1 + 2, 'x', [3])"))
exec(compile(ast.fix_missing_locations(t), "<t>", "exec"))
e = ast.Expression(ast.BinOp(ast.Constant(20), ast.Mult(), ast.Call(ast.Name("len"), [ast.Constant("abc")], [])))
ast.fix_missing_locations(e)
print(eval(compile(e, "<e>", "eval")), dump(e))
print(sum(1 for _ in ast.walk(tree)), isinstance(ast.parse("1", mode="eval"), ast.Expression))
print(dump(ast.parse("x = 1\ny = [2]"), indent=2))
