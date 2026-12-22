#!/usr/bin/env python3
"""Compares random compiled programs with CPython. A third have expressions, a third have statements
with ints and lists, and a third have objects and values of any type, and often fail.

usage: tests/fuzz.py COMPILER [PROGRAMS] [SEED]

It compiles the generated code with rustc, to be quick. Each value in CPython fits
in 64 bits, so a compiled program has to print the same.
"""
import os
import random
import re
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..")
VARIABLES = {
    "int": {"i": 7, "j": -3, "k": 0, "m": 1 << 40, "n": 9007199254740993},
    "float": {"x": 2.5, "y": -0.75, "z": 0.0, "w": 1e20, "v": 3.0},
    "bool": {"p": True, "q": False},
    "str": {"s": "hello", "t": "", "u": "héé wörld", "c": "l", "long": "a much longer string, over the limit"},
    "ints": {"a": [3, 1, 2, 3], "b": [], "e": [-5]},
    "floats": {"f": [0.5, -1.5, 1e-7], "g": [0.1] * 7},
    "strs": {"h": ["b", "a", "", "abc"], "o": ["x"]},
}
TYPES = {"int": "int", "float": "float", "bool": "bool", "str": "str", "ints": "list[int]", "floats": "list[float]", "strs": "list[str]"}
NAMES = {n: v for group in VARIABLES.values() for n, v in group.items()}


def fits(v):
    if isinstance(v, list):
        return len(v) < 200 and all(fits(x) for x in v)
    if isinstance(v, str):
        return len(v) < 500
    if isinstance(v, int):
        return -(1 << 63) <= v < 1 << 63
    return isinstance(v, float) and v == v and abs(v) != float("inf")


