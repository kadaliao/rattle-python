from os import urandom as _urandom
from _rt import is_big, needs_index, random_new, random_seed, random_float, random_bits, random_bytes, random_state, random_restore
from _rt import log as _log, sqrt as _sqrt, exp as _exp, cos as _cos, sin as _sin
from _rt import hash_start as _hash_start, hash_digest as _hash_digest
from math import floor as _floor, ceil as _ceil, acos as _acos, lgamma as _lgamma, fabs as _fabs, log2 as _log2, isfinite as _isfinite
from math import pi as _pi, e as _e
from operator import index as _index
from itertools import accumulate as _accumulate, repeat as _repeat
from collections.abc import Sequence as _Sequence

__all__ = [
    "Random", "SystemRandom", "betavariate", "binomialvariate", "choice", "choices", "expovariate", "gammavariate", "gauss",
    "getrandbits", "getstate", "lognormvariate", "normalvariate", "paretovariate", "randbytes", "randint", "random",
    "randrange", "sample", "seed", "setstate", "shuffle", "triangular", "uniform", "vonmisesvariate", "weibullvariate",
]

TWOPI = 6.283185307179586
NV_MAGICCONST = 1.7155277699214135
LOG4 = 1.3862943611198906
SG_MAGICCONST = 2.504077396776274
BPF = 53
RECIP_BPF = 2.0 ** -53

