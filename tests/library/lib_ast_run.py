import ast
t = ast.parse("x = 1 + 2"); ns = {}
exec(compile(t, "<x>", "exec"), ns); print(ns["x"])
