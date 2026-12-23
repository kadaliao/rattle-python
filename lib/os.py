import posixpath as path
import sys
from _rt import os_getenv, os_getcwd, os_listdir, os_stat, os_mkdir, os_rmdir, os_remove, os_rename, os_getpid, os_urandom
from _rt import os_symlink, os_link, os_readlink, os_chmod, os_utime, os_chown, os_chdir, open_files, file_numbered, set_mask
from abc import ABC, abstractmethod
from _collections_abc import Mapping, MutableMapping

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
SCHED_OTHER, SCHED_FIFO, SCHED_RR, SCHED_BATCH, SCHED_IDLE = 0, 1, 2, 3, 5

getcwd = os_getcwd

def getcwdb():
    return fsencode(os_getcwd())

def chdir(path):
    os_chdir(path)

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

_fspath = fspath

def fsencode(filename):
    filename = fspath(filename)
    return filename.encode("utf-8", "surrogateescape") if isinstance(filename, str) else filename

def fsdecode(filename):
    filename = fspath(filename)
    return filename.decode("utf-8", "surrogateescape") if isinstance(filename, bytes) else filename

# Changes stay in this program.
class _Environ(MutableMapping):
    def __init__(self):
        self._own = {}
        self._all = False

    def _load(self):
        """All that the program began with"""
        self._all = True
        try:
            with _io_open("/proc/self/environ", "rb") as f:
                items = f.read().split(b"\0")
        except OSError:
            return
        for item in items:
            name, found, value = item.partition(b"=")
            if found:
                self._own.setdefault(fsdecode(name), fsdecode(value))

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
        for text in (key, value):
            if not isinstance(text, str):
                raise TypeError(f"str expected, not {type(text).__name__}")
            if "\0" in text:
                raise ValueError("embedded null byte")
        if not key or "=" in key:
            raise ValueError("illegal environment variable name") if key else OSError(22, "Invalid argument")
        self._own[key] = value

    def __delitem__(self, key):
        self[key]
        self._own[key] = None

    def __iter__(self):
        if not self._all:
            self._load()
        return iter([k for k, v in self._own.items() if v is not None])

    def __len__(self):
        return len(list(iter(self)))

    def copy(self):
        return dict(self)

    def setdefault(self, key, value):
        if key not in self:
            self[key] = value
        return self[key]

    def __repr__(self):
        items = ", ".join(f"{key!r}: {value!r}" for key, value in self.items())
        return f"environ({{{items}}})"

    def __ior__(self, other):
        self.update(other)
        return self

    def __or__(self, other):
        if not isinstance(other, Mapping):
            return NotImplemented
        new = dict(self)
        new.update(other)
        return new

    def __ror__(self, other):
        if not isinstance(other, Mapping):
            return NotImplemented
        new = dict(other)
        new.update(self)
        return new

def _io_open(*args):
    import io
    return io.open(*args)

class _EnvironBytes(MutableMapping):
    """The same variables as bytes"""

    def _key(self, key):
        if not isinstance(key, bytes):
            raise TypeError(f"bytes expected, not {type(key).__name__}")
        return fsdecode(key)

    def __getitem__(self, key):
        try:
            return fsencode(environ[self._key(key)])
        except KeyError:
            raise KeyError(key) from None

    def __setitem__(self, key, value):
        environ[self._key(key)] = self._key(value)

    def __delitem__(self, key):
        del environ[self._key(key)]

    def __iter__(self):
        return iter([fsencode(key) for key in environ])

    def __len__(self):
        return len(environ)

environ = _Environ()
environb = _EnvironBytes()

def getenv(key, default=None):
    return environ.get(key, default)

def putenv(key, value):
    environ[key] = value

def unsetenv(key):
    environ.pop(key, None)

def getenvb(key, default=None):
    return environb.get(key, default)

defpath = "/bin:/usr/bin"

def get_exec_path(env=None):
    if env is None:
        env = environ
    found = env.get("PATH")
    if found is None and b"PATH" in env:
        found = env[b"PATH"]
    if isinstance(found, bytes):
        found = fsdecode(found)
    return (defpath if found is None else found).split(pathsep)

def listdir(path=None):
    if path is None:
        path = "."
    names = os_listdir(path)
    if isinstance(fspath(path), bytes):
        return [fsencode(name) for name in names]
    return names

