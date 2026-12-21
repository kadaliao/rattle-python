import os
from _rt import os_getcwd, os_getenv, os_stat, os_readlink

curdir = "."
pardir = ".."
extsep = "."
sep = "/"
pathsep = ":"
defpath = "/bin:/usr/bin"
altsep = None
devnull = "/dev/null"
supports_unicode_filenames = False

def _text(path):
    if isinstance(path, str):
        return path
    return os.fspath(path)

def normcase(s):
    return _text(s)

def isabs(s):
    return _text(s).startswith("/")

def join(a, *p):
    path = _text(a)
    for b in p:
        b = _text(b)
        if b.startswith("/") or not path:
            path = b
        elif path.endswith("/"):
            path += b
        else:
            path += "/" + b
    return path

def split(p):
    p = _text(p)
    i = p.rfind("/") + 1
    head, tail = p[:i], p[i:]
    if head and head != "/" * len(head):
        head = head.rstrip("/")
    return head, tail

def splitext(p):
    p = _text(p)
    start = p.rfind("/") + 1
    dot = p.rfind(".")
    if dot > start and p[start:dot].strip("."):
        return p[:dot], p[dot:]
    return p, ""

def splitdrive(p):
    return "", _text(p)

def splitroot(p):
    p = _text(p)
    if not p.startswith("/"):
        return "", "", p
    if p.startswith("//") and not p.startswith("///"):
        return "", "//", p[2:]
    return "", "/", p[1:]

def basename(p):
    p = _text(p)
    return p[p.rfind("/") + 1:]

def dirname(p):
    return split(p)[0]

def _stat(path, follow=True):
    try:
        return os_stat(path, follow)
    except (OSError, ValueError):
        return None

def exists(path):
    return _stat(path) is not None

def lexists(path):
    return _stat(path, False) is not None

def isfile(path):
    found = _stat(path)
    return found is not None and found[0] == "f"

def isdir(path):
    found = _stat(path)
    return found is not None and found[0] == "d"

def islink(path):
    found = _stat(path, False)
    return found is not None and found[0] == "l"

def ismount(path):
    return _text(path) == "/"

def getsize(filename):
    return os_stat(filename, True)[1]

def getmtime(filename):
    return os_stat(filename, True)[2]

getatime = getmtime
getctime = getmtime

def expanduser(path):
    path = _text(path)
    if path == "~" or path.startswith("~/"):
        home = os_getenv("HOME")
        if home:
            return home.rstrip("/") + path[1:] or "/"
    return path

def expandvars(path):
    path = _text(path)
    out = []
    i = 0
    while i < len(path):
        if path[i] == "$" and i + 1 < len(path):
            if path[i + 1] == "{" and "}" in path[i:]:
                end = path.index("}", i)
                name, after = path[i + 2:end], end + 1
            else:
                after = i + 1
                while after < len(path) and (path[after].isalnum() or path[after] == "_"):
                    after += 1
                name = path[i + 1:after]
            value = os_getenv(name) if name else None
            out.append(path[i:after] if value is None else value)
            i = after
        else:
            out.append(path[i])
            i += 1
    return "".join(out)

def normpath(path):
    path = _text(path)
    if not path:
        return "."
    root = splitroot(path)[1]
    parts = []
    for part in path.split("/"):
        if not part or part == ".":
            continue
        if part != ".." or (not root and not parts) or (parts and parts[-1] == ".."):
            parts.append(part)
        elif parts:
            parts.pop()
    return (root + "/".join(parts)) or "."

def abspath(path):
    path = _text(path)
    if not path.startswith("/"):
        path = join(os_getcwd(), path)
    return normpath(path)

ALLOW_MISSING = object()

def realpath(filename, /, *, strict=False):
    filename = abspath(filename)
    rest = [p for p in filename.split("/") if p]
    rest.reverse()
    out = "/"
    seen = 0
    while rest:
        name = rest.pop()
        if name == "..":
            out = dirname(out)
            continue
        if name == ".":
            continue
        full = join(out, name)
        found = _stat(full, False)
        if found is None:
            if strict is True:
                raise FileNotFoundError(2, "No such file or directory", full)
        elif found[0] == "l":
            seen += 1
            if seen > 40:
                if strict:
                    raise OSError(40, "Too many levels of symbolic links", full)
                out = full
                continue
            target = os_readlink(full)
            if target.startswith("/"):
                out = "/"
            parts = [p for p in target.split("/") if p]
            parts.reverse()
            rest.extend(parts)
            continue
        out = full
    return out

def relpath(path, start=None):
    if not path:
        raise ValueError("no path specified")
    start_list = [x for x in abspath("." if start is None else start).split("/") if x]
    path_list = [x for x in abspath(path).split("/") if x]
    i = len(commonprefix([start_list, path_list]))
    out = [".."] * (len(start_list) - i) + path_list[i:]
    return "/".join(out) if out else "."

def commonprefix(m):
    if not m:
        return ""
    s1, s2 = min(m), max(m)
    for i, c in enumerate(s1):
        if c != s2[i]:
            return s1[:i]
    return s1

def commonpath(paths):
    paths = [_text(p) for p in paths]
    if not paths:
        raise ValueError("commonpath() arg is an empty sequence")
    if len({p.startswith("/") for p in paths}) > 1:
        raise ValueError("Can't mix absolute and relative paths")
    split_paths = [[c for c in p.split("/") if c and c != "."] for p in paths]
    common = commonprefix(split_paths)
    return ("/" if paths[0].startswith("/") else "") + "/".join(common)

def samefile(f1, f2):
    return abspath(f1) == abspath(f2)