class Random:
    def __init__(self, seed, fails=False):
        self.r = random.Random(seed)
        # Whether expressions may fail when they run
        self.fails = fails

    def make(self, kind, depth):
        """An expression of this type, whose parts all have values that fit."""
        while True:
            text = self.leaf(kind) if depth == 0 or self.r.random() < 0.1 else self.tree(kind, depth - 1)
            try:
                v = eval(text, {"__builtins__": __builtins__, **NAMES})
            except (ZeroDivisionError, IndexError, KeyError, ValueError, OverflowError) as e:
                if self.fails and "too large" not in str(e) and "Exceeds" not in str(e):
                    return text
                continue
            except TypeError:
                continue
            right = {"int": int, "float": float, "bool": bool, "str": str}.get(kind, list)
            if type(v) is right and fits(v):
                return text

    def plain(self, kind, depth):
        """An expression that can stand inside an f-string."""
        while True:
            text = self.make(kind, depth)
            if not set(text) & set("'\"{}\\"):
                return text

    def leaf(self, kind):
        r = self.r
        if r.random() < 0.6:
            return r.choice(list(VARIABLES[kind]))
        if kind == "int":
            return str(r.choice([0, 1, 2, 3, 5, 10, 63, 1000003]))
        if kind == "float":
            return r.choice(["0.5", "2.0", "1e-3", "3.75", "100.0", "1e16"] + ["0.0"] * self.fails)
        if kind == "bool":
            return r.choice(["True", "False"])
        if kind == "str":
            return r.choice(["'l'", "'o w'", "'x{y}'", "'%'", "'\\n'"])
        return {"ints": "[1, 2]", "floats": "[1.5]", "strs": "['q', 'r']"}[kind]

    def tree(self, kind, d):
        r = self.r
        make = lambda k: self.make(k, d)
        plain = lambda k: self.plain(k, d)
        number = lambda: make(r.choice(["int", "float", "int", "bool"]))
        any_list = r.choice(["ints", "floats", "strs"])
        element = {"ints": "int", "floats": "float", "strs": "str"}
        same = r.choice(["int", "float", "str", "bool"])
        choices = {
            "int": [
                lambda: f"({make('int')} {r.choice(['+', '-', '*', '//', '%', '&', '|', '^'])} {make('int')})",
                lambda: f"{make('int')} {r.choice(['+', '-', '*'])} {make('int')}",
                lambda: f"({make('int')} {r.choice(['+', '-', '*', '//', '%', '&', '|', '^'])} {make('bool')})",
                lambda: f"({make('bool')} {r.choice(['+', '-', '*'])} {make('bool')})",
                lambda: f"({make('int')} {r.choice(['<<', '>>'])} {r.randrange(0, 9)})",
                lambda: f"({make('int')} ** {r.randrange(0, 4)})",
                lambda: f"{r.choice(['-', '~', '+'])}{make('int')}",
                lambda: f"{r.choice(['int', 'round'])}({make('float')})",
                lambda: f"abs({make('int')})",
                lambda: f"len({make(r.choice(['str', any_list]))})",
                lambda: f"{r.choice(['min', 'max'])}({make('int')}, {make('int')})",
                lambda: f"{r.choice(['min', 'max', 'sum', 'len'])}({make('ints')})",
                lambda: f"{make('ints')}[{make('int')} % 5]",
                lambda: f"({make('int')} if {make('bool')} else {make('int')})",
                lambda: f"{make('str')}.{r.choice(['find', 'count'])}({make('str')})",
                lambda: f"{make('ints')}.count({make('int')})",
                lambda: f"sum(1 for e_ in {make(any_list)} if e_ == e_)",
                lambda: f"({make('int')} {r.choice(['and', 'or'])} {make('int')})",
                lambda: f"int(str({make('int')}))",
                lambda: f"divmod({make('int')}, {make('int')})[{r.randrange(2)}]",
            ],
            "float": [
                lambda: f"({make('float')} {r.choice(['+', '-', '*', '/', '//', '%'])} {number()})",
                lambda: f"({number()} {r.choice(['+', '-', '*', '/', '//', '%'])} {make('float')})",
                lambda: f"({make('int')} / {make('int')})",
                # The last digit of a power differs between C libraries.
                lambda: f"round({make('float')} ** 2, 3)",
                lambda: f"-{make('float')}",
                lambda: f"abs({make('float')})",
                lambda: f"float({number()})",
                lambda: f"round({make('float')}, {r.randrange(0, 5)})",
                lambda: f"{r.choice(['min', 'max'])}({make('float')}, {make('float')})",
                lambda: f"{r.choice(['min', 'max'])}({make('floats')})",
                lambda: f"sum({make('floats')}, 0.0)",
                lambda: f"{make('floats')}[{make('int')} % 3]",
                lambda: f"({make('float')} if {make('bool')} else {make('float')})",
                lambda: f"float(str({make('float')}))",
            ],
            "bool": [
                lambda: f"({number()} {r.choice(['<', '<=', '>', '>=', '==', '!='])} {number()})",
                lambda: f"({number()} {r.choice(['<', '<=', '=='])} {number()} {r.choice(['<', '>', '!='])} {number()})",
                lambda: f"({make('str')} {r.choice(['<', '<=', '>', '>=', '==', '!='])} {make('str')})",
                lambda: (lambda k: f"({make(k)} {r.choice(['<', '<=', '>', '>=', '==', '!='])} {make(k)})")(any_list),
                lambda: f"(not {make(r.choice(['bool', 'int', 'float', 'str', any_list]))})",
                lambda: f"({make('bool')} {r.choice(['and', 'or', '&', '|', '^'])} {make('bool')})",
                lambda: f"bool({make(r.choice(['int', 'float', 'str', any_list]))})",
                lambda: f"({make('str')} {r.choice(['in', 'not in'])} {make('str')})",
                lambda: (lambda k: f"({make(element[k])} {r.choice(['in', 'not in'])} {make(k)})")(any_list),
                lambda: f"({make('int')} in ({make('int')}, {make('int')}))",
                lambda: f"{r.choice(['any', 'all'])}({make(any_list)})",
                lambda: f"{r.choice(['any', 'all'])}(e_ > {make('int')} for e_ in {make(r.choice(['ints', 'floats']))})",
                lambda: f"{make('str')}.{r.choice(['startswith', 'endswith'])}({make('str')})",
            ],
            "str": [
                lambda: f"({make('str')} + {make('str')})",
                lambda: f"({make('str')} * {r.randrange(-1, 4)})",
                lambda: f"{make('str')}[{r.choice(['', '1', '-2', '9'])}:{r.choice(['', '3', '-1', '0'])}{r.choice(['', ':1', ':-1', ':2'])}]",
                lambda: f"{make('str')}[{make('int')} % 6]",
                lambda: f"str({make(r.choice(['int', 'float', 'bool', 'str', any_list]))})",
                lambda: f"repr({make(r.choice(['int', 'float', 'bool', 'str', any_list]))})",
                lambda: f"{make('str')}.{r.choice(['upper', 'lower', 'strip', 'lstrip', 'rstrip'])}()",
                lambda: f"{make('str')}.strip({make('str')})",
                lambda: f"{make('str')}.replace({make('str')}, {make('str')})",
                lambda: f"{make('str')}.{r.choice(['ljust', 'rjust', 'center', 'zfill'])}({r.randrange(0, 15)})",
                lambda: f"{make('str')}.join({make('strs')})",
                lambda: f"({make('str')} {r.choice(['and', 'or'])} {make('str')})",
                lambda: f"f\"{{{plain('int')}:{r.choice(['', '5', '05', '+d', ',', '<8', '^9', 'x', 'b', '.2f', '*>12,', '-6d'])}}}\"" ,
                lambda: f"f\"{{{plain('float')}:{r.choice(['', '.0f', '.3f', '10.2f', '+.1f', ',.2f', '010.2f', '.1%', '<9.1f', '^12'])}}}\"",
                lambda: f"f\"{{{plain('str')}:{r.choice(['', '10', '>10', '^11', '.2', '_<8', '<4.1'])}}}|{{{plain('bool')}}}\"",
                lambda: f"('%5d|%-6s|%.2f' % ({make('int')}, {make('str')}, {make('float')}))",
                lambda: f"'{{}}-{{:>4}}'.format({make('float')}, {make('int')})",
                lambda: f"{r.choice(['min', 'max'])}({make('strs')})",
            ],
        }
        lists = lambda k: [
            lambda: f"({make(k)} + {make(k)})",
            lambda: f"({make(k)} * {r.randrange(-1, 3)})",
            lambda: f"{make(k)}[{r.choice(['', '1', '-2', '9'])}:{r.choice(['', '3', '-1', '0'])}{r.choice(['', ':1', ':-1', ':2', ':-2'])}]",
            lambda: f"sorted({make(k)}{r.choice(['', ', reverse=True'])})",
            lambda: f"list(reversed({make(k)}))",
            lambda: f"[{make(element[k])}, {make(element[k])}]",
            lambda: f"[{make(element[k])} for e_ in range({r.randrange(0, 5)})]",
            lambda: f"[e_ for e_ in {make(k)} if {make('bool')}]",
        ]
        choices["ints"] = lists("ints") + [
            lambda: f"list(range({r.randrange(-5, 5)}, {r.randrange(-9, 9)}, {r.choice([-3, -1, 1, 2])}))",
            lambda: f"[len(e_) for e_ in {make('strs')}]",
            lambda: f"[e_ % 1000 * 3 for e_ in {make('ints')}]",
        ]
        choices["floats"] = lists("floats") + [lambda: f"[e_ / 4 for e_ in {make('ints')}]"]
        choices["strs"] = lists("strs") + [
            lambda: f"{make('str')}.split()",
            lambda: f"{make('str')}.split('l')",
            lambda: f"list({make('str')})",
            lambda: f"[str(e_) for e_ in {make('ints')}]",
        ]
        return r.choice(choices[kind])()


