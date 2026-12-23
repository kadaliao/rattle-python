from _rt import json_error_class, json_loads_with, json_scan

class JSONDecodeError(ValueError):
    def __init__(self, msg, doc, pos):
        lineno = doc.count("\n", 0, pos) + 1
        colno = pos - doc.rfind("\n", 0, pos)
        ValueError.__init__(self, "%s: line %d column %d (char %d)" % (msg, lineno, colno, pos))
        self.msg = msg
        self.doc = doc
        self.pos = pos
        self.lineno = lineno
        self.colno = colno

json_error_class(JSONDecodeError)

# The string that starts before `end`, and the place after it
def scanstring(s, end, strict=True, /):
    if end < 1 or end > len(s):
        raise ValueError("end is out of bounds")
    # What is there may be past its quote.
    text, at = json_scan('"' + s[end:], 0, (None, None, None, None, None), strict)
    return text, at + end - 1

class JSONDecoder:
    def __init__(self, *, object_hook=None, parse_float=None, parse_int=None, parse_constant=None, strict=True,
                 object_pairs_hook=None):
        self.object_hook = object_hook
        self.parse_float = parse_float
        self.parse_int = parse_int
        self.parse_constant = parse_constant
        self.strict = strict
        self.object_pairs_hook = object_pairs_hook

    def _hooks(self):
        return (self.object_hook, self.object_pairs_hook, self.parse_float, self.parse_int, self.parse_constant)

    def decode(self, s):
        return json_loads_with(s, self._hooks(), self.strict)

    def raw_decode(self, s, idx=0):
        return json_scan(s, idx, self._hooks(), self.strict)