class Random:
    VERSION = 3

    def __init__(self, x=None):
        self._which = random_new()
        self.gauss_next = None
        self.seed(x)

    def seed(self, a=None, version=2):
        random_seed(self._which, None if a is None else _number(a, version))
        self.gauss_next = None

    def getstate(self):
        return (3, tuple(random_state(self._which)), self.gauss_next)

    def setstate(self, state):
        version = state[0]
        if version != 2 and version != 3:
            raise ValueError(f"state with version {version} passed to Random.setstate() of version 3")
        _, internal, self.gauss_next = state
        if version == 2:
            try:
                internal = tuple(x % (2 ** 32) for x in internal)
            except ValueError as e:
                raise TypeError from e
        if not isinstance(internal, tuple):
            raise TypeError("state vector must be a tuple")
        if len(internal) != 625:
            raise ValueError("state vector is the wrong size")
        for x in internal:
            if x < 0:
                raise OverflowError("can't convert negative int to unsigned")
        if internal[624] > 624:
            raise ValueError("invalid state")
        random_restore(self._which, list(internal))

    def __getstate__(self):
        return self.getstate()

    def __setstate__(self, state):
        self.setstate(state)

    def __reduce__(self):
        return self.__class__, (), self.getstate()

    def random(self):
        return random_float(self._which)

    def getrandbits(self, k):
        k = _index(k)
        if k < 0:
            raise ValueError("number of bits must be non-negative")
        if k > 63:
            return int.from_bytes(random_bytes(self._which, k), "little")
        return random_bits(self._which, k)

    def randbytes(self, n):
        if n < 0:
            raise ValueError("number of bits must be non-negative")
        return random_bytes(self._which, n * 8)

    def _randbelow(self, n):
        if is_big(n):
            return self._randbelow_with_getrandbits(n)
        k = n.bit_length()
        r = random_bits(self._which, k)
        while r >= n:
            r = random_bits(self._which, k)
        return r

    def _randbelow_with_getrandbits(self, n):
        k = n.bit_length()
        r = self.getrandbits(k)
        while r >= n:
            r = self.getrandbits(k)
        return r

    def _randbelow_without_getrandbits(self, n, maxsize=9007199254740992):
        random = self.random
        if n >= maxsize:
            from warnings import warn
            warn("Underlying random() generator does not supply \n"
                 "enough bits to choose from a population range this large.\n"
                 "To remove the range limitation, add a getrandbits() method.")
            return _floor(random() * n)
        rem = maxsize % n
        limit = (maxsize - rem) / maxsize   # int(limit * maxsize) % n == 0
        r = random()
        while r >= limit:
            r = random()
        return _floor(r * maxsize) % n

    def randrange(self, start, stop=None, step=1):
        first = _index(start) if needs_index(start) else start
        if stop is None:
            if step != 1:
                raise TypeError("Missing a non-None stop argument")
            if first <= 0:
                raise ValueError("empty range for randrange()")
            return self._randbelow(first)
        width = (_index(stop) if needs_index(stop) else stop) - first
        if needs_index(step):
            step = _index(step)
        if step == 1:
            if width <= 0:
                raise ValueError(f"empty range in randrange({start}, {stop})")
            return first + self._randbelow(width)
        if step > 0:
            n = (width + step - 1) // step
        elif step < 0:
            n = (width + step + 1) // step
        else:
            raise ValueError("zero step for randrange()")
        if n <= 0:
            raise ValueError(f"empty range in randrange({start}, {stop}, {step})")
        return first + step * self._randbelow(n)

    def randint(self, a, b):
        return self.randrange(a, b + 1)

    def uniform(self, a, b):
        return a + (b - a) * self.random()

    def triangular(self, low=0.0, high=1.0, mode=None):
        u = self.random()
        try:
            c = 0.5 if mode is None else (mode - low) / (high - low)
        except ZeroDivisionError:
            return low
        if u > c:
            u = 1.0 - u
            c = 1.0 - c
            low, high = high, low
        return low + (high - low) * _sqrt(u * c)

    def normalvariate(self, mu=0.0, sigma=1.0):
        while True:
            u1 = self.random()
            u2 = 1.0 - self.random()
            z = NV_MAGICCONST * (u1 - 0.5) / u2
            zz = z * z / 4.0
            if zz <= -_log(u2):
                break
        return mu + z * sigma

    def gauss(self, mu=0.0, sigma=1.0):
        z = self.gauss_next
        self.gauss_next = None
        if z is None:
            x2pi = self.random() * TWOPI
            g2rad = _sqrt(-2.0 * _log(1.0 - self.random()))
            z = _cos(x2pi) * g2rad
            self.gauss_next = _sin(x2pi) * g2rad
        return mu + z * sigma

    def lognormvariate(self, mu=0.0, sigma=1.0):
        return _exp(self.normalvariate(mu, sigma))

    def expovariate(self, lambd=1.0):
        return -_log(1.0 - self.random()) / lambd

    def vonmisesvariate(self, mu, kappa):
        if kappa <= 1e-6:
            return TWOPI * self.random()
        s = 0.5 / kappa
        r = s + _sqrt(1.0 + s * s)
        while True:
            u1 = self.random()
            z = _cos(_pi * u1)
            d = z / (r + z)
            u2 = self.random()
            if u2 < 1.0 - d * d or u2 <= (1.0 - d) * _exp(d):
                break
        q = 1.0 / r
        f = (q + z) / (1.0 + q * z)
        u3 = self.random()
        if u3 > 0.5:
            theta = (mu + _acos(f)) % TWOPI
        else:
            theta = (mu - _acos(f)) % TWOPI
        return theta

    def paretovariate(self, alpha):
        u = 1.0 - self.random()
        return u ** (-1.0 / alpha)

    def weibullvariate(self, alpha, beta):
        u = 1.0 - self.random()
        return alpha * (-_log(u)) ** (1.0 / beta)

    def gammavariate(self, alpha, beta):
        if alpha <= 0.0 or beta <= 0.0:
            raise ValueError("gammavariate: alpha and beta must be > 0.0")
        if alpha > 1.0:
            ainv = _sqrt(2.0 * alpha - 1.0)
            bbb = alpha - 1.3862943611198906
            ccc = alpha + ainv
            while True:
                u1 = self.random()
                if not 1e-7 < u1 < 0.9999999:
                    continue
                u2 = 1.0 - self.random()
                v = _log(u1 / (1.0 - u1)) / ainv
                x = alpha * _exp(v)
                z = u1 * u1 * u2
                r = bbb + ccc * v - x
                if r + 2.504077396776274 - 4.5 * z >= 0.0 or r >= _log(z):
                    return x * beta
        elif alpha == 1.0:
            return -_log(1.0 - self.random()) * beta
        while True:
            u = self.random()
            b = (2.718281828459045 + alpha) / 2.718281828459045
            p = b * u
            if p <= 1.0:
                x = p ** (1.0 / alpha)
            else:
                x = -_log((b - p) / alpha)
            u1 = self.random()
            if p > 1.0:
                if u1 <= x ** (alpha - 1.0):
                    return x * beta
            elif u1 <= _exp(-x):
                return x * beta

    def betavariate(self, alpha, beta):
        y = self.gammavariate(alpha, 1.0)
        if y:
            return y / (y + self.gammavariate(beta, 1.0))
        return 0.0

    def binomialvariate(self, n=1, p=0.5):
        if n < 0:
            raise ValueError("n must be non-negative")
        if p <= 0.0 or p >= 1.0:
            if p == 0.0:
                return 0
            if p == 1.0:
                return n
            raise ValueError("p must be in the range 0.0 <= p <= 1.0")
        if n == 1:
            return _index(self.random() < p)
        if p > 0.5:
            return n - self.binomialvariate(n, 1.0 - p)
        if n * p < 10.0:
            x = y = 0
            c = _log2(1.0 - p)
            if not c:
                return x
            while True:
                try:
                    y += _floor(_log2(self.random()) / c) + 1
                except ValueError:
                    continue
                if y > n:
                    return x
                x += 1
        assert n*p >= 10.0 and p <= 0.5
        setup_complete = False
        spq = _sqrt(n * p * (1.0 - p))  # Standard deviation of the distribution
        b = 1.15 + 2.53 * spq
        a = -0.0873 + 0.0248 * b + 0.01 * p
        c = n * p + 0.5
        vr = 0.92 - 4.2 / b
        while True:
            u = self.random()
            u -= 0.5
            us = 0.5 - _fabs(u)
            try:
                k = _floor((2.0 * a / us + b) * u + c)
            except ZeroDivisionError:
                continue
            if k < 0 or k > n:
                continue
            v = self.random()
            if us >= 0.07 and v <= vr:
                return k
            if not setup_complete:
                alpha = (2.83 + 5.1 / b) * spq
                lpq = _log(p / (1.0 - p))
                m = _floor((n + 1) * p)         # Mode of the distribution
                h = _lgamma(m + 1) + _lgamma(n - m + 1)
                setup_complete = True           # Only needs to be done once
            v *= alpha / (a / (us * us) + b)
            if _log(v) <= h - _lgamma(k + 1) - _lgamma(n - k + 1) + (k - m) * lpq:
                return k

    def choice(self, seq):
        if len(seq) == 0:
            raise IndexError("Cannot choose from an empty sequence")
        return seq[self._randbelow(len(seq))]

    def shuffle(self, x):
        for i in range(len(x) - 1, 0, -1):
            j = self._randbelow(i + 1)
            x[i], x[j] = x[j], x[i]

    def choices(self, population, weights=None, *, cum_weights=None, k=1):
        n = len(population)
        if cum_weights is None:
            if weights is None:
                return [population[_floor(self.random() * n)] for i in range(k)]
            if isinstance(weights, int):
                raise TypeError(f"The number of choices must be a keyword argument: k={weights!r}")
            cum_weights = []
            total = 0
            for w in weights:
                total += w
                cum_weights.append(total)
        elif weights is not None:
            raise TypeError("Cannot specify both weights and cumulative weights")
        if len(cum_weights) != n:
            raise ValueError("The number of weights does not match the population")
        total = cum_weights[-1] + 0.0
        if total <= 0.0:
            raise ValueError("Total of weights must be greater than zero")
        if not _isfinite(total):
            raise ValueError("Total of weights must be finite")
        out = []
        for i in range(k):
            x = self.random() * total
            lo = 0
            hi = n - 1
            while lo < hi:
                mid = (lo + hi) // 2
                if x < cum_weights[mid]:
                    hi = mid
                else:
                    lo = mid + 1
            out.append(population[lo])
        return out

    def sample(self, population, k, *, counts=None):
        if not isinstance(population, _Sequence):
            raise TypeError("Population must be a sequence.  For dicts or sets, use sorted(d).")
        n = len(population)
        if counts is not None:
            sums = list(_accumulate(counts))
            if len(sums) != n:
                raise ValueError("The number of counts does not match the population")
            total = sums.pop() if sums else 0
            if not isinstance(total, int):
                raise TypeError("Counts must be integers")
            if total < 0:
                raise ValueError("Counts must be non-negative")
            return [population[_place(sums, s)] for s in self.sample(range(total), k=k)]
        if k < 0 or k > n:
            raise ValueError("Sample larger than population or is negative")
        result = []
        setsize = 21
        if k > 5:
            size = 4
            while size < k * 3:
                size *= 4
            setsize += size
        if n <= setsize:
            pool = [x for x in population]
            for i in range(k):
                j = self._randbelow(n - i)
                result.append(pool[j])
                pool[j] = pool[n - i - 1]
        else:
            selected = set()
            for i in range(k):
                j = self._randbelow(n)
                while j in selected:
                    j = self._randbelow(n)
                selected.add(j)
                result.append(population[j])
        return result