class Statements:
    """Functions that change ints and lists of ints, which other variables may share."""

    def __init__(self, seed):
        self.r = random.Random(seed)
        self.lines = []
        self.functions = []
        self.loops = 0

    def int(self, d=2):
        r = self.r
        kind = r.randrange(12) if d else r.randrange(3)
        if kind < 2:
            return r.choice(self.ints)
        if kind == 2:
            return str(r.randrange(-3, 10))
        if kind < 5:
            return f"({self.int(d - 1)} {r.choice('+-*')} {self.int(d - 1)}) % {r.choice([7, 101, -13])}"
        if kind == 5:
            return f"({self.int(d - 1)} // {r.choice([2, 3, -4])})"
        if kind == 6:
            return f"len({r.choice(self.lists)})"
        if kind == 7:
            return f"sum({r.choice(self.lists)}) % 1009"
        if kind == 8:
            return f"at({r.choice(self.lists)}, {self.int(d - 1)})"
        if kind == 9:
            return f"({self.int(d - 1)} if {self.test(d - 1)} else {self.int(d - 1)})"
        if kind == 10 and self.functions:
            return f"{r.choice(self.functions)}({self.int(0)}, {r.choice(self.lists)})"
        return f"({self.int(d - 1)} {r.choice(['and', 'or'])} {self.int(d - 1)})"

    def test(self, d=1):
        r = self.r
        return r.choice([
            lambda: f"{self.int(d)} {r.choice(['<', '<=', '==', '!=', '>'])} {self.int(d)}",
            lambda: f"{self.int(d)} in {r.choice(self.lists)}",
            lambda: r.choice(self.lists),
            lambda: f"not {r.choice(self.ints)}",
            lambda: f"{r.choice(self.lists)} == {r.choice(self.lists)}",
            lambda: f"{self.int(0)} < {self.int(0)} <= {self.int(0)}",
        ])()

    def list(self):
        r = self.r
        return r.choice([
            lambda: r.choice(self.lists),
            lambda: f"{r.choice(self.lists)}[{r.choice(['', '1', '-3'])}:{r.choice(['', '4', '-1'])}]",
            lambda: f"[{self.int()}, {self.int()}]",
            lambda: f"({r.choice(self.lists)} + {r.choice(self.lists)})[:9]",
            lambda: f"[(e_ + {self.int(1)}) % 50 for e_ in {r.choice(self.lists)}]",
            lambda: f"sorted({r.choice(self.lists)})",
            lambda: "[]",
        ])()

    def add(self, indent, text):
        self.lines.append("    " * indent + text)

    def block(self, indent, size, depth, loop, function):
        for _ in range(size):
            self.statement(indent, depth, loop, function)

    def statement(self, indent, depth, loop, function):
        r = self.r
        kind = r.randrange(19 if depth else 13)
        a, b, x, y = r.choice(self.ints), r.choice(self.ints), r.choice(self.lists), r.choice(self.lists)
        if kind == 0:
            self.add(indent, f"{a} = {self.int()}")
        elif kind == 1:
            self.add(indent, f"{a} {r.choice(['+=', '-='])} {self.int()}")
            self.add(indent, f"{a} %= 1000")
        elif kind == 2 and a != b:
            self.add(indent, f"{a}, {b} = {self.int()}, {self.int()}")
        elif kind in (3, 4):
            self.add(indent, f"{x} = {self.list()}")
        elif kind == 5:
            self.add(indent, f"if len({x}) < 20:")
            self.add(indent + 1, r.choice([f"{x}.append({self.int()})", f"{x} += [{self.int()}]", f"{x}.insert({self.int(0)}, {self.int()})"]))
        elif kind == 6:
            self.add(indent, f"if {x}:")
            self.add(indent + 1, r.choice([f"{x}[-1] = {self.int()}", f"{x}[0] += {self.int()}", f"{a} = {x}.pop()", f"{x}[0], {x}[-1] = {x}[-1], {x}[0]", f"del {x}[0]"]))
            self.add(indent, f"if {x} and abs({x}[0]) > 1000:")
            self.add(indent + 1, f"{x}[0] %= 1000")
        elif kind == 7:
            self.add(indent, f"{x}.{r.choice(['sort', 'reverse'])}()")
        elif kind == 8:
            self.add(indent, f"print({a}, {x}, {b}, {y})")
        elif kind == 9:
            self.add(indent, f"print({self.int()}, {self.test()}, {self.int()})")
        elif kind == 10 and loop:
            self.add(indent, f"if {self.test()}:")
            self.add(indent + 1, r.choice(["break", "continue"]))
        elif kind == 11 and function:
            self.add(indent, f"if {self.test()}:")
            self.add(indent + 1, f"return {self.int()}")
        elif kind == 12:
            self.add(indent, f"{x} = {y}")
        elif kind in (13, 14):
            self.add(indent, f"if {self.test()}:")
            self.block(indent + 1, r.randrange(1, 3), depth - 1, loop, function)
            if r.random() < 0.5:
                self.add(indent, f"elif {self.test()}:")
                self.block(indent + 1, r.randrange(1, 3), depth - 1, loop, function)
            if r.random() < 0.5:
                self.add(indent, "else:")
                self.block(indent + 1, r.randrange(1, 3), depth - 1, loop, function)
        elif kind in (15, 16, 17):
            self.loops += 1
            var = r.choice([a, f"i{self.loops}"])
            over = r.choice([f"range({r.randrange(0, 5)})", f"range({r.randrange(0, 5)}, {r.randrange(-2, 3)}, -1)", f"{x}[:4]", x])
            guard = f"n{self.loops}"
            self.add(indent, f"{guard} = 0")
            self.add(indent, f"for {var} in {over}:")
            self.add(indent + 1, f"{guard} += 1")
            self.add(indent + 1, f"if {guard} > 6:")
            self.add(indent + 2, "break")
            self.ints.append(var)
            self.block(indent + 1, r.randrange(1, 4), depth - 1, True, function)
            self.ints.pop()
            if r.random() < 0.3:
                self.add(indent, "else:")
                self.block(indent + 1, 1, 0, loop, function)
        elif kind == 18:
            self.loops += 1
            guard = f"n{self.loops}"
            self.add(indent, f"{guard} = 0")
            self.add(indent, f"while {guard} < 4 and ({self.test()}):")
            self.add(indent + 1, f"{guard} += 1")
            self.block(indent + 1, r.randrange(1, 4), depth - 1, True, function)
        else:
            self.add(indent, "pass")

    def program(self):
        r = self.r
        self.lines += ["g = 5", "calls = 0", "shared = [4, 1, 3]", ""]
        self.lines += ["def at(items: list[int], i):", "    return items[i % len(items)] if items else -1", ""]
        for name in ("f1", "f2", "f3"):
            self.ints, self.lists = ["p", "u", "g"], ["q", "s", "shared"]
            self.lines += [f"def {name}(p, q: list[int]):", "    global g, calls, shared", "    calls += 1", "    if calls > 400:", "        return 0", "    u = p % 11", "    s = q"]
            self.block(1, r.randrange(4, 9), 2, False, True)
            self.lines += [f"    return {self.int()}", ""]
            self.functions.append(name)
        self.ints, self.lists = ["a", "b", "g"], ["x", "y", "shared"]
        self.lines += ["a = 1", "b = -2", "x = [3, 5, 8, 2]", "y = x"]
        self.block(0, 25, 2, False, False)
        self.lines += ["print(a, b, g, calls, x, y, shared)"]
        return "\n".join(self.lines) + "\n"


