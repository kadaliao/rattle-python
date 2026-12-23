from _rt import stat_sums, stat_root, stat_products, normal_inverse, decimal_part
from math import erf, exp, fabs, fsum, hypot, log, sqrt, tau
import math

__all__ = ["NormalDist", "StatisticsError", "correlation", "covariance", "fmean", "geometric_mean", "harmonic_mean",
           "kde", "kde_random", "linear_regression", "mean", "median", "median_grouped", "median_high", "median_low", "mode", "multimode",
           "pstdev", "pvariance", "quantiles", "stdev", "variance"]

_Decimal = decimal_part("Decimal")
_SQRT2 = sqrt(2.0)

class StatisticsError(ValueError):
    pass

# The sums are exact: stat_sums() adds up fractions, and only the result becomes a float again.

def _convert(value, kind):
    """The value as a number of the type of the data"""
    if type(value) is kind:
        return value
    if issubclass(kind, int) and value.denominator != 1:
        return float(value)
    if issubclass(kind, _Decimal) and hasattr(value, "denominator"):
        return kind(value.numerator) / kind(value.denominator)
    return kind(value)

def _spread(data, center):
    """The type, the sum of the squared distances from the mean or another center, that center, and the count"""
    if center is not None:
        kind, total, _, n = stat_sums([(x - center) * (x - center) for x in data], False)
        return kind, total, center, n
    kind, total, squares, n = stat_sums(data, True)
    if n == 0 or not hasattr(total, "denominator"):
        return kind, total, total, n
    return kind, (n * squares - total * total) / n, total / n, n

def _root(value, kind):
    if not hasattr(value, "denominator"):
        raise ValueError("inf or nan encountered in data")
    if issubclass(kind, _Decimal):
        return _decimal_root(value.numerator, value.denominator)
    return stat_root(value)

def _decimal_root(n: object, m: object):
    """The square root of n / m, rounded correctly"""
    if n == 0:
        return _Decimal("0.0")
    root = (_Decimal(n) / _Decimal(m)).sqrt()
    a, b = root.as_integer_ratio()
    # Whether n / m is beyond the middle between the root and a neighbour of it
    plus = root.next_plus()
    c, d = plus.as_integer_ratio()
    if 4 * n * (b * d) * (b * d) > m * (b * c + d * a) * (b * c + d * a):
        return plus
    minus = root.next_minus()
    c, d = minus.as_integer_ratio()
    if 4 * n * (b * d) * (b * d) < m * (b * c + d * a) * (b * c + d * a):
        return minus
    return root

# Averages

def mean(data):
    kind, total, _, n = stat_sums(data, False)
    if n < 1:
        raise StatisticsError("mean requires at least one data point")
    return _convert(total / n, kind)

def fmean(data, weights=None):
    if weights is None:
        xs = data if hasattr(data, "__len__") else list(data)
        total = fsum(xs)
        if not len(xs):
            raise StatisticsError("fmean requires at least one data point")
        return total / len(xs)
    xs = list(data)
    ws = list(weights)
    if len(xs) != len(ws):
        raise StatisticsError("data and weights must be the same length")
    total = stat_products(xs, ws)
    weight = fsum(ws)
    if not weight:
        raise StatisticsError("sum of weights must be non-zero")
    return total / weight

def geometric_mean(data) -> float:
    logs: list[float] = []
    zero = False
    n = 0
    for x in data:
        n += 1
        if x > 0.0 or x != x:
            logs.append(log(x))
        elif x == 0.0:
            zero = True
        else:
            raise StatisticsError("No negative inputs allowed", x)
    if not n:
        raise StatisticsError("Must have a non-empty dataset")
    total = fsum(logs)
    if total != total:
        return math.nan
    if zero:
        return math.nan if total == math.inf else 0.0
    return exp(total / n)

def _is_real(x):
    return isinstance(x, (int, float, _Decimal)) or hasattr(x, "denominator")

