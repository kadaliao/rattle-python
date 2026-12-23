# rattle-python

用 [Rattle](https://github.com/anthropics/rattle) 实现的 Python。Rattle 是 Anthropic 推出的类 Rust 语言，程序要经过机器检查的证明才能编译。CPython 是用 C 实现的 Python，PyPy 用的是 RPython，RustPython 用的是 Rust，这个项目用的是 Rattle。它把 Python 程序编译成 Linux 可执行文件，编译时由 Rattle 证明这个文件是内存安全的。

- **能跑真正的 Python**：类、异常、生成器、`async`、闭包、装饰器、`match`、元类、大整数、`exec` 和 `eval`，以及标准库里大约 200 个模块。
- **能通过 CPython 自己的测试的 88%**：在语言和我们已有的模块范围内，CPython 3.13 能过 26,388 个，我们过了 23,228 个。[下文](#证明说明了什么)写明了怎么算的。
- **能直接跑知名的第三方包**：Flask 能提供网页，requests 能收发 HTTP，Jinja2、rich、Pygments、PyYAML、BeautifulSoup、click 等 38 个包的输出和 CPython 相同，只是没有变快。
- **能跑 Python 官方基准测试集 [pyperformance](https://github.com/python/pyperformance) 里的 35 个程序**，一行都不用改。平均速度是 CPython 3.10 的 4.1 到 4.4 倍。编译器能推断出类型的代码提升最大，最多快 36 倍。
- **证明覆盖可执行文件里的一切**，一直到内存分配器。没有一行证明是手写的，编译器自身也证明过。

[English](README.md)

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
$ scripts/compile.sh ~/rattle/rattle out shapes.py   # 在一台 M1 Max 上
shapes: compiled and verified in 39 s
$ time python3 shapes.py   # 在下文的 AMD 机器上
1.309e+18
real	0m5.664s
$ time ./shapes
1.309e+18
real	0m0.090s
```

这是个人项目，不是 Anthropic 做的，也没有得到它的认可。

## 速度

测速用了两台云主机：一台有 2 个 Intel Haswell 处理器核，另一台有 2 个 AMD EPYC 7K62 的核，都是 Linux，CPython 都是 3.10.12。pyperformance 测的是当前这一版，其他几张表测的是 v0.3.0。

### pyperformance

下表是原样编译、带证明的程序。时间是跑一遍基准的毫秒数，取 5 次里最短的一次。括号里是速度倍数，即 CPython 的用时除以编译后的用时，小于 1 就是比 CPython 慢。

| 基准 | Intel：编译后 | Intel：CPython | AMD：编译后 | AMD：CPython |
|---|---|---|---|---|
| `richards_super` | 3.61（36 倍） | 132 | 3.12（35 倍） | 109 |
| `chaos` | 5.56（28 倍） | 158 | 4.07（32 倍） | 130 |
| `richards` | 3.37（33 倍） | 110 | 2.80（31 倍） | 86.7 |
| `float` | 8.06（20 倍） | 165 | 4.18（29 倍） | 120 |
| `go` | 19.7（17 倍） | 344 | 14.2（19 倍） | 270 |
| `raytrace` | 39.3（18 倍） | 692 | 36.8（15 倍） | 552 |
| `nbody` | 15.3（13 倍） | 198 | 11.1（13 倍） | 144 |
| `hexiom` | 1.32（10 倍） | 13.5 | 0.991（11 倍） | 11.1 |
| `deepcopy_memo` | 0.0069（11 倍） | 0.076 | 0.0053（11 倍） | 0.058 |
| `coroutines` | 6.27（7.7 倍） | 48.5 | 4.41（8.0 倍） | 35.3 |
| `typing_runtime_protocols` | 0.087（8.5 倍） | 0.747 | 0.092（6.2 倍） | 0.574 |
| `scimark_monte_carlo` | 21.6（7.4 倍） | 159 | 21.3（6.2 倍） | 131 |
| `scimark_fft` | 97.1（6.0 倍） | 578 | 79.3（5.9 倍） | 469 |
| `deltablue` | 1.74（6.5 倍） | 11.3 | 1.58（5.7 倍） | 9.05 |
| `json_dumps` | 3.12（5.9 倍） | 18.6 | 2.65（5.5 倍） | 14.7 |
| `spectral_norm` | 47.1（4.8 倍） | 225 | 34.3（5.4 倍） | 184 |
| `deepcopy` | 0.099（6.4 倍） | 0.631 | 0.093（5.3 倍） | 0.491 |
| `fannkuch` | 151（4.7 倍） | 713 | 107（5.2 倍） | 561 |
| `comprehensions` | 0.0068（5.7 倍） | 0.038 | 0.0059（5.2 倍） | 0.031 |
| `regex_effbot` | 0.891（5.0 倍） | 4.46 | 0.689（5.1 倍） | 3.54 |
| `nqueens` | 28.5（5.1 倍） | 146 | 23.9（4.9 倍） | 117 |
| `generators` | 17.7（4.6 倍） | 81.0 | 12.3（4.7 倍） | 58.6 |
| `scimark_sor` | 57.2（5.0 倍） | 287 | 52.4（4.6 倍） | 240 |
| `btree` | 1102（4.0 倍） | 4437 | 938（3.8 倍） | 3590 |
| `scimark_sparse_mat_mult` | 2.11（3.6 倍） | 7.67 | 1.54（3.7 倍） | 5.77 |
| `scimark_lu` | 50.6（4.5 倍） | 229 | 51.7（3.6 倍） | 188 |
| `deepcopy_reduce` | 0.0013（4.2 倍） | 0.0055 | 0.0014（3.1 倍） | 0.0044 |
| `mdp` | 1378（3.6 倍） | 4906 | 1271（3.1 倍） | 3982 |
| `json_loads` | 0.013（2.9 倍） | 0.037 | 0.0095（3.1 倍） | 0.029 |
| `crypto_pyaes` | 57.1（2.9 倍） | 166 | 45.8（3.0 倍） | 135 |
| `async_generators` | 226（2.8 倍） | 622 | 173（2.8 倍） | 476 |
| `bpe_tokeniser` | 3427（2.4 倍） | 8111 | 2844（2.2 倍） | 6251 |
| `meteor_contest` | 70.8（2.4 倍） | 169 | 55.4（2.2 倍） | 121 |
| `logging_silent` | 0.0001（3.0 倍） | 0.0003 | 0.0001（2.0 倍） | 0.0002 |
| `pyflate` | 514（2.0 倍） | 1026 | 458（1.7 倍） | 782 |
| `tomli_loads` | 2059（2.1 倍） | 4244 | 1944（1.6 倍） | 3192 |
| `decimal_pi` | 219（1.9 倍） | 419 | 198（1.6 倍） | 318 |
| `pprint_safe_repr` | 856（1.7 倍） | 1494 | 853（1.4 倍） | 1186 |
| `pprint_pformat` | 1769（1.7 倍） | 3036 | 1815（1.3 倍） | 2415 |
| `logging_simple` | 0.0086（1.6 倍） | 0.013 | 0.0076（1.2 倍） | 0.0094 |
| `logging_format` | 0.010（1.5 倍） | 0.015 | 0.0084（1.2 倍） | 0.010 |
| `pidigits` | 338（0.8 倍） | 262 | 207（持平） | 205 |
| `telco` | 9.40（1.1 倍） | 10.0 | 9.29（0.9 倍） | 8.66 |
| `genshi_text` | 55.3（0.8 倍） | 42.3 | 51.1（0.6 倍） | 32.8 |
| `genshi_xml` | 160（0.6 倍） | 89.7 | 124（0.6 倍） | 73.0 |
| **几何平均** | **4.4 倍** | | **4.1 倍** | |

表里没有 pyperformance 中需要大型包（比如 Django、SQLAlchemy）或者我们还没有的模块的程序。另外试过的 `sqlglot_v2` 在 CPython 3.13 里也会报错退出。

### 第三方包

[`bench/packages/`](bench/packages) 里的程序原样使用这些包，带证明编译。每个程序会打印自己的循环用了多久，表里取 3 次里最短的一次，单位是秒，括号里是速度倍数。

| 包 | 程序做什么 | Intel：编译后 | Intel：CPython | AMD：编译后 | AMD：CPython |
|---|---|---|---|---|---|
| qrcode | 生成二维码：位运算和列表 | 0.529（2.2 倍） | 1.164 | 0.461（2.0 倍） | 0.914 |
| PyYAML | 解析并写出 YAML | 0.898（1.0 倍） | 0.929 | 0.777（0.9 倍） | 0.710 |
| rsa | 签名和验签：大整数 | 1.186（0.9 倍） | 1.015 | 0.903（0.9 倍） | 0.774 |
| tomlkit | 解析并写出 TOML，保留注释 | 0.340（1.0 倍） | 0.356 | 0.294（0.8 倍） | 0.245 |
| Jinja2 | 渲染带循环、过滤器、宏和继承的页面 | 0.918（0.6 倍） | 0.582 | 0.690（0.6 倍） | 0.413 |
| markdown-it-py | 渲染 Markdown | 2.625（0.6 倍） | 1.689 | 2.380（0.5 倍） | 1.303 |

我们还试了 BeautifulSoup、Mako、Pygments 和 rich，但它们的证明没通过，原因见[下文](#支持什么)。

### 小程序

[`bench/small/`](bench/small) 里都是循环、数字和列表，编译器能推断出全部类型。时间从启动算到结束，单位是秒：编译后的程序取 5 次运行里最短的一次，CPython 取 3 次里最短的一次。括号里同样是速度倍数。

| 程序 | 做什么 | Intel：编译后 | Intel：CPython | AMD：编译后 | AMD：CPython |
|---|---|---|---|---|---|
| `spectral_norm` | 短函数和浮点数的推导式 | 0.026（51 倍） | 1.332 | 0.016（65 倍） | 1.039 |
| `mandelbrot` | 浮点运算 | 0.030（53 倍） | 1.582 | 0.020（63 倍） | 1.255 |
| `nbody` | 列表里的浮点数 | 0.039（32 倍） | 1.249 | 0.022（45 倍） | 0.986 |
| `fib` | 递归调用，`fib(34)` | 0.042（51 倍） | 2.145 | 0.041（40 倍） | 1.630 |
| `collatz` | 循环里的整数运算 | 0.083（37 倍） | 3.103 | 0.074（30 倍） | 2.226 |
| `sieve` | 一千万个布尔值的列表 | 0.199（11 倍） | 2.269 | 0.045（21 倍） | 0.945 |
| `sorting` | 用 Python 写的快速排序，加上 `sorted()` | 0.110（19 倍） | 2.136 | 0.081（17 倍） | 1.383 |
| `matmul` | 浮点数的二维列表 | 0.131（13 倍） | 1.651 | 0.074（16 倍） | 1.158 |
| `queens` | 递归回溯 | 0.024（11 倍） | 0.272 | 0.019（11 倍） | 0.210 |
| `dicts` | 整数键和字符串键的字典 | 0.198（6 倍） | 1.259 | 0.138（8 倍） | 1.080 |
| `strings` | 拼接、切分和扫描文本 | 0.098（5 倍） | 0.448 | 0.068（5 倍） | 0.340 |

### 该期待什么

- **新版 CPython 更快。**按 CPython 自己的发布说明，3.11 在 pyperformance 上比 3.10 快 25%，之后的版本又更快。所以和现在的 CPython 比，提升会比表里小。
- **有些程序更慢。**Genshi 的模板只有 CPython 0.6 到 0.8 倍的速度；`pidigits` 和 `telco` 几乎全是长整数和十进制小数运算，速度是 CPython 的 0.8 到 1.1 倍。
- **第三方包目前基本没有提速。**只有 qrcode 更快，它主要是位运算和列表。包里的代码是为任意类型的值写的，编译器推断不出多少类型，运行时库再去做 CPython 用 C 做的事，反而更慢。
- **类型决定速度。**编译器根据用法给每个变量和属性推断一个类型。推断得出来，对象就是结构体，数字就是机器数；推断不出来，就像 CPython 一样在运行时查看值的类型，提升就很小。`--why` 会说明是什么让类型推断不出来。
- **CPython 本来用 C 写的部分提升很小**：长整数、文本、字典、正则表达式和排序。
- **编译很慢。**在 M1 Max 上，小程序的证明要半分钟，用到 `logging` 的要 2 分钟，Jinja2 这么大的最多要 20 分钟。所以它适合运行时间长，或者要反复运行的程序。

## 支持什么

**语言**是 Python 3.13：带元类、描述符和运算符的类，异常和异常组，生成器，`async`，闭包，装饰器，`with`，`match`，类型参数，f-string，以及集合、字典和大整数。下面这些和 CPython 的做法不同，或者不支持：

- 没有交互模式，也没有直接运行 `.py` 文件的命令。要先编译程序，再运行生成的可执行文件。
- `exec`、`eval` 和 `compile` 用一个内置在可执行文件里的解释器来运行字符串形式的代码，这个解释器也一起证明过。这些代码比编译后的代码慢得多，而且只能导入程序本身已有的模块。
- 类型能推断出来的 `int` 是 64 位的，结果放不下时程序报错停下，绝不会带着错误的数字继续跑。加上 `--big-ints`，整数可以任意大，但对它们的循环会慢 3 到 18 倍。
- 所有模块都在编译时找好。程序用算出来的名字导入的模块，编译器大多能找到，找不到的要用 `--include` 写明。程序加进 `sys.meta_path` 的查找器能提供一个包下面的模块（six 就是这样做的），但不能提供顶层的模块。
- 没有捕获的异常不打印调用栈，加上 `--trace` 会打印出错的文件和行号。
- 线程一个接一个地跑：每个线程一启动就跑到结束。所以服务器一次只处理一个客户端，程序也不能当自己的客户端。
- 互相引用成环的对象要到程序结束才释放内存，其余对象和 CPython 一样，一没人引用就释放。
- `sum()` 加浮点数的方式和 CPython 3.12 及以后相同，比 3.10 舍入得更准。`math.erf` 之类函数的最后一位可能不同。
- 在 `x.f(y)` 里，先算 `y` 再查找 `f`，只有两者都出错时才看得出区别。

**标准库**有 `argparse`、`asyncio`、`collections`、`contextlib`、`csv`、`dataclasses`、`datetime`、`decimal`、`enum`、`fractions`、`functools`、`heapq`、`inspect`、`io`、`itertools`、`json`、`logging`、`math`、`os`、`pathlib`、`pickle`、`random`、`re`、`statistics`、`string`、`struct`、`sys`、`tempfile`、`textwrap`、`threading`、`time`、`tomllib`、`typing`、`unittest`、`urllib.parse`、`uuid`、`weakref` 等，全部在 [`lib/`](lib) 里。`socket`、`http.server`、`http.client` 和 `urllib.request` 能走 TCP。有些模块只有常用的部分，比如 `asyncio` 没有网络功能，`locale` 只有 “C” 这一种区域设置。没有 `ssl`、`sqlite3`、`bz2` 和 `ctypes`，`subprocess` 和 `multiprocessing` 不能启动进程。

**第三方包**只要是纯 Python、没超出上面的范围，就能用。`--path` 指定包所在的文件夹。在我们的测试里，下面这些包原样使用，输出和 CPython 3.13 相同：

attrs, beautifulsoup4, cachetools, click, decorator, Flask, h11, hpack, idna, Jinja2, Mako, markdown-it-py, mistune, more-itertools, msgpack, packaging, parso, pathspec, pluggy, pyasn1, pycparser, Pygments, python-dateutil, python-dotenv, pytz, PyYAML, qrcode, requests, resolvelib, rich, rsa, six, sortedcontainers, tenacity, tomlkit, toolz, tqdm, wcwidth

这些测试是用 rustc 编译跑的，因为更快。带证明编译时，如果程序里有一个函数大到超出 Rattle 证明器的上限，证明就会失败。目前 rich 的大表、Pygments 的大表（rich 和 Mako 也会导入它）和 charset_normalizer 的大表（装了它的话，BeautifulSoup 会导入）就是这样。导入它们的程序能用 rustc 编译，但还不能带证明编译。

`six` 要加 `--include urllib.parse --include builtins`，`python-dateutil` 要加 `--include _thread`，因为它们按名字导入的这些模块编译器找不到。

`requests` 能走普通 HTTP，但不带 `charset_normalizer`，因为它需要一个 C 模块。`pyparsing` 和 `loguru` 不能用，因为它们要查看调用栈帧；PyJWT 也不能用，因为它需要 `ssl`。`docutils` 现在还不能用：它在解析文本时报错退出。带 C 扩展的包，比如 NumPy，都不能用。

## 证明说明了什么

整个可执行文件都经过了验证，包括 Rattle 的标准库，前提是 Rattle 的[威胁模型](https://github.com/anthropics/rattle/blob/main/rattle/docs/THREAT_MODEL.md)里列出的假设成立。它不会出现未定义行为，比如读到缓冲区末尾之外，或者使用已经释放的内存。对编译出来的程序来说，不管给它什么输入都是如此；对编译器来说，不管给它什么 Python 程序都是如此。

证明只说明这一点，它不说明编译器的翻译是对的。这一点靠测试检查：

- CPython 自己的测试：我们用 [`tests/cpython/run.py`](tests/cpython/run.py) 跑它测试集里的 289 个文件，都是关于语言本身和 `lib/` 里已有模块的。CPython 3.13 在这些文件里能过 26,388 个测试，我们过了 23,228 个，占 88%，其中 88 个文件全部通过。关于 CPython 的 C 接口、字节码、垃圾回收、导入系统、进程、线程和套接字的文件，以及 `asyncio` 的文件，[没有纳入](tests/cpython/names.txt)；需要子进程、网络或大量内存的单个测试也不算。这些测试是用更快的 rustc 编译、在 Linux 上跑的；CPython 自己的成绩是在 macOS 上跑出来的，所以少数只在那里存在的测试算我们没过。没过的 3,160 个里，有 581 个是被我们跳过或没能开始的。也有整块缺失的功能：十来种东亚编码、`dbm` 的其他格式、运行时取函数的源码，以及线程交替运行。其余的分散在很多文件里，常常是细节，比如报错的措辞。
- 我们自己写的 273 个测试程序的输出和 CPython 相同，或者在做不到的地方以正确的报错停下。
- pyperformance 的 35 个程序，结果和 CPython 相同。
- [`tests/fuzz.py`](tests/fuzz.py) 随机生成程序，里面有表达式、循环、类、异常和混合类型的值。最近的 600 个里，有 599 个输出和 CPython 相同。不同的那一个里，有个异常的 `__context__` 是另一个异常，而 CPython 里是 `None`。

程序仍然可能报错退出，也可能用光内存。

源码用的是 Rattle 的 [Rust 方言](https://github.com/anthropics/rattle/blob/main/rattle/tests/dialect/README.md)，所以都是 `.rs` 文件，同时也是合法的 Rust，用 rustc 也能编译，只是那样就没有证明了。代码里没有用到 Rattle 的契约（写明一个函数做什么，并证明它确实这样做）。

Python 已经有别的实现，比如 [PyPy](https://pypy.org) 和 [RustPython](https://github.com/RustPython/RustPython)，也有别的编译器，比如 [Nuitka](https://github.com/Nuitka/Nuitka)、[mypyc](https://github.com/mypyc/mypyc) 和 [Codon](https://github.com/exaloop/codon)。它们更成熟，Nuitka 支持全部语法和第三方包。这个项目的不同之处在于证明。

## 试用

只有 rustc 的话，在任何系统上都能试编译器，只是没有证明：

```sh
rustc --edition 2024 -O src/main.rs -o rattle-python
scripts/quick.sh ./rattle-python bench/small/nbody.py    # 生成 ./nbody
```

第一次运行时它还会编译运行时库。[发布页](https://github.com/kadaliao/rattle-python/releases)上有验证过的编译器，适用于 x86-64 Linux。

验证过的可执行文件需要 x86-64 Linux，处理器要支持 AVX2（Intel 2013 年以后、AMD 2015 年以后的处理器），在更老的处理器上会报 “Illegal instruction” 退出。在 Apple 芯片的 Mac 上，可以在 [OrbStack](https://orbstack.dev) 的 Linux 虚拟机里运行，x86-64 程序会经 Rosetta 转译。

## 自己构建和证明

你需要一份 Rattle 的代码，检出到提交 `3237c149`，并按 [Rattle 的 README](https://github.com/anthropics/rattle/blob/main/rattle/README.md#building-from-source) 构建好它的编译器。这要四到六个小时和 32 GiB 内存。然后：

```sh
scripts/prove.sh /path/to/rattle/rattle out    # RATTLE_DIR 是代码里的 rattle/ 文件夹
scripts/compile.sh /path/to/rattle/rattle out PROGRAM.py
```

`prove.sh` 检查 Rattle 的逻辑，证明标准库、运行时库和编译器，把验证过的编译器放在 `out/python`。在一台 M1 Max 上、分了 9 个核的 arm64 Linux 虚拟机里经 Rosetta 运行，大约用了 11 分钟。`compile.sh` 会复用标准库和运行时库的证明。

`prove.sh` 中途停了，再运行一次就会从那里接着做。如果这期间源码、Rattle 或设置变了，它会拒绝复用旧结果。

我们用的 Rattle 编译器是在那台虚拟机里自举出来的，Rattle 官方并不支持这么做。它的 SHA-256 是 `23e6913c2e428dbf0972dba09fabd78a4fa6da16f51076cfa222488fc8d781de`，这个版本的可执行文件的 SHA-256 是 `2dc6fdc074b364c3d81e7e744be3f2f2214149aa16d29f300c7d3e62638835e2`。我们没在别的机器上构建过 Rattle 编译器，所以不知道你构建出来的是否逐字节相同。

`BUILD.bazel` 是给 Rattle 代码里的 `bazel run //examples/python -- --lib LIB PROGRAM.py` 用的，但我们没试过。

运行测试需要 rustc，以及作为 `python3` 的 CPython 3.15：

```sh
tests/run.sh ./rattle-python
tests/fuzz.py ./rattle-python 50    # 50 个随机程序
tests/cpython/run.py ./rattle-python json.test_dump textwrap    # CPython 的测试，需要作为 python3.13 的 CPython 3.13
tests/resume.sh    # 检查 prove.sh 不会复用别的源码的结果（在 Linux 上跑，不需要 rustc 和 Rattle）
```

[`bench/pyperformance.sh`](bench/pyperformance.sh) 和 [`bench/small.sh`](bench/small.sh) 可以重复上面的测速。

## 工作原理

整个实现有四部分：编译器、运行时库、标准库，以及给 `exec` 和 `eval` 用的解释器。标准库是用 Python 写的，其余都是用 Rattle 写的。

编译器跟踪每个值在整个程序里（包括它导入的模块）的流向，直到类型不再变化。然后它写出一个 Rattle 程序，Python 自带的功能都交给运行时库：文本、列表、字典、异常，以及类型未知的值。对这个函数：

```python
def fib(n):
    if n < 2:
        return n
    return fib(n - 1) + fib(n - 2)
```

它写出下面的代码，其中 `sub` 和 `add` 在结果超出 64 位时报错，`is_deep` 在调用太深时抛出 `RecursionError`：

```rust
fn f_fib_1(n_2: i64) -> R<i64> {
    if is_deep() { return Err(too_deep()); }
    if (n_2 < 2i64) {
        return Ok(n_2);
    }
    return Ok(add(f_fib_1(sub(n_2, 1i64)?)?, f_fib_1(sub(n_2, 2i64)?)?)?);
}
```

属性能推断出来的类会变成结构体。程序运行时会修改的类，或者对象的属性是用算出来的名字设置的类，就变成带字典的对象，和 CPython 一样。生成器和协程变成 Rust 的 `async` 块。

| 路径 | 内容 |
|---|---|
| `src/lexer.rs`、`src/parser.rs`、`src/ast.rs` | 词法、递归下降语法分析和语法树 |
| `src/scope.rs`、`src/modules.rs` | 名字、导入，以及哪些类能做成结构体 |
| `src/types.rs`、`src/compiler.rs` | 类型，以及推断类型的循环 |
| `src/expr.rs`、`src/calls.rs`、`src/classes.rs`、`src/stmt.rs`、`src/typed.rs` | 把程序写成 Rattle 代码 |
| `src/check.rs`、`src/private.rs`、`src/written.rs` | 要看完整段程序才能发现的语法错误、私有名字，以及写成文字的注解 |
| `src/split.rs` | 用 `--parts` 把大程序拆成几个 crate，逐个证明 |
| `runtime/` | 编译后的程序调用的运行时库 |
| `script/` | 运行 `exec`、`eval` 和 `compile` 的解释器，只有用到它们的程序才会带上 |
| `lib/` | 用 Python 写的标准库，`lib/cpython/` 来自 CPython 3.13 |
| `tests/` | 测试程序、随机生成的程序，以及运行 CPython 自己的测试的脚本 |
| `bench/` | 基准程序 |
| `demo/` | 演示 Rattle 抓出的 bug |
| `scripts/` | `prove.sh` 证明本项目，`compile.sh` 编译一个程序并证明它，`quick.sh` 用 rustc 编译 |

## 看 Rattle 抓 bug

[`demo/bug.patch`](demo/bug.patch) 往 `src/main.rs` 里加了一个 bug：它读了程序文本末尾之后的一个字节。

```rust
    // The bug: this peeks at the byte after the last one, which isn't there.
    let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
```

Rattle 拒绝构建它，并指出是哪一行：

```text
error: no rule proves this statement: this makes or follows a raw pointer
   --> examples/python-bug/src/main.rs:129:27
    |
129 |     let after = unsafe { *src.as_bytes().as_ptr().add(src.len()) };
    |                           ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    prove it by hand: give `run-read-add {𝓁} : run-read-add-given {𝓁, _}` in proofs/Invariants.antt
```

rustc 能编译同样的代码，编译器运行起来也像什么事都没有，但它其实读到了一个属于别处的字节。Heartbleed 就是这类 bug。

按上文构建并证明好项目之后，`demo/catch-a-bug.sh RATTLE_DIR OUT_DIR` 会把两种情况都跑一遍。

## 许可证

[Apache 2.0](LICENSE)。`lib/cpython/` 里的模块来自 CPython，使用 [PSF 许可证](lib/cpython/LICENSE)，导入了它们的程序编译后也包含它们。可执行文件里包含 Rattle 的标准库，它同样是 Apache 2.0，其中含有其他项目的代码。发布包的 `THIRD_PARTY/` 里附有这些许可证和声明。
