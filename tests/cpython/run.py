#!/usr/bin/env python3.13
"""Runs CPython's own tests, and counts how many of those that CPython passes we pass too.

usage: tests/cpython/run.py COMPILER [NAME...] [--jobs N] [--work DIR] [--reference] [--runtime DIR] [--list] [--big-ints]

Needs CPython 3.13 with its `test` package, which it takes the tests from, and rustc, which it uses in place of
Rattle to be quick. So it proves nothing. NAME is that of a file without `test_`. The default are those in names.txt.

Each file is compiled with the small copy of `test.support` in site/, since the whole one would add much code to
each. CPython runs the file with the same one, and only tests that pass there count. What the small copy skips are
tests that are only for CPython's C code, or need subprocesses, a network or a lot of memory. Doctests don't count.

--work keeps the files, and only repeats what changed. --reference only runs CPython, and leaves its results in
--work, where another machine can take them, which then needs no CPython 3.13. --runtime takes librt.rlib and
libscript.rlib from DIR rather than to compile them. --list prints each test that fails.
--big-ints compiles the tests with that option of the compiler, where ints have no limit.
"""
import argparse
import ast
import concurrent.futures
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
# What of test/support/__init__.py works as it is. site/ has the rest.
KEEP = """Error TestFailed ResourceDenied get_attribute sortdict run_code check_syntax_error captured_output
captured_stdout captured_stderr captured_stdin disable_gc run_with_locale run_with_locales run_with_tz swap_attr
swap_item Matcher detect_api_mismatch check__all__ patch check_free_after_iterating _ALWAYS_EQ ALWAYS_EQ _NEVER_EQ
NEVER_EQ _LARGEST LARGEST _SMALLEST SMALLEST adjust_int_max_str_digits BrokenIter control_characters_c0
check_disallow_instantiation catch_unraisable_exception late_deletion CPUStopwatch iter_slot_wrappers""".split()
WHOLE = ["testcase.py", "numbers.py", "warnings_helper.py", "ast_helper.py", "hashlib_helper.py", "logging_helper.py", "hypothesis_helper.py",
         "refleak_helper.py", "asyncore.py", "asynchat.py", "smtpd.py"]
DRIVER = '''import sys
import unittest
import {module} as module

out = open(sys.argv[1], "a")
after = sys.argv[2] if len(sys.argv) > 2 else None


def note(*words):
    out.write(" ".join(words) + "\\n")
    out.flush()


def why(err):
    text = str(err[1]).strip()
    return err[0].__name__ + ": " + (text.splitlines()[0][:200] if text else "")


class Result(unittest.TestResult):
    def startTest(self, test):
        super().startTest(test)
        self.how = "pass"
        note("start", test.id())

    def stopTest(self, test):
        super().stopTest(test)
        note("end", self.how)

    def addError(self, test, err):
        self.how = "fail " + why(err)
        if not isinstance(test, unittest.TestCase):
            note("outside", test.id(), self.how)

    def addFailure(self, test, err):
        self.how = "fail " + why(err)

    def addSubTest(self, test, subtest, err):
        if err is not None:
            self.how = "fail " + why(err)

    def addSkip(self, test, reason):
        self.how = "skip"

    def addUnexpectedSuccess(self, test):
        self.how = "fail unexpected success"


def tests(suite):
    for t in suite:
        if isinstance(t, unittest.TestSuite):
            yield from tests(t)
        else:
            yield t


loader = unittest.TestLoader()
every = list(tests(loader.loadTestsFromModule(module)))
if after is not None:
    every = every[[t.id() for t in every].index(after) + 1:]
unittest.TestSuite(every).run(Result())
note("done")
'''


def make_site(folder):
    """A folder with CPython's tests and the small test.support."""
    import test
    source = os.path.dirname(test.__file__)
    shutil.rmtree(folder, ignore_errors=True)
    shutil.copytree(source, os.path.join(folder, "test"), ignore=shutil.ignore_patterns(
        "support", "__pycache__", "test_asyncio", "test_capi", "test_tkinter", "test_ttk", "test_idle*"))
    support = os.path.join(folder, "test", "support")
    os.mkdir(support)
    for name in WHOLE:
        shutil.copy(os.path.join(source, "support", name), support)
    shutil.copytree(os.path.join(source, "support", "_hypothesis_stubs"), os.path.join(support, "_hypothesis_stubs"))
    shutil.copytree(os.path.join(HERE, "site"), folder, dirs_exist_ok=True)
    with open(os.path.join(source, "support", "__init__.py"), encoding="utf-8") as f:
        text = f.read()
    lines, kept = text.splitlines(), []
    for node in ast.parse(text).body:
        names = [t.id for t in node.targets if isinstance(t, ast.Name)] if isinstance(node, ast.Assign) else [getattr(node, "name", None)]
        if any(n in KEEP for n in names):
            first = min([node.lineno] + [d.lineno for d in getattr(node, "decorator_list", [])])
            kept.append("\n".join(lines[first - 1:node.end_lineno]))
    with open(os.path.join(support, "__init__.py"), "a", encoding="utf-8") as f:
        f.write("\n\n# What follows is from CPython's test/support/__init__.py.\n\n" + "\n\n\n".join(kept) + "\n")


