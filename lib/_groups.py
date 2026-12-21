# The classes of exception groups, and what `except*` does with them

class BaseExceptionGroup(BaseException):
    __module__ = "builtins"

    def __new__(cls, message, exceptions, /):
        if not isinstance(message, str):
            raise TypeError(f"argument 1 must be str, not {type(message).__name__}")
        given = exceptions
        exceptions = tuple(exceptions)
        if not exceptions:
            raise ValueError("second argument (exceptions) must be a non-empty sequence")
        for i, e in enumerate(exceptions):
            if not isinstance(e, BaseException):
                raise ValueError(f"Item {i} of second argument (exceptions) is not an exception")
        if cls is BaseExceptionGroup:
            if all(isinstance(e, Exception) for e in exceptions):
                cls = ExceptionGroup
        elif issubclass(cls, Exception):
            if not all(isinstance(e, Exception) for e in exceptions):
                raise TypeError("Cannot nest BaseExceptions in an ExceptionGroup")
        self = super().__new__(cls, message, exceptions)
        self.message = message
        self.exceptions = exceptions
        self._given = given
        return self

    def __init__(self, message, exceptions, /):
        super().__init__(message, exceptions)

    def derive(self, excs):
        return BaseExceptionGroup(self.message, excs)

    def _like(self, excs):
        if not excs:
            return None
        out = self.derive(excs)
        out.__cause__ = self.__cause__
        out.__context__ = self.__context__
        notes = getattr(self, "__notes__", None)
        if notes:
            out.__notes__ = list(notes)
        return out

    def split(self, condition):
        if isinstance(condition, type) or isinstance(condition, tuple):
            test = lambda e: isinstance(e, condition)
        elif callable(condition):
            test = condition
        else:
            raise TypeError("expected a function, exception type or tuple of exception types")
        return self._split(test)

    def _split(self, test):
        if test(self):
            return self, None
        inside, outside = [], []
        for e in self.exceptions:
            if isinstance(e, BaseExceptionGroup):
                a, b = e._split(test)
                if a is not None:
                    inside.append(a)
                if b is not None:
                    outside.append(b)
            elif test(e):
                inside.append(e)
            else:
                outside.append(e)
        if not outside:
            return self, None
        if not inside:
            return None, self
        return self._like(inside), self._like(outside)

    def subgroup(self, condition):
        return self.split(condition)[0]

    def __str__(self):
        n = len(self.exceptions)
        return f"{self.message} ({n} sub-exception{'' if n == 1 else 's'})"

    def __repr__(self):
        return f"{type(self).__name__}({self.message!r}, {self._given!r})"

    def __class_getitem__(cls, item):
        return cls

class ExceptionGroup(BaseExceptionGroup, Exception):
    __module__ = "builtins"

def wrap(e):
    return e if isinstance(e, BaseExceptionGroup) else BaseExceptionGroup("", (e,))

def split(group, kinds):
    for kind in kinds if isinstance(kinds, tuple) else (kinds,):
        if issubclass(kind, BaseExceptionGroup):
            raise TypeError("catching ExceptionGroup with except* is not allowed. Use except instead.")
    if group is None:
        return None, None
    return group.split(kinds)

def finish(original, rest, raised):
    again = []
    new = []
    for match, e in raised:
        if e is original or e is match:
            again.append(match)
        else:
            new.append(e)
    grouped = isinstance(original, BaseExceptionGroup)
    if not new:
        if rest is None and not again:
            return
        if not grouped or rest is not None and not again and rest is original:
            raise original
        kept = {id(x) for part in (again if rest is None else again + [rest]) for x in _leaves(part)}
        raise original.subgroup(lambda e: id(e) in kept)
    if again or rest is not None:
        if grouped:
            kept = {id(x) for part in (again if rest is None else again + [rest]) for x in _leaves(part)}
            new.append(original.subgroup(lambda e: id(e) in kept))
        else:
            new.append(original)
    if len(new) == 1 and not grouped and isinstance(new[0], BaseExceptionGroup):
        raise new[0]
    raise BaseExceptionGroup("", new)

def _leaves(e):
    if isinstance(e, BaseExceptionGroup):
        for x in e.exceptions:
            yield from _leaves(x)
    else:
        yield e
