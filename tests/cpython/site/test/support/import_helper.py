# A small test.support.import_helper. A compiled program has all its modules from the start, so there is one of each:
# tests of the version in C and of the one in Python get the same.
import contextlib
import importlib
import unittest

from .os_helper import unlink


class _CApi:
    """What tests get for a module like _testcapi. Some import it for the whole class, and use it in a few tests."""
    def __getattr__(self, name):
        def skip(*args, **kwargs):
            raise unittest.SkipTest("only for CPython")
        return skip


def import_module(name, deprecated=False, *, required_on=()):
    if name.startswith("_test"):
        return _CApi()
    try:
        return importlib.import_module(name)
    except ImportError as e:
        raise unittest.SkipTest(str(e))


def import_fresh_module(name, fresh=(), blocked=(), *, deprecated=False, usefrozen=False):
    try:
        return importlib.import_module(name)
    except ImportError:
        return None


@contextlib.contextmanager
def isolated_modules():
    raise unittest.SkipTest("needs to import a module again")
    yield


class CleanImport:
    def __init__(self, *names, usefrozen=False):
        raise unittest.SkipTest("needs to import a module again")


class DirsOnSysPath:
    def __init__(self, *paths):
        raise unittest.SkipTest("needs to import a module while it runs")


def unload(*args, **kwargs):
    raise unittest.SkipTest("needs to import a module again")


forget = make_legacy_pyc = ensure_lazy_imports = ready_to_import = unload
modules_setup = modules_cleanup = unload
