# linecache
import os
import sys

__all__ = ["getline", "clearcache", "checkcache", "lazycache"]

# The size of each file, when it changed, its lines and its path. One that a loader gives later has only a function.
cache = {}

def clearcache():
    cache.clear()

def getline(filename, lineno, module_globals=None):
    lines = getlines(filename, module_globals)
    if 1 <= lineno <= len(lines):
        return lines[lineno - 1]
    return ""

def getlines(filename, module_globals=None):
    entry = cache.get(filename)
    if entry is not None and len(entry) != 1:
        return entry[2]
    try:
        return updatecache(filename, module_globals)
    except MemoryError:
        clearcache()
        return []

def checkcache(filename=None):
    for name in list(cache) if filename is None else [filename]:
        entry = cache.get(name)
        if entry is None or len(entry) == 1 or entry[1] is None:
            continue
        try:
            stat = os.stat(entry[3])
        except (OSError, ValueError):
            cache.pop(name, None)
            continue
        if entry[0] != stat.st_size or entry[1] != stat.st_mtime:
            cache.pop(name, None)

def _made_up(filename):
    return not filename or filename.startswith("<") and filename.endswith(">")

# The encoding that one of the first two lines of a file names
def _encoding(data):
    if data.startswith(b"\xef\xbb\xbf"):
        return "utf-8-sig"
    for line in data.split(b"\n", 2)[:2]:
        line = line.strip()
        if line and not line.startswith(b"#"):
            break
        at = line.find(b"coding")
        if at >= 0 and line[at + 6:at + 7] in (b":", b"="):
            name = bytearray()
            for c in line[at + 7:].lstrip():
                if not (c < 128 and chr(c).isalnum() or c in b"-_."):
                    break
                name.append(c)
            if name:
                return name.decode()
    return "utf-8"

def updatecache(filename, module_globals=None):
    entry = cache.pop(filename, None)
    if _made_up(filename):
        return []
    path = filename
    try:
        try:
            stat = os.stat(path)
        except OSError:
            if entry is None or len(entry) != 1:
                entry = _from_loader(filename, module_globals)
            if entry is not None:
                try:
                    text = entry[0]()
                except (ImportError, OSError):
                    pass
                else:
                    if text is None:
                        return []
                    lines = [line + "\n" for line in text.splitlines()]
                    cache[filename] = len(text), None, lines, filename
                    return lines
            if os.path.isabs(filename):
                return []
            for folder in sys.path:
                path = os.path.join(folder, filename)
                if os.path.exists(path):
                    break
            else:
                return []
            stat = os.stat(path)
        with open(path, "rb") as f:
            data = f.read()
        text = data.decode(_encoding(data))
    except (OSError, ValueError, LookupError):
        return []
    lines = text.replace("\r\n", "\n").replace("\r", "\n").split("\n")
    lines = [line + "\n" for line in (lines if lines[-1] or len(lines) == 1 else lines[:-1])]
    cache[filename] = stat.st_size, stat.st_mtime, lines, path
    return lines

def lazycache(filename, module_globals):
    entry = cache.get(filename)
    if entry is not None:
        return len(entry) == 1
    entry = _from_loader(filename, module_globals)
    if entry is None:
        return False
    cache[filename] = entry
    return True

# How to ask the loader of a module for its text
def _from_loader(filename, module_globals):
    if _made_up(filename) or not module_globals or "__name__" not in module_globals:
        return None
    spec = module_globals.get("__spec__")
    name = getattr(spec, "name", None) or module_globals["__name__"]
    loader = getattr(spec, "loader", None)
    if loader is None:
        loader = module_globals.get("__loader__")
    get_source = getattr(loader, "get_source", None)
    if not name or not get_source:
        return None
    return (lambda: get_source(name),)
