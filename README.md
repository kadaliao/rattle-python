# rattle-python

A Python compiler and interpreter written in [Rattle](https://github.com/anthropics/rattle), Anthropic's Rust-like language with machine-checked proofs.

- **The compiler** turns a typed subset of Python into machine code that runs 5 to 67 times as fast as CPython 3.10 on 11 benchmark programs. Each executable that it makes comes with a proof that it's memory safe. No proof is written by hand.
- **The interpreter** runs more of Python, such as classes and exceptions, but slower than CPython. It's proved memory safe too, and so is the compiler.

[中文说明](README.zh-CN.md)

```console
$ cat fib.py
def fib(n):
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)

print(fib(34))
$ scripts/compile.sh ~/rattle/rattle out fib.py   # on an M1 Max
fib: compiled and verified in 19 s
$ time python3 fib.py   # on the Intel machine below
5702887
real	0m2.088s
$ time ./fib
5702887
real	0m0.044s
```

This is an independent project, not made or endorsed by Anthropic.

## Speed

The programs in [`bench/compiled/`](bench/compiled) print the same output in both. Times are in seconds, start to finish: the shortest of 5 runs for the compiled program, and of 3 for CPython.

| Program | What it does | Intel: compiled | Intel: CPython | AMD: compiled | AMD: CPython |
|---|---|---|---|---|---|
| `spectral_norm` | Short functions and comprehensions of floats | 0.025 (**55×** faster) | 1.366 | 0.016 (**67×** faster) | 1.073 |
| `mandelbrot` | Floating-point arithmetic | 0.030 (**52×** faster) | 1.568 | 0.020 (**62×** faster) | 1.249 |
| `fib` | Recursive calls, `fib(34)` | 0.044 (**47×** faster) | 2.088 | 0.037 (**43×** faster) | 1.598 |
| `collatz` | Integer arithmetic in a loop | 0.075 (**42×** faster) | 3.122 | 0.055 (**40×** faster) | 2.207 |
| `nbody` | Floats in lists | 0.040 (**33×** faster) | 1.311 | 0.022 (**43×** faster) | 0.953 |
| `sorting` | A quicksort in Python, and `sorted()` | 0.127 (**17×** faster) | 2.125 | 0.096 (**15×** faster) | 1.409 |
| `queens` | Recursive backtracking | 0.024 (**12×** faster) | 0.284 | 0.018 (**12×** faster) | 0.214 |
| `matmul` | Lists of lists of floats | 0.145 (**12×** faster) | 1.693 | 0.074 (**16×** faster) | 1.162 |
| `sieve` | A list of 10 million bools | 0.199 (**11×** faster) | 2.248 | 0.047 (**20×** faster) | 0.938 |
| `dicts` | Dicts with int and string keys | 0.179 (**7×** faster) | 1.281 | 0.117 (**9×** faster) | 1.075 |
| `strings` | Building, splitting and scanning text | 0.100 (**5×** faster) | 0.469 | 0.070 (**5×** faster) | 0.339 |

The Intel machine is a cloud machine with 2 cores of an Intel Haswell processor, and the AMD one has 2 cores of an EPYC 7K62. Both run Linux with CPython 3.10.12. Newer versions of CPython are faster: on an Apple M2 with CPython 3.15, the same programs, built with rustc, ran 4 to 42 times as fast.

- Loops, arithmetic and function calls gain the most, since the compiled program has machine integers and floats where CPython makes objects.
- Strings, dicts and `list.sort()` gain the least, since CPython has those in C already.
- Compiling a small program takes about 20 seconds on an M1 Max, nearly all of it for the proof. So it pays off for a program that runs long or often.

## What the compiler supports

It works out one type for each variable, from how the program uses it. That's where the speed comes from, and also the limits:

- **Values**: `int`, `float`, `bool`, `str`, `list`, `dict`, and tuples of 2 to 4 values. A list has items of one type, and so do the keys and the values of a dict.
- **Statements**: assignment with unpacking, `if`, `while` and `for` with `else`, functions with defaults and keyword arguments, recursion, `global`, `raise`, `assert`, and `del` of an item.
- **Expressions**: all arithmetic, comparisons and slices, comprehensions, f-strings, `%` and `.format()`, and `lambda` as a `key=`.
- **Library**: the common builtins and methods, `input()`, and parts of `math`, `time` and `sys`.

It's missing classes, `try`, sets, generators, nested functions, `None` as a value, and every other import. What it doesn't support is an error with a line number, before the program runs:

```console
$ ./rattle-python --emit total.py
total.py: line 3: 'total' is int on line 1, but float here: a variable has one type in compiled programs (write 0.0 instead of 0 for a float)
```

A compiled program differs from CPython in these ways:

- Integers have 64 bits. One that doesn't fit stops the program with an error. It never wraps around.
- These also stop it with an error: an int to a negative power, which is a float in Python, a function that ends without a value where one is needed, and `isdigit()` and the like on text that isn't ASCII.
- An error in the program prints one line, like the last one of CPython's traceback, and nothing can catch it. Recursion that is too deep crashes instead of raising `RecursionError`.
- The last digit of `**` with floats and of functions such as `math.sin` can differ, and `sum()` adds floats like CPython 3.12 and later, which rounds better than 3.10.
- `[nan] == [nan]` is false even for the same NaN, since values have no identity.

`--emit` prints the Rattle code. `rt` is [`runtime/rt.rs`](runtime/rt.rs), whose `add` and `sub` stop the program if the result doesn't fit:

```rust
fn fib(n: i64) -> i64 {
    if n < 2 {
        return n;
    }
    return rt::add(fib(rt::sub(n, 1)), fib(rt::sub(n, 2)));
}
```

Python has other compilers, such as [Codon](https://github.com/exaloop/codon), [mypyc](https://github.com/mypyc/mypyc) and [Nuitka](https://github.com/Nuitka/Nuitka), and they support much more of the language. What's different here is the proof.

## What the proof says

The whole executable is verified, Rattle's standard library included, under the assumptions in Rattle's [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md). It can't do anything undefined, such as read past the end of a buffer or use memory after freeing it. For the interpreter and the compiler, that holds whatever Python program you give them. For a compiled program, it holds whatever input you give it.

That's all the proof says. It doesn't say that the compiler translates Python correctly, or that the interpreter follows Python's semantics. Tests check that:

- 24 compiled programs print the same as CPython, 14 more are refused with the right message, and 13 stop where an integer doesn't fit or a value doesn't exist, instead of going on with a wrong one.
- [`tests/compiled/fuzz.py`](tests/compiled/fuzz.py) makes up random programs, some with expressions and some with loops, functions and shared lists. The last 400 of them agreed with CPython, after earlier ones had found 4 bugs.
- The interpreter passes 15 tests of its own.

A program can still stop with an error, or run out of memory or stack.

The sources are written in Rattle's [Rust dialect](https://github.com/anthropics/rattle/blob/main/rattle/tests/dialect/README.md). So they are `.rs` files that are also valid Rust, and rustc compiles them too, though without any proof. They don't use Rattle's contracts, which state what a function does and prove it.

## Try it

Executables need x86-64 Linux, on a processor with AVX2 (Intel since 2013, AMD since 2015). On an older one they stop with "Illegal instruction". On a Mac with Apple silicon they run in a Linux machine of [OrbStack](https://orbstack.dev), which runs x86-64 programs through Rosetta.

To run the interpreter, or see the code that the compiler writes, one executable is enough:

```sh
./rattle-python -c 'print(sum([i * i for i in range(10)]), "squares")'
./rattle-python FILE.py
./rattle-python --emit FILE.py
```

The [releases](https://github.com/kadaliao/rattle-python/releases) have it.

To compile a program with its proof, you need Rattle's compiler, as below. To only try the speed, rustc is enough:

```sh
mkdir fib && ./rattle-python --emit fib.py > fib/main.rs && cp runtime/rt.rs fib/
rustc --edition 2021 -O fib/main.rs -o fib/fib
```

## Build and prove it yourself

You need a checkout of Rattle at commit `3237c149` with its compiler built, as [Rattle's README](https://github.com/anthropics/rattle/blob/main/rattle/README.md#building-from-source) says. That takes four to six hours and 32 GiB of memory. Then:

```sh
scripts/prove.sh /path/to/rattle/rattle out    # RATTLE_DIR is the rattle/ folder in the checkout
tests/run.sh out/python
scripts/compile.sh /path/to/rattle/rattle out FILE.py
```

`prove.sh` copies `src/` to `examples/python/src` in RATTLE_DIR, and then calls the compiler's steps with the arguments that Rattle's Bazel rules give them. It checks Rattle's logic, proves the standard library and this project, and leaves the verified executable in `out/python`. That took about 9 minutes in an arm64 Linux machine with 9 cores of an M1 Max, under Rosetta. `compile.sh` reuses the proofs of the standard library.

We used a compiler that we bootstrapped in that machine, although Rattle doesn't support doing that. Its SHA-256 is `23e6913c2e428dbf0972dba09fabd78a4fa6da16f51076cfa222488fc8d781de`, and that of the executable of this version is `0372839e288a54b1407f2eca35d98c930f230346d7765e15bedd17d21be72f3a`. We haven't built the compiler on another machine, so we don't know if yours will give the same bytes.

`BUILD.bazel` is meant for `bazel run //examples/python -- FILE.py` in a Rattle checkout, but we haven't tried it.

For a quick check without proofs, rustc is enough:

```sh
rustc --edition 2021 -O src/main.rs -o /tmp/python
tests/run.sh /tmp/python
tests/compiled/run.sh /tmp/python        # compares compiled programs with python3, which has to be 3.15
tests/compiled/fuzz.py /tmp/python 50    # 50 random programs
```

## The interpreter

It walks the syntax tree, and supports these:

- **Values**: `int` (64 bits, where overflow raises `OverflowError`), `float`, `bool`, `None`, `str`, `list`, `tuple`, `dict` (in insertion order) and `range`.
- **Expressions**: arithmetic and bitwise operators, chained comparisons, `and`, `or` and `not`, `in`, `is`, conditional expressions, indexing, slicing, calls with keyword, `*` and `**` arguments, `lambda`, f-strings with format specs, list and dict comprehensions, and generator expressions as arguments, which make a list.
- **Statements**: assignment with unpacking, augmented assignment, `if`, `while`, `for` (both with `else`), `def` with defaults, `*args` and `**kwargs`, closures with `nonlocal` and `global`, `class` with inheritance, `super()` and operator methods, `try`, `except`, `else` and `finally`, `raise`, `assert` and `del`.
- **Builtins**: `print`, `len`, `range`, `int`, `float`, `str`, `bool`, `abs`, `min`, `max`, `sum`, `list`, `tuple`, `dict`, `sorted`, `reversed`, `enumerate`, `zip`, `map`, `filter`, `isinstance`, `repr`, `ord`, `chr`, `any`, `all`, `round`, `divmod`, `pow`, `type`, `hasattr`, `getattr`, `setattr`, `callable`, `hex` and `bin`, and the common methods of `str`, `list` and `dict`.

It's missing `import` and so the whole standard library, `yield`, decorators, `with`, `async`, sets, big integers, `%` and `.format()` formatting, `input()`, star targets in assignments, and tracebacks with line numbers. `map`, `zip`, `enumerate` and `dict.keys()` return lists.

On the same two machines, it takes 1.3 to 4.0 times as long as CPython 3.10 on 6 of the 9 programs in [`bench/`](bench). It's much slower with dicts (6 to 8 times), where it compares a key with each one in turn, and with strings that grow in a loop (14 to 34 times), which it copies each time. It starts in about a millisecond, where CPython takes 15.

## Watch Rattle catch a bug

[`demo/bug.patch`](demo/bug.patch) adds a bug to `src/main.rs`. It reads one byte past the end of the program's text:

```rust
    // The bug: this peeks at the byte after the last one, which isn't there.
    let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
```

Rattle refuses to build it, and points at the line:

```text
error: no rule proves this statement: this makes or follows a raw pointer
  --> examples/python-bug/src/main.rs:55:27
   |
55 |     let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
   |                           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    prove it by hand: give `run-read-add {𝓁} : run-read-add-given {𝓁, _}` in proofs/Invariants.antt
```

rustc compiles the same code, and the program runs as if nothing were wrong. It prints `hello` and exits with 0, after reading a byte that belongs to something else. Heartbleed was this kind of bug.

`demo/catch-a-bug.sh RATTLE_DIR OUT_DIR` runs both, after you've built and proved the project as above.

## Layout

| Path | Contents |
|---|---|
| `src/lexer.rs`, `src/parser.rs`, `src/ast.rs` | Tokens, a recursive descent parser, and the syntax tree |
| `src/types.rs` | The compiler's types: one for each variable and function |
| `src/emit.rs` | Writes the program as Rattle code |
| `runtime/rt.rs` | What compiled programs call: strings, lists, dicts, formatting and errors |
| `src/interp.rs` | The interpreter |
| `src/main.rs` | `python FILE.py`, `python -c CODE` and `python --emit FILE.py` |
| `tests/` | 15 programs for the interpreter, and `tests/compiled/` for the compiler |
| `bench/` | 9 programs to time in the interpreter, and `bench/compiled/` for the compiler |
| `demo/` | The bug that Rattle catches |
| `scripts/prove.sh` | Builds and proves this project |
| `scripts/compile.sh` | Compiles a Python program and proves the result |

## License

[Apache 2.0](LICENSE). The executables include Rattle's standard library, which is Apache 2.0 as well and contains code from other projects. The releases come with their licenses and notices, in `THIRD_PARTY/`.
