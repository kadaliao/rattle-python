# The classes of exception groups, and what `except*` does with them

class BaseExceptionGroup(BaseException):
    __module__ = "builtins"

    def __new__(cls, *args):
        if len(args) != 2:
            raise TypeError(f"BaseExceptionGroup.__new__() takes exactly 2 arguments ({len(args)} given)")
        message, given = args
        if not isinstance(message, str):
            shown = "None" if message is None else type(message).__name__
            raise TypeError(f"BaseExceptionGroup.__new__() argument 1 must be str, not {shown}")
        if not hasattr(type(given), "__getitem__") or isinstance(given, (dict, set)):
            raise TypeError("second argument (exceptions) must be a sequence")
        exceptions = tuple(given)
        if not exceptions:
            raise ValueError("second argument (exceptions) must be a non-empty sequence")
        for i, e in enumerate(exceptions):
            if not isinstance(e, BaseException):
                raise ValueError(f"Item {i} of second argument (exceptions) is not an exception")
        if all([isinstance(e, Exception) for e in exceptions]):
            if cls is BaseExceptionGroup:
                cls = ExceptionGroup
        elif cls is ExceptionGroup:
            raise TypeError("Cannot nest BaseExceptions in an ExceptionGroup")
        elif issubclass(cls, Exception):
            raise TypeError(f"Cannot nest BaseExceptions in '{cls.__name__}'")
        self = super().__new__(cls, message, given)
        self._message = message
        self._exceptions = exceptions
        # As the program gave them
        self._shown = repr(list(exceptions) if isinstance(given, list) else exceptions if isinstance(given, tuple) else given)
        return self

    def __init__(self, *args):
        super().__init__(*args)

    @property
    def message(self):
        """exception message"""
        return self._message

    @message.setter
    def message(self, value):
        raise AttributeError("readonly attribute")

    @property
    def exceptions(self):
        """nested exceptions"""
        return self._exceptions

    @exceptions.setter
    def exceptions(self, value):
        raise AttributeError("readonly attribute")

    def derive(self, excs, /):
        return BaseExceptionGroup(self._message, list(excs))

    def _like(self, excs):
        if not excs:
            return None
        out = self.derive(tuple(excs))
        if not isinstance(out, BaseExceptionGroup):
            raise TypeError("derive must return an instance of BaseExceptionGroup")
        out.__traceback__ = self.__traceback__
        out.__context__ = self.__context__
        out.__cause__ = self.__cause__
        notes = getattr(self, "__notes__", None)
        if isinstance(notes, (list, tuple)):
            out.__notes__ = list(notes)
        return out

    def split(self, matcher_value, /):
        return self._split(_matcher(matcher_value))

    def _split(self, test):
        if test(self):
            return self, None
        inside, outside = [], []
        for e in self._exceptions:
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
        return self._like(inside), self._like(outside)

    def subgroup(self, matcher_value, /):
        return self._subgroup(_matcher(matcher_value))

    def _subgroup(self, test):
        if test(self):
            return self
        inside = []
        for e in self._exceptions:
            if isinstance(e, BaseExceptionGroup):
                a = e._subgroup(test)
                if a is not None:
                    inside.append(a)
            elif test(e):
                inside.append(e)
        return self._like(inside)

    def __str__(self):
        n = len(self._exceptions)
        return f"{self._message} ({n} sub-exception{'' if n == 1 else 's'})"

    def __repr__(self):
        return f"{type(self).__name__}({self._message!r}, {self._shown})"

    def __class_getitem__(cls, item):
        from types import GenericAlias
        return GenericAlias(cls, item)

def _matcher(value):
    if isinstance(value, type):
        if issubclass(value, BaseException):
            return lambda e: isinstance(e, value)
    elif isinstance(value, tuple):
        if all([isinstance(x, type) and issubclass(x, BaseException) for x in value]):
            return lambda e: isinstance(e, value)
    elif callable(value):
        return value
    raise TypeError("expected an exception type, a tuple of exception types, or a callable (other than a class)")

class ExceptionGroup(BaseExceptionGroup, Exception):
    __module__ = "builtins"

def split(group, kinds):
    for kind in kinds if isinstance(kinds, tuple) else (kinds,):
        if not isinstance(kind, type) or not issubclass(kind, BaseException):
            raise TypeError("catching classes that do not inherit from BaseException is not allowed")
        if issubclass(kind, BaseExceptionGroup):
            raise TypeError("catching ExceptionGroup with except* is not allowed. Use except instead.")
    if group is None:
        return None, None
    if not isinstance(group, BaseExceptionGroup):
        return (BaseExceptionGroup("", (group,)), None) if isinstance(group, kinds) else (None, group)
    parts = group.split(kinds)
    if not isinstance(parts, tuple):
        raise TypeError(f"{type(group).__name__}.split must return a tuple, not {type(parts).__name__}")
    if len(parts) < 2:
        raise TypeError(f"{type(group).__name__}.split must return a 2-tuple, got tuple of size {len(parts)}")
    return parts[0], parts[1]

# After all the `except*`: `raised` has the part that each took, what came out of it, and whether by a `raise` alone.
def finish(original, rest, raised):
    if not isinstance(original, BaseExceptionGroup):
        # At most one of them took it.
        for match, e, again in raised:
            _raise(e)
        if rest is not None:
            _raise(original)
        return
    if rest is not None and rest is original:
        _raise(original)
    parts = [match for match, e, again in raised if e is match and again]
    new = [e for match, e, again in raised if not (e is match and again)]
    if rest is not None:
        parts.append(rest)
    if parts:
        kept = {id(x) for part in parts for x in _leaves(part)}
        left = original._subgroup(lambda e: id(e) in kept)
        if not new:
            left.__context__ = original.__context__
            _raise(left)
        new.append(left)
    if len(new) == 1:
        _raise(new[0])
    if new:
        _raise(BaseExceptionGroup("", new))

# Raises it as it is: `raise` makes the exception that is being handled its context.
def _raise(e):
    context = e.__context__
    try:
        raise e
    finally:
        e.__context__ = context

def _leaves(e):
    if isinstance(e, BaseExceptionGroup):
        for x in e._exceptions:
            yield from _leaves(x)
    else:
        yield e
