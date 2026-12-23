# All modules of a compiled program are known when it is made. These functions give only those.

import sys
from _rt import import_by_name

__import__ = __import__

def import_module(name, package=None):
    if name.startswith("."):
        if not package:
            raise TypeError(f"the 'package' argument is required to perform a relative import for {name!r}")
        level = len(name) - len(name.lstrip("."))
        for _ in range(level - 1):
            package = package.rpartition(".")[0]
        name = package + "." + name[level:] if name[level:] else package
    return import_by_name(name)

def reload(module):
    return module

def invalidate_caches():
    pass
