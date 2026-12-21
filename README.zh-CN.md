# rattle-python

一个用 [Rattle](https://github.com/anthropics/rattle) 写的 Python 解释器。Rattle 是 Anthropic 推出的类 Rust 语言，程序要经过机器检查的证明才能编译。Rattle 证明了：不管运行什么 Python 程序，这个解释器都不会出现未定义行为，比如读到缓冲区末尾之外，或者使用已经释放的内存。整个证明没有一行是手写的。

[English](README.md)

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

- 逐个节点执行语法树的解释器，支持 Python 3 的一个子集，4,600 行 Rattle 代码。
- 一个 750 KB 的静态可执行文件，运行在 x86-64 Linux 上。
- 13 个测试和 9 个基准程序的输出，和 CPython 逐字节相同。
- 大多数代码比 CPython 3.10 慢 2 到 5 倍，长字符串和大字典慢得多。见[速度](#速度)。

这是个人项目，不是 Anthropic 做的，也没有得到它的认可。

## 证明说明了什么

整个可执行文件都经过了验证，包括 Rattle 的标准库，前提是 Rattle 的[威胁模型](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md)里列出的假设成立。不管给它什么 Python 程序，解释器自己的代码都不会碰不该碰的内存。

证明只说明这一点。它不说明解释器的行为符合 Python 语义，这一点只靠测试检查。解释器仍然可能因为 panic 而退出，也可能用光内存或栈。

源码用的是 Rattle 的 [Rust 方言](https://github.com/anthropics/rattle/blob/main/rattle/tests/dialect/README.md)，所以都是 `.rs` 文件，同时也是合法的 Rust，用 rustc 也能编译，只是那样就没有证明了。代码里没有用到 Rattle 的契约（写明一个函数做什么，并证明它确实这样做）。

## 试用

从[发布页](https://github.com/kadaliao/rattle-python/releases)下载 `rattle-python-v0.1.0-x86_64-linux.tar.gz`。它需要 x86-64 Linux，处理器要支持 AVX2（Intel 2013 年以后、AMD 2015 年以后的处理器），在更老的处理器上会报 “Illegal instruction” 退出。在 Apple 芯片的 Mac 上，可以在 [OrbStack](https://orbstack.dev) 的 Linux 虚拟机里运行，x86-64 程序会经 Rosetta 转译。

```sh
sha256sum -c SHA256SUMS
tar -xzf rattle-python-v0.1.0-x86_64-linux.tar.gz
cd rattle-python-v0.1.0
./rattle-python -c 'print(sum([i * i for i in range(10)]), "squares")'
tests/run.sh ./rattle-python
bench/bench.sh ./rattle-python python3
```

## 支持什么

- **值**：`int`（64 位，溢出时抛出 `OverflowError`）、`float`、`bool`、`None`、`str`、`list`、`tuple`、`dict`（保持插入顺序）和 `range`。
- **表达式**：算术和位运算、链式比较、`and`、`or` 和 `not`、`in`、`is`、条件表达式、下标、切片、带关键字参数和 `*`、`**` 参数的调用、`lambda`、带格式说明的 f-string、列表推导式和字典推导式。
- **语句**：带解包的赋值、增量赋值、`if`、`while`、`for`（都可以带 `else`）、带默认值的 `def`、`*args` 和 `**kwargs`、用 `nonlocal` 和 `global` 的闭包、带继承的 `class`、`super()` 和运算符方法、`try`、`except`、`else` 和 `finally`、`raise`、`assert` 和 `del`。
- **内置函数**：`print`、`len`、`range`、`int`、`float`、`str`、`bool`、`abs`、`min`、`max`、`sum`、`list`、`tuple`、`dict`、`sorted`、`reversed`、`enumerate`、`zip`、`map`、`filter`、`isinstance`、`repr`、`ord`、`chr`、`any`、`all`、`round`、`divmod`、`pow`、`type`、`hasattr`、`getattr`、`setattr`、`callable`、`hex` 和 `bin`，以及 `str`、`list`、`dict` 的常用方法。

还不支持：`import`（因此整个标准库都用不了）、生成器和 `yield`、装饰器、`with`、`async`、集合、大整数、`%` 和 `.format()` 格式化、`input()`、赋值里的星号目标，以及带行号的错误回溯。`map`、`zip`、`enumerate` 和 `dict.keys()` 返回的是列表。大多数实际程序开头就是 `import`，所以跑不了。

## 速度

[`bench/`](bench) 里有 9 个小程序。下表每个时间都是 3 次运行里最短的一次，单位是秒，旁边是同一台机器自带的 CPython；括号里是 Rattle 版用时是 CPython 的几倍。每个程序两边的输出都相同。

| 程序 | 做什么 | Intel：Rattle | Intel：CPython | AMD：Rattle | AMD：CPython |
|---|---|---|---|---|---|
| `hello` | 打印一行 | 0.001（快 15 倍） | 0.015 | 0.001（快 14 倍） | 0.014 |
| `loops` | 400 万次循环 | 1.836（2.2 倍） | 0.828 | 1.409（1.9 倍） | 0.736 |
| `sorting` | 给 20 万个数排序 | 0.379（2.1 倍） | 0.177 | 0.300（2.2 倍） | 0.139 |
| `mandelbrot` | 浮点运算 | 0.801（3.2 倍） | 0.248 | 0.695（3.3 倍） | 0.208 |
| `objects` | 创建对象、调用方法 | 1.166（3.9 倍） | 0.299 | 0.977（4.0 倍） | 0.243 |
| `nqueens` | 递归回溯 | 0.317（4.7 倍） | 0.067 | 0.238（4.4 倍） | 0.054 |
| `fib` | 递归调用，`fib(30)` | 1.622（5.2 倍） | 0.313 | 1.342（5.3 倍） | 0.251 |
| `dicts` | 更新一个有 1,000 个键的字典 | 0.618（14 倍） | 0.045 | 0.411（9.8 倍） | 0.042 |
| `strings` | 用 `+=` 拼字符串 | 7.532（37 倍） | 0.206 | 2.494（15 倍） | 0.168 |

Intel 那台是有 2 个 Intel Haswell 处理器核的云主机，AMD 那台有 2 个 EPYC 7K62 的核，都是 Linux，CPython 都是 3.10.12。新版 CPython 更快，和新版比差距会更大。

- 启动只要大约 1 毫秒，因为没有东西需要加载。
- 大多数代码慢 2 到 5 倍。这个解释器直接在语法树上执行，而 CPython 先编译成字节码，又经过了几十年的优化。
- 字典和字符串最慢，原因在解释器，而不在 Rattle。字典查找一个键时要和每个键逐一比较；`a + b` 会把两个字符串复制进一个新串，所以在循环里不断往字符串上加东西，每次都要整串复制一遍。

我们没有在同一台机器上比较 Rattle 和 rustc 编出来的代码，所以说不清差距里有多少来自编译器。

## 看 Rattle 抓 bug

[`demo/bug.patch`](demo/bug.patch) 往 `src/main.rs` 里加了一个 bug：它读了程序文本末尾之后的一个字节。

```rust
    // The bug: this peeks at the byte after the last one, which isn't there.
    let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
```

Rattle 拒绝编译，并指出是哪一行：

```text
error: no rule proves this statement: this makes or follows a raw pointer
  --> examples/python-bug/src/main.rs:50:27
   |
50 |     let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
   |                           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    prove it by hand: give `run-read-add {𝓁} : run-read-add-given {𝓁, _}` in proofs/Invariants.antt
```

同样的代码 rustc 照样编译，程序运行起来也看不出任何问题：打印 `hello`，退出码是 0，但它读了一个不属于它的字节。Heartbleed 就是这类 bug。

按下文构建并证明过解释器之后，运行 `demo/catch-a-bug.sh RATTLE_DIR OUT_DIR` 就能看到这两种结果。

## 自己构建和证明

你需要一份 Rattle 的代码，停在提交 `3237c149`，并按 [Rattle 的 README](https://github.com/anthropics/rattle/blob/main/rattle/README.md#building-from-source) 编好它的编译器。这需要四到六个小时和 32 GiB 内存。然后运行：

```sh
scripts/prove.sh /path/to/rattle/rattle out    # RATTLE_DIR 是 Rattle 代码里的 rattle/ 目录
tests/run.sh out/python
```

脚本先把 `src/` 复制到 RATTLE_DIR 里的 `examples/python/src`，再按 Rattle 的 Bazel 规则给出的参数，逐步调用编译器。它会检查 Rattle 的逻辑库，证明标准库和解释器，最后把验证过的可执行文件放在 `out/python`。在一台 M1 Max 上的 arm64 Linux 虚拟机里（9 个核，通过 Rosetta），这一步用了大约 9 分钟。

发布的程序就是这样构建的，用的编译器是我们在这台虚拟机里自举出来的，不过 Rattle 官方并不支持这种做法。我们的编译器的 SHA-256 是 `23e6913c2e428dbf0972dba09fabd78a4fa6da16f51076cfa222488fc8d781de`，可执行文件的是 `9dc9117a330742daccf32d72bc6e986f37ed3bdff69988edf9b857de18af48d1`。我们用两个不同版本的编译器跑了三次证明，得到的文件逐字节相同。我们没有在别的机器上编过编译器，所以不知道你编出来的是不是也一样。

`BUILD.bazel` 是给 Rattle 代码里的 `bazel run //examples/python -- FILE.py` 准备的，但还没试过。

只想快速检查，不要证明，用 rustc 就够了：

```sh
rustc --edition 2021 -O src/main.rs -o /tmp/python
tests/run.sh /tmp/python
```

## 目录

| 路径 | 内容 |
|---|---|
| `src/lexer.rs` | 词法分析，用 `INDENT` 和 `DEDENT` 表示缩进 |
| `src/parser.rs` | 递归下降语法分析 |
| `src/ast.rs` | 语法树 |
| `src/interp.rs` | 值、作用域、类、异常、内置函数和方法 |
| `src/main.rs` | `python FILE.py` 和 `python -c CODE` |
| `tests/` | 13 个 Python 程序、CPython 的输出，以及 `run.sh` |
| `bench/` | 9 个计时用的程序，以及 `bench.sh` |
| `demo/` | Rattle 抓到的那个 bug |
| `scripts/prove.sh` | 构建并证明解释器 |

## 许可证

[Apache 2.0](LICENSE)。发布的可执行文件里包含 Rattle 的标准库，它也是 Apache 2.0，其中有改编自其他项目的代码。它们的许可证和声明随发布包一起提供，在 `THIRD_PARTY/` 里。
