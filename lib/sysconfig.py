# The parts of sysconfig that programs ask about the system with
import sys as _sys

_vars = {
    "prefix": _sys.prefix, "exec_prefix": _sys.exec_prefix, "base": _sys.prefix, "platbase": _sys.exec_prefix,
    "py_version": _sys.version.split()[0], "py_version_short": "%d.%d" % _sys.version_info[:2],
    "py_version_nodot": "%d%d" % _sys.version_info[:2], "EXT_SUFFIX": "", "SOABI": None, "Py_GIL_DISABLED": 0, "Py_DEBUG": 0,
    "TZPATH": "/usr/share/zoneinfo:/usr/lib/zoneinfo:/usr/share/lib/zoneinfo:/etc/zoneinfo",
}

def get_config_vars(*args):
    if args:
        return [_vars.get(name) for name in args]
    return _vars

def get_config_var(name):
    return _vars.get(name)

def get_platform():
    return "linux-x86_64" if _sys.platform == "linux" else _sys.platform

def get_python_version():
    return _vars["py_version_short"]

def get_path_names():
    return ("stdlib", "platstdlib", "purelib", "platlib", "include", "scripts", "data")

def get_scheme_names():
    return ("posix_prefix",)

def get_default_scheme():
    return "posix_prefix"

def get_paths(scheme="posix_prefix", vars=None, expand=True):
    lib = f"{_sys.prefix}/lib/python{_vars['py_version_short']}"
    return {
        "stdlib": lib, "platstdlib": lib, "purelib": lib + "/site-packages", "platlib": lib + "/site-packages",
        "include": f"{_sys.prefix}/include/python{_vars['py_version_short']}", "scripts": _sys.prefix + "/bin", "data": _sys.prefix,
    }

def get_path(name, scheme="posix_prefix", vars=None, expand=True):
    return get_paths()[name]