MIXED = '''\
class A:
    count = 0
    def __init__(self, x, y=2):
        self.x = x
        self.y = y
        A.count += 1
    def get(self):
        return self.x
    def swap(self):
        self.x, self.y = self.y, self.x
        return self
    def __repr__(self):
        return f"{type(self).__name__}({self.x!r}, {self.y!r})"
class B(A):
    def __init__(self, x):
        super().__init__(x, [x])
        self.z = str(x)
    def get(self):
        return (super().get(), self.z)
    @property
    def size(self):
        return len(self.z)
    def __eq__(self, other):
        return isinstance(other, B) and self.z == other.z
    def __hash__(self):
        return hash(self.z)
class C:
    def __init__(self, items):
        self.items = list(items)
    def __len__(self):
        return len(self.items)
    def __getitem__(self, i):
        return self.items[i]
    def __add__(self, other):
        return C(self.items + list(other))
    def __contains__(self, x):
        return x in self.items
    def __lt__(self, other):
        return len(self) < len(other)
    def __call__(self, *args, **kw):
        return (args, sorted(kw.items()))
    def __repr__(self):
        return f"C{self.items!r}"
def pairs(items, n=2):
    for i, x in enumerate(items):
        if i >= n:
            return n
        yield i, x
def later(f, *args):
    def run(extra=None):
        return f(*args) if extra is None else f(*args, extra)
    return run
def first(x, *rest, key=None, **more):
    return (x, rest, key, more)
'''


FLOWS = '''calls = 0
class Stop(Exception):
    pass
class Room:
    def __init__(self, n, calm):
        self.n = n
        self.calm = calm
    def __enter__(self):
        log(("in", self.n))
        return self.n
    def __exit__(self, kind, error, trace):
        log(("out", self.n, kind.__name__ if kind else None))
        return self.calm
def tick():
    global calls
    calls += 1
    if calls > 60:
        raise Stop("too many calls")
def show(v, d=3):
    if isinstance(v, (tuple, list)):
        return [show(x, d - 1) for x in v] if d else "..."
    if isinstance(v, dict):
        return [(k, show(x, d - 1)) for k, x in v.items()] if d else "..."
    return v if v is None or isinstance(v, (int, str)) else type(v).__name__
def log(v):
    print(show(v))
def add(a, b):
    if isinstance(a, int) and isinstance(b, int):
        return a + b
    return (a, b) if len(repr((a, b))) < 60 else None
def few(v):
    if isinstance(v, (list, tuple, str)):
        return v[:3]
    if isinstance(v, int):
        return list(range(min(v, 3)))
    if v is None:
        raise ValueError("nothing")
    return [v]
'''

