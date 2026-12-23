# A small test.support.os_helper
import collections.abc
import contextlib
import os
import shutil
import tempfile
import unittest

TESTFN_ASCII = "@test_{}_tmp".format(os.getpid())
TESTFN = TESTFN_UNICODE = TESTFN_ASCII + "-\xe0\xf2"
TESTFN_NONASCII = TESTFN_ASCII + "-\xe6"
TESTFN_UNENCODABLE = TESTFN_UNDECODABLE = None
FS_NONASCII = "\xe6"
SAVEDCWD = os.getcwd()


def _same(test):
    return test


def _no():
    return False


def _yes():
    return True


skip_unless_symlink = skip_unless_hardlink = skip_unless_working_chmod = skip_if_dac_override = _same
skip_unless_xattr = skip_unless_dac_override = unittest.skip("needs another system")
can_symlink = can_hardlink = can_chmod = _yes
can_xattr = can_dac_override = _no


def unlink(filename):
    try:
        os.unlink(filename)
    except (FileNotFoundError, NotADirectoryError):
        pass


def rmdir(dirname):
    try:
        os.rmdir(dirname)
    except FileNotFoundError:
        pass


def rmtree(path):
    if not os.path.isdir(path):
        return
    os.chmod(path, 0o700)
    for name in os.listdir(path):
        full = os.path.join(path, name)
        if os.path.isdir(full) and not os.path.islink(full):
            rmtree(full)
        else:
            os.unlink(full)
    os.rmdir(path)


def create_empty_file(filename):
    with open(filename, "wb"):
        pass


@contextlib.contextmanager
def temp_dir(path=None, quiet=False):
    if path is None:
        path = os.path.realpath(tempfile.mkdtemp())
    else:
        os.mkdir(path)
    try:
        yield path
    finally:
        rmtree(path)


@contextlib.contextmanager
def change_cwd(path, quiet=False):
    saved = os.getcwd()
    os.chdir(os.path.realpath(path))
    try:
        yield os.getcwd()
    finally:
        os.chdir(saved)


@contextlib.contextmanager
def temp_cwd(name="tempcwd", quiet=False):
    with temp_dir() as path:
        with change_cwd(path) as cwd:
            yield cwd


@contextlib.contextmanager
def open_dir_fd(path):
    raise unittest.SkipTest("needs descriptors of folders")
    yield


def fs_is_case_insensitive(directory):
    return False


_longpath = str


@contextlib.contextmanager
def temp_umask(umask):
    old = os.umask(umask)
    try:
        yield
    finally:
        os.umask(old)


def fd_count():
    raise unittest.SkipTest("needs descriptors")


def make_bad_fd():
    with open(TESTFN, "wb") as file:
        fd = file.fileno()
    unlink(TESTFN)
    return fd


class FakePath:
    """Simple implementation of the path protocol."""
    def __init__(self, path):
        self.path = path

    def __repr__(self):
        return f"<FakePath {self.path!r}>"

    def __fspath__(self):
        if isinstance(self.path, BaseException) or isinstance(self.path, type) and issubclass(self.path, BaseException):
            raise self.path
        return self.path


class EnvironmentVarGuard(collections.abc.MutableMapping):
    """Changes the environment, and puts it back at the end."""
    def __init__(self):
        self._environ = os.environ
        self._changed = {}

    def __getitem__(self, name):
        return self._environ[name]

    def __setitem__(self, name, value):
        self._changed.setdefault(name, self._environ.get(name))
        self._environ[name] = value

    def __delitem__(self, name):
        self._changed.setdefault(name, self._environ.get(name))
        self._environ.pop(name, None)

    def keys(self):
        return self._environ.keys()

    def __iter__(self):
        return iter(self._environ)

    def __len__(self):
        return len(self._environ)

    def set(self, name, value):
        self[name] = value

    def unset(self, *names):
        for name in names:
            del self[name]

    def copy(self):
        return dict(self)

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        for name, value in self._changed.items():
            if value is None:
                self._environ.pop(name, None)
            else:
                self._environ[name] = value
