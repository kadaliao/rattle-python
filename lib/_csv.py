QUOTE_MINIMAL, QUOTE_ALL, QUOTE_NONNUMERIC, QUOTE_NONE, QUOTE_STRINGS, QUOTE_NOTNULL = 0, 1, 2, 3, 4, 5
__version__ = "1.0"

class Error(Exception):
    __module__ = "_csv"

_dialects = {}
_limit = 131072
_unset = object()

def register_dialect(name, dialect=None, /, **fmtparams):
    if not isinstance(name, str):
        raise TypeError("dialect name must be a string")
    _dialects[name] = Dialect(dialect, **fmtparams)

def unregister_dialect(name, /):
    if name not in _dialects:
        raise Error("unknown dialect")
    del _dialects[name]

def get_dialect(name, /):
    if name not in _dialects:
        raise Error("unknown dialect")
    return _dialects[name]

def list_dialects():
    return list(_dialects)

def field_size_limit(new_limit=_unset, /):
    global _limit
    old = _limit
    if new_limit is not _unset:
        if type(new_limit) is not int:
            raise TypeError("limit must be an integer")
        _limit = new_limit
    return old

def _character(name, value, empty):
    if value is None and empty:
        return None
    if not isinstance(value, str):
        raise TypeError(f'"{name}" must be string{" or None" if empty else ""}, not {type(value).__name__}')
    if len(value) != 1:
        raise TypeError(f'"{name}" must be a 1-character string')
    return value

class Dialect:
    def __init__(self, dialect=None, delimiter=_unset, doublequote=_unset, escapechar=_unset, lineterminator=_unset,
                 quotechar=_unset, quoting=_unset, skipinitialspace=_unset, strict=_unset, **more):
        for name in more:
            raise TypeError(f"this function got an unexpected keyword argument '{name}'")
        if isinstance(dialect, str):
            dialect = get_dialect(dialect)

        def pick(given, name, default):
            if given is not _unset:
                return given
            return default if dialect is None else getattr(dialect, name, default)

        quote = pick(quotechar, "quotechar", '"')
        how = pick(quoting, "quoting", _unset)
        self._delimiter = _character("delimiter", pick(delimiter, "delimiter", ","), False)
        self._doublequote = bool(pick(doublequote, "doublequote", True))
        self._escapechar = _character("escapechar", pick(escapechar, "escapechar", None), True)
        end = pick(lineterminator, "lineterminator", "\r\n")
        if end is not None and not isinstance(end, str):
            raise TypeError('"lineterminator" must be a string')
        self._lineterminator = end
        self._quotechar = _character("quotechar", quote, True)
        if how is not _unset and type(how) is not int:
            raise TypeError('"quoting" must be an integer')
        self._quoting = QUOTE_MINIMAL if how is _unset else how
        self._skipinitialspace = bool(pick(skipinitialspace, "skipinitialspace", False))
        self._strict = bool(pick(strict, "strict", False))
        if not 0 <= self._quoting <= 5:
            raise TypeError('bad "quoting" value')
        if quote is None and how is _unset:
            self._quoting = QUOTE_NONE
        if self._quoting != QUOTE_NONE and self._quotechar is None:
            raise TypeError("quotechar must be set if quoting enabled")
        if end is None:
            raise TypeError("lineterminator must be set")
        for name, c in (("delimiter", self._delimiter), ("escapechar", self._escapechar), ("quotechar", self._quotechar)):
            if c is not None:
                if c == "\r" or c == "\n" or c == " " and self._skipinitialspace and name != "delimiter":
                    raise ValueError(f"bad {name} value")
                if c in end:
                    raise ValueError(f"bad {name} or lineterminator value")
        if self._delimiter == self._escapechar:
            raise ValueError("bad delimiter or escapechar value")
        if self._delimiter == self._quotechar:
            raise ValueError("bad delimiter or quotechar value")
        if self._escapechar is not None and self._escapechar == self._quotechar:
            raise ValueError("bad escapechar or quotechar value")

    @property
    def delimiter(self): return self._delimiter
    @property
    def doublequote(self): return self._doublequote
    @property
    def escapechar(self): return self._escapechar
    @property
    def lineterminator(self): return self._lineterminator
    @property
    def quotechar(self): return self._quotechar
    @property
    def quoting(self): return self._quoting
    @property
    def skipinitialspace(self): return self._skipinitialspace
    @property
    def strict(self): return self._strict

    def __reduce_ex__(self, protocol):
        raise TypeError(f"cannot pickle '{type(self).__name__}' instances")

