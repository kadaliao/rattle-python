from _rt import standard_file, program_args, current_exception, sys_modules, meta_path as _meta_path, running_module as _running_module
from types import SimpleNamespace as _Namespace

argv = program_args()
orig_argv = argv[:]
stdin = standard_file(0)
stdout = standard_file(1)
stderr = standard_file(2)
__stdin__ = stdin
__stdout__ = stdout
__stderr__ = stderr
maxsize = 9223372036854775807
maxunicode = 1114111
platform = "linux"
version = "3.13.0 (rattle-python)"
hexversion = 0x030d00f0
api_version = 1013
byteorder = "little"
path = []
path_hooks = []
meta_path = _meta_path()
modules = sys_modules()
executable = ""
prefix = "/usr"
base_prefix = prefix
exec_prefix = prefix
base_exec_prefix = prefix
platlibdir = "lib"
warnoptions = []
dont_write_bytecode = True
pycache_prefix = None
float_repr_style = "short"
copyright = ""
_git = ("", "", "")
stdlib_module_names = frozenset(("__future__ _abc _aix_support _android_support _apple_support _ast _asyncio _bisect _blake2 _bz2 _codecs "
    "_codecs_cn _codecs_hk _codecs_iso2022 _codecs_jp _codecs_kr _codecs_tw _collections _collections_abc _colorize "
    "_compat_pickle _compression _contextvars _csv _ctypes _curses _curses_panel _datetime _dbm _decimal "
    "_elementtree _frozen_importlib _frozen_importlib_external _functools _gdbm _hashlib _heapq _imp "
    "_interpchannels _interpqueues _interpreters _io _ios_support _json _locale _lsprof _lzma _markupbase _md5 "
    "_multibytecodec _multiprocessing _opcode _opcode_metadata _operator _osx_support _overlapped _pickle "
    "_posixshmem _posixsubprocess _py_abc _pydatetime _pydecimal _pyio _pylong _pyrepl _queue _random _scproxy "
    "_sha1 _sha2 _sha3 _signal _sitebuiltins _socket _sqlite3 _sre _ssl _stat _statistics _string _strptime _struct "
    "_suggestions _symtable _sysconfig _thread _threading_local _tkinter _tokenize _tracemalloc _typing _uuid "
    "_warnings _weakref _weakrefset _winapi _wmi _zoneinfo abc antigravity argparse array ast asyncio atexit base64 "
    "bdb binascii bisect builtins bz2 cProfile calendar cmath cmd code codecs codeop collections colorsys "
    "compileall concurrent configparser contextlib contextvars copy copyreg csv ctypes curses dataclasses datetime "
    "dbm decimal difflib dis doctest email encodings ensurepip enum errno faulthandler fcntl filecmp fileinput "
    "fnmatch fractions ftplib functools gc genericpath getopt getpass gettext glob graphlib grp gzip hashlib heapq "
    "hmac html http idlelib imaplib importlib inspect io ipaddress itertools json keyword linecache locale logging "
    "lzma mailbox marshal math mimetypes mmap modulefinder msvcrt multiprocessing netrc nt ntpath nturl2path "
    "numbers opcode operator optparse os pathlib pdb pickle pickletools pkgutil platform plistlib poplib posix "
    "posixpath pprint profile pstats pty pwd py_compile pyclbr pydoc pydoc_data pyexpat queue quopri random re "
    "readline reprlib resource rlcompleter runpy sched secrets select selectors shelve shlex shutil signal site "
    "smtplib socket socketserver sqlite3 sre_compile sre_constants sre_parse ssl stat statistics string stringprep "
    "struct subprocess symtable sys sysconfig syslog tabnanny tarfile tempfile termios textwrap this threading time "
    "timeit tkinter token tokenize tomllib trace traceback tracemalloc tty turtle turtledemo types typing "
    "unicodedata unittest urllib uuid venv warnings wave weakref webbrowser winreg winsound wsgiref xml xmlrpc "
    "zipapp zipfile zipimport zlib zoneinfo").split())
builtin_module_names = ("_rt", "builtins", "sys", "time")

class _Version(tuple):
    @property
    def major(self):
        return self[0]

    @property
    def minor(self):
        return self[1]

    @property
    def micro(self):
        return self[2]

    @property
    def releaselevel(self):
        return self[3]

    @property
    def serial(self):
        return self[4]

    def __repr__(self):
        return "sys.version_info(major=%d, minor=%d, micro=%d, releaselevel=%r, serial=%d)" % tuple(self)

