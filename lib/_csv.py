QUOTE_MINIMAL, QUOTE_ALL, QUOTE_NONNUMERIC, QUOTE_NONE, QUOTE_STRINGS, QUOTE_NOTNULL = 0, 1, 2, 3, 4, 5
__version__ = "1.0"

class Error(Exception):
    __module__ = "_csv"

_dialects = {}
_limit = 131072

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

def field_size_limit(new_limit=None, /):
    global _limit
    old = _limit
    if new_limit is not None:
        if not isinstance(new_limit, int):
            raise TypeError("limit must be an integer")
        _limit = new_limit
    return old

_unset = object()

def _character(name, value, empty):
    if value is None and empty:
        return None
    if not isinstance(value, str):
        what = "a unicode character or None" if empty else "a unicode character"
        raise TypeError(f'"{name}" must be {what}, not {type(value).__name__}')
    if len(value) != 1:
        what = "a unicode character or None" if empty else "a unicode character"
        raise TypeError(f'"{name}" must be {what}, not a string of length {len(value)}')
    return value

class Dialect:
    def __init__(self, dialect=None, delimiter=_unset, doublequote=_unset, escapechar=_unset, lineterminator=_unset,
                 quotechar=_unset, quoting=_unset, skipinitialspace=_unset, strict=_unset):
        if isinstance(dialect, str):
            dialect = get_dialect(dialect)

        def pick(given, name, default):
            if given is not _unset:
                return given
            return default if dialect is None else getattr(dialect, name, default)

        quoting_given = quoting
        self.delimiter = _character("delimiter", pick(delimiter, "delimiter", ","), False)
        self.doublequote = bool(pick(doublequote, "doublequote", True))
        self.escapechar = _character("escapechar", pick(escapechar, "escapechar", None), True)
        self.lineterminator = pick(lineterminator, "lineterminator", "\r\n")
        self.quotechar = _character("quotechar", pick(quotechar, "quotechar", '"'), True)
        self.quoting = pick(quoting, "quoting", QUOTE_MINIMAL)
        self.skipinitialspace = bool(pick(skipinitialspace, "skipinitialspace", False))
        self.strict = bool(pick(strict, "strict", False))
        if not isinstance(self.quoting, int):
            raise TypeError('"quoting" must be an integer, not ' + type(self.quoting).__name__)
        if not 0 <= self.quoting <= 5:
            raise TypeError('bad "quoting" value')
        if self.quotechar is None and quoting_given is _unset:
            self.quoting = QUOTE_NONE
        if self.quoting != QUOTE_NONE and self.quotechar is None:
            raise TypeError("quotechar must be set if quoting enabled")
        if not isinstance(self.lineterminator, str):
            raise TypeError(f'"lineterminator" must be a string, not {type(self.lineterminator).__name__}')

class _Reader:
    def __init__(self, lines, dialect):
        self._lines = iter(lines)
        self.dialect = dialect
        self.line_num = 0

    def __iter__(self):
        return self

    def __next__(self):
        d = self.dialect
        delimiter, quote, escape = d.delimiter, d.quotechar, d.escapechar
        quoting = d.quoting
        if quoting == QUOTE_NONE:
            quote = None
        row = []
        field = []
        # 0 at the start of the row, 1 at the start of a field, 2 in a field, 3 in quotes, 4 after a quote in quotes,
        # 5 after an escape, 6 after an escape in quotes
        state = 0
        quoted = False
        while True:
            try:
                line = next(self._lines)
            except StopIteration:
                if state == 3 or state == 6 or state == 5:
                    if d.strict:
                        raise Error("unexpected end of data")
                    row.append(self._finish(field, quoted))
                    return row
                raise
            if not isinstance(line, str):
                raise Error(f"iterator should return strings, not {type(line).__name__} "
                            "(the file should be opened in text mode)")
            self.line_num += 1
            i, n = 0, len(line)
            if state == 5:
                state = 2
            while i < n:
                c = line[i]
                if state == 3:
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
                        state = 6
                    elif d.doublequote:
                        state = 4
                    else:
                        state = 2
                    continue
                i += 1
                if state == 4:
                    if c == quote and quoting != QUOTE_NONE:
                        field.append(c)
                        state = 3
                    elif c == delimiter:
                        row.append(self._finish(field, quoted))
                        field = []
                        quoted = False
                        state = 1
                    elif c == "\n" or c == "\r":
                        state = self._end(line, i)
                        row.append(self._finish(field, quoted))
                        return row
                    elif d.strict:
                        raise Error(f"'{delimiter}' expected after '{quote}'")
                    else:
                        field.append(c)
                        state = 2
                elif state == 5 or state == 6:
                    field.append(c)
                    state = 2 if state == 5 else 3
                elif c == "\n" or c == "\r":
                    self._end(line, i)
                    if state == 0:
                        return row
                    row.append(self._finish(field, quoted))
                    return row
                elif c == delimiter:
                    row.append(self._finish(field, quoted))
                    field = []
                    quoted = False
                    state = 1
                elif c == escape:
                    state = 5
                elif state != 2 and c == quote:
                    quoted = True
                    state = 3
                elif state != 2 and c == " " and d.skipinitialspace:
                    if state == 0:
                        state = 1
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
                    state = 2
            if state == 3:
                continue
            if state == 6 or state == 5:
                field.append("\n")
                state = 3 if state == 6 else 2
                continue
            if state == 0:
                return row
            row.append(self._finish(field, quoted))
            return row

    def _end(self, line, i):
        if line[i:].strip("\r\n"):
            raise Error("new-line character seen in unquoted field - do you need to open the file with newline=''?")
        return 0

    def _finish(self, parts, quoted):
        text = parts[0] if len(parts) == 1 else "".join(parts)
        if len(text) > _limit:
            raise Error(f"field larger than field limit ({_limit})")
        if not quoted:
            quoting = self.dialect.quoting
            if quoting == QUOTE_NONNUMERIC:
                return float(text)
            if quoting == QUOTE_STRINGS:
                return float(text) if text else None
            if quoting == QUOTE_NOTNULL and not text:
                return None
        return text

