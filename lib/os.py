import posixpath as path
import sys
from _rt import os_getenv, os_getcwd, os_listdir, os_stat, os_mkdir, os_rmdir, os_remove, os_rename, os_getpid, os_urandom
from _rt import os_symlink, os_link, os_readlink, os_chmod, os_utime, open_files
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
O_NOFOLLOW = 0o400000
O_CLOEXEC = 0o2000000
O_NONBLOCK = 2048
O_DIRECTORY = 0o200000
SEEK_SET = 0
SEEK_CUR = 1
SEEK_END = 2

getcwd = os_getcwd
getpid = os_getpid
urandom = os_urandom
rmdir = os_rmdir

class PathLike(ABC):
    __slots__ = ()

    def __class_getitem__(cls, item):
        from types import GenericAlias
        return GenericAlias(cls, item)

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
    return filename.encode("utf-8", "surrogateescape") if isinstance(filename, str) else filename

def fsdecode(filename):
    filename = fspath(filename)
    return filename.decode("utf-8", "surrogateescape") if isinstance(filename, bytes) else filename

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

class stat_result(tuple):
    def __new__(cls, found):
        if len(found) != 12:
            found = tuple(found)
            return tuple.__new__(cls, found[:10])
        kind, size, time, mode, ino, dev, nlink, uid, gid, atime, mtime, ctime = found
        self = tuple.__new__(cls, (mode, ino, dev, nlink, uid, gid, size, atime // 10**9, mtime // 10**9, ctime // 10**9))
        self.st_atime, self.st_mtime, self.st_ctime = atime / 1e9, mtime / 1e9, ctime / 1e9
        self.st_atime_ns, self.st_mtime_ns, self.st_ctime_ns = atime, mtime, ctime
        return self

    st_mode = property(lambda self: self[0])
    st_ino = property(lambda self: self[1])
    st_dev = property(lambda self: self[2])
    st_nlink = property(lambda self: self[3])
    st_uid = property(lambda self: self[4])
    st_gid = property(lambda self: self[5])
    st_size = property(lambda self: self[6])

    def __repr__(self):
        return ("os.stat_result(st_mode=%d, st_ino=%d, st_dev=%d, st_nlink=%d, st_uid=%d, st_gid=%d, st_size=%d, "
                "st_atime=%d, st_mtime=%d, st_ctime=%d)" % tuple(self))

class terminal_size(tuple):
    columns = property(lambda self: self[0])
    lines = property(lambda self: self[1])

    def __repr__(self):
        return f"os.terminal_size(columns={self[0]}, lines={self[1]})"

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
    raise OSError(25, "Inappropriate ioctl for device")

def _exit(status):
    raise SystemExit(status)

def chmod(path, mode, *, dir_fd=None, follow_symlinks=True):
    os_chmod(path, mode)

lchmod = chmod

def symlink(src, dst, target_is_directory=False, *, dir_fd=None):
    os_symlink(src, dst)

def link(src, dst, *, src_dir_fd=None, dst_dir_fd=None, follow_symlinks=True):
    os_link(src, dst)

def readlink(path, *, dir_fd=None):
    return os_readlink(path)

def utime(path, times=None, *, ns=None, dir_fd=None, follow_symlinks=True):
    if ns is None:
        if times is None:
            from time import time_ns
            ns = (0, time_ns())
        else:
            ns = (0, int(times[1] * 1e9))
    os_utime(path, ns[1])

def system(command):
    raise OSError("programs can't start others here")

# File descriptors are numbers that stand for a file object and its path; the runtime has the table.
_open_files = open_files()

def open(path, flags, mode=0o777, *, dir_fd=None):
    import io
    access = flags & 3
    there = _exists(path)
    if flags & O_CREAT and flags & O_EXCL and there:
        raise FileExistsError(17, "File exists", path)
    if not there and not flags & O_CREAT:
        raise FileNotFoundError(2, "No such file or directory", path)
    if not there or flags & O_TRUNC and access != O_RDONLY:
        io.open(path, "wb").close()
        if not there and mode != 0o777:
            os_chmod(path, mode & ~0o022)
    how = "ab+" if flags & O_APPEND else "rb" if access == O_RDONLY else "rb+"
    fd = 3
    while fd in _open_files:
        fd += 1
    _open_files[fd] = (io.open(path, how, 0), path)
    return fd

def _exists(name):
    return path.lexists(name)

def _file_of(fd):
    if fd in _open_files:
        return _open_files[fd][0]
    if fd in (0, 1, 2):
        return (sys.stdin, sys.stdout, sys.stderr)[fd].buffer
    raise OSError(9, "Bad file descriptor")

def close(fd):
    _file_of(fd).close()
    _open_files.pop(fd, None)

def read(fd, n):
    return _file_of(fd).read(n)

def write(fd, data):
    f = _file_of(fd)
    out = f.write(data)
    if fd in (1, 2):
        f.flush()
    return out

def lseek(fd, position, whence):
    return _file_of(fd).seek(position, whence)

def fstat(fd):
    if fd not in _open_files:
        raise OSError(9, "Bad file descriptor")
    return stat(_open_files[fd][1])

def fsync(fd):
    pass

def fdopen(fd, mode="r", buffering=-1, encoding=None, errors=None, newline=None, closefd=True, opener=None):
    import io
    return io.open(fd, mode, buffering, encoding, errors, newline)

supports_dir_fd = set()
supports_fd = set()
supports_follow_symlinks = set()
supports_effective_ids = set()
supports_bytes_environ = False

def umask(mask):
    return 0o022
