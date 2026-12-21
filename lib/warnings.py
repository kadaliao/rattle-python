import sys

filters = []
_seen = set()
_catchers = []

class WarningMessage:
    def __init__(self, message, category, filename, lineno, file=None, line=None, source=None):
        self.message = message
        self.category = category
        self.filename = filename
        self.lineno = lineno
        self.file = file
        self.line = line
        self.source = source

def warn(message, category=None, stacklevel=1, source=None, *, skip_file_prefixes=()):
    if isinstance(message, Warning):
        category = type(message)
    elif category is None:
        category = UserWarning
    warn_explicit(message, category, "<program>", 0)

def warn_explicit(message, category, filename, lineno, module=None, registry=None, module_globals=None, source=None):
    text = str(message)
    action = "default"
    if category in (DeprecationWarning, PendingDeprecationWarning, ImportWarning, ResourceWarning):
        action = "ignore"
    for act, start, cat in filters:
        if issubclass(category, cat) and text.startswith(start):
            action = act
            break
    if not isinstance(message, Warning):
        message = category(message)
    if action == "error":
        raise message
    if action == "ignore":
        return
    if action in ("default", "once", "module") and not _catchers:
        if (text, category) in _seen:
            return
        _seen.add((text, category))
    if _catchers:
        _catchers[-1].append(WarningMessage(message, category, filename, lineno))
    else:
        showwarning(message, category, filename, lineno)

def showwarning(message, category, filename, lineno, file=None, line=None):
    print(formatwarning(message, category, filename, lineno, line), end="", file=file or sys.stderr)

def formatwarning(message, category, filename, lineno, line=None):
    return f"{filename}:{lineno}: {category.__name__}: {message}\n"

def filterwarnings(action, message="", category=Warning, module="", lineno=0, append=False):
    entry = (action, message, category)
    if append:
        filters.append(entry)
    else:
        filters.insert(0, entry)

def simplefilter(action, category=Warning, lineno=0, append=False):
    filterwarnings(action, "", category, append=append)

def resetwarnings():
    filters.clear()

class catch_warnings:
    def __init__(self, *, record=False, module=None, action=None, category=Warning, lineno=0, append=False):
        self._record = record
        self._action = action
        self._category = category

    def __enter__(self):
        self._filters = filters[:]
        if self._action is not None:
            simplefilter(self._action, self._category)
        if self._record:
            log = []
            _catchers.append(log)
            return log

    def __exit__(self, *exc_info):
        filters[:] = self._filters
        if self._record:
            _catchers.pop()

class deprecated:
    def __init__(self, message, /, *, category=DeprecationWarning, stacklevel=1):
        self.message = message
        self.category = category

    def __call__(self, arg, /):
        arg.__deprecated__ = self.message
        return arg

def _deprecated(name, message="", *, remove):
    pass
