#!/usr/bin/env python3
"""Compares random expressions in compiled programs with CPython.

usage: tests/compiled/fuzz.py RATTLE_PYTHON [PROGRAMS] [SEED]

It compiles the generated code with rustc, to be quick. Each expression gives a
value in CPython that fits in 64 bits, so a compiled program has to print the same.
"""
import os
import random
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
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
    def __init__(self, seed):
        self.r = random.Random(seed)

    def make(self, kind, depth):
        """An expression of this type, whose parts all have values that fit."""
        while True:
            text = self.leaf(kind) if depth == 0 or self.r.random() < 0.1 else self.tree(kind, depth - 1)
            try:
                v = eval(text, {"__builtins__": __builtins__, **NAMES})
            except (ZeroDivisionError, IndexError, ValueError, OverflowError, TypeError):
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
            return r.choice(["0.5", "2.0", "1e-3", "3.75", "100.0", "1e16"])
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
                lambda: f"({make('float')} ** 2)",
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


def program(seed):
    rng = Random(seed)
    lines = []
    for kind, names in VARIABLES.items():
        for name, value in names.items():
            lines.append(f"{name}: {TYPES[kind]} = {value!r}")
    for _ in range(120):
        kind = rng.r.choice(list(VARIABLES))
        lines.append(f"print({rng.make(kind, rng.r.randrange(1, 4))})")
    return "\n".join(lines) + "\n"


def run(compiler, folder, seed):
    here = os.path.join(folder, str(seed))
    os.mkdir(here)
    source = os.path.join(here, "program.py")
    with open(source, "w") as f:
        f.write(program(seed))
    emitted = subprocess.run([compiler, "--emit", source], capture_output=True, text=True)
    if emitted.returncode:
        return f"seed {seed}: {emitted.stderr.strip()}"
    with open(os.path.join(here, "main.rs"), "w") as f:
        f.write(emitted.stdout)
    os.symlink(os.path.join(ROOT, "runtime", "rt.rs"), os.path.join(here, "rt.rs"))
    built = subprocess.run(["rustc", "--edition", "2021", "-C", "overflow-checks=on", "-o", here + "/run", here + "/main.rs"], capture_output=True, text=True)
    if built.returncode:
        return f"seed {seed}: rustc refuses the code\n" + "\n".join(x for x in built.stderr.splitlines() if x.startswith("error"))[:600]
    got = subprocess.run([here + "/run"], capture_output=True, text=True)
    want = subprocess.run([sys.executable, source], capture_output=True, text=True)
    if got.stdout == want.stdout:
        return None
    sources = open(source).read().splitlines()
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
        results = list(pool.map(lambda s: run(os.path.abspath(sys.argv[1]), folder, s), range(first, first + count)))
    bad = [r for r in results if r]
    for r in bad[:8]:
        print(r)
    print(f"{count - len(bad)}/{count} programs agree")
    sys.exit(1 if bad else 0)


main()