def limited(command, seconds, megabytes=3000, **options):
    """Runs a command that may take this long and this much memory. Gives its code, or why it was stopped."""
    p = subprocess.Popen(command, stdin=subprocess.DEVNULL, **options)
    end = time.monotonic() + seconds
    while True:
        try:
            return p.wait(0.5)
        except subprocess.TimeoutExpired:
            pass
        rss = subprocess.run(["ps", "-o", "rss=", "-p", str(p.pid)], capture_output=True, text=True).stdout.strip()
        stop = "out of time" if time.monotonic() > end else "out of memory" if rss and int(rss) > megabytes * 1024 else None
        if stop:
            p.kill()
            p.wait()
            return stop


def run_tests(command, folder, env=None):
    """Runs the tests of a program. Goes on after the one that makes it crash. Gives a dict of test: outcome."""
    results, after, outside = {}, None, []
    log, errors = os.path.join(folder, "log"), os.path.join(folder, "errors")
    for _ in range(60):
        if os.path.exists(log):
            os.remove(log)
        cwd = tempfile.mkdtemp(dir=folder)
        with open(errors, "wb") as err:
            code = limited(command + [log] + ([after] if after else []), 90, cwd=cwd, env=env, stdout=subprocess.DEVNULL, stderr=err)
        shutil.rmtree(cwd, ignore_errors=True)
        current, done = None, False
        if os.path.exists(log):
            with open(log, encoding="utf-8", errors="replace") as f:
                for line in f:
                    word, _, rest = line.rstrip("\n").partition(" ")
                    if word == "start":
                        current = rest
                    elif word == "end" and current:
                        results[current], after, current = rest, current, None
                    elif word == "outside":
                        outside.append(rest)
                    elif word == "done":
                        done = True
        if done:
            break
        with open(errors, encoding="utf-8", errors="replace") as f:
            last = [l.strip() for l in f if l.strip() and "RUST_BACKTRACE" not in l]
        reason = code if isinstance(code, str) else " ".join(last[-2:])[-250:] or f"code {code}"
        if current is None:
            outside.append("stopped between tests: " + reason)
            break
        results[current], after = "crash " + reason, current
    return results, outside


def check(name, options):
    """Compares the results of a file of tests. Gives a dict with them."""
    folder = os.path.join(options.work, "t", name)
    os.makedirs(folder, exist_ok=True)
    site = os.path.join(options.work, "site")
    module = name if name.startswith("test.") else "test.test_" + name
    program = os.path.join(folder, f"run_{name.replace('.', '_')}.py")
    with open(program, "w") as f:
        f.write(DRIVER.format(module=module))
    want_file, got_file = os.path.join(folder, "want.json"), os.path.join(folder, "got.json")
    if os.path.exists(want_file):
        with open(want_file) as f:
            want = json.load(f)
    else:
        want = run_tests([sys.executable, "-W", "ignore", program], folder, dict(os.environ, PYTHONPATH=site))
        with open(want_file, "w") as f:
            json.dump(want, f, indent=1)
    if options.reference:
        return {"name": name, "want": want, "results": want[0], "outside": want[1], "refused": None}
    code_file, err_file = os.path.join(folder, "main.rs"), os.path.join(folder, "err")
    # Modules that the tests import with the functions of import_helper have to be named.
    path = os.path.join(site, module.replace(".", os.sep))
    files = [path + ".py", os.path.join(path, "__init__.py")]
    if module.count(".") > 1:
        files.append(os.path.join(os.path.dirname(path), "__init__.py"))
    named = set()
    for file in files:
        if os.path.exists(file):
            with open(file, encoding="utf-8") as f:
                named |= set(re.findall(r"""import_(?:fresh_)?module\(\s*['"]([\w.]+)['"]""", f.read()))
    include = [w for m in sorted(named) if any(os.path.exists(os.path.join(ROOT, "lib", d, m + ".py")) for d in ("", "cpython")) for w in ("--include", m)]
    with open(code_file, "wb") as out, open(err_file, "wb") as err:
        code = limited([options.compiler, "--trace", *(["--big-ints"] if options.big_ints else []), "--lib", os.path.join(ROOT, "lib"), "--path", site, *include, program], 180, stdout=out, stderr=err)
    with open(code_file, "rb") as f:
        key = hashlib.sha256(f.read() + options.key).hexdigest()
    if os.path.exists(got_file):
        with open(got_file) as f:
            old = json.load(f)
        if old["key"] == key and code == 0:
            return dict(old, name=name, want=want)
    got = {"key": key, "results": {}, "outside": [], "refused": None}
    if code == 0:
        binary = os.path.join(folder, "run")
        with open(err_file, "wb") as err:
            code = limited(["rustc", "--edition", "2024", "-C", "opt-level=0", "-A", "warnings", code_file, "--extern", f"rt={options.runtime}/librt.rlib",
                            "--extern", f"script={options.runtime}/libscript.rlib", "-o", binary], 400, 6000, stderr=err)
        if code == 0:
            got["results"], got["outside"] = run_tests([binary], folder)
            os.remove(binary)
    if code != 0:
        with open(err_file, encoding="utf-8", errors="replace") as f:
            errors = [l.strip() for l in f if l.strip() and not l.startswith("note")]
        rust = [l for l in errors if l.startswith("error")]
        got["refused"] = (code if isinstance(code, str) else "") + (rust or errors[-1:] or [""])[0][:300]
    with open(got_file, "w") as f:
        json.dump(got, f, indent=1)
    return dict(got, name=name, want=want)