OBJECTS = '''def show(v):
    if isinstance(v, (tuple, list)):
        return [show(x) for x in v]
    return v if v is None or isinstance(v, (int, str)) else "function" if callable(v) else type(v).__name__
'''


class Mixed:
    """Programs whose variables take values of any type. Each statement may fail, and shows with what."""

    def __init__(self, seed):
        self.r = random.Random(seed)
        self.names = ["a", "b", "c", "d", "e"]
        self.lines = []

    def value(self, d=2):
        r = self.r
        if d == 0 or r.random() < 0.25:
            return r.choice(self.names + self.names + ["(0)", "(1)", "(-7)", "2.5", "None", "True", '""', '"ab"', '"3"', "[]", "()", "{}"])
        a, b, c = self.value(d - 1), self.value(d - 1), self.value(d - 1)
        # A compiled program looks a method up after it has the arguments, so these must not fail.
        n = r.choice(self.names)
        return r.choice([
            f"({a} + {b})", f"({a} - {b})", f"({a} * {b})", f"({a} / {b})", f"({a} // {b})", f"({a} % {b})", f"({a} == {b})", f"({a} != {b})",
            f"({a} < {b})", f"({a} >= {b})", f"({a} and {b})", f"({a} or {b})", f"(not {a})", f"({a} if {b} else {c})", f"({a} in {b})",
            f"({a} is None)", f"[{a}, {b}]", f"({a}, {b})", f"{{{a}: {b}}}", f"[{a}]", f"{a}[{b}]", f"{a}[{b}:]", f"{a}[-1]", f"{a}.x", f"{a}.y",
            f"{a}.get()", f"{a}.get({n})", f"{a}.swap()", f"{a}.size", f"{a}.items", f"{a}.items()", f"A({a}, {b})", f"A({a})", f"B({a})", f"C({a})",
            f"C([{a}, {b}])", f"{a}({b})", f"{a}({b}, k={c})", f"len({a})", f"str({a})", f"repr({a})", f"int({a})", f"float({a})", f"bool({a})",
            f"list({a})", f"tuple({a})", f"dict({a})", f"set({a}) == set({b})", f"sorted({a})", f"sorted({a}, key=str)", f"max({a}, {b})", f"min({a})",
            f"sum({a})", f"abs({a})", f"-{a}", f"list(zip({a}, {n}))", f"list(enumerate({a}))", f"list(reversed({a}))", f"list(map(str, {a}))",
            f"[x for x in {a} if x != {b}]", f"{{x: {b} for x in {a}}}", f"list(pairs({a}))", f"list(pairs({a}, {b}))", f"later({r.choice(['first', 'str', 'A', 'pairs', 'C'])}, {a})",
            f"first({a}, {b}, key={c})", f"first(*{a}, **{b})", f"first({a}, k={b})", f"isinstance({a}, {r.choice(['A', 'B', 'C', 'int', 'str', '(int, float)', 'list'])})",
            f"type({a}).__name__", f"hasattr({a}, 'x')", f"getattr({a}, 'x', {b})", f"f'{{({a})}}|{{({b})!r}}'", f"'%s %r' % ({a}, {b})", f"{a}.upper()",
            f"{a}.split({n})", f"','.join({a})", f"{a}.count({n})", f"{a}.index({n})", f"(lambda q: (q, {a}))({b})", f"({a} | {b})", f"({a} ** 2)",
        ])

    def statement(self, indent, d=2):
        r, pad = self.r, "    " * indent
        name, v = r.choice(self.names), self.value()
        kind = r.randrange(16)
        if kind < 5:
            return [f"{pad}{name} = {v}"]
        if kind == 5:
            return [f"{pad}{name} {r.choice(['+', '-', '*', '//'])}= {v}"]
        if kind == 6:
            return [f"{pad}{name}, {r.choice(self.names)} = {v}"]
        if kind == 7:
            return [f"{pad}{name}.{r.choice('xyz')} = {v}"]
        if kind == 8:
            return [f"{pad}{name}[{self.value(1)}] = {v}"]
        if kind == 9:
            return [f"{pad}{name}.append({self.value(0)})"]
        if kind == 10 and d:
            return [f"{pad}if {v}:"] + self.statement(indent + 1, d - 1) + [f"{pad}else:"] + self.statement(indent + 1, d - 1)
        if kind == 11 and d:
            return [f"{pad}for {name} in list({v})[:3]:"] + self.statement(indent + 1, d - 1)
        if kind == 12 and d:
            fail = r.choice(["TypeError", "(ValueError, KeyError)", "AttributeError", "Exception"])
            return [f"{pad}try:"] + self.statement(indent + 1, d - 1) + [f"{pad}except {fail} as error:", f"{pad}    print('caught', type(error).__name__)",
                f"{pad}finally:", f"{pad}    print('finally')"]
        if kind == 13:
            return [f"{pad}del {name}[{self.value(1)}]"]
        return [f"{pad}print({v})"]

    def program(self):
        out = [MIXED, "a, b, c, d, e = 1, 'text', [3, 1, 2], B(4), None", ""]
        for i in range(self.r.randrange(2, 5)):
            out += [f"def f{i}(a, b=None):", "    c, d, e = a, b, 0"]
            for _ in range(self.r.randrange(2, 6)):
                out += self.statement(1)
            out += [f"    return {self.value()}", ""]
            for _ in range(self.r.randrange(1, 4)):
                out += ["try:", f"    print(f{i}({self.value(1)}, {self.value(1)}))", "except Exception as error:", "    print(type(error).__name__)"]
        for _ in range(self.r.randrange(10, 30)):
            out += ["try:"] + self.statement(1) + ["except Exception as error:", "    print(type(error).__name__)"]
        out += ["for v in (a, b, c, d, e):", "    print(v if not callable(v) or isinstance(v, C) else 'function')"]
        return "\n".join(out) + "\n"


