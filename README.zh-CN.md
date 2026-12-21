# rattle-python

用 [Rattle](https://github.com/anthropics/rattle) 写的 Python 编译器和解释器。Rattle 是 Anthropic 推出的类 Rust 语言，程序要经过机器检查的证明才能编译。

- **编译器**把 Python 的一个子集翻译成机器码。在 11 个基准程序上，速度是 CPython 3.10 的 5 到 67 倍。它编出的每个程序都附带一份内存安全的证明，证明没有一行是手写的。
- **解释器**支持的 Python 更多，比如类和异常，但比 CPython 慢。解释器和编译器自身也都证明过内存安全。

[English](README.md)

```console
$ cat fib.py
def fib(n):
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)

print(fib(34))
$ scripts/compile.sh ~/rattle/rattle out fib.py   # 在一台 M1 Max 上
fib: compiled and verified in 19 s
$ time python3 fib.py   # 在下文的 Intel 机器上
5702887
real	0m2.088s
$ time ./fib
5702887
real	0m0.044s
```

这是个人项目，不是 Anthropic 做的，也没有得到它的认可。

## 速度

[`bench/compiled/`](bench/compiled) 里每个程序两边的输出都相同。时间从启动算到结束，单位是秒：编译后的程序取 5 次运行里最短的一次，CPython 取 3 次里最短的一次。

| 程序 | 做什么 | Intel：编译后 | Intel：CPython | AMD：编译后 | AMD：CPython |
|---|---|---|---|---|---|
| `spectral_norm` | 短函数和浮点数的推导式 | 0.025（快 55 倍） | 1.366 | 0.016（快 67 倍） | 1.073 |
| `mandelbrot` | 浮点运算 | 0.030（快 52 倍） | 1.568 | 0.020（快 62 倍） | 1.249 |
| `fib` | 递归调用，`fib(34)` | 0.044（快 47 倍） | 2.088 | 0.037（快 43 倍） | 1.598 |
| `collatz` | 循环里的整数运算 | 0.075（快 42 倍） | 3.122 | 0.055（快 40 倍） | 2.207 |
| `nbody` | 列表里的浮点数 | 0.040（快 33 倍） | 1.311 | 0.022（快 43 倍） | 0.953 |
| `sorting` | 用 Python 写的快速排序，加上 `sorted()` | 0.127（快 17 倍） | 2.125 | 0.096（快 15 倍） | 1.409 |
| `queens` | 递归回溯 | 0.024（快 12 倍） | 0.284 | 0.018（快 12 倍） | 0.214 |
| `matmul` | 浮点数的二维列表 | 0.145（快 12 倍） | 1.693 | 0.074（快 16 倍） | 1.162 |
| `sieve` | 一千万个布尔值的列表 | 0.199（快 11 倍） | 2.248 | 0.047（快 20 倍） | 0.938 |
| `dicts` | 整数键和字符串键的字典 | 0.179（快 7 倍） | 1.281 | 0.117（快 9 倍） | 1.075 |
| `strings` | 拼接、切分和扫描文本 | 0.100（快 5 倍） | 0.469 | 0.070（快 5 倍） | 0.339 |

Intel 那台是有 2 个 Intel Haswell 处理器核的云主机，AMD 那台有 2 个 EPYC 7K62 的核，都是 Linux，CPython 都是 3.10.12。新版 CPython 更快：在一台 Apple M2 上和 CPython 3.15 比，同样的程序用 rustc 编译后快 4 到 42 倍。

- 循环、算术和函数调用提升最大：编译后直接用机器整数和浮点数，而 CPython 每个数都是一个对象。
- 字符串、字典和 `list.sort()` 提升最小，因为 CPython 的这些部分本来就是用 C 写的。
- 在 M1 Max 上编译一个小程序大约要 20 秒，几乎全花在证明上。所以它适合运行时间长，或者要反复运行的程序。

## 编译器支持什么

编译器根据变量的用法，为每个变量推断出一个类型。速度由此而来，限制也由此而来：

- **值**：`int`、`float`、`bool`、`str`、`list`、`dict`，以及 2 到 4 个值的元组。一个列表里的元素类型要相同，字典的键和值也一样。
- **语句**：带解包的赋值、`if`、可以带 `else` 的 `while` 和 `for`、带默认值和关键字参数的函数、递归、`global`、`raise`、`assert`，以及删除元素的 `del`。
- **表达式**：全部算术、比较和切片，推导式，f-string，`%` 和 `.format()`，以及用作 `key=` 的 `lambda`。
- **库**：常用的内置函数和方法、`input()`，以及 `math`、`time` 和 `sys` 的一部分。

还不支持：类、`try`、集合、生成器、嵌套函数、把 `None` 当值用，以及其他 `import`。遇到不支持的写法，会在程序运行之前报错并指出行号：

```console
$ ./rattle-python --emit total.py
total.py: line 3: 'total' is int on line 1, but float here: a variable has one type in compiled programs (write 0.0 instead of 0 for a float)
```

编译后的程序和 CPython 有这些不同：

- 整数是 64 位的。放不下时程序会报错退出，绝不会悄悄回绕成错误的数。
- 下面几种情况也会报错退出：整数的负数次方（在 Python 里结果是浮点数）；需要返回值的地方，函数没有返回值就结束了；对非 ASCII 文本调用 `isdigit()` 这类方法。
- 程序出错时只打印一行，内容相当于 CPython 错误回溯的最后一行，而且没有办法捕获。递归太深时会直接崩溃，而不是抛出 `RecursionError`。
- 浮点数的 `**` 和 `math.sin` 这类函数，最后一位数字可能不同；浮点数的 `sum()` 和 CPython 3.12 及以后的算法一样，舍入误差更小。
- `[nan] == [nan]` 总是假，哪怕是同一个 NaN，因为值没有身份的概念。

`--emit` 会打印翻译出来的 Rattle 代码。其中的 `rt` 是 [`runtime/rt.rs`](runtime/rt.rs)，它的 `add` 和 `sub` 会在结果放不下时让程序停下：

```rust
fn fib(n: i64) -> i64 {
    if n < 2 {
        return n;
    }
    return rt::add(fib(rt::sub(n, 1)), fib(rt::sub(n, 2)));
}
```

Python 已经有别的编译器，比如 [Codon](https://github.com/exaloop/codon)、[mypyc](https://github.com/mypyc/mypyc) 和 [Nuitka](https://github.com/Nuitka/Nuitka)，它们支持的语法多得多。这个项目的不同之处在于证明。

## 证明说明了什么

整个可执行文件都经过了验证，包括 Rattle 的标准库，前提是 Rattle 的[威胁模型](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md)里列出的假设成立。它不会出现未定义行为，比如读到缓冲区末尾之外，或者使用已经释放的内存。对解释器和编译器来说，不管给它什么 Python 程序都是如此；对编译出来的程序来说，不管给它什么输入都是如此。

证明只说明这一点。它不说明编译器的翻译是对的，也不说明解释器符合 Python 语义，这些靠测试检查：

- 24 个编译后的程序，输出和 CPython 相同；另有 14 个程序应当被拒绝，报错信息也正确；还有 13 个程序在整数放不下或值不存在时停下来，而不是带着错误的值继续跑。
- [`tests/compiled/fuzz.py`](tests/compiled/fuzz.py) 随机生成程序，一部分是表达式，另一部分有循环、函数和共享的列表。它先后找出了 4 个 bug，修完后最近的 400 个全部和 CPython 一致。
- 解释器通过了它自己的 15 个测试。

程序仍然可能报错退出，也可能用光内存或栈。

源码用的是 Rattle 的 [Rust 方言](https://github.com/anthropics/rattle/blob/main/rattle/tests/dialect/README.md)，所以都是 `.rs` 文件，同时也是合法的 Rust，用 rustc 也能编译，只是那样就没有证明了。代码里没有用到 Rattle 的契约（写明一个函数做什么，并证明它确实这样做）。

## 试用

可执行文件需要 x86-64 Linux，处理器要支持 AVX2（Intel 2013 年以后、AMD 2015 年以后的处理器），在更老的处理器上会报 “Illegal instruction” 退出。在 Apple 芯片的 Mac 上，可以在 [OrbStack](https://orbstack.dev) 的 Linux 虚拟机里运行，x86-64 程序会经 Rosetta 转译。

想运行解释器，或者看看编译器写出的代码，有一个可执行文件就够了：

```sh
./rattle-python -c 'print(sum([i * i for i in range(10)]), "squares")'
./rattle-python FILE.py
./rattle-python --emit FILE.py
```

可以从[发布页](https://github.com/kadaliao/rattle-python/releases)下载。

要编译程序并得到证明，需要按下文准备好 Rattle 的编译器。只想试试速度的话，用 rustc 就行：

```sh
mkdir fib && ./rattle-python --emit fib.py > fib/main.rs && cp runtime/rt.rs fib/
rustc --edition 2021 -O fib/main.rs -o fib/fib
```

## 自己构建和证明

你需要一份 Rattle 的代码，停在提交 `3237c149`，并按 [Rattle 的 README](https://github.com/anthropics/rattle/blob/main/rattle/README.md#building-from-source) 编好它的编译器。这需要四到六个小时和 32 GiB 内存。然后运行：

```sh
scripts/prove.sh /path/to/rattle/rattle out    # RATTLE_DIR 是 Rattle 代码里的 rattle/ 目录
tests/run.sh out/python
scripts/compile.sh /path/to/rattle/rattle out FILE.py
```

`prove.sh` 先把 `src/` 复制到 RATTLE_DIR 里的 `examples/python/src`，再按 Rattle 的 Bazel 规则给出的参数，逐步调用编译器。它会检查 Rattle 的逻辑库，证明标准库和这个项目，最后把验证过的可执行文件放在 `out/python`。在一台 M1 Max 上的 arm64 Linux 虚拟机里（9 个核，通过 Rosetta），这一步用了大约 9 分钟。`compile.sh` 会复用标准库的证明。

我们用的编译器是在这台虚拟机里自举出来的，不过 Rattle 官方并不支持这种做法。它的 SHA-256 是 `23e6913c2e428dbf0972dba09fabd78a4fa6da16f51076cfa222488fc8d781de`，这个版本的可执行文件的是 `0372839e288a54b1407f2eca35d98c930f230346d7765e15bedd17d21be72f3a`。我们没有在别的机器上编过编译器，所以不知道你编出来的是不是也一样。

`BUILD.bazel` 是给 Rattle 代码里的 `bazel run //examples/python -- FILE.py` 准备的，但还没试过。

只想快速检查，不要证明，用 rustc 就够了：

```sh
rustc --edition 2021 -O src/main.rs -o /tmp/python
tests/run.sh /tmp/python
tests/compiled/run.sh /tmp/python        # 和 python3 对比编译后的程序，python3 要是 3.15
tests/compiled/fuzz.py /tmp/python 50    # 50 个随机程序
```

## 解释器

它直接在语法树上执行，支持这些：

- **值**：`int`（64 位，溢出时抛出 `OverflowError`）、`float`、`bool`、`None`、`str`、`list`、`tuple`、`dict`（保持插入顺序）和 `range`。
- **表达式**：算术和位运算、链式比较、`and`、`or` 和 `not`、`in`、`is`、条件表达式、下标、切片、带关键字参数和 `*`、`**` 参数的调用、`lambda`、带格式说明的 f-string、列表推导式和字典推导式，以及用作参数的生成器表达式（会直接生成列表）。
- **语句**：带解包的赋值、增量赋值、`if`、`while`、`for`（都可以带 `else`）、带默认值的 `def`、`*args` 和 `**kwargs`、用 `nonlocal` 和 `global` 的闭包、带继承的 `class`、`super()` 和运算符方法、`try`、`except`、`else` 和 `finally`、`raise`、`assert` 和 `del`。
- **内置函数**：`print`、`len`、`range`、`int`、`float`、`str`、`bool`、`abs`、`min`、`max`、`sum`、`list`、`tuple`、`dict`、`sorted`、`reversed`、`enumerate`、`zip`、`map`、`filter`、`isinstance`、`repr`、`ord`、`chr`、`any`、`all`、`round`、`divmod`、`pow`、`type`、`hasattr`、`getattr`、`setattr`、`callable`、`hex` 和 `bin`，以及 `str`、`list`、`dict` 的常用方法。

还不支持：`import`（因此整个标准库都用不了）、`yield`、装饰器、`with`、`async`、集合、大整数、`%` 和 `.format()` 格式化、`input()`、赋值里的星号目标，以及带行号的错误回溯。`map`、`zip`、`enumerate` 和 `dict.keys()` 返回的是列表。

在同样的两台机器上，[`bench/`](bench) 的 9 个程序里有 6 个，用时是 CPython 3.10 的 1.3 到 4.0 倍。字典慢得多（6 到 8 倍），因为查找时要和每个键逐一比较；在循环里不断加长的字符串也慢得多（14 到 34 倍），因为每次都要整串复制。启动只要大约 1 毫秒，CPython 要 15 毫秒。

## 看 Rattle 抓 bug

[`demo/bug.patch`](demo/bug.patch) 往 `src/main.rs` 里加了一个 bug：它读了程序文本末尾之后的一个字节。

```rust
    // The bug: this peeks at the byte after the last one, which isn't there.
    let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
```

Rattle 拒绝编译，并指出是哪一行：

```text
error: no rule proves this statement: this makes or follows a raw pointer
  --> examples/python-bug/src/main.rs:55:27
   |
55 |     let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
   |                           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    prove it by hand: give `run-read-add {𝓁} : run-read-add-given {𝓁, _}` in proofs/Invariants.antt
```

同样的代码 rustc 照样编译，程序运行起来也看不出任何问题：打印 `hello`，退出码是 0，但它读了一个不属于它的字节。Heartbleed 就是这类 bug。

按上文构建并证明过这个项目之后，运行 `demo/catch-a-bug.sh RATTLE_DIR OUT_DIR` 就能看到这两种结果。

## 目录

| 路径 | 内容 |
|---|---|
| `src/lexer.rs`、`src/parser.rs`、`src/ast.rs` | 词法分析、递归下降语法分析、语法树 |
| `src/types.rs` | 编译器的类型推断：每个变量和函数一个类型 |
| `src/emit.rs` | 把程序写成 Rattle 代码 |
| `runtime/rt.rs` | 编译后的程序会调用的部分：字符串、列表、字典、格式化和报错 |
| `src/interp.rs` | 解释器 |
| `src/main.rs` | `python FILE.py`、`python -c CODE` 和 `python --emit FILE.py` |
| `tests/` | 解释器的 15 个测试；编译器的测试在 `tests/compiled/` |
| `bench/` | 给解释器计时的 9 个程序；编译器的在 `bench/compiled/` |
| `demo/` | Rattle 抓到的那个 bug |
| `scripts/prove.sh` | 构建并证明这个项目 |
| `scripts/compile.sh` | 编译一个 Python 程序并证明结果 |

## 许可证

[Apache 2.0](LICENSE)。可执行文件里包含 Rattle 的标准库，它也是 Apache 2.0，其中有改编自其他项目的代码。它们的许可证和声明随发布包一起提供，在 `THIRD_PARTY/` 里。