def harmonic_mean(data, weights=None):
    negative = "harmonic mean does not support negative values"
    xs = list(data)
    n = len(xs)
    if n < 1:
        raise StatisticsError("harmonic_mean requires at least one data point")
    if n == 1 and weights is None:
        if not _is_real(xs[0]):
            raise TypeError("unsupported type")
        if xs[0] < 0:
            raise StatisticsError(negative)
        return xs[0]
    weight: object = n
    if weights is None:
        ws: list[object] = [1] * n
    else:
        ws = list(weights)
        if len(ws) != n:
            raise StatisticsError("Number of weights does not match data size")
        for w in ws:
            if w < 0:
                raise StatisticsError(negative)
        weight = stat_sums(ws, False)[1]
    parts: list[object] = []
    for i in range(n):
        if xs[i] < 0:
            raise StatisticsError(negative)
        if not ws[i]:
            parts.append(0)
        elif not xs[i]:
            return 0
        else:
            parts.append(ws[i] / xs[i])
    kind, total, _, _ = stat_sums(parts, False)
    if total <= 0:
        raise StatisticsError("Weighted sum must be positive")
    return _convert(weight / total, kind)

# Order

def _sorted(data):
    xs = sorted(data)
    if not xs:
        raise StatisticsError("no median for empty data")
    return xs

def median(data):
    xs = _sorted(data)
    i = len(xs) // 2
    return xs[i] if len(xs) % 2 == 1 else (xs[i - 1] + xs[i]) / 2