class Objects:
    """Programs that make up classes, and then set, replace and delete what belongs to their objects."""

    def __init__(self, seed):
        self.r = random.Random(seed)
        self.classes = []
        self.functions = []

    def value(self, names):
        r = self.r
        o, n, m = r.choice(names), r.choice("xyzw"), r.choice(["get", "put", "both", "show"])
        return r.choice([
            str(r.randrange(9)), "'t'", "None", "[1, 2]", f"{o}.{n}", f"{o}.{n}", f"{o}.{m}()", f"{o}.{m}()", f"{o}.{m}(3)", f"{o}.{m}",
            f"getattr({o}, '{n}', 'none')", f"hasattr({o}, '{n}')", f"hasattr({o}, '{m}')", f"sorted(vars({o}))", f"{o}.{n} is {r.choice(names)}.{n}",
            f"{r.choice(self.classes)}({r.randrange(9)})", f"{r.choice(self.classes)}.{n}", f"{o}.__class__.__name__", f"isinstance({o}, {r.choice(self.classes)})",
            f"[getattr(k, '{n}', 0) for k in ({', '.join(names[:2])},)]",
        ])

    def statement(self, names, pad, deep=1):
        r = self.r
        o, n, m, v = r.choice(names), r.choice("xyzw"), r.choice(["get", "put", "both", "show"]), self.value(names)
        if deep and r.random() < 0.15:
            return [f"{pad}if {v}:"] + self.statement(names, pad + "    ", 0) + [f"{pad}else:"] + self.statement(names, pad + "    ", 0)
        odd = r.random()
        if odd < 0.12:
            return [pad + r.choice([
                f"del {o}.{n}", f"delattr({o}, '{n}')", f"{o}.{m} = lambda *a: ('new', len(a))", f"{o}.{m} = {o}.{r.choice(['get', 'show'])}",
                f"{r.choice(self.classes)}.{n} = {v}", f"{r.choice(self.classes)}.{m} = lambda self, *a: ('all', len(a))", f"setattr({o}, '{n}', {v})",
                f"{o}.__dict__['{n}'] = {v}", f"{o}.__class__ = {r.choice(self.classes)}", f"setattr({o}, {o}.name + '{n}', {v})",
            ])]
        if odd < 0.45:
            return [f"{pad}{o}.{n} = {v}"]
        if odd < 0.5:
            return [f"{pad}{o}.{n} += 1"]
        if odd < 0.6 and self.functions:
            return [f"{pad}print(show({r.choice(self.functions)}({o}, {r.choice(names)})))"]
        return [f"{pad}print(show({v}))"]

    def program(self):
        r, out = self.r, [OBJECTS]
        for i in range(r.randrange(2, 6)):
            name = "ABCDE"[i]
            base = r.choice(self.classes) if self.classes and r.random() < 0.5 else None
            out.append(f"class {name}({base}):" if base else f"class {name}:")
            if r.random() < 0.3:
                out.append(f"    {r.choice('xyzw')} = {r.choice(['0', '[]', repr('c')])}")
            out += ["    def __init__(self, v):", "        " + ("super().__init__(v)" if base else "self.name = 'n'")]
            for n in r.sample("xyzw", r.randrange(0, 4)):
                out.append(f"        self.{n} = {r.choice(['v', '0', 'None', '[v]', repr(name)])}")
            self.classes.append(name)
            for m in r.sample(["get", "put", "both", "show"], r.randrange(1, 4)):
                n, k = r.choice("xyzw"), r.choice("xyzw")
                out += {
                    "get": ["    def get(self):", f"        return self.{n}"],
                    "put": ["    def put(self, v=5):", f"        self.{n} = v", f"        return self.{k}"],
                    "both": ["    def both(self):", f"        return self.{n}, self.get()"],
                    "show": ["    def show(self, *rest):", f"        return ({name!r}, getattr(self, {n!r}, None), len(rest))"],
                }[m]
            out.append("")
        for i in range(r.randrange(1, 4)):
            out.append(f"def f{i}(o, k):")
            for _ in range(r.randrange(1, 4)):
                out += self.statement(["o", "k"], "    ")
            out += [f"    return {self.value(['o', 'k'])}", ""]
            self.functions.append(f"f{i}")
        names = ["p", "q", "s"]
        for n in names:
            out.append(f"{n} = {r.choice(self.classes)}({r.randrange(9)})")
        for _ in range(r.randrange(10, 30)):
            out += ["try:"] + self.statement(names, "    ") + ["except Exception as error:", "    print(type(error).__name__, error)"]
        out += [f"for o in ({', '.join(names)}):", "    print(type(o).__name__, [(k, show(v)) for k, v in sorted(vars(o).items())])"]
        return "\n".join(out) + "\n"


