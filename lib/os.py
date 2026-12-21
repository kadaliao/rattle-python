import posixpath as path
import sys
from _rt import os_getenv, os_getcwd, os_listdir, os_stat, os_mkdir, os_rmdir, os_remove, os_rename, os_getpid, os_urandom
from abc import ABC, abstractmethod
from _collections_abc import MutableMapping

name = "posix"
linesep = "\n"
curdir = "."
pardir = ".."
sep = "/"
altsep = None
extsep = "."
pathsep = ":"
devnull = "/dev/null"
error = OSError
F_OK = 0
R_OK = 4
W_OK = 2
X_OK = 1
O_RDONLY = 0
O_WRONLY = 1
O_RDWR = 2
O_CREAT = 64
O_EXCL = 128
O_TRUNC = 512
O_APPEND = 1024
SEEK_SET = 0
SEEK_CUR = 1
SEEK_END = 2

getcwd = os_getcwd
getpid = os_getpid
urandom = os_urandom
rmdir = os_rmdir

class PathLike(ABC):
    __slots__ = ()

    @abstractmethod
    def __fspath__(self):
        raise NotImplementedError

    @classmethod
    def __subclasshook__(cls, subclass):
        if cls is PathLike:
            return hasattr(subclass, "__fspath__") or NotImplemented
        return NotImplemented

def fspath(path):
    if isinstance(path, (str, bytes)):
        return path
    f = getattr(type(path), "__fspath__", None)
    if f is None:
        raise TypeError(f"expected str, bytes or os.PathLike object, not {type(path).__name__}")
    out = f(path)
    if isinstance(out, (str, bytes)):
        return out
    raise TypeError(f"expected {type(path).__name__}.__fspath__() to return str or bytes, not {type(out).__name__}")

def fsencode(filename):
    filename = fspath(filename)
    return filename.encode() if isinstance(filename, str) else filename

def fsdecode(filename):
    filename = fspath(filename)
    return filename.decode() if isinstance(filename, bytes) else filename

# Changes stay in this program. Iteration goes over the names that it has asked for or set.
class _Environ(MutableMapping):
    def __init__(self):
        self._own = {}

    def _value(self, key):
        if not isinstance(key, str):
            raise TypeError(f"str expected, not {type(key).__name__}")
        if key not in self._own:
            self._own[key] = os_getenv(key)
        return self._own[key]

    def __getitem__(self, key):
        value = self._value(key)
        if value is None:
            raise KeyError(key)
        return value

    def __setitem__(self, key, value):
        if not isinstance(value, str):
            raise TypeError(f"str expected, not {type(value).__name__}")
        self._own[key] = value

    def __delitem__(self, key):
        self[key]
        self._own[key] = None

    def __iter__(self):
        for name in ("PATH", "HOME", "USER", "SHELL", "LANG", "TERM", "PWD", "TMPDIR"):
            self._value(name)
        return iter([k for k, v in self._own.items() if v is not None])

    def __len__(self):
        return len(list(iter(self)))

    def copy(self):
        return dict(self)

    def __repr__(self):
        return f"environ({dict(self)!r})"

environ = _Environ()

def getenv(key, default=None):
    return environ.get(key, default)

def putenv(key, value):
    environ[key] = value

def unsetenv(key):
    environ.pop(key, None)

def listdir(path="."):
    return os_listdir(path)

class stat_result:
    def __init__(self, found):
        kind, size, time = found
        self.st_mode = {"f": 0o100644, "d": 0o040755, "l": 0o120777}.get(kind, 0)
        self.st_ino = 0
        self.st_dev = 0
        self.st_nlink = 1
        self.st_uid = 0
        self.st_gid = 0
        self.st_size = size
        self.st_atime = self.st_mtime = self.st_ctime = time
        self.st_mtime_ns = int(time * 1e9)

def stat(path, *, dir_fd=None, follow_symlinks=True):
    return stat_result(os_stat(path, follow_symlinks))

def lstat(path, *, dir_fd=None):
    return stat_result(os_stat(path, False))

def access(path_, mode, *, dir_fd=None, effective_ids=False, follow_symlinks=True):
    return path.exists(path_)

def mkdir(path, mode=0o777, *, dir_fd=None):
    os_mkdir(path)

def makedirs(name, mode=0o777, exist_ok=False):
    head, tail = path.split(name)
    if not tail:
        head, tail = path.split(head)
    if head and tail and not path.exists(head):
        makedirs(head, exist_ok=exist_ok)
    try:
        os_mkdir(name)
    except OSError:
        if not exist_ok or not path.isdir(name):
            raise

def remove(path, *, dir_fd=None):
    os_remove(path)

unlink = remove

def removedirs(name):
    os_rmdir(name)
    head, tail = path.split(name)
    while head and tail:
        try:
            os_rmdir(head)
        except OSError:
            break
        head, tail = path.split(head)

def rename(src, dst, *, src_dir_fd=None, dst_dir_fd=None):
    os_rename(src, dst)

replace = rename

class DirEntry:
    def __init__(self, folder, name):
        self.name = name
        self.path = path.join(folder, name)

    def is_dir(self, *, follow_symlinks=True):
        return path.isdir(self.path) and (follow_symlinks or not path.islink(self.path))

    def is_file(self, *, follow_symlinks=True):
        return path.isfile(self.path) and (follow_symlinks or not path.islink(self.path))

    def is_symlink(self):
        return path.islink(self.path)

    def stat(self, *, follow_symlinks=True):
        return stat(self.path, follow_symlinks=follow_symlinks)

    def __fspath__(self):
        return self.path

    def __repr__(self):
        return f"<DirEntry {self.name!r}>"

class _Scan:
    def __init__(self, folder):
        self._items = iter([DirEntry(folder, name) for name in os_listdir(folder)])

    def __iter__(self):
        return self

    def __next__(self):
        return next(self._items)

    def __enter__(self):
        return self

    def __exit__(self, *args):
        pass

    def close(self):
        pass

def scandir(path="."):
    return _Scan(fspath(path))

def walk(top, topdown=True, onerror=None, followlinks=False):
    top = fspath(top)
    dirs, files = [], []
    try:
        names = os_listdir(top)
    except OSError as error:
        if onerror is not None:
            onerror(error)
        return
    for name in names:
        (dirs if path.isdir(path.join(top, name)) else files).append(name)
    if topdown:
        yield top, dirs, files
    for name in dirs:
        inner = path.join(top, name)
        if followlinks or not path.islink(inner):
            yield from walk(inner, topdown, onerror, followlinks)
    if not topdown:
        yield top, dirs, files

def cpu_count():
    return 1

process_cpu_count = cpu_count

def getppid():
    return 1

def getuid():
    return 0

def getlogin():
    return environ.get("USER", "")

def strerror(code):
    return {2: "No such file or directory", 13: "Permission denied", 17: "File exists", 20: "Not a directory",
            21: "Is a directory"}.get(code, f"Unknown error {code}")

def isatty(fd):
    return False

def get_terminal_size(fd=1):
    from collections import namedtuple
    return namedtuple("terminal_size", "columns lines")(80, 24)

def _exit(status):
    raise SystemExit(status)

def chmod(path, mode, *, dir_fd=None, follow_symlinks=True):
    pass

def system(command):
    raise OSError("programs can't start others here")

def fdopen(fd, *args, **kwargs):
    raise OSError("there are no file descriptors here")
