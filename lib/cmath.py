"""The functions of cmath, after CPython's Modules/cmathmodule.c"""
import math as _m
from math import copysign as _copysign, fabs as _fabs, hypot as _hypot, isfinite as _finite, ldexp as _ldexp

pi = 3.141592653589793
e = 2.718281828459045
tau = 6.283185307179586
inf = float("inf")
nan = float("nan")
infj = complex(0.0, inf)
nanj = complex(0.0, nan)

_LARGE = 1.7976931348623157e308 / 4.0
_SQRT_LARGE = 6.703903964971298e153
_LOG_LARGE = 708.3964185322641
_SQRT_MIN = 1.4916681462400413e-154
_MIN = 2.2250738585072014e-308
_LN2 = 0.6931471805599453
_LN10 = 2.302585092994046

# What the functions give for infinities and for nan. The rows are the real parts -inf, negative, -0.0, 0.0,
# positive, inf and nan, and the columns are the same for the imaginary parts. _E is an error.
_I, _N, _P, _P12, _P14, _P34 = inf, nan, pi, pi / 2, pi / 4, 3 * pi / 4
_E = (None, None)

_acos_special = [
    [(_P34, _I), (_P, _I), (_P, _I), (_P, -_I), (_P, -_I), (_P34, -_I), (_N, _I)],
    [(_P12, _I), None, None, None, None, (_P12, -_I), (_N, _N)],
    [(_P12, _I), None, None, None, None, (_P12, -_I), (_P12, _N)],
    [(_P12, _I), None, None, None, None, (_P12, -_I), (_P12, _N)],
    [(_P12, _I), None, None, None, None, (_P12, -_I), (_N, _N)],
    [(_P14, _I), (0.0, _I), (0.0, _I), (0.0, -_I), (0.0, -_I), (_P14, -_I), (_N, _I)],
    [(_N, _I), (_N, _N), (_N, _N), (_N, _N), (_N, _N), (_N, -_I), (_N, _N)],
]
_acosh_special = [
    [(_I, -_P34), (_I, -_P), (_I, -_P), (_I, _P), (_I, _P), (_I, _P34), (_I, _N)],
    [(_I, -_P12), None, None, None, None, (_I, _P12), (_N, _N)],
    [(_I, -_P12), None, None, None, None, (_I, _P12), (_N, _N)],
    [(_I, -_P12), None, None, None, None, (_I, _P12), (_N, _N)],
    [(_I, -_P12), None, None, None, None, (_I, _P12), (_N, _N)],
    [(_I, -_P14), (_I, -0.0), (_I, -0.0), (_I, 0.0), (_I, 0.0), (_I, _P14), (_I, _N)],
    [(_I, _N), (_N, _N), (_N, _N), (_N, _N), (_N, _N), (_I, _N), (_N, _N)],
]
_asin_special = [
    [(-_P14, -_I), (-_P12, -_I), (-_P12, -_I), (-_P12, _I), (-_P12, _I), (-_P14, _I), (_N, -_I)],
    [(-0.0, -_I), None, None, None, None, (-0.0, _I), (_N, _N)],
    [(-0.0, -_I), None, None, None, None, (-0.0, _I), (-0.0, _N)],
    [(0.0, -_I), None, None, None, None, (0.0, _I), (0.0, _N)],
    [(0.0, -_I), None, None, None, None, (0.0, _I), (_N, _N)],
    [(_P14, -_I), (_P12, -_I), (_P12, -_I), (_P12, _I), (_P12, _I), (_P14, _I), (_N, -_I)],
    [(_N, -_I), (_N, _N), (_N, _N), (_N, _N), (_N, _N), (_N, _I), (_N, _N)],
]
_asinh_special = [
    [(-_I, -_P14), (-_I, -0.0), (-_I, -0.0), (-_I, 0.0), (-_I, 0.0), (-_I, _P14), (-_I, _N)],
    [(-_I, -_P12), None, None, None, None, (-_I, _P12), (_N, _N)],
    [(-_I, -_P12), None, None, None, None, (-_I, _P12), (_N, _N)],
    [(_I, -_P12), None, None, None, None, (_I, _P12), (_N, _N)],
    [(_I, -_P12), None, None, None, None, (_I, _P12), (_N, _N)],
    [(_I, -_P14), (_I, -0.0), (_I, -0.0), (_I, 0.0), (_I, 0.0), (_I, _P14), (_I, _N)],
    [(_I, _N), (_N, _N), (_N, -0.0), (_N, 0.0), (_N, _N), (_I, _N), (_N, _N)],
]
_atan_special = [
    [(-_P12, -0.0), (-_P12, -0.0), (-_P12, -0.0), (-_P12, 0.0), (-_P12, 0.0), (-_P12, 0.0), (-_P12, -0.0)],
    [(-_P12, -0.0), None, None, None, None, (-_P12, 0.0), (_N, _N)],
    [(-_P12, -0.0), None, None, None, None, (-_P12, 0.0), (_N, _N)],
    [(_P12, -0.0), None, None, None, None, (_P12, 0.0), (_N, _N)],
    [(_P12, -0.0), None, None, None, None, (_P12, 0.0), (_N, _N)],
    [(_P12, -0.0), (_P12, -0.0), (_P12, -0.0), (_P12, 0.0), (_P12, 0.0), (_P12, 0.0), (_P12, -0.0)],
    [(_N, -0.0), (_N, _N), (_N, -0.0), (_N, 0.0), (_N, _N), (_N, 0.0), (_N, _N)],
]
_atanh_special = [
    [(-0.0, -_P12), (-0.0, -_P12), (-0.0, -_P12), (-0.0, _P12), (-0.0, _P12), (-0.0, _P12), (-0.0, _N)],
    [(-0.0, -_P12), None, None, None, None, (-0.0, _P12), (_N, _N)],
    [(-0.0, -_P12), None, None, None, None, (-0.0, _P12), (-0.0, _N)],
    [(0.0, -_P12), None, None, None, None, (0.0, _P12), (0.0, _N)],
    [(0.0, -_P12), None, None, None, None, (0.0, _P12), (_N, _N)],
    [(0.0, -_P12), (0.0, -_P12), (0.0, -_P12), (0.0, _P12), (0.0, _P12), (0.0, _P12), (0.0, _N)],
    [(0.0, -_P12), (_N, _N), (_N, _N), (_N, _N), (_N, _N), (0.0, _P12), (_N, _N)],
]
_cos_special = [
    [_E, _E, _E, _E, _E, _E, (_N, _N)],
    [(_I, -_I), None, None, None, None, (_I, _I), (_N, _N)],
    [(_I, -0.0), None, None, None, None, (_I, 0.0), (_N, 0.0)],
    [(_I, 0.0), None, None, None, None, (_I, -0.0), (_N, 0.0)],
    [(_I, _I), None, None, None, None, (_I, -_I), (_N, _N)],
    [_E, _E, _E, _E, _E, _E, (_N, _N)],
    [(_I, _N), (_N, _N), (_N, 0.0), (_N, 0.0), (_N, _N), (_I, _N), (_N, _N)],
]
_cosh_special = [
    [_E, (_I, _I), (_I, 0.0), (_I, -0.0), (_I, -_I), _E, (_I, _N)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, None, None, None, None, _E, (_N, 0.0)],
    [_E, None, None, None, None, _E, (_N, 0.0)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, (_I, -_I), (_I, -0.0), (_I, 0.0), (_I, _I), _E, (_I, _N)],
    [(_N, _N), (_N, _N), (_N, 0.0), (_N, 0.0), (_N, _N), (_N, _N), (_N, _N)],
]
_exp_special = [
    [(0.0, 0.0), (0.0, -0.0), (0.0, -0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0), (0.0, 0.0)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, (_I, -_I), (_I, -0.0), (_I, 0.0), (_I, _I), _E, (_I, _N)],
    [(_N, _N), (_N, _N), (_N, -0.0), (_N, 0.0), (_N, _N), (_N, _N), (_N, _N)],
]
_log_special = [
    [(_I, -_P34), (_I, -_P), (_I, -_P), (_I, _P), (_I, _P), (_I, _P34), (_I, _N)],
    [(_I, -_P12), None, None, None, None, (_I, _P12), (_N, _N)],
    [(_I, -_P12), None, None, None, None, (_I, _P12), (_N, _N)],
    [(_I, -_P12), None, None, None, None, (_I, _P12), (_N, _N)],
    [(_I, -_P12), None, None, None, None, (_I, _P12), (_N, _N)],
    [(_I, -_P14), (_I, -0.0), (_I, -0.0), (_I, 0.0), (_I, 0.0), (_I, _P14), (_I, _N)],
    [(_I, _N), (_N, _N), (_N, _N), (_N, _N), (_N, _N), (_I, _N), (_N, _N)],
]
_sin_special = [
    [_E, _E, _E, _E, _E, _E, (_N, _N)],
    [(-_I, -_I), None, None, None, None, (-_I, _I), (_N, _N)],
    [(-0.0, -_I), None, None, None, None, (-0.0, _I), (-0.0, _N)],
    [(0.0, -_I), None, None, None, None, (0.0, _I), (0.0, _N)],
    [(_I, -_I), None, None, None, None, (_I, _I), (_N, _N)],
    [_E, _E, _E, _E, _E, _E, (_N, _N)],
    [(_N, -_I), (_N, _N), (_N, -0.0), (_N, -0.0), (_N, _N), (_N, -_I), (_N, _N)],
]
_sinh_special = [
    [_E, (-_I, -_I), (-_I, -0.0), (-_I, 0.0), (-_I, _I), _E, (_I, _N)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, None, None, None, None, _E, (0.0, _N)],
    [_E, None, None, None, None, _E, (0.0, _N)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, (_I, -_I), (_I, -0.0), (_I, 0.0), (_I, _I), _E, (_I, _N)],
    [(_N, _N), (_N, _N), (_N, -0.0), (_N, 0.0), (_N, _N), (_N, _N), (_N, _N)],
]
_sqrt_special = [
    [(_I, -_I), (0.0, -_I), (0.0, -_I), (0.0, _I), (0.0, _I), (_I, _I), (_N, _I)],
    [(_I, -_I), None, None, None, None, (_I, _I), (_N, _N)],
    [(_I, -_I), None, None, None, None, (_I, _I), (_N, _N)],
    [(_I, -_I), None, None, None, None, (_I, _I), (_N, _N)],
    [(_I, -_I), None, None, None, None, (_I, _I), (_N, _N)],
    [(_I, -_I), (_I, -0.0), (_I, -0.0), (_I, 0.0), (_I, 0.0), (_I, _I), (_I, _N)],
    [(_I, -_I), (_N, _N), (_N, _N), (_N, _N), (_N, _N), (_I, _I), (_N, _N)],
]
_tan_special = [
    [(0.0, -1.0), _E, _E, _E, _E, (0.0, 1.0), (_N, _N)],
    [(-0.0, -1.0), None, None, None, None, (-0.0, 1.0), (_N, _N)],
    [(-0.0, -1.0), None, None, None, None, (-0.0, 1.0), (-0.0, _N)],
    [(0.0, -1.0), None, None, None, None, (0.0, 1.0), (0.0, _N)],
    [(0.0, -1.0), None, None, None, None, (0.0, 1.0), (_N, _N)],
    [(0.0, -1.0), _E, _E, _E, _E, (0.0, 1.0), (_N, _N)],
    [(0.0, -1.0), (_N, _N), (_N, _N), (_N, _N), (_N, _N), (0.0, 1.0), (_N, _N)],
]
_tanh_special = [
    [(-1.0, 0.0), (-1.0, -0.0), (-1.0, -0.0), (-1.0, 0.0), (-1.0, 0.0), (-1.0, 0.0), (-1.0, 0.0)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [_E, None, None, None, None, _E, (_N, _N)],
    [(1.0, 0.0), (1.0, -0.0), (1.0, -0.0), (1.0, 0.0), (1.0, 0.0), (1.0, 0.0), (1.0, 0.0)],
    [(_N, _N), (_N, _N), (_N, -0.0), (_N, 0.0), (_N, _N), (_N, _N), (_N, _N)],
]

def _place(x: float) -> int:
    if x != x:
        return 6
    if _copysign(1.0, x) < 0.0:
        return 0 if x == -inf else 2 if x == 0.0 else 1
    return 5 if x == inf else 3 if x == 0.0 else 4

def _special(table, x: float, y: float):
    found = table[_place(x)][_place(y)]
    if found[0] is None:
        raise ValueError("math domain error")
    return complex(found[0], found[1])

def _c(z) -> complex:
    if type(z) is complex:
        return z
    if isinstance(z, (str, bytes)) or not isinstance(z, (int, float, complex)) and not (
            hasattr(z, "__complex__") or hasattr(z, "__float__") or hasattr(z, "__index__")):
        raise TypeError(f"must be real number, not {type(z).__name__}")
    return complex(z)

def _check(x: float, y: float) -> complex:
    if x - x != 0.0 or y - y != 0.0:
        raise OverflowError("math range error")
    return complex(x, y)

def sqrt(z, /):
    """Return the square root of z."""
    z = _c(z)
    x, y = z.real, z.imag
    if not (_finite(x) and _finite(y)):
        return _special(_sqrt_special, x, y)
    if x == 0.0 and y == 0.0:
        return complex(0.0, y)
    ax, ay = _fabs(x), _fabs(y)
    if ax < _MIN and ay < _MIN:
        ax = _ldexp(ax, 53)
        s = _ldexp(_m.sqrt(ax + _hypot(ax, _ldexp(ay, 53))), -27)
    else:
        ax /= 8.0
        s = 2.0 * _m.sqrt(ax + _hypot(ax, ay / 8.0))
    d = ay / (2.0 * s)
    if x >= 0.0:
        return complex(s, _copysign(d, y))
    return complex(d, _copysign(s, y))

def acos(z, /):
    """Return the arc cosine of z."""
    z = _c(z)
    x, y = z.real, z.imag
    if not (_finite(x) and _finite(y)):
        return _special(_acos_special, x, y)
    if _fabs(x) > _LARGE or _fabs(y) > _LARGE:
        real = _m.atan2(_fabs(y), x)
        if x < 0.0:
            return complex(real, -_copysign(_m.log(_hypot(x / 2.0, y / 2.0)) + _LN2 * 2.0, y))
        return complex(real, _copysign(_m.log(_hypot(x / 2.0, y / 2.0)) + _LN2 * 2.0, -y))
    s1 = sqrt(complex(1.0 - x, -y))
    s2 = sqrt(complex(1.0 + x, y))
    return complex(2.0 * _m.atan2(s1.real, s2.real), _m.asinh(s2.real * s1.imag - s2.imag * s1.real))

def acosh(z, /):
    """Return the inverse hyperbolic cosine of z."""
    z = _c(z)
    x, y = z.real, z.imag
    if not (_finite(x) and _finite(y)):
        return _special(_acosh_special, x, y)
    if _fabs(x) > _LARGE or _fabs(y) > _LARGE:
        return complex(_m.log(_hypot(x / 2.0, y / 2.0)) + _LN2 * 2.0, _m.atan2(y, x))
    s1 = sqrt(complex(x - 1.0, y))
    s2 = sqrt(complex(x + 1.0, y))
    return complex(_m.asinh(s1.real * s2.real + s1.imag * s2.imag), 2.0 * _m.atan2(s1.imag, s2.real))

def asin(z, /):
    """Return the arc sine of z."""
    z = _c(z)
    r = asinh(complex(-z.imag, z.real))
    return complex(r.imag, -r.real)

def asinh(z, /):
    """Return the inverse hyperbolic sine of z."""
    z = _c(z)
    x, y = z.real, z.imag
    if not (_finite(x) and _finite(y)):
        return _special(_asinh_special, x, y)
    if _fabs(x) > _LARGE or _fabs(y) > _LARGE:
        size = _m.log(_hypot(x / 2.0, y / 2.0)) + _LN2 * 2.0
        real = _copysign(size, x) if y >= 0.0 else -_copysign(size, -x)
        return complex(real, _m.atan2(y, _fabs(x)))
    s1 = sqrt(complex(1.0 + y, -x))
    s2 = sqrt(complex(1.0 - y, x))
    return complex(_m.asinh(s1.real * s2.imag - s2.real * s1.imag), _m.atan2(y, s1.real * s2.real - s1.imag * s2.imag))

def atan(z, /):
    """Return the arc tangent of z."""
    z = _c(z)
    r = atanh(complex(-z.imag, z.real))
    return complex(r.imag, -r.real)

def atanh(z, /):
    """Return the inverse hyperbolic tangent of z."""
    z = _c(z)
    x, y = z.real, z.imag
    if not (_finite(x) and _finite(y)):
        return _special(_atanh_special, x, y)
    if x < 0.0 or (x == 0.0 and _copysign(1.0, x) < 0.0):
        return -atanh(-z)
    ay = _fabs(y)
    if x > _SQRT_LARGE or ay > _SQRT_LARGE:
        h = _hypot(x / 2.0, y / 2.0)
        return complex(x / 4.0 / h / h, -_copysign(pi / 2.0, -y))
    if x == 1.0 and ay < _SQRT_MIN:
        if ay == 0.0:
            raise ValueError("math domain error")
        return complex(-_m.log(_m.sqrt(ay) / _m.sqrt(_hypot(ay, 2.0))), _copysign(_m.atan2(2.0, -ay) / 2.0, y))
    return complex(_m.log1p(4.0 * x / ((1.0 - x) * (1.0 - x) + ay * ay)) / 4.0,
                   -_m.atan2(-2.0 * y, (1.0 - x) * (1.0 + x) - ay * ay) / 2.0)

def cos(z, /):
    """Return the cosine of z."""
    z = _c(z)
    return cosh(complex(-z.imag, z.real))

def cosh(z, /):
    """Return the hyperbolic cosine of z."""
    z = _c(z)
    x, y = z.real, z.imag
    if not (_finite(x) and _finite(y)):
        if x - x != 0.0 and x == x and _finite(y) and y != 0.0:
            return complex(_copysign(inf, _m.cos(y)), _copysign(inf, _m.sin(y)) if x > 0.0 else -_copysign(inf, _m.sin(y)))
        return _special(_cosh_special, x, y)
    if _fabs(x) > _LOG_LARGE:
        less = x - _copysign(1.0, x)
        return _check(_m.cos(y) * _cosh(less) * e, _m.sin(y) * _sinh(less) * e)
    return _check(_m.cos(y) * _cosh(x), _m.sin(y) * _sinh(x))

def exp(z, /):
    """Return the exponential value e**z."""
    z = _c(z)
    x, y = z.real, z.imag
    if not (_finite(x) and _finite(y)):
        if x - x != 0.0 and x == x and _finite(y) and y != 0.0:
            if x > 0.0:
                return complex(_copysign(inf, _m.cos(y)), _copysign(inf, _m.sin(y)))
            return complex(_copysign(0.0, _m.cos(y)), _copysign(0.0, _m.sin(y)))
        return _special(_exp_special, x, y)
    if x > _LOG_LARGE:
        size = _exp(x - 1.0)
        return _check(size * _m.cos(y) * e, size * _m.sin(y) * e)
    size = _exp(x)
    return _check(size * _m.cos(y), size * _m.sin(y))

def _exp(x: float) -> float:
    return inf if x > 709.782712893384 else _m.exp(x)

def _cosh(x: float) -> float:
    return inf if _fabs(x) > 710.4758600739439 else _m.cosh(x)

def _sinh(x: float) -> float:
    return _copysign(inf, x) if _fabs(x) > 710.4758600739439 else _m.sinh(x)

def _log(z: complex) -> complex:
    x, y = z.real, z.imag
    if not (_finite(x) and _finite(y)):
        return _special(_log_special, x, y)
    ax, ay = _fabs(x), _fabs(y)
    if ax > _LARGE or ay > _LARGE:
        real = _m.log(_hypot(ax / 2.0, ay / 2.0)) + _LN2
    elif ax < _MIN and ay < _MIN:
        if ax == 0.0 and ay == 0.0:
            raise ValueError("math domain error")
        real = _m.log(_hypot(_ldexp(ax, 53), _ldexp(ay, 53))) - 53.0 * _LN2
    else:
        h = _hypot(ax, ay)
        if 0.71 <= h and h <= 1.73:
            most, least = (ax, ay) if ax > ay else (ay, ax)
            real = _m.log1p((most - 1.0) * (most + 1.0) + least * least) / 2.0
        else:
            real = _m.log(h)
    return complex(real, _m.atan2(y, x))

def log(z, base=None, /):
    """log(z[, base]) -> the logarithm of z to the given base."""
    out = _log(_c(z))
    if base is not None:
        under = _log(_c(base))
        if under == 0:
            raise ValueError("math domain error")
        return out / under
    return out

def log10(z, /):
    """Return the base-10 logarithm of z."""
    r = _log(_c(z))
    return complex(r.real / _LN10, r.imag / _LN10)

def sin(z, /):
    """Return the sine of z."""
    z = _c(z)
    r = sinh(complex(-z.imag, z.real))
    return complex(r.imag, -r.real)

def sinh(z, /):
    """Return the hyperbolic sine of z."""
    z = _c(z)
    x, y = z.real, z.imag
    if not (_finite(x) and _finite(y)):
        if x - x != 0.0 and x == x and _finite(y) and y != 0.0:
            return complex(_copysign(inf, _m.cos(y)) if x > 0.0 else -_copysign(inf, _m.cos(y)), _copysign(inf, _m.sin(y)))
        return _special(_sinh_special, x, y)
    if _fabs(x) > _LOG_LARGE:
        less = x - _copysign(1.0, x)
        return _check(_m.cos(y) * _sinh(less) * e, _m.sin(y) * _cosh(less) * e)
    return _check(_m.cos(y) * _sinh(x), _m.sin(y) * _cosh(x))

def tan(z, /):
    """Return the tangent of z."""
    z = _c(z)
    r = tanh(complex(-z.imag, z.real))
    return complex(r.imag, -r.real)

def tanh(z, /):
    """Return the hyperbolic tangent of z."""
    z = _c(z)
    x, y = z.real, z.imag
    if not (_finite(x) and _finite(y)):
        if x - x != 0.0 and x == x and _finite(y) and y != 0.0:
            return complex(_copysign(1.0, x), _copysign(0.0, 2.0 * _m.sin(y) * _m.cos(y)))
        return _special(_tanh_special, x, y)
    if _fabs(x) > _LOG_LARGE:
        return complex(_copysign(1.0, x), 4.0 * _m.sin(y) * _m.cos(y) * _exp(-2.0 * _fabs(x)))
    tx, ty = _m.tanh(x), _m.tan(y)
    cx = 1.0 / _m.cosh(x)
    txty = tx * ty
    under = 1.0 + txty * txty
    return complex(tx * (1.0 + ty * ty) / under, ((ty / under) * cx) * cx)

def phase(z, /):
    """Return argument, also known as the phase angle, of a complex."""
    z = _c(z)
    return _m.atan2(z.imag, z.real)

def polar(z, /):
    """Convert a complex from rectangular coordinates to polar coordinates."""
    z = _c(z)
    return abs(z), _m.atan2(z.imag, z.real)

def rect(r, phi, /):
    """Convert from polar coordinates to rectangular coordinates."""
    r, phi = float(r), float(phi)
    if not (_finite(r) and _finite(phi)):
        if r - r != 0.0 and r == r and _finite(phi) and phi != 0.0:
            if r > 0.0:
                return complex(_copysign(inf, _m.cos(phi)), _copysign(inf, _m.sin(phi)))
            return complex(-_copysign(inf, _m.cos(phi)), -_copysign(inf, _m.sin(phi)))
        if r == 0.0 and phi != phi:
            return complex(0.0, 0.0)
        if r != r:
            return complex(nan, 0.0 if phi == 0.0 else nan)
        if _finite(phi):
            return complex(r, _copysign(0.0, phi) if r > 0.0 else -_copysign(0.0, phi))
        if phi == phi:
            if r == 0.0:
                return complex(0.0, 0.0)
            raise ValueError("math domain error")
        return complex(inf if r - r != 0.0 else nan, nan)
    if phi == 0.0:
        return complex(r, r * phi)
    return complex(r * _m.cos(phi), r * _m.sin(phi))

def isfinite(z, /):
    """Return True if both the real and imaginary parts of z are finite, else False."""
    z = _c(z)
    return _finite(z.real) and _finite(z.imag)

def isnan(z, /):
    """Checks if the real or imaginary part of z not a number (NaN)."""
    z = _c(z)
    return z.real != z.real or z.imag != z.imag

def isinf(z, /):
    """Checks if the real or imaginary part of z is infinite."""
    z = _c(z)
    return _m.isinf(z.real) or _m.isinf(z.imag)

def isclose(a, b, *, rel_tol=1e-09, abs_tol=0.0):
    """Determine whether two complex numbers are close in value."""
    a, b = _c(a), _c(b)
    if rel_tol < 0.0 or abs_tol < 0.0:
        raise ValueError("tolerances must be non-negative")
    if a == b:
        return True
    if isinf(a) or isinf(b):
        return False
    diff = abs(a - b)
    return diff <= rel_tol * abs(b) or diff <= rel_tol * abs(a) or diff <= abs_tol
