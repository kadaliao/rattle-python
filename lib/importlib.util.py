# All modules of a compiled program are known when it is made. These functions give only those.

import sys
from importlib import import_module
from importlib.machinery import ModuleSpec, SourceFileLoader

MAGIC_NUMBER = b"\xf3\r\r\n"


def resolve_name(name, package):
    if not name.startswith("."):
        return name
    if not package:
        raise ImportError(f"no package specified for {name!r} (required for relative module names)")
    level = len(name) - len(name.lstrip("."))
    bits = package.rsplit(".", level - 1)
    if len(bits) < level:
        raise ImportError("attempted relative import beyond top-level package")
    return f"{bits[0]}.{name[level:]}" if name[level:] else bits[0]


def find_spec(name, package=None):
    name = resolve_name(name, package)
    module = sys.modules.get(name)
    if module is None:
        # This runs the module, since its place is only known then.
        try:
            module = import_module(name)
        except ModuleNotFoundError as e:
            if e.name != name:
                raise
            return None
    return _spec_of(name, module)


def _spec_of(name, module):
    file = getattr(module, "__file__", None)
    spec = ModuleSpec(name, SourceFileLoader(name, file) if file else None, origin=file)
    spec.has_location = file is not None
    path = getattr(module, "__path__", None)
    if path is not None:
        spec.submodule_search_locations = list(path)
    return spec


def spec_from_loader(name, loader, *, origin=None, is_package=None):
    return ModuleSpec(name, loader, origin=origin, is_package=is_package)


def spec_from_file_location(name, location=None, *, loader=None, submodule_search_locations=None):
    spec = ModuleSpec(name, loader or SourceFileLoader(name, str(location)), origin=str(location))
    spec.has_location = True
    spec.submodule_search_locations = submodule_search_locations
    return spec


def module_from_spec(spec):
    from types import ModuleType
    module = ModuleType(spec.name)
    module.__file__ = spec.origin
    module.__spec__ = spec
    module.__loader__ = spec.loader
    module.__package__ = spec.parent
    return module


def cache_from_source(path, debug_override=None, *, optimization=None):
    head, _, tail = path.rpartition("/")
    return f"{head}/__pycache__/{tail.rpartition('.')[0]}.cpython-313.pyc" if head else f"__pycache__/{tail.rpartition('.')[0]}.cpython-313.pyc"


def source_hash(source_bytes):
    raise NotImplementedError("a compiled program has no bytecode")
