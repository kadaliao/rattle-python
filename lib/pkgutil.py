import importlib

def resolve_name(name):
    if ":" in name:
        path, _, rest = name.partition(":")
        found = importlib.import_module(path)
        parts = rest.split(".") if rest else []
    else:
        parts = name.split(".")
        found = importlib.import_module(parts.pop(0))
    for part in parts:
        found = getattr(found, part)
    return found

def iter_modules(path=None, prefix=""):
    return iter(())

def walk_packages(path=None, prefix="", onerror=None):
    return iter(())

def get_data(package, resource):
    return None

def extend_path(path, name):
    return path
