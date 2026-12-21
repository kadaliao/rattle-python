# All modules of a compiled program are known when it is made. These functions give only those.

import sys

def import_module(name, package=None):
    if name in sys.modules:
        return sys.modules[name]
    raise ModuleNotFoundError(f"No module named {name!r}", name=name)

def reload(module):
    return module

def invalidate_caches():
    pass