def _place(sums, s):
    lo = 0
    hi = len(sums)
    while lo < hi:
        mid = (lo + hi) // 2
        if s < sums[mid]:
            hi = mid
        else:
            lo = mid + 1
    return lo

def _number(a, version):
    if isinstance(a, int):
        return abs(a)
    if version == 1 and isinstance(a, (str, bytes)):
        text = a.decode("latin-1") if isinstance(a, bytes) else a
        x: object = ord(text[0]) << 7 if text else 0
        for c in text:
            x = ((1000003 * x) ^ ord(c)) & 0xFFFFFFFFFFFFFFFF
        return x ^ len(text)
    if version == 2 and isinstance(a, (str, bytes, bytearray)):
        data = a.encode() if isinstance(a, str) else bytes(a)
        return int.from_bytes(data + _hash_digest("sha512", _hash_start("sha512", data)), "big")
    if not isinstance(a, (float, str, bytes, bytearray)):
        raise TypeError("The only supported seed types are:\nNone, int, float, str, bytes, and bytearray.")
    x = hash(a)
    return x if x >= 0 else x + 2 ** 64

_inst = Random()

def seed(a=None, version=2):
    _inst.seed(a, version)

def getstate():
    return _inst.getstate()

def setstate(state):
    _inst.setstate(state)

