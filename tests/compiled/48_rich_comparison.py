class Expr:
    def __init__(self, op, *args): self.op, self.args = op, args
    def __eq__(self, o): return Expr("==", self, o)
    def __ne__(self, o): return Expr("!=", self, o)
    def __lt__(self, o): return Expr("<", self, o)
    def __gt__(self, o): return Expr(">", self, o)
    def __and__(self, o): return Expr("and", self, o)
    def __bool__(self): return self.op == "=="
    def __repr__(self): return f"({self.op} {' '.join(map(repr, self.args))})"
class Col(Expr):
    def __init__(self, name): super().__init__("col", name)
age, name = Col("age"), Col("name")
q = (age > 18) & (name == "bob")
print(q, 18 < age, age != 3, [age < 5, 3 == age])
if age == 3: print("true")
if not (age < 3): print("false")
w = age < 3 and 5
print(w, (age == 3) and 5)
def f(a, b): return a == b
print(f(1, 1), f("a", "b"), f(age, 1), f([1], [1]))
x = f(2, 2); print(x is True, type(f(age, 3)).__name__)
print([y for y in [1, age, 2] if y == 2])
class V:
    def __init__(self, v): self.v = v
    def __lt__(self, o): return self.v < o.v
print(sorted([V(3), V(1)])[0].v, V(1) < V(2), V(1) > V(2))
