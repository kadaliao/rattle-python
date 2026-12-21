# linecache
__all__ = ["getline", "clearcache", "checkcache", "lazycache"]

cache = {}

def clearcache():
    cache.clear()

def getline(filename, lineno, module_globals=None):
    lines = getlines(filename, module_globals)
    if 1 <= lineno <= len(lines):
        return lines[lineno - 1]
    return ""

def getlines(filename, module_globals=None):
    if filename in cache:
        return cache[filename][2]
    return updatecache(filename, module_globals)

def checkcache(filename=None):
    if filename is None:
        for name in list(cache):
            if cache[name][0]:
                del cache[name]
    elif filename in cache and cache[filename][0]:
        del cache[filename]

def updatecache(filename, module_globals=None):
    if not filename or filename.startswith("<") and filename.endswith(">"):
        return []
    try:
        with open(filename, encoding="utf-8") as f:
            lines = f.readlines()
    except (OSError, UnicodeDecodeError):
        return []
    if not lines:
        lines = ["\n"]
    elif not lines[-1].endswith("\n"):
        lines[-1] += "\n"
    cache[filename] = len(lines), 0, lines, filename
    return lines

def lazycache(filename, module_globals):
    return False
