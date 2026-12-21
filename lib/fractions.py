from _rt import fraction_class

__all__ = ["Fraction"]

Fraction = fraction_class()

def _ten_to(k: int) -> object:
    ten: object = 10
    return ten ** k

# Rounding for format()

def _round_to(n, d, exponent: int):
    """The multiple of 10 ** exponent that is nearest to n / d, without the sign and the zeros"""
    n = abs(n)
    if exponent >= 0:
        d *= _ten_to(exponent)
    else:
        n *= _ten_to(-exponent)
    q, r = divmod(n, d)
    if r * 2 > d or r * 2 == d and q % 2 == 1:
        q += 1
    return q

def _round_figures(n, d, figures: int):
    """So many digits of n / d, and their exponent"""
    if n == 0:
        return n, 1 - figures
    top, bottom = str(abs(n)), str(d)
    exponent = len(top) - len(bottom) + (1 if bottom <= top else 0) - figures
    digits = _round_to(n, d, exponent)
    if len(str(digits)) > figures:
        return digits // 10, exponent + 1
    return digits, exponent

def _group(digits: str, sep: str) -> str:
    if not sep:
        return digits
    first = (len(digits) - 1) % 3 + 1
    parts = [digits[:first]]
    for i in range(first, len(digits), 3):
        parts.append(digits[i:i + 3])
    return sep.join(parts)

class _Spec:
    """A format specification, taken apart"""
    def __init__(self, spec: str):
        self.good = False
        self.fill = " "
        self.align = ""
        self.sign = ""
        self.no_minus_zero = False
        self.alternate = False
        self.zeros = False
        self.width = 0
        self.sep = ""
        self.precision = -1
        self.kind = ""
        i = 0
        if len(spec) > 1 and spec[1] in "<>=^":
            self.fill = spec[0]
            self.align = spec[1]
            i = 2
        elif spec and spec[0] in "<>=^":
            self.align = spec[0]
            i = 1
        spec += "\0"
        if spec[i] in "-+ ":
            if spec[i] != "-":
                self.sign = spec[i]
            i += 1
        if spec[i] == "z":
            self.no_minus_zero = True
            i += 1
        if spec[i] == "#":
            self.alternate = True
            i += 1
        if spec[i] == "0" and spec[i + 1] in "0123456789":
            self.zeros = True
            i += 1
        start = i
        while spec[i] in "0123456789":
            i += 1
        if i > start:
            if spec[start] == "0" and i > start + 1:
                return
            self.width = int(spec[start:i])
        if spec[i] in ",_":
            self.sep = spec[i]
            i += 1
        if spec[i] == ".":
            i += 1
            start = i
            while spec[i] in "0123456789":
                i += 1
            if i == start or spec[start] == "0" and i > start + 1:
                return
            self.precision = int(spec[start:i])
        if spec[i] in "eEfFgG%":
            self.kind = spec[i]
            i += 1
        elif self.no_minus_zero or self.zeros or self.precision >= 0:
            return
        self.good = spec[i:] == "\0" and not (self.align and self.zeros)

    def pad(self, sign: str, body: str) -> str:
        padding = self.fill * (self.width - len(sign) - len(body))
        if self.align == "<":
            return sign + body + padding
        if self.align == "=":
            return sign + padding + body
        if self.align == "^":
            half = len(padding) // 2
            return padding[:half] + sign + body + padding[half:]
        return padding + sign + body

def _format_plain(n, d, spec: _Spec) -> str:
    body = _group(str(abs(n)), spec.sep)
    if d > 1 or spec.alternate:
        body += "/" + _group(str(d), spec.sep)
    return spec.pad("-" if n < 0 else spec.sign, body)

def _format_float(n, d, spec: _Spec) -> str:
    kind = spec.kind
    precision = 6 if spec.precision < 0 else spec.precision
    suffix = ""
    if kind in "fF%":
        value = _round_to(n, d, -precision - 2 if kind == "%" else -precision)
        point = precision
        if kind == "%":
            suffix = "%"
    else:
        figures = max(precision, 1) if kind in "gG" else precision + 1
        value, exponent = _round_figures(n, d, figures)
        point = -exponent
        if kind in "eE" or exponent > 0 or exponent + figures <= -4:
            point = figures - 1
            exponent += point
            suffix = ("E" if kind in "EG" else "e") + ("-" if exponent < 0 else "+") + str(abs(exponent)).zfill(2)
    sign = "-" if n < 0 and not (spec.no_minus_zero and value == 0) else spec.sign
    digits = str(value).zfill(point + 1)
    cut = len(digits) - point
    whole, part = digits[:cut], digits[cut:]
    if kind in "gG" and not spec.alternate:
        part = part.rstrip("0")
    if part or spec.alternate:
        part = "." + part
    part += suffix
    if spec.zeros or spec.align == "=" and spec.fill == "0":
        room = spec.width - len(sign) - len(part)
        whole = whole.zfill(3 * room // 4 + 1 if spec.sep else room)
    return spec.pad(sign, _group(whole, spec.sep) + part)

def _format(self, format_spec):
    spec = _Spec(format_spec)
    if not spec.good:
        raise ValueError("Invalid format specifier %r for object of type %r" % (format_spec, type(self).__name__))
    if spec.kind:
        return _format_float(self.numerator, self.denominator, spec)
    return _format_plain(self.numerator, self.denominator, spec)

def _limit_denominator(self, max_denominator: object = 1000000):
    """The closest fraction whose denominator is at most max_denominator"""
    if max_denominator < 1:
        raise ValueError("max_denominator should be at least 1")
    n, d = self.numerator, self.denominator
    if d <= max_denominator:
        return Fraction(self)
    # The convergents of the continued fraction
    p0: object = 0
    q0: object = 1
    p1: object = 1
    q1: object = 0
    while True:
        a = n // d
        q2 = q0 + a * q1
        if q2 > max_denominator:
            break
        p0, q0, p1, q1 = p1, q1, p0 + a * p1, q2
        n, d = d, n - a * d
    k = (max_denominator - q0) // q1
    if 2 * d * (q0 + k * q1) <= self.denominator:
        return Fraction(p1, q1)
    return Fraction(p0 + k * p1, q0 + k * q1)

Fraction.__format__ = _format
Fraction.limit_denominator = _limit_denominator
