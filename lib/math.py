from _rt import (sqrt, exp, expm1, log_base, log2, log10, log1p, sin, cos, tan, asin, acos, atan, atan2, sinh, cosh, tanh,
                 asinh, acosh, atanh, cbrt, fabs, degrees, radians, fmod, copysign, ldexp, fsum, gamma, lgamma, erf, erfc)
from _rt import log as _log, hypot2, fpow, isclose as _isclose, isqrt as _isqrt, isqrt_big, floor_float, ceil_float, trunc_float
from _rt import frexp_part, frexp_exp, gcd2

pi = 3.141592653589793
e = 2.718281828459045
tau = 6.283185307179586
inf = 1e400
nan = inf - inf
pow = fpow

def log(x, base=None):
    if base is None:
        return _log(x)
    return log_base(x, base)

def floor(x):
    if isinstance(x, float):
        return floor_float(x)
    if isinstance(x, int):
        return x
    if hasattr(type(x), "__floor__"):
        return x.__floor__()
    return floor_float(x)

def ceil(x):
    if isinstance(x, float):
        return ceil_float(x)
    if isinstance(x, int):
        return x
    if hasattr(type(x), "__ceil__"):
        return x.__ceil__()
    return ceil_float(x)

def trunc(x):
    if isinstance(x, float):
        return trunc_float(x)
    if isinstance(x, int):
        return x
    if hasattr(type(x), "__trunc__"):
        return x.__trunc__()
    raise TypeError(f"type {type(x).__name__} doesn't define __trunc__ method")

def isnan(x):
    return x != x

def isinf(x):
    return x == inf or x == -inf

def isfinite(x):
    return x - x == 0

def isclose(a, b, *, rel_tol=1e-09, abs_tol=0.0):
    return _isclose(a, b, rel_tol, abs_tol)

def isqrt(n):
    if isinstance(n, int):
        return _isqrt(n)
    return isqrt_big(n)

def hypot(*xs):
    if len(xs) == 2:
        return hypot2(xs[0], xs[1])
    return sqrt(fsum([x * x for x in xs]))

def dist(p, q):
    return sqrt(fsum([(a - b) * (a - b) for a, b in zip(p, q)]))

def frexp(x):
    return (frexp_part(x), frexp_exp(x))

def modf(x):
    if isinf(x):
        return (copysign(0.0, x), x)
    whole = x - fmod(x, 1.0)
    return (copysign(x - whole, x), copysign(whole, x))

def gcd(*xs):
    out = 0
    for x in xs:
        out = gcd2(out, x)
    return out

def lcm(*xs):
    out = 1
    for x in xs:
        if x == 0:
            return 0
        out = abs(out * x) // gcd2(out, x)
    return out

def factorial(n):
    if n < 0:
        raise ValueError("factorial() not defined for negative values")
    out = 1
    for i in range(2, n + 1):
        out *= i
    return out

def comb(n, k):
    if n < 0 or k < 0:
        raise ValueError("n must be a non-negative integer" if n < 0 else "k must be a non-negative integer")
    if k > n:
        return 0
    k = min(k, n - k)
    out = 1
    for i in range(k):
        out = out * (n - i) // (i + 1)
    return out

def perm(n, k=None):
    if k is None:
        return factorial(n)
    if k > n:
        return 0
    out = 1
    for i in range(k):
        out *= n - i
    return out

def prod(xs, *, start=1):
    for x in xs:
        start = start * x
    return start

def sumprod(p, q):
    return sum(a * b for a, b in zip(p, q, strict=True))

def fma(x, y, z, /):
    x, y, z = float(x), float(y), float(z)
    if isinf(x) or isinf(y) or isnan(x) or isnan(y) or isnan(z):
        r = x * y + z
        if isnan(r) and not (isnan(x) or isnan(y) or isnan(z)):
            raise ValueError("invalid operation in fma")
        return r
    if isinf(z):
        return z
    if x == 0.0 or y == 0.0:
        return x * y + z
    a, b = x.as_integer_ratio()
    c, d = y.as_integer_ratio()
    e, f = z.as_integer_ratio()
    top = a * c * f + e * b * d
    if top == 0:
        return 0.0
    try:
        r = top / (b * d * f)
    except OverflowError:
        raise OverflowError("overflow in fma")
    return r if r != 0.0 else copysign(0.0, 1.0 if top > 0 else -1.0)

def ulp(x, /):
    x = fabs(x)
    if isnan(x) or isinf(x):
        return x
    if x == 0.0:
        return 5e-324
    return ldexp(1.0, max(frexp(x)[1] - 53, -1074))

def _next(x, up):
    if x == 0.0:
        return 5e-324 if up else -5e-324
    if (x > 0.0) == up:
        return x + copysign(ulp(x), x) if not isinf(x) else x
    if isinf(x):
        return copysign(1.7976931348623157e308, x)
    # Just below a power of two, the numbers are twice as close.
    m, e = frexp(fabs(x))
    step = ldexp(1.0, max(e - (54 if m == 0.5 else 53), -1074))
    return x - copysign(step, x)

def nextafter(x, y, /, *, steps=None):
    x, y = float(x), float(y)
    if steps is not None and steps < 0:
        raise ValueError("steps must be a non-negative integer")
    if isnan(x) or isnan(y):
        return x + y
    for _ in range(1 if steps is None else steps):
        if x == y:
            return y
        x = _next(x, y > x)
    return x

def exp2(x, /):
    x = float(x)
    if isinf(x) or isnan(x):
        return 2.0 ** x
    if x >= 1024.0:
        raise OverflowError("math range error")
    return 2.0 ** x

def remainder(x, y, /):
    x, y = float(x), float(y)
    if isnan(x) or isnan(y):
        return x + y
    if isinf(x) or y == 0.0:
        raise ValueError("math domain error")
    if isinf(y):
        return x
    a, b = fabs(x), fabs(y)
    m = fmod(a, b)
    c = b - m
    if m < c:
        r = m
    elif m > c:
        r = -c
    else:
        r = m - 2.0 * fmod(0.5 * (a - m), b)
    return copysign(1.0, x) * r
