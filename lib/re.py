from _rt import regex_new, regex_run, regex_findall, regex_split, regex_scan, regex_after
from _rt import regex_pieces, regex_sub, regex_escape
from _rt import regex_group, regex_groups, regex_start, regex_end, regex_span, regex_expand, regex_part

_END = 9223372036854775807

class PatternError(Exception):
    __module__ = "re"

    def __init__(self, msg, pattern=None, pos=None):
        self.msg = msg
        self.pattern = pattern
        self.pos = pos
        self.lineno = None
        self.colno = None
        if pattern is not None and pos is not None:
            newline = "\n" if isinstance(pattern, str) else b"\n"
            self.lineno = pattern.count(newline, 0, pos) + 1
            self.colno = pos - pattern.rfind(newline, 0, pos)
            msg = f"{msg} at position {pos}"
            if newline in pattern:
                msg = f"{msg} (line {self.lineno}, column {self.colno})"
        super().__init__(msg)

error = PatternError

_NAMES = [
    ("ASCII", 256), ("IGNORECASE", 2), ("LOCALE", 4), ("UNICODE", 32), ("MULTILINE", 8), ("DOTALL", 16),
    ("VERBOSE", 64), ("DEBUG", 128),
]

class RegexFlag(int):
    @property
    def value(self):
        return int(self)

    @property
    def name(self):
        return "|".join([name for name, bit in _NAMES if int(self) & bit]) or "NOFLAG"

    def __or__(self, other):
        return RegexFlag(int(self) | int(other))

    def __and__(self, other):
        return RegexFlag(int(self) & int(other))

    def __xor__(self, other):
        return RegexFlag(int(self) ^ int(other))

    def __invert__(self):
        return RegexFlag(~int(self) & 511)

    __ror__ = __or__
    __rand__ = __and__
    __rxor__ = __xor__

    def __repr__(self):
        return "|".join(["re." + name for name, bit in _NAMES if int(self) & bit]) or "re.NOFLAG"

    __str__ = __repr__

NOFLAG = RegexFlag(0)
ASCII = A = RegexFlag(256)
IGNORECASE = I = RegexFlag(2)
LOCALE = L = RegexFlag(4)
UNICODE = U = RegexFlag(32)
MULTILINE = M = RegexFlag(8)
DOTALL = S = RegexFlag(16)
VERBOSE = X = RegexFlag(64)
DEBUG = RegexFlag(128)

class Match:
    __module__ = "re"

    def __init__(self, pattern, found):
        self.re = pattern
        self._found = found

    def group(self, group=0, *more):
        first = regex_group(self._found, group)
        if not more:
            return first
        return (first, *[regex_group(self._found, g) for g in more])

    def __getitem__(self, group):
        return regex_group(self._found, group)

    def groups(self, default=None):
        return regex_groups(self._found, default)

    def groupdict(self, default=None):
        texts = regex_groups(self._found, default)
        return {name: texts[i - 1] for name, i in self.re.groupindex.items()}

    def start(self, group=0):
        return regex_start(self._found, group)

    def end(self, group=0):
        return regex_end(self._found, group)

    def span(self, group=0):
        return regex_span(self._found, group)

    def expand(self, template):
        return regex_expand(self._found, template)

    @property
    def pos(self):
        return regex_part(self._found, 0)

    @property
    def endpos(self):
        return regex_part(self._found, 1)

    @property
    def string(self):
        return regex_part(self._found, 2)

    @property
    def lastindex(self):
        return regex_part(self._found, 3)

    @property
    def lastgroup(self):
        return regex_part(self._found, 4)

    @property
    def regs(self):
        return tuple([regex_span(self._found, i) for i in range(self.re.groups + 1)])

    def __repr__(self):
        return f"<re.Match object; span={self.span()}, match={repr(self.group())[:50]}>"

