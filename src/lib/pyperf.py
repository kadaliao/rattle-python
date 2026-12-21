# The part of the pyperf module that the programs of pyperformance use. It also runs under CPython,
# so that both are measured in the same way.
#
# --loops=N and --values=N fix how often a benchmark runs; otherwise a value takes a tenth of a second
# or more, and the best of five counts. --check runs everything once and shows no times, but results.

import sys
import time

perf_counter = time.perf_counter

class Namespace:
    pass

class _Option:
    def __init__(self, names, dest, action, kind, default, nargs):
        self.names = names
        self.dest = dest
        self.action = action
        self.kind = kind
        self.default = default
        self.nargs = nargs

class ArgumentParser:
    def __init__(self):
        self.options = []

    def add_argument(self, *names, dest=None, action="store", type=None, default=None, nargs=None, const=None,
                     help=None, metavar=None, choices=None, required=False):
        if dest is None:
            dest = names[0]
            for name in names:
                if name.startswith("--"):
                    dest = name
                    break
            dest = dest.lstrip("-").replace("-", "_")
        if action == "store_true" and default is None:
            default = False
        self.options.append(_Option(names, dest, action, type, default, nargs))

    def parse_args(self, words):
        out = Namespace()
        for option in self.options:
            setattr(out, option.dest, option.default)
        free = [option for option in self.options if not option.names[0].startswith("-")]
        at = 0
        while at < len(words):
            word = words[at]
            at += 1
            name, eq, value = word.partition("=")
            found = None
            for option in self.options:
                if name in option.names:
                    found = option
            if not word.startswith("-"):
                if not free:
                    raise SystemExit("unrecognized arguments: " + word)
                found = free.pop(0)
                value = word
            elif found is None:
                raise SystemExit("unrecognized arguments: " + word)
            elif found.action == "store_true":
                setattr(out, found.dest, True)
                continue
            elif not eq:
                value = words[at]
                at += 1
            setattr(out, found.dest, value if found.kind is None else found.kind(value))
        return out

def _shown(x):
    if x is None or isinstance(x, (bool, int, float, str)):
        return True
    return isinstance(x, (list, tuple)) and all(_shown(y) for y in x)

class Runner:
    def __init__(self, add_cmdline_args=None, values=None, processes=None, loops=None, warmups=None, min_time=None, metadata=None):
        self.metadata = {}
        self.argparser = ArgumentParser()
        self.loops = 0
        self.values = 5
        self.check = False
        self.words = []
        for word in sys.argv[1:]:
            if word.startswith("--loops="):
                self.loops = int(word[8:])
            elif word.startswith("--values="):
                self.values = int(word[9:])
            elif word == "--check":
                self.check = True
            else:
                self.words.append(word)

    def parse_args(self):
        return self.argparser.parse_args(self.words)

    def _measure(self, name, run, inner):
        if self.check:
            run(1)
            print(name, "ran")
            return
        loops = self.loops
        best = None
        if loops == 0:
            loops = 1
            while True:
                took = run(loops)
                if took >= 0.1:
                    break
                loops *= 2
            best = took
        for _ in range(self.values if best is None else self.values - 1):
            took = run(loops)
            if best is None or took < best:
                best = took
        print(f"{name}: {best / loops / inner * 1000:.6g} ms", file=sys.stderr)

    # The compiler turns bench_func(name, f, x) into _bench_func(name, lambda: f(x)), and the others alike.
    def _bench_func(self, name, func, inner_loops=1):
        result = None

        def run(loops):
            nonlocal result
            start = perf_counter()
            for _ in range(loops):
                result = func()
            return perf_counter() - start

        self._measure(name, run, inner_loops or 1)
        if self.check and _shown(result):
            print(result)

    def _bench_time_func(self, name, func, inner_loops=1):
        self._measure(name, func, inner_loops or 1)

    def _bench_async_func(self, name, func, inner_loops=1, loop_factory=None):
        import asyncio

        async def run(loops):
            start = perf_counter()
            for _ in range(loops):
                await func()
            return perf_counter() - start

        self._measure(name, lambda loops: asyncio.run(run(loops)), inner_loops or 1)

    def bench_func(self, name, func, *args, inner_loops=1):
        self._bench_func(name, lambda: func(*args), inner_loops)

    def bench_time_func(self, name, func, *args, inner_loops=1):
        self._bench_time_func(name, lambda loops: func(loops, *args), inner_loops)

    def bench_async_func(self, name, func, *args, inner_loops=1, loop_factory=None):
        self._bench_async_func(name, lambda: func(*args), inner_loops)