def main():
    parser = argparse.ArgumentParser(usage=__doc__.split("\n\n")[1].removeprefix("usage: "))
    parser.add_argument("compiler")
    parser.add_argument("names", nargs="*")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--work")
    parser.add_argument("--reference", action="store_true")
    parser.add_argument("--runtime")
    parser.add_argument("--list", action="store_true")
    parser.add_argument("--big-ints", action="store_true")
    options = parser.parse_args()
    options.runtime = options.runtime and os.path.abspath(options.runtime)
    options.compiler = os.path.abspath(options.compiler)
    if not options.names:
        with open(os.path.join(HERE, "names.txt")) as f:
            options.names = [n for line in f if not line.startswith("#") for n in line.split()]
    keep = options.work is not None
    options.work = os.path.abspath(options.work) if keep else tempfile.mkdtemp()
    os.makedirs(options.work, exist_ok=True)
    if sys.version_info[:2] == (3, 13):
        make_site(os.path.join(options.work, "site"))
    elif not os.path.exists(os.path.join(options.work, "site")):
        sys.exit("this needs CPython 3.13, or its results from --reference")
    if not options.runtime and not options.reference:
        options.runtime = options.work
        for command in (["--crate-name", "rt", "-o", "librt.rlib", f"{ROOT}/runtime/src/lib.rs"],
                        ["--crate-name", "script", "--extern", "rt=librt.rlib", "-o", "libscript.rlib", f"{ROOT}/script/src/lib.rs"]):
            subprocess.run(["rustc", "--edition", "2024", "-O", "-A", "warnings", "--crate-type", "rlib"] + command, check=True, cwd=options.work)
    options.key = b""
    for name in () if options.reference else ("librt.rlib", "libscript.rlib"):
        with open(os.path.join(options.runtime, name), "rb") as f:
            options.key += hashlib.sha256(f.read()).digest()
    total = passed = whole = 0
    with concurrent.futures.ThreadPoolExecutor(options.jobs) as pool:
        for future in concurrent.futures.as_completed([pool.submit(check, n, options) for n in options.names]):
            r = future.result()
            good = [t for t, how in r["want"][0].items() if how == "pass"]
            ours = [t for t in good if r["results"].get(t) == "pass"]
            total, passed, whole = total + len(good), passed + len(ours), whole + (len(good) == len(ours))
            extra = r["refused"] or "; ".join(r["outside"][:2])
            print(f"{r['name']:26} {len(ours):4} of {len(good):4}  {extra[:200]}", flush=True)
            if options.list:
                for t in good:
                    if r["results"].get(t) != "pass":
                        print("    ", t.split(".", 2)[-1], "|", r["results"].get(t, "didn't run"))
    print(f"{passed} of the {total} tests that CPython passes ({100 * passed / max(total, 1):.1f}%), {whole} of {len(options.names)} files without a failure")
    if not keep:
        shutil.rmtree(options.work, ignore_errors=True)


if __name__ == "__main__":
    main()