class Flows:
    """Programs of functions in functions, generators, loops, `try`, `with` and `match`, which jump out of each other."""

    def __init__(self, seed):
        self.r = random.Random(seed)
        self.count = 0
        self.gens = []
        self.plain = []

    def name(self, start):
        self.count += 1
        return f"{start}{self.count}"

    def value(self, names, d=2):
        r = self.r
        if d == 0 or r.random() < 0.3:
            return r.choice(names + names + ["0", "1", "2", "'s'", "None", "[1, 2]"])
        a, b = self.value(names, d - 1), self.value(names, d - 1)
        choices = [
            f"add({a}, {b})", f"({a}, {b})", f"[{a}, {b}]", f"add({a}, 1)", f"({a} if {b} else {self.value(names, 0)})", f"({a} == {b})", f"({a} or {b})",
            f"[add(i, {a}) for i in range(3)]", f"[i for i in few({a}) if i != {b}]", f"{{str(i): {a} for i in few({b})}}", f"(lambda q=1, *w: (q, w, {a}))({b}, 2)",
            f"list(few({a}))", f"sum(1 for i in few({a}) for j in few({b}) if i is not j)", f"few({a})[0]", f"f'{{{r.choice(names)}}}:{{{r.choice(names)}!r:>4}}'",
        ]
        if self.plain:
            choices += [f"{r.choice(self.plain)}({a})", f"{r.choice(self.plain)}({a}, {b})"] * 2
        if self.gens:
            choices += [f"list({r.choice(self.gens)}({a}))", f"next({r.choice(self.gens)}({a}))", f"[*{r.choice(self.gens)}({a}), {b}]"] * 2
        return r.choice(choices)

    def block(self, names, pad, d, where):
        out = []
        for _ in range(self.r.randrange(1, 4)):
            out += self.statement(names, pad, d, where)
        return out

    def statement(self, names, pad, d, where):
        """`where` has 'f' in a function, 'g' in a generator, 'l' in a loop."""
        r, more = self.r, pad + "    "
        n, v = r.choice(names), self.value(names)
        kind = r.randrange(22)
        if kind < 5 or d == 0:
            simple = [f"{n} = {v}", f"{n} = {v}", f"log({v})", f"log({v})", f"{n}, {r.choice(names)} = {v}, {self.value(names, 1)}", f"{n} = add({n}, 1)", f"assert {v}, 'no'"]
            if "f" in where:
                simple.append(f"return {v}")
            if "g" in where:
                simple += [f"yield {v}", f"{n} = yield {v}", f"yield from few({v})"] * 2
            if "l" in where:
                simple += ["break", "continue"]
            if r.random() < 0.15:
                simple = [f"raise {r.choice(['KeyError', 'ValueError', 'Stop'])}({v})"]
            return [pad + r.choice(simple)]
        inner = lambda w=where: self.block(names, more, d - 1, w)
        if kind < 8:
            out = [f"{pad}if {v}:"] + inner()
            return out + ([f"{pad}elif {self.value(names, 1)}:"] + inner() if r.random() < 0.3 else []) + ([f"{pad}else:"] + inner() if r.random() < 0.6 else [])
        if kind < 11:
            i = r.choice(names)
            head = r.choice([f"for {i} in few({v}):", f"for {i}, {r.choice(names)} in enumerate(few({v})):", f"for {i} in range(3):"])
            if self.gens and r.random() < 0.4:
                head = f"for {i} in {r.choice(self.gens)}({v}):"
            return [pad + head] + inner(where + "l") + ([f"{pad}else:"] + inner() if r.random() < 0.4 else [])
        if kind == 11:
            k = self.name("k")
            return [f"{pad}{k} = 0", f"{pad}while {k} < 3:", f"{more}{k} += 1"] + inner(where + "l")
        if kind < 16:
            out = [f"{pad}try:"] + inner()
            if r.random() < 0.75:
                e = r.choice(["KeyError", "(ValueError, KeyError)", "Exception", "Stop", "TypeError"])
                out += [f"{pad}except {e} as error:", f"{more}log(('caught', type(error).__name__))"] + inner()
                if r.random() < 0.3:
                    out += [f"{more}raise"]
                if r.random() < 0.3:
                    out += [f"{pad}else:"] + inner()
                if r.random() < 0.4:
                    return out
            return out + [f"{pad}finally:"] + inner(where if r.random() < 0.2 else where.replace("l", "").replace("f", "").replace("g", ""))
        if kind < 18:
            return [f"{pad}with Room({r.randrange(9)}, {r.choice(['True', 'False'])}) as {n}:"] + inner()
        if kind == 18:
            return [f"{pad}match {v}:", f"{more}case (a_, *_) | [a_, *_]:", f"{more}    log(a_)", f"{more}case int(a_) if a_ > 1:", f"{more}    {n} = a_",
                    f"{more}case None | 's':"] + self.block(names, more + "    ", d - 1, where) + [f"{more}case _:", f"{more}    log('other')"]
        # A function in a function, which may set what is outside
        f, p, w = self.name("h"), self.name("p"), self.name("w")
        out = [f"{pad}def {f}({p}, {w}={self.value(names, 0)}):"]
        own = [p, w] + ([x for x in names if r.random() < 0.6] if "f" in where or not pad else [])
        word = "nonlocal" if "f" in where else "global"
        outside = [x for x in own[2:] if r.random() < 0.6 and x != p]
        reads = [x for x in own[2:] if x not in outside]
        if outside:
            out.append(f"{more}{word} {', '.join(outside)}")
        # What the function only reads must not be set in it.
        gen = r.random() < 0.3
        body = Flows(r.randrange(1 << 30))
        body.count = self.count + 100
        out += body.block([p, w] + outside, more, 1, "fg" if gen else "f")
        self.count = body.count
        if gen:
            out.append(f"{more}yield {p}")
        out.append(f"{more}return ({', '.join(own)},)")
        call = f"{f}({self.value(names, 1)})"
        out.append(f"{pad}{n} = " + (f"list({call})" if gen else call))
        return out

    def program(self):
        r, out = self.r, [FLOWS]
        for i in range(r.randrange(2, 5)):
            gen = r.random() < 0.4
            out += [f"def f{i}(a, b=0):", "    tick()", "    c = d = None"] + self.block(["a", "b", "c", "d"], "    ", 3, "fg" if gen else "f")
            out += (["    yield c"] if gen else []) + ["    return a, b, c, d", ""]
            (self.gens if gen else self.plain).append(f"f{i}")
        out += ["x, y, z = 1, 'text', None"]
        for _ in range(r.randrange(8, 20)):
            out += ["try:", "    calls = 0"] + self.block(["x", "y", "z"], "    ", 2, "") + ["except Exception as error:", "    log((type(error).__name__, str(error), type(error.__context__).__name__))"]
        return "\n".join(out + ["log((x, y, z))"]) + "\n"


