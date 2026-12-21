# Tracebacks without frames: a compiled program doesn't keep track of its calls.

import sys
from itertools import islice

def walk_stack(f):
    return iter(())

def walk_tb(tb):
    return iter(())

class FrameSummary:
    def __init__(self, filename, lineno, name, *, lookup_line=True, locals=None, line=None, **kw):
        self.filename = filename
        self.lineno = lineno
        self.name = name
        self.line = line
        self.locals = locals

    def __iter__(self):
        return iter([self.filename, self.lineno, self.name, self.line])

    def __eq__(self, other):
        return tuple(self) == tuple(other)

    def __repr__(self):
        return f"<FrameSummary file {self.filename}, line {self.lineno} in {self.name}>"

class StackSummary(list):
    @classmethod
    def extract(cls, frame_gen, *, limit=None, lookup_lines=True, capture_locals=False):
        return cls()

    @classmethod
    def from_list(cls, a_list):
        return cls(f if isinstance(f, FrameSummary) else FrameSummary(*f[:3], line=f[3]) for f in a_list)

    def format_frame_summary(self, frame_summary):
        text = f'  File "{frame_summary.filename}", line {frame_summary.lineno}, in {frame_summary.name}\n'
        if frame_summary.line:
            text += f"    {frame_summary.line.strip()}\n"
        return text

    def format(self, **kwargs):
        return [self.format_frame_summary(f) for f in self]

def extract_tb(tb, limit=None):
    return StackSummary()

def extract_stack(f=None, limit=None):
    return StackSummary()

def format_list(extracted_list):
    return StackSummary.from_list(extracted_list).format()

def print_list(extracted_list, file=None):
    for line in format_list(extracted_list):
        print(line, file=sys.stderr if file is None else file, end="")

def format_tb(tb, limit=None):
    return []

def print_tb(tb, limit=None, file=None):
    pass

def format_stack(f=None, limit=None):
    return []

def print_stack(f=None, limit=None, file=None):
    pass

def clear_frames(tb):
    pass

_cause_message = "\nThe above exception was the direct cause of the following exception:\n\n"
_context_message = "\nDuring handling of the above exception, another exception occurred:\n\n"

_unset = object()

class TracebackException:
    def __init__(self, exc_type, exc_value, exc_traceback, *, limit=None, lookup_lines=True, capture_locals=False,
                 compact=False, max_group_width=15, max_group_depth=10, save_exc_type=True, _seen=None):
        if _seen is None:
            _seen = set()
        _seen.add(id(exc_value))
        self.stack = StackSummary()
        self.exc_type = exc_type
        self.exc_type_str = _class_name(exc_type) if exc_type is not None else None
        self._str = _safe_string(exc_value, "exception")
        self.__notes__ = getattr(exc_value, "__notes__", None)
        self.__suppress_context__ = exc_value.__suppress_context__ if exc_value is not None else False
        self.__cause__ = self._other(exc_value.__cause__, _seen) if exc_value is not None else None
        self.__context__ = self._other(exc_value.__context__, _seen) if exc_value is not None else None
        self.exceptions = None
        if isinstance(exc_value, BaseExceptionGroup):
            self.exceptions = [self._other(e, _seen) for e in exc_value.exceptions]

    def _other(self, e, seen):
        if e is None or id(e) in seen:
            return None
        return TracebackException(type(e), e, e.__traceback__, _seen=seen)

    @classmethod
    def from_exception(cls, exc, *args, **kwargs):
        return cls(type(exc), exc, exc.__traceback__, *args, **kwargs)

    def __str__(self):
        return self._str

    def format_exception_only(self, *, show_group=False, **kwargs):
        if self.exc_type is None:
            yield "NoneType: None\n"
            return
        yield f"{self.exc_type_str}: {self._str}\n" if self._str else f"{self.exc_type_str}\n"
        notes = self.__notes__
        if notes is not None:
            for note in notes:
                for line in str(note).split("\n"):
                    yield line + "\n"

    def format(self, *, chain=True, _ctx=None, **kwargs):
        if chain:
            if self.__cause__ is not None:
                yield from self.__cause__.format(chain=chain)
                yield _cause_message
            elif self.__context__ is not None and not self.__suppress_context__:
                yield from self.__context__.format(chain=chain)
                yield _context_message
        if self.exc_type is not None:
            yield "Traceback (most recent call last):\n"
        yield from self.stack.format()
        yield from self.format_exception_only()

    def print(self, *, file=None, chain=True, **kwargs):
        if file is None:
            file = sys.stderr
        for line in self.format(chain=chain):
            print(line, file=file, end="")

def _class_name(kind):
    module = kind.__module__
    if module in ("__main__", "builtins"):
        return kind.__qualname__
    return f"{module}.{kind.__qualname__}"

def _safe_string(value, what):
    try:
        return str(value)
    except Exception:
        return f"<{what} str() failed>"

def _parse(exc, value):
    if value is _unset:
        return exc
    return value

def format_exception(exc, /, value=_unset, tb=_unset, limit=None, chain=True, **kwargs):
    e = _parse(exc, value)
    return list(TracebackException(type(e), e, None).format(chain=chain)) if e is not None else ["NoneType: None\n"]

def print_exception(exc, /, value=_unset, tb=_unset, limit=None, file=None, chain=True, **kwargs):
    for line in format_exception(exc, value, chain=chain):
        print(line, file=sys.stderr if file is None else file, end="")

def format_exception_only(exc, /, value=_unset, *, show_group=False, **kwargs):
    e = _parse(exc, value)
    return list(TracebackException(type(e), e, None).format_exception_only()) if e is not None else ["NoneType: None\n"]

def format_exc(limit=None, chain=True):
    return "".join(format_exception(sys.exception(), chain=chain))

def print_exc(limit=None, file=None, chain=True):
    print_exception(sys.exception(), file=file, chain=chain)

def print_last(limit=None, file=None, chain=True):
    raise ValueError("no last exception")
