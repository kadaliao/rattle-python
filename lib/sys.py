from _rt import standard_file, program_args, current_exception, sys_modules, meta_path as _meta_path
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
    int_max_str_digits=4300)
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
    return string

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

def displayhook(value, /):
    if value is not None:
        print(repr(value))

def excepthook(kind, value, traceback, /):
    from traceback import print_exception
    print_exception(kind, value, traceback)

__excepthook__ = excepthook

def unraisablehook(unraisable, /):
    pass

def audit(event, /, *args):
    pass

def addaudithook(hook, /):
    pass