# Where the reader is in a line
_START_RECORD, _START_FIELD, _IN_FIELD, _IN_QUOTES, _AFTER_QUOTE, _ESCAPED, _ESCAPED_IN_QUOTES, _AFTER_ESCAPED_END, _AFTER_END = range(9)

class _Reader:
    def __init__(self, lines, dialect):
        self._lines = iter(lines)
        self._dialect = dialect
        self._line_num = 0
        self._busy = 0

    @property
    def dialect(self): return self._dialect
    @property
    def line_num(self): return self._line_num

    def __iter__(self):
        return self

    def __next__(self):
        d = self._dialect
        delimiter, quote, escape, quoting = d._delimiter, d._quotechar, d._escapechar, d._quoting
        if quoting == QUOTE_NONE:
            quote = None
        skip, strict, double = d._skipinitialspace, d._strict, d._doublequote
        row = []
        field = []
        state = _START_RECORD
        quoted = False
        self._busy += 1
        turn = self._busy
        while True:
            try:
                line = next(self._lines)
            except StopIteration:
                if field or state == _IN_QUOTES:
                    if strict:
                        raise Error("unexpected end of data") from None
                    row.append(self._finish(field, quoted, quoting))
                    return row
                raise
            if not isinstance(line, str):
                raise Error(f"iterator should return strings, not {type(line).__name__} "
                            "(the file should be opened in text mode)")
            if self._busy != turn:
                raise Error("iterator has already advanced the reader")
            self._line_num += 1
            i, n = 0, len(line)
            while i < n:
                if state == _IN_QUOTES:
                    # Takes all up to the next quote or escape at once.
                    j = line.find(quote, i)
                    if escape is not None:
                        k = line.find(escape, i)
                        if k >= 0 and (j < 0 or k < j):
                            j = k
                    if j < 0:
                        field.append(line[i:])
                        i = n
                        break
                    if j > i:
                        field.append(line[i:j])
                    i = j + 1
                    if line[j] == escape:
                        state = _ESCAPED_IN_QUOTES
                    else:
                        state = _AFTER_QUOTE if double else _IN_FIELD
                    continue
                c = line[i]
                i += 1
                if state <= _START_FIELD:
                    if c == "\n" or c == "\r":
                        if state == _START_FIELD:
                            row.append(self._finish(field, quoted, quoting))
                        state = _AFTER_END
                    elif c == quote:
                        quoted = True
                        state = _IN_QUOTES
                    elif c == escape:
                        state = _ESCAPED
                    elif c == " " and skip:
                        state = _START_FIELD
                    elif c == delimiter:
                        row.append(self._finish(field, quoted, quoting))
                        quoted = False
                        state = _START_FIELD
                    else:
                        # Takes all of a plain field at once.
                        j = i
                        while j < n:
                            x = line[j]
                            if x == delimiter or x == "\n" or x == "\r" or x == escape:
                                break
                            j += 1
                        field.append(line[i - 1:j])
                        i = j
                        state = _IN_FIELD
                elif state == _IN_FIELD or state == _AFTER_ESCAPED_END:
                    if c == "\n" or c == "\r":
                        row.append(self._finish(field, quoted, quoting))
                        field = []
                        state = _AFTER_END
                    elif c == escape:
                        state = _ESCAPED
                    elif c == delimiter:
                        row.append(self._finish(field, quoted, quoting))
                        field = []
                        quoted = False
                        state = _START_FIELD
                    else:
                        field.append(c)
                        state = _IN_FIELD
                elif state == _AFTER_QUOTE:
                    if c == quote:
                        field.append(c)
                        state = _IN_QUOTES
                    elif c == delimiter:
                        row.append(self._finish(field, quoted, quoting))
                        field = []
                        quoted = False
                        state = _START_FIELD
                    elif c == "\n" or c == "\r":
                        row.append(self._finish(field, quoted, quoting))
                        field = []
                        state = _AFTER_END
                    elif strict:
                        raise Error(f"'{delimiter}' expected after '{quote}'")
                    else:
                        field.append(c)
                        state = _IN_FIELD
                elif state == _ESCAPED:
                    field.append(c)
                    state = _AFTER_ESCAPED_END if c == "\n" or c == "\r" else _IN_FIELD
                elif state == _ESCAPED_IN_QUOTES:
                    field.append(c)
                    state = _IN_QUOTES
                elif c != "\n" and c != "\r":
                    raise Error("new-line character seen in unquoted field - do you need to open the file with newline=''?")
            # The end of the line
            if state == _START_FIELD or state == _IN_FIELD or state == _AFTER_QUOTE:
                row.append(self._finish(field, quoted, quoting))
                return row
            if state == _START_RECORD or state == _AFTER_END:
                return row
            if state == _ESCAPED or state == _ESCAPED_IN_QUOTES:
                field.append("\n")
                state = _IN_FIELD if state == _ESCAPED else _IN_QUOTES

    def _finish(self, parts, quoted, quoting):
        text = parts[0] if len(parts) == 1 else "".join(parts)
        if len(text) > _limit:
            raise Error(f"field larger than field limit ({_limit})")
        if not quoted and quoting >= QUOTE_NONNUMERIC and quoting != QUOTE_NONE:
            if text:
                if quoting != QUOTE_NOTNULL:
                    return float(text)
            elif quoting != QUOTE_NONNUMERIC:
                return None
        return text

