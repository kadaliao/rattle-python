# rattle-python

Python, implemented in [Rattle](https://github.com/anthropics/rattle), Anthropic's Rust-like language with machine-checked proofs. CPython is Python in C, PyPy is Python in RPython, and RustPython is Python in Rust. This is Python in Rattle: it compiles a Python program into a Linux executable, and Rattle proves, as it compiles it, that the executable is memory safe.

- **It runs real Python**: classes, exceptions, generators, `async`, closures, decorators, `match`, metaclasses, big integers, `exec` and `eval`, and about 200 modules of the standard library.
- **It passes 88% of CPython's own tests** for the language and for the modules that we have: 23,228 of the 26,388 that CPython 3.13 passes. [Below](#what-the-proof-says) is what that counts.
- **It runs well-known packages unchanged**: Flask serves web pages, requests talks HTTP, and Jinja2, rich, Pygments, PyYAML, BeautifulSoup, click and 30 more print the same as in CPython, though not faster.
- **It runs 35 programs of [pyperformance](https://github.com/python/pyperformance)**, Python's own benchmark suite, without changing a line. On average they're 4.1 to 4.4 times as fast as in CPython 3.10. Code whose types the compiler can work out gains the most: up to 36 times.
- **The proof covers everything in the executable**, down to the memory allocator. No proof is written by hand. The compiler itself is proved too.

[中文说明](README.zh-CN.md)

```console
$ cat shapes.py
from dataclasses import dataclass

@dataclass
class Circle:
    r: float

    def area(self):
        return 3.14159 * self.r ** 2

shapes = [Circle(i / 10) for i in range(5_000_000)]
print(f"{sum(c.area() for c in shapes):.6g}")
$ scripts/compile.sh ~/rattle/rattle out shapes.py   # on an M1 Max
shapes: compiled and verified in 39 s
$ time python3 shapes.py   # on the AMD machine below
1.309e+18
real	0m5.664s
$ time ./shapes
1.309e+18
real	0m0.090s
```

This is an independent project, not made or endorsed by Anthropic.

## Speed

We timed the programs on two cloud machines: one with 2 cores of an Intel Haswell processor, and one with 2 cores of an AMD EPYC 7K62. Both run Linux with CPython 3.10.12. The times of pyperformance are those of this version, and the others those of v0.3.0.

### pyperformance

These are the unmodified programs, compiled with the proof. A time is that of one run of the benchmark, in milliseconds: the shortest of 5 values.

| Benchmark | Intel: compiled | Intel: CPython | AMD: compiled | AMD: CPython |
|---|---|---|---|---|
| `richards_super` | 3.61 (**36×** faster) | 132 | 3.12 (**35×** faster) | 109 |
| `chaos` | 5.56 (**28×** faster) | 158 | 4.07 (**32×** faster) | 130 |
| `richards` | 3.37 (**33×** faster) | 110 | 2.80 (**31×** faster) | 86.7 |
| `float` | 8.06 (**20×** faster) | 165 | 4.18 (**29×** faster) | 120 |
| `go` | 19.7 (**17×** faster) | 344 | 14.2 (**19×** faster) | 270 |
| `raytrace` | 39.3 (**18×** faster) | 692 | 36.8 (**15×** faster) | 552 |
| `nbody` | 15.3 (**13×** faster) | 198 | 11.1 (**13×** faster) | 144 |
| `hexiom` | 1.32 (**10×** faster) | 13.5 | 0.991 (**11×** faster) | 11.1 |
| `deepcopy_memo` | 0.0069 (**11×** faster) | 0.076 | 0.0053 (**11×** faster) | 0.058 |
| `coroutines` | 6.27 (**7.7×** faster) | 48.5 | 4.41 (**8.0×** faster) | 35.3 |
| `typing_runtime_protocols` | 0.087 (**8.5×** faster) | 0.747 | 0.092 (**6.2×** faster) | 0.574 |
| `scimark_monte_carlo` | 21.6 (**7.4×** faster) | 159 | 21.3 (**6.2×** faster) | 131 |
| `scimark_fft` | 97.1 (**6.0×** faster) | 578 | 79.3 (**5.9×** faster) | 469 |
| `deltablue` | 1.74 (**6.5×** faster) | 11.3 | 1.58 (**5.7×** faster) | 9.05 |
| `json_dumps` | 3.12 (**5.9×** faster) | 18.6 | 2.65 (**5.5×** faster) | 14.7 |
| `spectral_norm` | 47.1 (**4.8×** faster) | 225 | 34.3 (**5.4×** faster) | 184 |
| `deepcopy` | 0.099 (**6.4×** faster) | 0.631 | 0.093 (**5.3×** faster) | 0.491 |
| `fannkuch` | 151 (**4.7×** faster) | 713 | 107 (**5.2×** faster) | 561 |
| `comprehensions` | 0.0068 (**5.7×** faster) | 0.038 | 0.0059 (**5.2×** faster) | 0.031 |
| `regex_effbot` | 0.891 (**5.0×** faster) | 4.46 | 0.689 (**5.1×** faster) | 3.54 |
| `nqueens` | 28.5 (**5.1×** faster) | 146 | 23.9 (**4.9×** faster) | 117 |
| `generators` | 17.7 (**4.6×** faster) | 81.0 | 12.3 (**4.7×** faster) | 58.6 |
| `scimark_sor` | 57.2 (**5.0×** faster) | 287 | 52.4 (**4.6×** faster) | 240 |
| `btree` | 1102 (**4.0×** faster) | 4437 | 938 (**3.8×** faster) | 3590 |
| `scimark_sparse_mat_mult` | 2.11 (**3.6×** faster) | 7.67 | 1.54 (**3.7×** faster) | 5.77 |
| `scimark_lu` | 50.6 (**4.5×** faster) | 229 | 51.7 (**3.6×** faster) | 188 |
| `deepcopy_reduce` | 0.0013 (**4.2×** faster) | 0.0055 | 0.0014 (**3.1×** faster) | 0.0044 |
| `mdp` | 1378 (**3.6×** faster) | 4906 | 1271 (**3.1×** faster) | 3982 |
| `json_loads` | 0.013 (**2.9×** faster) | 0.037 | 0.0095 (**3.1×** faster) | 0.029 |
| `crypto_pyaes` | 57.1 (**2.9×** faster) | 166 | 45.8 (**3.0×** faster) | 135 |
| `async_generators` | 226 (**2.8×** faster) | 622 | 173 (**2.8×** faster) | 476 |
| `bpe_tokeniser` | 3427 (**2.4×** faster) | 8111 | 2844 (**2.2×** faster) | 6251 |
| `meteor_contest` | 70.8 (**2.4×** faster) | 169 | 55.4 (**2.2×** faster) | 121 |
| `logging_silent` | 0.0001 (**3.0×** faster) | 0.0003 | 0.0001 (**2.0×** faster) | 0.0002 |
| `pyflate` | 514 (**2.0×** faster) | 1026 | 458 (**1.7×** faster) | 782 |
| `tomli_loads` | 2059 (**2.1×** faster) | 4244 | 1944 (**1.6×** faster) | 3192 |
| `decimal_pi` | 219 (**1.9×** faster) | 419 | 198 (**1.6×** faster) | 318 |
| `pprint_safe_repr` | 856 (**1.7×** faster) | 1494 | 853 (**1.4×** faster) | 1186 |
| `pprint_pformat` | 1769 (**1.7×** faster) | 3036 | 1815 (**1.3×** faster) | 2415 |
| `logging_simple` | 0.0086 (**1.6×** faster) | 0.013 | 0.0076 (**1.2×** faster) | 0.0094 |
| `logging_format` | 0.010 (**1.5×** faster) | 0.015 | 0.0084 (**1.2×** faster) | 0.010 |
| `pidigits` | 338 (0.8×, slower) | 262 | 207 (same) | 205 |
| `telco` | 9.40 (**1.1×** faster) | 10.0 | 9.29 (0.9×, slower) | 8.66 |
| `genshi_text` | 55.3 (0.8×, slower) | 42.3 | 51.1 (0.6×, slower) | 32.8 |
| `genshi_xml` | 160 (0.6×, slower) | 89.7 | 124 (0.6×, slower) | 73.0 |
| **Geometric mean** | **4.4×** faster | | **4.1×** faster | |

The table leaves out the programs of pyperformance that need big packages, such as Django and SQLAlchemy, or modules that we don't have. One more that we tried, `sqlglot_v2`, stops with an error in CPython 3.13 itself.

### Packages

The programs in [`bench/packages/`](bench/packages) use packages as they come, compiled with the proof. Each prints how long its loop took. The table has the shortest of 3 runs, in seconds.

| Package | What the program does | Intel: compiled | Intel: CPython | AMD: compiled | AMD: CPython |
|---|---|---|---|---|---|
| qrcode | Makes QR codes: bits and lists | 0.529 (**2.2×** faster) | 1.164 | 0.461 (**2.0×** faster) | 0.914 |
| PyYAML | Parses and writes YAML | 0.898 (same) | 0.929 | 0.777 (0.9×, slower) | 0.710 |
| rsa | Signs and checks messages: big integers | 1.186 (0.9×, slower) | 1.015 | 0.903 (0.9×, slower) | 0.774 |
| tomlkit | Parses and writes TOML, keeping the comments | 0.340 (same) | 0.356 | 0.294 (0.8×, slower) | 0.245 |
| Jinja2 | Renders a page with a loop, filters, macros and inheritance | 0.918 (0.6×, slower) | 0.582 | 0.690 (0.6×, slower) | 0.413 |
| markdown-it-py | Renders Markdown | 2.625 (0.6×, slower) | 1.689 | 2.380 (0.5×, slower) | 1.303 |

We also tried BeautifulSoup, Mako, Pygments and rich, but their proofs fail, as [below](#what-it-supports) says.

### Small programs

The programs in [`bench/small/`](bench/small) are all loops, numbers and lists, with types that the compiler can work out. Times are in seconds, start to finish: the shortest of 5 runs for the compiled program, and of 3 for CPython.

| Program | What it does | Intel: compiled | Intel: CPython | AMD: compiled | AMD: CPython |
|---|---|---|---|---|---|
| `spectral_norm` | Short functions and comprehensions of floats | 0.026 (**51×** faster) | 1.332 | 0.016 (**65×** faster) | 1.039 |
| `mandelbrot` | Floating-point arithmetic | 0.030 (**53×** faster) | 1.582 | 0.020 (**63×** faster) | 1.255 |
| `nbody` | Floats in lists | 0.039 (**32×** faster) | 1.249 | 0.022 (**45×** faster) | 0.986 |
| `fib` | Recursive calls, `fib(34)` | 0.042 (**51×** faster) | 2.145 | 0.041 (**40×** faster) | 1.630 |
| `collatz` | Integer arithmetic in a loop | 0.083 (**37×** faster) | 3.103 | 0.074 (**30×** faster) | 2.226 |
| `sieve` | A list of 10 million bools | 0.199 (**11×** faster) | 2.269 | 0.045 (**21×** faster) | 0.945 |
| `sorting` | A quicksort in Python, and `sorted()` | 0.110 (**19×** faster) | 2.136 | 0.081 (**17×** faster) | 1.383 |
| `matmul` | Lists of lists of floats | 0.131 (**13×** faster) | 1.651 | 0.074 (**16×** faster) | 1.158 |
| `queens` | Recursive backtracking | 0.024 (**11×** faster) | 0.272 | 0.019 (**11×** faster) | 0.210 |
| `dicts` | Dicts with int and string keys | 0.198 (**6×** faster) | 1.259 | 0.138 (**8×** faster) | 1.080 |
| `strings` | Building, splitting and scanning text | 0.098 (**5×** faster) | 0.448 | 0.068 (**5×** faster) | 0.340 |

### What to expect

- **Newer versions of CPython are faster.** CPython 3.11 was 25% faster than 3.10 on pyperformance, by its own release notes, and later versions gained more. So against a current CPython the gains are smaller than in the tables.
- **Some programs are slower.** Genshi's templates run at 0.6 to 0.8 times the speed of CPython, and `pidigits` and `telco`, which are all long integers and decimals, at 0.8 to 1.1 times its speed.
- **Packages gain little yet.** Only qrcode, which is mostly bits and lists, is faster. Their code is written for values of any type, so the compiler can work out few types, and the runtime then does what CPython does in C, but more slowly.
- **Types decide.** The compiler works out a type for each variable and attribute from how the program uses it. Where it can, an object is a struct and a number is a machine number. Where it can't, the value is looked at while the program runs, as in CPython, and little is gained. `--why` says what keeps the types from being known.
- **What CPython has in C gains little**: long numbers, text, dicts, regular expressions and sorting.
- **Compiling is slow.** The proof takes half a minute for a small program, 2 minutes for one that uses `logging`, and up to 20 minutes for one as big as Jinja2, on an M1 Max. So it pays off for a program that runs long or often.

## What it supports

**The language** is Python 3.13: classes with metaclasses, descriptors and operators, exceptions and exception groups, generators, `async`, closures, decorators, `with`, `match`, type parameters, f-strings, and sets, dicts and big integers. These work in another way than in CPython, or not at all:

- There is no interactive prompt, and no command that runs a `.py` file directly. A program is compiled first, and then you run its executable.
- `exec`, `eval` and `compile` run strings of code with an interpreter that is part of the executable, and is proved with it. That code is much slower than compiled code, and it can only import the modules that the program has.
- An `int` whose type is known has 64 bits, and the program stops with an error if a result doesn't fit. It never goes on with a wrong number. With `--big-ints`, ints have any size, but loops over them are 3 to 18 times slower.
- Every module is found when the program is compiled. The compiler finds most modules that a program imports by a computed name. Others have to be named with `--include`. Finders that a program adds to `sys.meta_path` can give the parts of a package, as six does, but not modules of their own.
- An uncaught exception prints no list of calls. `--trace` adds the file and the line.
- Threads run one after the other: each runs to its end when it starts. So a server handles one client after another, and a program can't be its own client.
- Objects that refer to each other in a circle keep their memory until the program ends. All others go as soon as nothing refers to them, as in CPython.
- `sum()` adds floats like CPython 3.12 and later, which rounds better than 3.10. The last digit of functions such as `math.erf` can differ.
- In `x.f(y)`, `y` is worked out before `f` is looked up, which only shows if both fail.

**The standard library** has `argparse`, `asyncio`, `collections`, `contextlib`, `csv`, `dataclasses`, `datetime`, `decimal`, `enum`, `fractions`, `functools`, `heapq`, `inspect`, `io`, `itertools`, `json`, `logging`, `math`, `os`, `pathlib`, `pickle`, `random`, `re`, `statistics`, `string`, `struct`, `sys`, `tempfile`, `textwrap`, `threading`, `time`, `tomllib`, `typing`, `unittest`, `urllib.parse`, `uuid`, `weakref` and more. [`lib/`](lib) has them all. `socket`, `http.server`, `http.client` and `urllib.request` work over TCP. Some modules have only their common parts: `asyncio` has no network, for example, and `locale` only knows the "C" locale. There is no `ssl`, `sqlite3`, `bz2` or `ctypes`, and `subprocess` and `multiprocessing` can't start processes.

**Packages** that are all Python work if they stay within that. `--path` names the folder where they are. These print the same as in CPython 3.13 in our tests, unchanged:

attrs, beautifulsoup4, cachetools, click, decorator, Flask, h11, hpack, idna, Jinja2, Mako, markdown-it-py, mistune, more-itertools, msgpack, packaging, parso, pathspec, pluggy, pyasn1, pycparser, Pygments, python-dateutil, python-dotenv, pytz, PyYAML, qrcode, requests, resolvelib, rich, rsa, six, sortedcontainers, tenacity, tomlkit, toolz, tqdm, wcwidth

We ran these tests with rustc, which is quicker. With the proof, a program fails if one of its functions is too big for Rattle's prover. For now that's so for the big tables of rich, of Pygments, which rich and Mako import too, and of charset_normalizer, which BeautifulSoup imports if it's there. Programs that import them compile with rustc, but not yet with the proof.

`six` needs `--include urllib.parse --include builtins`, and `python-dateutil` needs `--include _thread`, for modules that they import by names that the compiler doesn't find.

`requests` works over plain HTTP, without `charset_normalizer`, which needs a C module. `pyparsing` and `loguru` don't work, since they look at the frames of the calls, and neither does PyJWT, which needs `ssl`. `docutils` doesn't work yet: it stops with an error while it parses. Packages with C extensions, such as NumPy, don't work.

## What the proof says

The whole executable is verified, Rattle's standard library included, under the assumptions in Rattle's [threat model](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md). It can't do anything undefined, such as read past the end of a buffer or use memory after freeing it. For a compiled program, that holds whatever input you give it. For the compiler, it holds whatever Python program you give it.

That's all the proof says. It doesn't say that the compiler translates Python correctly. Tests check that:

- CPython's own tests: we run 289 files of its test suite, about the language and the modules in `lib/`, with [`tests/cpython/run.py`](tests/cpython/run.py). Of the 26,388 tests that CPython 3.13 passes there, we pass 23,228, which is 88%, and 88 files pass whole. Files about CPython's C API, bytecode, garbage collector, import system, processes, threads and sockets, and those of `asyncio`, are [left out](tests/cpython/names.txt), and so are single tests that need a subprocess, a network or a lot of memory. We compiled them with rustc, which is quicker, and ran them on Linux. CPython's own result is from macOS, so the few tests that only exist there count as failures of ours. Of the 3,160 that we don't pass, 581 are ones that we skip or that can't start. Whole areas are missing too: a dozen East Asian encodings, `dbm`'s other formats, the source of a function at run time, and threads that take turns. The rest are spread over many files, and are often about details, such as the words of an error message.
- 273 test programs of our own print the same as CPython, or stop with the right message where they can't.
- The 35 programs of pyperformance give the same results as CPython.
- [`tests/fuzz.py`](tests/fuzz.py) makes up random programs, with expressions, loops, classes, exceptions and values of mixed types. Of the last 600, 599 printed the same as CPython. In the other one, an exception had another one as its `__context__`, where CPython has `None`.

A program can still stop with an error, or run out of memory.

The sources are written in Rattle's [Rust dialect](https://github.com/anthropics/rattle/blob/main/rattle/tests/dialect/README.md). So they are `.rs` files that are also valid Rust, and rustc compiles them too, though without any proof. They don't use Rattle's contracts, which state what a function does and prove it.

Python has other implementations, such as [PyPy](https://pypy.org) and [RustPython](https://github.com/RustPython/RustPython), and other compilers, such as [Nuitka](https://github.com/Nuitka/Nuitka), [mypyc](https://github.com/mypyc/mypyc) and [Codon](https://github.com/exaloop/codon). They are more mature, and Nuitka supports all of the language and its packages. What's different here is the proof.

## Try it

With only rustc, you can try the compiler on any system, without the proof:

```sh
rustc --edition 2024 -O src/main.rs -o rattle-python
scripts/quick.sh ./rattle-python bench/small/nbody.py    # makes ./nbody
```

The first time, this also compiles the runtime. The [releases](https://github.com/kadaliao/rattle-python/releases) have the verified compiler, for x86-64 Linux.

Verified executables need x86-64 Linux, on a processor with AVX2 (Intel since 2013, AMD since 2015). On an older one they stop with "Illegal instruction". On a Mac with Apple silicon they run in a Linux machine of [OrbStack](https://orbstack.dev), which runs x86-64 programs through Rosetta.

## Build and prove it yourself

You need a checkout of Rattle at commit `3237c149` with its compiler built, as [Rattle's README](https://github.com/anthropics/rattle/blob/main/rattle/README.md#building-from-source) says. That takes four to six hours and 32 GiB of memory. Then:

```sh
scripts/prove.sh /path/to/rattle/rattle out    # RATTLE_DIR is the rattle/ folder in the checkout
scripts/compile.sh /path/to/rattle/rattle out PROGRAM.py
```

`prove.sh` checks Rattle's logic, proves the standard library, the runtime and the compiler, and leaves the verified compiler in `out/python`. That took about 11 minutes in an arm64 Linux machine with 9 cores of an M1 Max, under Rosetta. `compile.sh` reuses the proofs of the standard library and the runtime.

If `prove.sh` stops, run it again and it goes on from there. If the sources, Rattle or the settings changed since, it refuses to reuse the old results.

We used a compiler that we bootstrapped in that machine, although Rattle doesn't support doing that. Its SHA-256 is `23e6913c2e428dbf0972dba09fabd78a4fa6da16f51076cfa222488fc8d781de`, and that of the executable of this version is `2dc6fdc074b364c3d81e7e744be3f2f2214149aa16d29f300c7d3e62638835e2`. We haven't built the compiler on another machine, so we don't know if yours will give the same bytes.

`BUILD.bazel` is meant for `bazel run //examples/python -- --lib LIB PROGRAM.py` in a Rattle checkout, but we haven't tried it.

To run the tests, which need rustc and CPython 3.15 as `python3`:

```sh
tests/run.sh ./rattle-python
tests/fuzz.py ./rattle-python 50    # 50 random programs
tests/cpython/run.py ./rattle-python json.test_dump textwrap    # CPython's tests, which need CPython 3.13 as python3.13
tests/resume.sh    # prove.sh doesn't reuse results of other sources (Linux, without rustc or Rattle)
```

[`bench/pyperformance.sh`](bench/pyperformance.sh) and [`bench/small.sh`](bench/small.sh) repeat the measurements above.

## How it works

The implementation has four parts: a compiler, a runtime, the standard library, and an interpreter for `exec` and `eval`. The standard library is in Python, and the rest is in Rattle.

The compiler follows every value through the whole program, with the modules that it imports, until the types no longer change. Then it writes one Rattle program, which calls the runtime for everything that Python does on its own: text, lists, dicts, exceptions, and values of unknown type. For this function:

```python
def fib(n):
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)
```

it writes this, where `sub` and `add` fail if the result doesn't fit in 64 bits, and `is_deep` raises `RecursionError` when the calls go too deep:

```rust
fn f_fib_1(n_2: i64) -> R<i64> {
    if is_deep() { return Err(too_deep()); }
    if (n_2 < 2i64) {
        return Ok(n_2);
    }
    return Ok(add(f_fib_1(sub(n_2, 1i64)?)?, f_fib_1(sub(n_2, 2i64)?)?)?);
}
```

A class whose attributes can be worked out becomes a struct. One that the program changes while it runs, or whose objects have attributes set by computed names, becomes an object with a dict, as in CPython. Generators and coroutines become `async` blocks of Rust.

| Path | Contents |
|---|---|
| `src/lexer.rs`, `src/parser.rs`, `src/ast.rs` | Tokens, a recursive descent parser, and the syntax tree |
| `src/scope.rs`, `src/modules.rs` | Names, imports, and which classes can be structs |
| `src/types.rs`, `src/compiler.rs` | The types, and the loop that works them out |
| `src/expr.rs`, `src/calls.rs`, `src/classes.rs`, `src/stmt.rs`, `src/typed.rs` | Write the program as Rattle code |
| `src/check.rs`, `src/private.rs`, `src/written.rs` | Errors of syntax that need the whole text, private names, and annotations as text |
| `src/split.rs` | Splits a big program into crates that are proved one at a time, with `--parts` |
| `runtime/` | What compiled programs call |
| `script/` | The interpreter for `exec`, `eval` and `compile`, which only programs that use them get |
| `lib/` | The standard library, in Python. `lib/cpython/` comes from CPython 3.13 |
| `tests/` | Test programs, random ones, and what runs CPython's own tests |
| `bench/` | The benchmarks |
| `demo/` | The bug that Rattle catches |
| `scripts/` | `prove.sh` proves this project, `compile.sh` compiles a program and proves it, and `quick.sh` compiles one with rustc |

## Watch Rattle catch a bug

[`demo/bug.patch`](demo/bug.patch) adds a bug to `src/main.rs`. It reads one byte past the end of the program's text:

```rust
    // The bug: this peeks at the byte after the last one, which isn't there.
    let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
```

Rattle refuses to build it, and points at the line:

```text
error: no rule proves this statement: this makes or follows a raw pointer
   --> examples/python-bug/src/main.rs:129:27
    |
129 |     let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
    |                           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    prove it by hand: give `run-read-add {𝓁} : run-read-add-given {𝓁, _}` in proofs/Invariants.antt
```

rustc compiles the same code, and the compiler runs as if nothing were wrong, after reading a byte that belongs to something else. Heartbleed was this kind of bug.

`demo/catch-a-bug.sh RATTLE_DIR OUT_DIR` runs both, after you've built and proved the project as above.

## License

[Apache 2.0](LICENSE). The modules in `lib/cpython/` come from CPython, under the [PSF License](lib/cpython/LICENSE), and compiled programs that import them contain them. The executables include Rattle's standard library, which is Apache 2.0 as well and contains code from other projects. The releases come with their licenses and notices, in `THIRD_PARTY/`.