class stat_result(tuple):
    def __new__(cls, found):
        if len(found) != 15:
            found = tuple(found)
            return tuple.__new__(cls, found[:10])
        kind, size, time, mode, ino, dev, nlink, uid, gid, atime, mtime, ctime, blocks, block_size, rdev = found
        self = tuple.__new__(cls, (mode, ino, dev, nlink, uid, gid, size, atime // 10**9, mtime // 10**9, ctime // 10**9))
        self.st_atime, self.st_mtime, self.st_ctime = atime / 1e9, mtime / 1e9, ctime / 1e9
        self.st_atime_ns, self.st_mtime_ns, self.st_ctime_ns = atime, mtime, ctime
        self.st_blocks, self.st_blksize, self.st_rdev = blocks, block_size, rdev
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

def access(path, mode, *, dir_fd=None, effective_ids=False, follow_symlinks=True):
    try:
        found = stat(path, follow_symlinks=follow_symlinks)
    except OSError:
        return False
    user = getuid()
    if user == 0:
        return not mode & X_OK or found[0] & 0o111 != 0 or found[0] & 0o170000 == 0o040000
    can = found[0] >> 6 if found[4] == user else found[0] >> 3 if found[5] == getgid() else found[0]
    return can & mode == mode

def mkdir(path, mode=0o777, *, dir_fd=None):
    os_mkdir(path)
    if mode & 0o777 != 0o777:
        os_chmod(path, mode & 0o7777 & ~_the_mask())

def makedirs(name, mode=0o777, exist_ok=False):
    head, tail = path.split(name)
    if not tail:
        head, tail = path.split(head)
    if head and tail and not path.exists(head):
        try:
            makedirs(head, exist_ok=exist_ok)
        except FileExistsError:
            pass
        if tail == (b"." if isinstance(tail, bytes) else "."):
            return
    try:
        mkdir(name, mode)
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

def renames(old, new):
    head, tail = path.split(new)
    if head and tail and not path.exists(head):
        makedirs(head)
    os_rename(old, new)
    head, tail = path.split(old)
    if head and tail:
        try:
            removedirs(head)
        except OSError:
            pass

def truncate(path, length):
    if isinstance(path, int):
        return ftruncate(path, length)
    with _io_open(path, "rb+") as f:
        f.truncate(length)

def ftruncate(fd, length):
    _file_of(fd).truncate(length)

def rename(src, dst, *, src_dir_fd=None, dst_dir_fd=None):
    os_rename(src, dst)

replace = rename

class DirEntry:
    def __new__(cls, *args):
        raise TypeError("cannot create 'posix.DirEntry' instances")

    def is_dir(self, *, follow_symlinks=True):
        return self._is(0o040000, follow_symlinks)

    def is_file(self, *, follow_symlinks=True):
        return self._is(0o100000, follow_symlinks)

    def is_symlink(self):
        return self._is(0o120000, False)

    def is_junction(self):
        return False

    def _is(self, kind, follow):
        try:
            return self.stat(follow_symlinks=follow)[0] & 0o170000 == kind
        except FileNotFoundError:
            return False

    def stat(self, *, follow_symlinks=True):
        if self._lstat is None:
            self._lstat = lstat(self.path)
        if not follow_symlinks or self._lstat[0] & 0o170000 != 0o120000:
            return self._lstat
        if self._stat is None:
            self._stat = stat(self.path)
        return self._stat

    def inode(self):
        return self.stat(follow_symlinks=False)[1]

    def __fspath__(self):
        return self.path

    def __repr__(self):
        return f"<DirEntry {self.name!r}>"

def _entry(folder, name):
    self = object.__new__(DirEntry)
    self.name = name
    self.path = path.join(folder, name)
    self._stat = self._lstat = None
    return self

class _Scan:
    def __init__(self, folder):
        self._items = iter([_entry(folder, name) for name in listdir(folder)])

    def __iter__(self):
        return self

    def __next__(self):
        return next(self._items)

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()

    def close(self):
        self._items = iter(())

def scandir(path=None):
    return _Scan("." if path is None else fspath(path))

_walk_symlinks_as_files = object()

def walk(top, topdown=True, onerror=None, followlinks=False):
    top = fspath(top)
    dirs, files, inside = [], [], []
    try:
        entries = scandir(top)
    except OSError as error:
        if onerror is not None:
            onerror(error)
        return
    for entry in entries:
        try:
            is_dir = entry.is_dir()
            if followlinks is _walk_symlinks_as_files and is_dir:
                is_dir = not entry.is_symlink()
        except OSError:
            is_dir = False
        (dirs if is_dir else files).append(entry.name)
        if is_dir and not topdown and (followlinks or not entry.is_symlink()):
            inside.append(entry.path)
    if topdown:
        yield top, dirs, files
        for name in dirs:
            inner = path.join(top, name)
            if followlinks or not path.islink(inner):
                yield from walk(inner, topdown, onerror, followlinks)
    else:
        for inner in inside:
            yield from walk(inner, topdown, onerror, followlinks)
        yield top, dirs, files

def cpu_count():
    return 1

process_cpu_count = cpu_count

def getppid():
    try:
        with _io_open("/proc/self/stat") as f:
            return int(f.read().rpartition(")")[2].split()[1])
    except OSError:
        return 1

def _of_process(pid, i):
    """A number of /proc/PID/stat, counted from the state"""
    if pid < 0:
        raise OSError(22, "Invalid argument")
    try:
        with _io_open(f"/proc/{pid or 'self'}/stat") as f:
            return int(f.read().rpartition(")")[2].split()[i])
    except FileNotFoundError:
        raise ProcessLookupError(3, "No such process") from None

def getpgrp():
    return _of_process(0, 2)

def getpgid(pid):
    return _of_process(pid, 2)

def getsid(pid, /):
    return _of_process(pid, 3)

def sched_getscheduler(pid, /):
    """Get the scheduling policy for the process identified by pid."""
    return _of_process(pid, 38)

def sched_get_priority_max(policy):
    if policy not in (0, 1, 2, 3, 5):
        raise OSError(22, "Invalid argument")
    return 99 if policy in (SCHED_FIFO, SCHED_RR) else 0

def sched_get_priority_min(policy):
    return 1 if sched_get_priority_max(policy) else 0

def sched_getaffinity(pid, /):
    """Return the affinity of the process identified by pid (or the current process if zero)."""
    if pid < 0:
        raise OSError(22, "Invalid argument")
    out = set()
    try:
        with _io_open(f"/proc/{pid or 'self'}/status") as f:
            for text in f:
                if text.startswith("Cpus_allowed_list:"):
                    for part in text.split()[1].split(","):
                        first, _, last = part.partition("-")
                        out.update(range(int(first), int(last or first) + 1))
    except FileNotFoundError:
        raise ProcessLookupError(3, "No such process") from None
    return out

def sched_yield():
    """Voluntarily relinquish the CPU."""

def getresuid():
    return tuple(_ids("Uid:")[:3])

def getresgid():
    return tuple(_ids("Gid:")[:3])

def major(device, /):
    return device >> 8 & 0xFFF | device >> 32 & ~0xFFF

def minor(device, /):
    return device & 0xFF | device >> 12 & 0xFFFFFF00

def makedev(major, minor, /):
    if not (0 <= major < 1 << 32 and 0 <= minor < 1 << 32):
        raise OverflowError("Python int too large to convert to C unsigned int")
    return (minor & 0xFF) | (major & 0xFFF) << 8 | (minor & ~0xFF) << 12 | (major & ~0xFFF) << 32

def _ids(line):
    """The real, effective and saved numbers of the user or of the group"""
    try:
        with _io_open("/proc/self/status") as f:
            for text in f:
                if text.startswith(line):
                    return [int(x) for x in text.split()[1:]]
    except OSError:
        pass
    return [0, 0, 0, 0]

def getuid():
    return _ids("Uid:")[0]

def geteuid():
    return _ids("Uid:")[1]

def getgid():
    return _ids("Gid:")[0]

def getegid():
    return _ids("Gid:")[1]

def getgroups():
    return _ids("Groups:")

def getlogin():
    return environ.get("USER", "")

class uname_result(tuple):
    sysname = property(lambda self: self[0])
    nodename = property(lambda self: self[1])
    release = property(lambda self: self[2])
    version = property(lambda self: self[3])
    machine = property(lambda self: self[4])

    def __repr__(self):
        return "posix.uname_result(sysname=%r, nodename=%r, release=%r, version=%r, machine=%r)" % tuple(self)

def uname():
    out = []
    for part in ("ostype", "hostname", "osrelease", "version"):
        with _io_open("/proc/sys/kernel/" + part) as f:
            out.append(f.read().rstrip("\n"))
    return uname_result((*out, "x86_64"))

_errors = {
    1: "Operation not permitted", 2: "No such file or directory", 3: "No such process", 4: "Interrupted system call",
    5: "Input/output error", 6: "No such device or address", 7: "Argument list too long", 8: "Exec format error",
    9: "Bad file descriptor", 10: "No child processes", 11: "Resource temporarily unavailable",
    12: "Cannot allocate memory", 13: "Permission denied", 14: "Bad address", 15: "Block device required",
    16: "Device or resource busy", 17: "File exists", 18: "Invalid cross-device link", 19: "No such device",
    20: "Not a directory", 21: "Is a directory", 22: "Invalid argument", 23: "Too many open files in system",
    24: "Too many open files", 25: "Inappropriate ioctl for device", 26: "Text file busy", 27: "File too large",
    28: "No space left on device", 29: "Illegal seek", 30: "Read-only file system", 31: "Too many links",
    32: "Broken pipe", 33: "Numerical argument out of domain", 34: "Numerical result out of range",
    35: "Resource deadlock avoided", 36: "File name too long", 37: "No locks available",
    38: "Function not implemented", 39: "Directory not empty", 40: "Too many levels of symbolic links",
    42: "No message of desired type", 43: "Identifier removed", 44: "Channel number out of range",
    45: "Level 2 not synchronized", 46: "Level 3 halted", 47: "Level 3 reset", 48: "Link number out of range",
    49: "Protocol driver not attached", 50: "No CSI structure available", 51: "Level 2 halted",
    52: "Invalid exchange", 53: "Invalid request descriptor", 54: "Exchange full", 55: "No anode",
    56: "Invalid request code", 57: "Invalid slot", 59: "Bad font file format", 60: "Device not a stream",
    61: "No data available", 62: "Timer expired", 63: "Out of streams resources", 64: "Machine is not on the network",
    65: "Package not installed", 66: "Object is remote", 67: "Link has been severed", 68: "Advertise error",
    69: "Srmount error", 70: "Communication error on send", 71: "Protocol error", 72: "Multihop attempted",
    73: "RFS specific error", 74: "Bad message", 75: "Value too large for defined data type",
    76: "Name not unique on network", 77: "File descriptor in bad state", 78: "Remote address changed",
    79: "Can not access a needed shared library", 80: "Accessing a corrupted shared library",
    81: ".lib section in a.out corrupted", 82: "Attempting to link in too many shared libraries",
    83: "Cannot exec a shared library directly", 84: "Invalid or incomplete multibyte or wide character",
    85: "Interrupted system call should be restarted", 86: "Streams pipe error", 87: "Too many users",
    88: "Socket operation on non-socket", 89: "Destination address required", 90: "Message too long",
    91: "Protocol wrong type for socket", 92: "Protocol not available", 93: "Protocol not supported",
    94: "Socket type not supported", 95: "Operation not supported", 96: "Protocol family not supported",
    97: "Address family not supported by protocol", 98: "Address already in use",
    99: "Cannot assign requested address", 100: "Network is down", 101: "Network is unreachable",
    102: "Network dropped connection on reset", 103: "Software caused connection abort",
    104: "Connection reset by peer", 105: "No buffer space available", 106: "Transport endpoint is already connected",
    107: "Transport endpoint is not connected", 108: "Cannot send after transport endpoint shutdown",
    109: "Too many references: cannot splice", 110: "Connection timed out", 111: "Connection refused",
    112: "Host is down", 113: "No route to host", 114: "Operation already in progress",
    115: "Operation now in progress", 116: "Stale file handle", 117: "Structure needs cleaning",
    118: "Not a XENIX named type file", 119: "No XENIX semaphores available", 120: "Is a named type file",
    121: "Remote I/O error", 122: "Disk quota exceeded", 123: "No medium found", 124: "Wrong medium type",
    125: "Operation canceled", 126: "Required key not available", 127: "Key has expired", 128: "Key has been revoked",
    129: "Key was rejected by service", 130: "Owner died", 131: "State not recoverable",
    132: "Operation not possible due to RF-kill", 133: "Memory page has hardware error",
}

def strerror(code, /):
    return _errors.get(code) or ("Success" if code == 0 else f"Unknown error {code}")

def waitstatus_to_exitcode(status):
    if status & 127 == 0:
        return status >> 8 & 255
    if status & 255 == 127:
        raise ValueError(f"process stopped by delivery of signal {status >> 8 & 255}")
    return -(status & 127)

def isatty(fd):
    return False

def get_terminal_size(fd=1):
    raise OSError(25, "Inappropriate ioctl for device")

def _exit(status):
    raise SystemExit(status)

def chmod(path, mode, *, dir_fd=None, follow_symlinks=True):
    os_chmod(path, mode)

lchmod = chmod

def fchmod(fd, mode):
    os_chmod(_path_of(fd), mode)

def chown(path, uid, gid, *, dir_fd=None, follow_symlinks=True):
    """Change the owner and group id of path to the numeric uid and gid."""
    os_chown(_path_of(path) if type(path) is int else path, uid, gid, follow_symlinks)

def lchown(path, uid, gid):
    os_chown(path, uid, gid, False)

def fchown(fd, uid, gid):
    os_chown(_path_of(fd), uid, gid, True)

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
            ns = (time_ns(),) * 2
        else:
            if type(times) is not tuple or len(times) != 2:
                raise TypeError("utime: 'times' must be either a tuple of two ints or None")
            ns = [x * 1000000000 if isinstance(x, int) else int(x * 1e9) for x in times]
    elif times is not None:
        raise ValueError("utime: you may specify either 'times' or 'ns' but not both")
    os_utime(_path_of(path) if type(path) is int else path, ns[0], ns[1])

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
            os_chmod(path, mode & ~_the_mask())
    how = "ab+" if flags & O_APPEND else "rb" if access == O_RDONLY else "rb+"
    f = io.open(path, how, 0)
    fd = f.fileno()
    _open_files[fd] = (f, path)
    return fd

def _exists(name):
    return path.lexists(name)

def _file_of(fd):
    if fd in _open_files:
        return _open_files[fd][0]
    found = file_numbered(fd)
    if found is not None:
        return found[0]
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

def _path_of(fd):
    if fd in (0, 1, 2):
        return f"/proc/self/fd/{fd}"
    found = _open_files.get(fd) or file_numbered(fd)
    if found is None:
        raise OSError(9, "Bad file descriptor")
    return found[1]

def fstat(fd):
    return stat(_path_of(fd))

def pread(fd, length, offset, /):
    """Read a number of bytes from a file descriptor starting at a particular offset."""
    f = _file_of(fd)
    at = f.tell()
    f.seek(offset)
    try:
        return f.read(length)
    finally:
        f.seek(at)

def pwrite(fd, data, offset, /):
    """Write bytes to a file descriptor starting at a particular offset."""
    f = _file_of(fd)
    at = f.tell()
    f.seek(offset)
    try:
        return f.write(data)
    finally:
        f.seek(at)

def readv(fd, buffers, /):
    count = 0
    for buffer in buffers:
        data = read(fd, len(buffer))
        buffer[:len(data)] = data
        count += len(data)
        if len(data) < len(buffer):
            break
    return count

def writev(fd, buffers, /):
    return write(fd, b"".join(buffers))

def preadv(fd, buffers, offset, flags=0, /):
    count = 0
    for buffer in buffers:
        data = pread(fd, len(buffer), offset + count)
        buffer[:len(data)] = data
        count += len(data)
        if len(data) < len(buffer):
            break
    return count

def pwritev(fd, buffers, offset, flags=0, /):
    return pwrite(fd, b"".join(buffers), offset)

def posix_fallocate(fd, offset, length, /):
    if offset < 0 or length <= 0:
        raise OSError(22, "Invalid argument")
    if fstat(fd).st_size < offset + length:
        ftruncate(fd, offset + length)

def posix_fadvise(fd, offset, length, advice, /):
    _path_of(fd)

def fsync(fd):
    (fd if hasattr(fd, "flush") else _file_of(fd)).flush()

def fdopen(fd, mode="r", buffering=-1, encoding=None, errors=None, newline=None, closefd=True, opener=None):
    import io
    return io.open(fd, mode, buffering, encoding, errors, newline, closefd)

supports_dir_fd = set()
supports_fd = set()
supports_follow_symlinks = set()
supports_effective_ids = set()
supports_bytes_environ = True

_mask = None

def _the_mask():
    return _first_mask() if _mask is None else _mask

def umask(mask):
    global _mask
    old = _the_mask()
    _mask = mask & 0o777
    set_mask(_mask)
    return old

def _first_mask():
    try:
        with _io_open("/proc/self/status") as f:
            for line in f:
                if line.startswith("Umask:"):
                    return int(line.split()[1], 8)
    except OSError:
        pass
    return 0o022