class Pattern:
    __module__ = "re"

    def __init__(self, pattern, flags):
        self.pattern = pattern
        self._number, self.flags, self.groups, self.groupindex = regex_new(PatternError, pattern, flags)

    def match(self, string, pos=0, endpos=_END):
        found = regex_run(self._number, 1, string, pos, endpos)
        return None if found is None else Match(self, found)

    prefixmatch = match

    def fullmatch(self, string, pos=0, endpos=_END):
        found = regex_run(self._number, 2, string, pos, endpos)
        return None if found is None else Match(self, found)

    def search(self, string, pos=0, endpos=_END):
        found = regex_run(self._number, 0, string, pos, endpos)
        return None if found is None else Match(self, found)

    def findall(self, string, pos=0, endpos=_END):
        return regex_findall(self._number, string, pos, endpos)

    def finditer(self, string, pos=0, endpos=_END):
        return _matches(self, regex_scan(self._number, string, pos, endpos, 4))

    def split(self, string, maxsplit=0):
        return regex_split(self._number, string, maxsplit)

    def sub(self, repl, string, count=0):
        return self.subn(repl, string, count)[0]

    def subn(self, repl, string, count=0):
        if not callable(repl):
            return regex_sub(self._number, repl, string, count)
        found, around = regex_pieces(self._number, string, count)
        out = []
        for i in range(len(found)):
            if around[i]:
                out.append(around[i])
            new = repl(Match(self, found[i]))
            if new is not None:
                out.append(new)
        out.append(around[-1])
        return (("" if isinstance(self.pattern, str) else b"").join(out), len(found))

    def __eq__(self, other):
        if not isinstance(other, Pattern):
            return NotImplemented
        return self.flags == other.flags and type(self.pattern) is type(other.pattern) and self.pattern == other.pattern

    def __hash__(self):
        return hash((self.pattern, self.flags))

    def __repr__(self):
        flags = self.flags
        if isinstance(self.pattern, str) and flags & 292 == 32:
            flags -= 32
        names = ["re." + name for name, bit in _SHOWN if flags & bit]
        end = ", " + "|".join(names) if names else ""
        return f"re.compile({repr(self.pattern)[:200]}{end})"

_SHOWN = [
    ("IGNORECASE", 2), ("LOCALE", 4), ("MULTILINE", 8), ("DOTALL", 16), ("UNICODE", 32), ("VERBOSE", 64), ("DEBUG", 128),
    ("ASCII", 256),
]

# Goes on from the first four matches.
def _matches(pattern, found):
    most = 4
    while True:
        for one in found:
            yield Match(pattern, one)
        if len(found) < most:
            return
        if most < 256:
            most *= 2
        found = regex_after(found[-1], most)

_cache = {}

def compile(pattern, flags=0):
    if isinstance(pattern, Pattern):
        if flags:
            raise ValueError("cannot process flags argument with a compiled pattern")
        return pattern
    key = (pattern, flags)
    found = _cache.get(key)
    if found is None:
        if not isinstance(pattern, (str, bytes)):
            raise TypeError("first argument must be string or compiled pattern")
        found = Pattern(pattern, flags)
        _cache[key] = found
    return found

def match(pattern, string, flags=0):
    return compile(pattern, flags).match(string)

prefixmatch = match

def fullmatch(pattern, string, flags=0):
    return compile(pattern, flags).fullmatch(string)

def search(pattern, string, flags=0):
    return compile(pattern, flags).search(string)

def findall(pattern, string, flags=0):
    return compile(pattern, flags).findall(string)

def finditer(pattern, string, flags=0):
    return compile(pattern, flags).finditer(string)

def split(pattern, string, maxsplit=0, flags=0):
    return compile(pattern, flags).split(string, maxsplit)

def sub(pattern, repl, string, count=0, flags=0):
    return compile(pattern, flags).sub(repl, string, count)

def subn(pattern, repl, string, count=0, flags=0):
    return compile(pattern, flags).subn(repl, string, count)

def escape(pattern):
    return regex_escape(pattern)

def purge():
    _cache.clear()

class Scanner:
    def __init__(self, lexicon, flags=0):
        self.lexicon = lexicon
        self._actions = {}
        parts = []
        group = 1
        for phrase, action in lexicon:
            self._actions[group] = action
            parts.append(f"({phrase})")
            group += compile(phrase, flags).groups + 1
        self.scanner = compile("|".join(parts), flags)

    def scan(self, string):
        result = []
        i = 0
        while True:
            m = self.scanner.match(string, i)
            if m is None:
                break
            j = m.end()
            if i == j:
                break
            action = self._actions[m.lastindex]
            if callable(action):
                self.match = m
                action = action(self, m.group())
            if action is not None:
                result.append(action)
            i = j
        return result, string[i:]
