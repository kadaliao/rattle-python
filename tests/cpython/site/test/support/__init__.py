# A small test.support. run.py adds the parts of CPython's that work as they are.
import contextlib
import functools
import io
import os
import re
import sys
import textwrap
import time
import types
import unittest
import warnings

verbose = 0
use_resources = {}
max_memuse = real_max_memuse = 0
LOOPBACK_TIMEOUT = 10.0
SHORT_TIMEOUT = 30.0
LONG_TIMEOUT = 300.0
INTERNET_TIMEOUT = 60.0
MAX_Py_ssize_t = sys.maxsize
_1M = 1 << 20
_1G = 1 << 30
_2G = 2 << 30
_4G = 4 << 30
PIPE_MAX_SIZE = 4 * 1024 * 1024 + 1
NHASHBITS = 64
MS_WINDOWS = is_jython = is_android = is_emscripten = is_wasi = is_apple = is_apple_mobile = False
has_fork_support = has_subprocess_support = has_socket_support = False
has_strftime_extensions = False
Py_DEBUG = Py_GIL_DISABLED = Py_TRACE_REFS = False
PGO = PGO_EXTENDED = HAVE_ASAN_FORK_BUG = is_s390x = False
HAVE_DOCSTRINGS = HAVE_PY_DOCSTRINGS = MISSING_C_DOCSTRINGS = False
TEST_MODULES_ENABLED = False
unix_shell = "/bin/sh"
TEST_HTTP_URL = "http://www.pythontest.net"
TEST_HOME_DIR = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TEST_DATA_DIR = os.path.join(TEST_HOME_DIR, "data")
STDLIB_DIR = REPO_ROOT = os.path.dirname(TEST_HOME_DIR)


def _skipped(reason):
    """A decorator that skips a test, for one that takes arguments or one that takes none."""
    def decorator(*args, **kwargs):
        if len(args) == 1 and not kwargs and callable(args[0]) and not isinstance(args[0], str):
            return unittest.skip(reason)(args[0])
        return unittest.skip(reason)
    return decorator


def _same(*args, **kwargs):
    if len(args) == 1 and not kwargs and callable(args[0]):
        return args[0]
    return lambda f: f


# Tests about CPython itself, and those that need what we don't have
cpython_only = refcount_test = requires_limited_api = requires_specialization = _skipped("only for CPython")
impl_detail = _skipped("only for CPython")
bigmemtest = bigaddrspacetest = nomemtest = _skipped("needs a lot of memory")
requires_docstrings = _skipped("needs the docstrings of CPython")
requires_subprocess = requires_fork = requires_working_socket = _skipped("needs processes or a network")
requires_debug_ranges = _skipped("needs the positions of the bytecode")
requires_venv_with_pip = requires_gil_enabled = _skipped("only for CPython")
requires_bz2 = requires_lzma = requires_gzip = requires_zlib = _skipped("needs a compressor")
requires_linux_version = requires_mac_ver = requires_freebsd_version = _skipped("needs another system")
requires_root_user = _skipped("needs root")
force_not_colorized_test_class = force_not_colorized = no_tracing = without_optimizer = _same
suppress_immortalization = skip_if_suppress_immortalization = _same
skip_if_sanitizer = skip_if_pgo_task = skip_if_buildbot = skip_if_buggy_ucrt_strfptime = skip_if_broken_multiprocessing_synchronize = system_must_validate_cert = _same
skip_emscripten_stack_overflow = skip_wasi_stack_overflow = expected_failure_if_gil_disabled = requires_IEEE_754 = _same
requires_non_root_user = skip_on_s390x = darwin_malloc_err_warning = _same


def requires_resource(resource):
    return unittest.skip(f"needs the resource {resource}")


def is_resource_enabled(resource):
    return False


def requires(resource, msg=None):
    raise unittest.SkipTest(msg or f"needs the resource {resource}")


def check_impl_detail(**guards):
    return guards.get("cpython") is False


def check_sanitizer(**guards):
    return False


def linked_to_musl():
    return False


def findfile(filename, subdir=None):
    if os.path.isabs(filename):
        return filename
    if subdir is not None:
        filename = os.path.join(subdir, filename)
    for folder in [TEST_HOME_DIR, TEST_DATA_DIR]:
        if os.path.exists(os.path.join(folder, filename)):
            return os.path.join(folder, filename)
    return filename


def load_package_tests(pkg_dir, loader, standard_tests, pattern):
    return standard_tests


def has_no_debug_ranges():
    return True


def maybe_get_event_loop_policy():
    return None


def wait_process(pid, *, exitcode, timeout=None):
    raise unittest.SkipTest("needs processes")


def open_urlresource(url, *args, **kwargs):
    raise unittest.SkipTest("needs a network")


def gc_collect():
    import gc
    gc.collect()


def calcobjsize(fmt):
    return 0


calcvobjsize = calcobjsize


def check_sizeof(test, o, size):
    raise unittest.SkipTest("only for CPython")


def get_c_recursion_limit():
    return 1000


def exceeds_recursion_limit():
    return 100_000


def get_recursion_depth():
    return 1


def get_recursion_available():
    return sys.getrecursionlimit() - 1


@contextlib.contextmanager
def infinite_recursion(max_depth=None):
    yield


set_recursion_limit = infinite_recursion


class SuppressCrashReport:
    def __enter__(self):
        return self

    def __exit__(self, *exc):
        pass


def run_in_subinterp(code):
    raise unittest.SkipTest("only for CPython")


run_in_subinterp_with_config = run_in_subinterp


def reap_children():
    pass


def print_warning(msg):
    pass


def setswitchinterval(interval):
    pass


def busy_retry(timeout, err_msg=None, /, *, error=True):
    end = time.monotonic() + timeout
    while time.monotonic() < end:
        yield


def sleeping_retry(timeout, err_msg=None, /, *, init_delay=0.010, max_delay=1.0, error=True):
    for _ in busy_retry(timeout, err_msg, error=error):
        yield
        time.sleep(init_delay)


def subTests(arg_names, arg_values, /, *, _do_cleanups=False):
    names = arg_names.replace(",", " ").split() if isinstance(arg_names, str) else arg_names
    single = isinstance(arg_names, str) and len(names) == 1
    arg_values = tuple(arg_values)

    def decorator(func):
        @functools.wraps(func)
        def wrapper(self, /, *args, **kwargs):
            for values in arg_values:
                each = dict(zip(names, (values,) if single else values))
                with self.subTest(**each):
                    func(self, *args, **kwargs, **each)
                if _do_cleanups:
                    self.doCleanups()
        return wrapper
    return decorator


def iter_builtin_types():
    for value in vars(__import__("builtins")).values():
        if isinstance(value, type):
            yield value