def median_low(data):
    xs = _sorted(data)
    return xs[(len(xs) - 1) // 2]

def median_high(data):
    xs = _sorted(data)
    return xs[len(xs) // 2]

def median_grouped(data, interval=1.0):
    xs = _sorted(data)
    n = len(xs)
    middle = xs[n // 2]
    below = 0
    same = 0
    for x in xs:
        if x < middle:
            below += 1
        elif x == middle:
            same += 1
        else:
            break
    try:
        width, center = float(interval), float(middle)
    except ValueError:
        raise TypeError("Value cannot be converted to a float")
    return center - width / 2.0 + width * (n / 2 - below) / same

def _counts(data):
    counts: dict[object, int] = {}
    for x in data:
        counts[x] = counts.get(x, 0) + 1
    return counts

def mode(data):
    counts = _counts(data)
    if not counts:
        raise StatisticsError("no mode for empty data")
    most = max(counts.values())
    for x, count in counts.items():
        if count == most:
            return x

def multimode(data):
    counts = _counts(data)
    if not counts:
        return []
    most = max(counts.values())
    return [x for x, count in counts.items() if count == most]

def quantiles(data, *, n=4, method="exclusive"):
    if n < 1:
        raise StatisticsError("n must be at least 1")
    xs = sorted(data)
    size = len(xs)
    if size < 2:
        if size == 1:
            return xs * (n - 1)
        raise StatisticsError("must have at least one data point")
    out = []
    if method == "inclusive":
        for i in range(1, n):
            j, delta = divmod(i * (size - 1), n)
            out.append((xs[j] * (n - delta) + xs[j + 1] * delta) / n)
        return out
    if method == "exclusive":
        for i in range(1, n):
            j = min(max(i * (size + 1) // n, 1), size - 1)
            delta = i * (size + 1) - j * n
            out.append((xs[j - 1] * (n - delta) + xs[j] * delta) / n)
        return out
    raise ValueError(f"Unknown method: {method!r}")

# Spread

def variance(data, xbar=None):
    kind, total, _, n = _spread(data, xbar)
    if n < 2:
        raise StatisticsError("variance requires at least two data points")
    return _convert(total / (n - 1), kind)

def pvariance(data, mu=None):
    kind, total, _, n = _spread(data, mu)
    if n < 1:
        raise StatisticsError("pvariance requires at least one data point")
    return _convert(total / n, kind)

def stdev(data, xbar=None):
    kind, total, _, n = _spread(data, xbar)
    if n < 2:
        raise StatisticsError("stdev requires at least two data points")
    return _root(total / (n - 1), kind)

def pstdev(data, mu=None):
    kind, total, _, n = _spread(data, mu)
    if n < 1:
        raise StatisticsError("pstdev requires at least one data point")
    return _root(total / n, kind)

# Two variables

def _ranks(data, start) -> list[float]:
    """The place of each item in the order, where equal ones share the average of their places"""
    xs = list(data)
    order = sorted(range(len(xs)), key=lambda i: xs[i])
    out = [0.0] * len(xs)
    i = 0
    while i < len(order):
        j = i + 1
        while j < len(order) and xs[order[j]] == xs[order[i]]:
            j += 1
        for k in range(i, j):
            out[order[k]] = start + i + (j - i - 1) / 2
        i = j
    return out

def _root_of_product(x: float, y: float) -> float:
    root = sqrt(x * y)
    if root - root != 0.0:
        if root == math.inf and x != math.inf and y != math.inf:
            return _root_of_product(x * 2.0 ** -512, y * 2.0 ** -512) / 2.0 ** -512
        return root
    if not root:
        if x and y:
            return _root_of_product(x * 2.0 ** 537, y * 2.0 ** 537) / 2.0 ** 537
        return root
    return root + float(stat_products([x, root], [y, -root])) / (2.0 * root)

def _check_pairs(name: str, x, y) -> int:
    n = len(x)
    if len(y) != n:
        raise StatisticsError(name + " requires that both inputs have same number of data points")
    if n < 2:
        raise StatisticsError(name + " requires at least two data points")
    return n

def _centered(data, n: int):
    center = fsum(data) / n
    return [x - center for x in data], center

def covariance(x, y, /):
    n = _check_pairs("covariance", x, y)
    return stat_products(_centered(x, n)[0], _centered(y, n)[0]) / (n - 1)

def correlation(x, y, /, *, method="linear"):
    n = _check_pairs("correlation", x, y)
    if method == "ranked":
        xs: object = _ranks(x, (n - 1) / -2)
        ys: object = _ranks(y, (n - 1) / -2)
    elif method == "linear":
        xs = _centered(x, n)[0]
        ys = _centered(y, n)[0]
    else:
        raise ValueError(f"Unknown method: {method!r}")
    root = _root_of_product(float(stat_products(xs, xs)), float(stat_products(ys, ys)))
    if not root:
        raise StatisticsError("at least one of the inputs is constant")
    return stat_products(xs, ys) / root

class LinearRegression(tuple):
    __slots__ = ()
    _fields = ("slope", "intercept")

    def __new__(cls, slope, intercept):
        return tuple.__new__(cls, (slope, intercept))

    @property
    def slope(self):
        return self[0]

    @property
    def intercept(self):
        return self[1]

    def _asdict(self):
        return {"slope": self[0], "intercept": self[1]}

    def _replace(self, slope=None, intercept=None):
        return LinearRegression(self[0] if slope is None else slope, self[1] if intercept is None else intercept)

    def __repr__(self):
        return f"LinearRegression(slope={self[0]!r}, intercept={self[1]!r})"

def linear_regression(x, y, /, *, proportional=False):
    n = _check_pairs("linear regression", x, y)
    if proportional:
        xx = stat_products(x, x)
        if not xx:
            raise StatisticsError("x is constant")
        return LinearRegression((stat_products(x, y) + 0.0) / xx, 0.0)
    xs, xbar = _centered(x, n)
    ys, ybar = _centered(y, n)
    xx = stat_products(xs, xs)
    if not xx:
        raise StatisticsError("x is constant")
    slope = (stat_products(xs, ys) + 0.0) / xx
    return LinearRegression(slope, ybar - slope * xbar)

# The normal distribution

class NormalDist:
    """A normal distribution"""
    __slots__ = ("_mu", "_sigma")

    def __init__(self, mu=0.0, sigma=1.0):
        if sigma < 0.0:
            raise StatisticsError("sigma must be non-negative")
        self._mu = float(mu)
        self._sigma = float(sigma)

    @classmethod
    def from_samples(cls, data):
        kind, total, center, n = _spread(data, None)
        if n < 2:
            raise StatisticsError("stdev requires at least two data points")
        if not hasattr(total, "denominator"):
            return cls(float(center), float(center) / float(total))
        return cls(float(center), stat_root(total / (n - 1)))

    def samples(self, n, *, seed=None):
        import random
        rnd = random.Random(seed)
        out = []
        for _ in range(n):
            out.append(normal_inverse(random.random() if seed is None else rnd.random(), self._mu, self._sigma))
        return out

    def pdf(self, x):
        spread = self._sigma * self._sigma
        if not spread:
            raise StatisticsError("pdf() not defined when sigma is zero")
        gap = x - self._mu
        return exp(gap * gap / (-2.0 * spread)) / sqrt(tau * spread)

    def cdf(self, x):
        if not self._sigma:
            raise StatisticsError("cdf() not defined when sigma is zero")
        return 0.5 * (1.0 + erf((x - self._mu) / (self._sigma * _SQRT2)))

    def inv_cdf(self, p):
        if p <= 0.0 or p >= 1.0:
            raise StatisticsError("p must be in the range 0.0 < p < 1.0")
        return normal_inverse(p, self._mu, self._sigma)

    def quantiles(self, n=4):
        return [self.inv_cdf(i / n) for i in range(1, n)]

    def overlap(self, other):
        """How much of the two distributions lies under both curves"""
        if not isinstance(other, NormalDist):
            raise TypeError("Expected another NormalDist instance")
        a, b = self, other
        if (b._sigma, b._mu) < (a._sigma, a._mu):
            a, b = b, a
        u, v = a._sigma * a._sigma, b._sigma * b._sigma
        if not u or not v:
            raise StatisticsError("overlap() not defined when sigma is zero")
        dv = v - u
        dm = fabs(b._mu - a._mu)
        if not dv:
            return 1.0 - erf(dm / (2.0 * a._sigma * _SQRT2))
        # The curves meet at two places.
        middle = a._mu * v - b._mu * u
        side = a._sigma * b._sigma * sqrt(dm * dm + dv * log(v / u))
        x1 = (middle + side) / dv
        x2 = (middle - side) / dv
        return 1.0 - (fabs(b.cdf(x1) - a.cdf(x1)) + fabs(b.cdf(x2) - a.cdf(x2)))

    def zscore(self, x):
        if not self._sigma:
            raise StatisticsError("zscore() not defined when sigma is zero")
        return (x - self._mu) / self._sigma

    @property
    def mean(self):
        return self._mu

    @property
    def median(self):
        return self._mu

    @property
    def mode(self):
        return self._mu

    @property
    def stdev(self):
        return self._sigma

    @property
    def variance(self):
        return self._sigma * self._sigma

    def __add__(self, other):
        if isinstance(other, NormalDist):
            return NormalDist(self._mu + other._mu, hypot(self._sigma, other._sigma))
        return NormalDist(self._mu + other, self._sigma)

    def __radd__(self, other):
        return self + other

    def __sub__(self, other):
        if isinstance(other, NormalDist):
            return NormalDist(self._mu - other._mu, hypot(self._sigma, other._sigma))
        return NormalDist(self._mu - other, self._sigma)

    def __rsub__(self, other):
        return -(self - other)

    def __mul__(self, other):
        return NormalDist(self._mu * other, self._sigma * fabs(other))

    def __rmul__(self, other):
        return self * other

    def __truediv__(self, other):
        return NormalDist(self._mu / other, self._sigma / fabs(other))

    def __pos__(self):
        return NormalDist(self._mu, self._sigma)

    def __neg__(self):
        return NormalDist(-self._mu, self._sigma)

    def __eq__(self, other):
        if not isinstance(other, NormalDist):
            return NotImplemented
        return self._mu == other._mu and self._sigma == other._sigma

    def __hash__(self):
        return hash((self._mu, self._sigma))

    def __repr__(self):
        return f"{type(self).__name__}(mu={self._mu!r}, sigma={self._sigma!r})"

# What few programs use
from _pystatistics import (
    _coerce, _decimal_sqrt_of_frac, _exact_ratio, _fail_neg, _float_sqrt_of_frac, _integer_sqrt_of_frac_rto, _isfinite, _kernel_invcdfs,
    _normal_dist_inv_cdf, _rank, _sqrtprod, _ss, _sum, kde, kde_random)