version_info = _Version((3, 13, 0, "final", 0))
implementation = _Namespace(name="rattle", version=version_info, hexversion=hexversion, cache_tag=None)
flags = _Namespace(
    debug=0, inspect=0, interactive=0, optimize=0, dont_write_bytecode=1, no_user_site=0, no_site=0, ignore_environment=0,
    verbose=0, bytes_warning=0, quiet=0, hash_randomization=0, isolated=0, dev_mode=False, utf8_mode=1, safe_path=False,
    int_max_str_digits=4300, warn_default_encoding=0, gil=1)
float_info = _Namespace(
    max=1.7976931348623157e+308, max_exp=1024, max_10_exp=308, min=2.2250738585072014e-308, min_exp=-1021,
    min_10_exp=-307, dig=15, mant_dig=53, epsilon=2.220446049250313e-16, radix=2, rounds=1)
int_info = _Namespace(bits_per_digit=30, sizeof_digit=4, default_max_str_digits=4300, str_digits_check_threshold=640)
hash_info = _Namespace(
    width=64, modulus=2305843009213693951, inf=314159, nan=0, imag=1000003, algorithm="siphash13", hash_bits=64,
    seed_bits=128, cutoff=0)

def exit(code=None, /):
    raise SystemExit(code)

def exception():
    return current_exception()

def exc_info():
    e = current_exception()
    if e is None:
        return None, None, None
    return type(e), e, e.__traceback__

def getrecursionlimit():
    return 1000

def setrecursionlimit(limit, /):
    pass

def intern(string, /):
    if not isinstance(string, str):
        raise TypeError(f"intern() argument must be str, not {type(string).__name__}")
    return string

class _Frame:
    """A frame of which nothing is known: compiled functions leave none."""

    __slots__ = ("f_back", "f_builtins", "f_code", "f_globals", "f_lasti", "f_lineno", "f_locals", "f_trace")

    def __init__(self):
        self.f_back = self.f_trace = None
        self.f_builtins = {}
        self.f_code = _Namespace(co_name="<unknown>", co_qualname="<unknown>", co_filename="<program>", co_firstlineno=0, co_flags=0)
        self.f_globals = {}
        self.f_lasti = 0
        self.f_lineno = 0
        self.f_locals = {}

    def clear(self):
        pass

def _getframe(depth=0, /):
    if not isinstance(depth, int):
        raise TypeError(f"'{type(depth).__name__}' object cannot be interpreted as an integer")
    return _Frame()

# Compiled functions leave no frames, so this is the module that is being imported, or the main one.
def _getframemodulename(depth=0):
    return _running_module()

def getsizeof(obj, default=0):
    return 64

def getrefcount(obj, /):
    return 2

def getdefaultencoding():
    return "utf-8"

def getfilesystemencoding():
    return "utf-8"

def getfilesystemencodeerrors():
    return "surrogateescape"

def getswitchinterval():
    return 0.005

def setswitchinterval(interval, /):
    pass

def get_int_max_str_digits():
    return 4300

def set_int_max_str_digits(maxdigits):
    pass

def is_finalizing():
    return False

def _is_gil_enabled():
    return True

def settrace(function, /):
    pass

def gettrace():
    return None

def setprofile(function, /):
    pass

def getprofile():
    return None

def breakpointhook(*args, **kws):
    from os import environ
    path = environ.get("PYTHONBREAKPOINT") or "pdb.set_trace"
    if path == "0":
        return None
    module, _, name = path.rpartition(".")
    import builtins
    try:
        hook = getattr(builtins if module in ("", "builtins") else __import__(module, fromlist=[name]), name)
    except (ImportError, AttributeError, ValueError):
        if path == "pdb.set_trace":
            raise RuntimeError("a compiled program has no debugger for breakpoint()") from None
        from warnings import warn
        warn(f'Ignoring unimportable $PYTHONBREAKPOINT: "{path}"', RuntimeWarning)
        return None
    return hook(*args, **kws)

__breakpointhook__ = breakpointhook

def displayhook(value, /):
    if value is not None:
        print(repr(value))

__displayhook__ = displayhook

def excepthook(kind, value, traceback, /):
    from traceback import print_exception
    print_exception(kind, value, traceback)

__excepthook__ = excepthook

def unraisablehook(unraisable, /):
    what = unraisable.err_msg or "Exception ignored in"
    print(f"{what}: {unraisable.object!r}", file=stderr)
    from traceback import print_exception
    print_exception(unraisable.exc_type, unraisable.exc_value, unraisable.exc_traceback)

__unraisablehook__ = unraisablehook

def audit(event, /, *args):
    pass

def addaudithook(hook, /):
    pass