def reader(iterable, /, dialect=None, **fmtparams):
    return _Reader(iterable, _make_dialect(dialect, fmtparams))

def _make_dialect(dialect, fmtparams):
    if isinstance(dialect, Dialect) and not fmtparams:
        return dialect
    return Dialect(dialect, **fmtparams)

def _is_number(x):
    return hasattr(x, "__index__") or hasattr(x, "__int__") or hasattr(x, "__float__") or isinstance(x, complex)

class _Writer:
    def __init__(self, write, dialect):
        self._write = write
        self._dialect = dialect
        self._special = [c for c in (dialect.delimiter, dialect.escapechar, dialect.quotechar, "\n", "\r") if c is not None]
        self._special.extend(c for c in dialect.lineterminator if c not in self._special)

    @property
    def dialect(self): return self._dialect

    def _field(self, value, alone):
        d = self._dialect
        quoting = d._quoting
        if isinstance(value, str):
            text = value
            quote = quoting != QUOTE_MINIMAL and quoting != QUOTE_NONE
        else:
            text = "" if value is None else str(value)
            quote = (quoting == QUOTE_ALL or quoting == QUOTE_NOTNULL and value is not None
                     or quoting == QUOTE_NONNUMERIC and not _is_number(value))
        if any(c in text for c in self._special):
            out = []
            for c in text:
                if c in self._special:
                    if quoting == QUOTE_NONE:
                        escape = True
                    elif c == d._quotechar:
                        escape = not d._doublequote
                        if not escape:
                            out.append(c)
                    else:
                        escape = c == d._escapechar
                    if escape:
                        if d._escapechar is None:
                            raise Error("need to escape, but no escapechar set")
                        out.append(d._escapechar)
                    else:
                        quote = True
                out.append(c)
            text = "".join(out)
        if not text and not quote:
            # A record with one field, which is empty, or one that a reader would skip
            spaces = d._delimiter == " " and d._skipinitialspace
            if alone or spaces:
                if quoting == QUOTE_NONE or value is None and quoting in (QUOTE_STRINGS, QUOTE_NOTNULL):
                    raise Error("empty field must be quoted if delimiter is a space and skipinitialspace is true" if spaces
                                else "single empty field record must be quoted")
                quote = True
        return d._quotechar + text + d._quotechar if quote else text

    def writerow(self, row, /):
        try:
            values = iter(row)
        except TypeError:
            raise Error(f"iterable expected, not {type(row).__name__}") from None
        values = list(values)
        alone = len(values) == 1
        return self._write(self._dialect._delimiter.join([self._field(v, alone) for v in values]) + self._dialect._lineterminator)

    def writerows(self, rows, /):
        for row in rows:
            self.writerow(row)

def writer(fileobj, /, dialect=None, **fmtparams):
    write = getattr(fileobj, "write", None)
    if not callable(write):
        raise TypeError('argument 1 must have a "write" method')
    return _Writer(write, _make_dialect(dialect, fmtparams))

Reader = _Reader
Writer = _Writer
