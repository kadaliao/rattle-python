# rattle-python

A Python interpreter written in [Rattle](https://github.com/anthropics/rattle), Anthropic's Rust-like language with machine-checked proofs. Rattle proved that no Python program can make this interpreter do anything undefined, such as read past the end of a buffer or use memory after freeing it. No proof was written by hand.

[中文说明](README.zh-CN.md)

```console
$ ./rattle-python bench/mandelbrot.py
...
..............::----------------======+++*.--   -=+:### =-.-@%%@**==------::::
..............:---------------====+++++**%.*#+%-###########-=:%*  +=-------:::
.............:-------------===++++++++**%@.+ ##################+:*++=-------::
.............:----------===****++++***%%: :####################+ %*+==-------:
............:------=====++*@:@%%@+@%%%@@*%######################@-.+==-------:
............----======+++**@.@=+-:*.. .:*#######################%:%+===-------
............--======+++++*%@.*######=%=+#########################@%+===-------
............=======+++**:  :.##########=######################### *+===-------
............=++++****%%@.--=%##########%########################.*++===-------
............##################################################%.%*++===-------
...
```

- A tree-walking interpreter for a subset of Python 3, in 4,600 lines of Rattle.
- One static executable of 750 KB for x86-64 Linux.
- On 13 tests and 9 benchmark programs, it prints the same bytes as CPython.
- It's 2 to 5 times slower than CPython 3.10 on most code, and much slower with long strings and big dicts. See [Speed](#speed).

This is an independent project, not made or endorsed by Anthropic.

## What the proof says

The whole executable is verified, Rattle's standard library included, under the assumptions in Rattle's [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md). Whatever Python program you give it, the interpreter's code can't touch memory that it shouldn't.

That's all the proof says. It doesn't say that the interpreter follows Python's semantics, which only the tests check. The interpreter can still stop with a panic, or run out of memory or stack.

The sources are written in Rattle's [Rust dialect](https://github.com/anthropics/rattle/blob/main/rattle/tests/dialect/README.md). So they are `.rs` files that are also valid Rust, and rustc compiles them too, though without any proof. They don't use Rattle's contracts, which state what a function does and prove it.

## Try it

Download `rattle-python-v0.1.0-x86_64-linux.tar.gz` from [the releases](https://github.com/kadaliao/rattle-python/releases). It needs x86-64 Linux, on a processor with AVX2 (Intel since 2013, AMD since 2015). On an older one it stops with "Illegal instruction". On a Mac with Apple silicon it runs in a Linux machine of [OrbStack](https://orbstack.dev), which runs x86-64 programs through Rosetta.

```sh
sha256sum -c SHA256SUMS
tar -xzf rattle-python-v0.1.0-x86_64-linux.tar.gz
cd rattle-python-v0.1.0
./rattle-python -c 'print(sum([i * i for i in range(10)]), "squares")'
tests/run.sh ./rattle-python
bench/bench.sh ./rattle-python python3
```

## What it supports

- **Values**: `int` (64 bits, where overflow raises `OverflowError`), `float`, `bool`, `None`, `str`, `list`, `tuple`, `dict` (in insertion order) and `range`.
- **Expressions**: arithmetic and bitwise operators, chained comparisons, `and`, `or` and `not`, `in`, `is`, conditional expressions, indexing, slicing, calls with keyword, `*` and `**` arguments, `lambda`, f-strings with format specs, and list and dict comprehensions.
- **Statements**: assignment with unpacking, augmented assignment, `if`, `while`, `for` (both with `else`), `def` with defaults, `*args` and `**kwargs`, closures with `nonlocal` and `global`, `class` with inheritance, `super()` and operator methods, `try`, `except`, `else` and `finally`, `raise`, `assert` and `del`.
- **Builtins**: `print`, `len`, `range`, `int`, `float`, `str`, `bool`, `abs`, `min`, `max`, `sum`, `list`, `tuple`, `dict`, `sorted`, `reversed`, `enumerate`, `zip`, `map`, `filter`, `isinstance`, `repr`, `ord`, `chr`, `any`, `all`, `round`, `divmod`, `pow`, `type`, `hasattr`, `getattr`, `setattr`, `callable`, `hex` and `bin`, and the common methods of `str`, `list` and `dict`.

It's missing `import` and so the whole standard library, generators and `yield`, decorators, `with`, `async`, sets, big integers, `%` and `.format()` formatting, `input()`, star targets in assignments, and tracebacks with line numbers. `map`, `zip`, `enumerate` and `dict.keys()` return lists. Most real programs start with `import`, so they won't run.

## Speed

[`bench/`](bench) has 9 small programs. Each time below is the shortest of 3 runs, in seconds, beside the CPython that came with the same machine, and in parentheses is how many times longer Rattle's took. Each program printed the same output in both.

| Program | What it does | Intel: Rattle | Intel: CPython | AMD: Rattle | AMD: CPython |
|---|---|---|---|---|---|
| `hello` | Prints a line | 0.001 (15× faster) | 0.015 | 0.001 (14× faster) | 0.014 |
| `loops` | 4 million loop iterations | 1.836 (2.2×) | 0.828 | 1.409 (1.9×) | 0.736 |
| `sorting` | Sorts 200,000 numbers | 0.379 (2.1×) | 0.177 | 0.300 (2.2×) | 0.139 |
| `mandelbrot` | Floating-point arithmetic | 0.801 (3.2×) | 0.248 | 0.695 (3.3×) | 0.208 |
| `objects` | Creates objects and calls methods | 1.166 (3.9×) | 0.299 | 0.977 (4.0×) | 0.243 |
| `nqueens` | Recursive backtracking | 0.317 (4.7×) | 0.067 | 0.238 (4.4×) | 0.054 |
| `fib` | Recursive calls, `fib(30)` | 1.622 (5.2×) | 0.313 | 1.342 (5.3×) | 0.251 |
| `dicts` | Updates a dict with 1,000 keys | 0.618 (14×) | 0.045 | 0.411 (9.8×) | 0.042 |
| `strings` | Builds strings with `+=` | 7.532 (37×) | 0.206 | 2.494 (15×) | 0.168 |

The Intel machine is a cloud machine with 2 cores of an Intel Haswell processor, and the AMD one has 2 cores of an EPYC 7K62. Both run Linux with CPython 3.10.12. Newer versions of CPython are faster, so against those the gap is wider.

- It starts in about a millisecond, since there's nothing to load.
- Most code is 2 to 5 times slower. The interpreter walks the syntax tree, where CPython compiles to bytecode and has decades of tuning.
- Dicts and strings are the slowest, for reasons in the interpreter rather than in Rattle. A dict looks up a key by comparing it with each key in turn, and `a + b` copies both strings into a new one, so a loop that keeps adding to a string copies it every time.

We haven't compared Rattle's code with rustc's on one machine, so we can't say how much of the gap comes from the compiler.

## Watch Rattle catch a bug

[`demo/bug.patch`](demo/bug.patch) adds a bug to `src/main.rs`. It reads one byte past the end of the program's text:

```rust
    // The bug: this peeks at the byte after the last one, which isn't there.
    let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
```

Rattle refuses to build it, and points at the line:

```text
error: no rule proves this statement: this makes or follows a raw pointer
  --> examples/python-bug/src/main.rs:50:27
   |
50 |     let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
   |                           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    prove it by hand: give `run-read-add {𝓁} : run-read-add-given {𝓁, _}` in proofs/Invariants.antt
```

rustc compiles the same code, and the program runs as if nothing were wrong. It prints `hello` and exits with 0, after reading a byte that belongs to something else. Heartbleed was this kind of bug.

`demo/catch-a-bug.sh RATTLE_DIR OUT_DIR` runs both, after you've built and proved the interpreter as below.

## Build and prove it yourself

You need a checkout of Rattle at commit `3237c149` with its compiler built, as [Rattle's README](https://github.com/anthropics/rattle/blob/main/rattle/README.md#building-from-source) says. That takes four to six hours and 32 GiB of memory. Then:

```sh
scripts/prove.sh /path/to/rattle/rattle out    # RATTLE_DIR is the rattle/ folder in the checkout
tests/run.sh out/python
```

The script copies `src/` to `examples/python/src` in RATTLE_DIR, and then calls the compiler's steps with the arguments that Rattle's Bazel rules give them. It checks Rattle's logic, proves the standard library and the interpreter, and leaves the verified executable in `out/python`. That took about 9 minutes in an arm64 Linux machine with 9 cores of an M1 Max, under Rosetta.

The release was built this way, with a compiler that we bootstrapped in that machine, although Rattle doesn't support doing that. Our compiler's SHA-256 is `23e6913c2e428dbf0972dba09fabd78a4fa6da16f51076cfa222488fc8d781de`, and the executable's is `9dc9117a330742daccf32d72bc6e986f37ed3bdff69988edf9b857de18af48d1`. Three proof runs, with two different builds of the compiler, gave the same bytes. We haven't built the compiler on another machine, so we don't know if yours will give the same ones.

`BUILD.bazel` is meant for `bazel run //examples/python -- FILE.py` in a Rattle checkout, but we haven't tried it.

For a quick check without proofs, rustc is enough:

```sh
rustc --edition 2021 -O src/main.rs -o /tmp/python
tests/run.sh /tmp/python
```

## Layout

| Path | Contents |
|---|---|
| `src/lexer.rs` | Tokens, with `INDENT` and `DEDENT` for the layout |
| `src/parser.rs` | A recursive descent parser |
| `src/ast.rs` | The syntax tree |
| `src/interp.rs` | Values, scopes, classes, exceptions, builtins and methods |
| `src/main.rs` | `python FILE.py` and `python -c CODE` |
| `tests/` | 13 Python programs with CPython's output, and `run.sh` |
| `bench/` | 9 programs to time, and `bench.sh` |
| `demo/` | The bug that Rattle catches |
| `scripts/prove.sh` | Builds and proves the interpreter |

## License

[Apache 2.0](LICENSE). The release's executable includes Rattle's standard library, which is Apache 2.0 as well and contains code from other projects. Their licenses and notices come with it, in `THIRD_PARTY/`.