def random():
    return _inst.random()

def getrandbits(k):
    return _inst.getrandbits(k)

def randrange(start, stop=None, step=1):
    return _inst.randrange(start, stop, step)

def randint(a, b):
    return _inst.randint(a, b)

def uniform(a, b):
    return _inst.uniform(a, b)

def triangular(low=0.0, high=1.0, mode=None):
    return _inst.triangular(low, high, mode)

def normalvariate(mu=0.0, sigma=1.0):
    return _inst.normalvariate(mu, sigma)

def gauss(mu=0.0, sigma=1.0):
    return _inst.gauss(mu, sigma)

def lognormvariate(mu=0.0, sigma=1.0):
    return _inst.lognormvariate(mu, sigma)

def expovariate(lambd=1.0):
    return _inst.expovariate(lambd)

def paretovariate(alpha):
    return _inst.paretovariate(alpha)

def weibullvariate(alpha, beta):
    return _inst.weibullvariate(alpha, beta)

def choice(seq):
    return _inst.choice(seq)

def shuffle(x):
    _inst.shuffle(x)

def choices(population, weights=None, *, cum_weights=None, k=1):
    return _inst.choices(population, weights, cum_weights=cum_weights, k=k)

def sample(population, k, *, counts=None):
    return _inst.sample(population, k, counts=counts)

def randbytes(n):
    return _inst.randbytes(n)

def gammavariate(alpha, beta):
    return _inst.gammavariate(alpha, beta)

def betavariate(alpha, beta):
    return _inst.betavariate(alpha, beta)

def vonmisesvariate(mu, kappa):
    return _inst.vonmisesvariate(mu, kappa)

def binomialvariate(n=1, p=0.5):
    return _inst.binomialvariate(n, p)

class SystemRandom(Random):
    def _randbelow(self, n):
        return self._randbelow_with_getrandbits(n)

    # Takes all from the system's source of randomness.
    def random(self):
        return (int.from_bytes(_urandom(7), "big") >> 3) * RECIP_BPF

    def getrandbits(self, k):
        if k < 0:
            raise ValueError("number of bits must be non-negative")
        size = (k + 7) // 8
        return int.from_bytes(_urandom(size), "big") >> (size * 8 - k)

    def randbytes(self, n):
        return _urandom(n)

    def seed(self, *args, **kwds):
        return None

    def getstate(self, *args, **kwds):
        raise NotImplementedError("System entropy source does not have state.")

    def setstate(self, *args, **kwds):
        raise NotImplementedError("System entropy source does not have state.")