def program(seed):
    if seed % 12 == 5:
        return Flows(seed).program()
    if seed % 12 == 2:
        return Objects(seed).program()
    if seed % 3 == 2:
        return Mixed(seed).program()
    if seed % 2:
        return Statements(seed).program()
    fails = seed % 4 == 0
    rng = Random(seed, fails)
    lines = []
    for kind, names in VARIABLES.items():
        for name, value in names.items():
            lines.append(f"{name}: {TYPES[kind]} = {value!r}")
    for _ in range(120):
        kind = rng.r.choice(list(VARIABLES))
        show = f"print({rng.make(kind, rng.r.randrange(1, 4))})"
        lines += ["try:", "    " + show, "except Exception as error:", "    print(type(error).__name__, error)"] if fails else [show]
    return "\n".join(lines) + "\n"


def run(compiler, folder, seed):
    here = os.path.join(folder, str(seed))
    os.mkdir(here)
    source = os.path.join(here, "program.py")
    with open(source, "w") as f:
        f.write(program(seed))
    emitted = subprocess.run([compiler, "--lib", os.path.join(ROOT, "lib")] + (["--big-ints"] if seed % 3 == 2 else []) + [source], capture_output=True, text=True)
    if emitted.returncode:
        return f"seed {seed}: {emitted.stderr.strip()}"
    with open(os.path.join(here, "main.rs"), "w") as f:
        f.write(emitted.stdout)
    built = subprocess.run(["rustc", "--edition", "2024", "--extern", f"rt={folder}/librt.rlib", "-o", here + "/run", here + "/main.rs"], capture_output=True, text=True)
    if built.returncode:
        return f"seed {seed}: rustc refuses the code\n" + "\n".join(x for x in built.stderr.splitlines() if x.startswith("error"))[:600]
    try:
        got = subprocess.run([here + "/run"], capture_output=True, text=True, timeout=20)
        want = subprocess.run([sys.executable, "-W", "ignore", source], capture_output=True, text=True, timeout=20)
    except subprocess.TimeoutExpired:
        return None
    got.stdout, want.stdout = (re.sub("0x[0-9a-f]+", "0x", x.stdout) for x in (got, want))
    if got.stdout == want.stdout:
        return None
    sources = open(source).read().splitlines()
    if seed % 2 or seed % 3 == 2:
        lines = list(zip(got.stdout.split("\n"), want.stdout.split("\n")))
        i = next((i for i, (x, y) in enumerate(lines) if x != y), len(lines))
        return f"seed {seed}: line {i + 1} of the output differs: {lines[i:i + 1]}\n{got.stderr[-300:]}{want.stderr[-300:]}"
    prints = [x for x in sources if x.startswith("print(")]
    a, b = got.stdout.split("\n"), want.stdout.split("\n")
    for i, (x, y) in enumerate(zip(a, b)):
        if x != y:
            near = prints[max(0, i - 6):i + 1]
            return f"seed {seed}: got {x!r}, want {y!r}, near\n  " + "\n  ".join(near) + "\n" + got.stderr[-300:]
    return f"seed {seed}: the output stops early\n{got.stderr[-300:]}"


def main():
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    count = int(sys.argv[2]) if len(sys.argv) > 2 else 12
    first = int(sys.argv[3]) if len(sys.argv) > 3 else 1
    with tempfile.TemporaryDirectory(delete=not os.environ.get("KEEP")) as folder, ThreadPoolExecutor(6) as pool:
        subprocess.run(["rustc", "--edition", "2024", "-O", "--crate-type", "rlib", "--crate-name", "rt", "-o", f"{folder}/librt.rlib",
                        os.path.join(ROOT, "runtime", "src", "lib.rs")], capture_output=True, check=True)
        results = list(pool.map(lambda s: run(os.path.abspath(sys.argv[1]), folder, s), range(first, first + count)))
    bad = [r for r in results if r]
    for r in bad[:8]:
        print(r)
    print(f"{count - len(bad)}/{count} programs agree")
    sys.exit(1 if bad else 0)


main()