def reader(iterable, /, dialect="excel", **fmtparams):
    return _Reader(iterable, _make_dialect(dialect, fmtparams))

def _make_dialect(dialect, fmtparams):
    if isinstance(dialect, Dialect) and not fmtparams:
        return dialect
    return Dialect(dialect, **fmtparams)

class _Writer:
    def __init__(self, write, dialect):
        self._write = write
        self.dialect = dialect
        self._special = [c for c in (dialect.delimiter, dialect.escapechar, dialect.quotechar, "\n", "\r") if c is not None]
        self._special.extend(c for c in dialect.lineterminator if c not in self._special)

    def _field(self, value, alone):
        d = self.dialect
        quoting = d.quoting
        if value is None:
            text = ""
            quote = quoting == QUOTE_ALL
            if quoting in (QUOTE_STRINGS, QUOTE_NOTNULL) and alone:
                raise Error("single empty field record must be quoted")
        elif isinstance(value, str):
            text = value
            quote = quoting in (QUOTE_ALL, QUOTE_NONNUMERIC, QUOTE_STRINGS, QUOTE_NOTNULL)
        else:
            text = repr(value) if isinstance(value, float) else str(value)
            quote = quoting in (QUOTE_ALL, QUOTE_NOTNULL) or quoting == QUOTE_NONNUMERIC and not isinstance(value, (int, float))
        special = any(c in text for c in self._special)
        if special or quoting == QUOTE_NONE:
            out = []
            for c in text:
                if c in self._special:
                    if quoting == QUOTE_NONE:
                        escape = True
                    elif c == d.quotechar:
                        escape = not d.doublequote
                        if not escape:
                            out.append(c)
                        quote = True
                    elif c == d.escapechar:
                        escape = True
                    else:
                        escape = False
                        quote = True
                    if escape:
                        if d.escapechar is None:
                            raise Error("need to escape, but no escapechar set")
                        out.append(d.escapechar)
                out.append(c)
            text = "".join(out)
        elif text and text[0] == " " and d.skipinitialspace and quoting != QUOTE_NONE:
            quote = True
        if not text and alone and not quote:
            if quoting == QUOTE_NONE:
                raise Error("single empty field record must be quoted")
            quote = True
        return d.quotechar + text + d.quotechar if quote else text

    def writerow(self, row, /):
        try:
            values = list(row)
        except TypeError:
            raise Error(f"iterable expected, not {type(row).__name__}") from None
        alone = len(values) == 1
        return self._write(self.dialect.delimiter.join([self._field(v, alone) for v in values]) + self.dialect.lineterminator)

    def writerows(self, rows, /):
        for row in rows:
            self.writerow(row)

def writer(fileobj, /, dialect="excel", **fmtparams):
    write = getattr(fileobj, "write", None)
    if not callable(write):
        raise TypeError('argument 1 must have a "write" method')
    return _Writer(write, _make_dialect(dialect, fmtparams))

Reader = _Reader
Writer = _Writer
