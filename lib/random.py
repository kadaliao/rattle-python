from os import urandom as _urandom
from _rt import random_new, random_seed, random_float, random_bits, random_bytes, random_state, random_restore
from _rt import log as _log, sqrt as _sqrt, exp as _exp, cos as _cos, sin as _sin
from math import floor as _floor

_TWOPI = 6.283185307179586
_NV_MAGIC = 1.7155277699214135

class Random:
    def __init__(self, x=None):
        self._which = random_new()
        self.gauss_next = None
        random_seed(self._which, _number(x))

    def seed(self, a=None, version=2):
        random_seed(self._which, _number(a))
        self.gauss_next = None

    def getstate(self):
        return (3, random_state(self._which), self.gauss_next)

    def setstate(self, state):
        random_restore(self._which, state[1])
        self.gauss_next = state[2]

    def random(self):
        return random_float(self._which)

    def getrandbits(self, k):
        if k > 63:
            return int.from_bytes(random_bytes(self._which, k), "little")
        return random_bits(self._which, k)

    def randbytes(self, n):
        return random_bytes(self._which, n * 8)

    def _randbelow(self, n):
        k = n.bit_length()
        r = random_bits(self._which, k)
        while r >= n:
            r = random_bits(self._which, k)
        return r

    def randrange(self, start, stop=None, step=1):
        if stop is None:
            if start <= 0:
                raise ValueError("empty range for randrange()")
            return self._randbelow(start)
        width = stop - start
        if step == 1:
            if width <= 0:
                raise ValueError(f"empty range in randrange({start}, {stop})")
            return start + self._randbelow(width)
        if step > 0:
            n = (width + step - 1) // step
        elif step < 0:
            n = (width + step + 1) // step
        else:
            raise ValueError("zero step for randrange()")
        if n <= 0:
            raise ValueError(f"empty range in randrange({start}, {stop}, {step})")
        return start + step * self._randbelow(n)

    def randint(self, a, b):
        if b < a:
            raise ValueError(f"empty range in randint({a}, {b})")
        return a + self._randbelow(b - a + 1)

    def uniform(self, a, b):
        return a + (b - a) * random_float(self._which)

    def triangular(self, low=0.0, high=1.0, mode=None):
        u = random_float(self._which)
        c = 0.5 if mode is None else (mode - low) / (high - low)
        if u > c:
            u = 1.0 - u
            c = 1.0 - c
            low, high = high, low
        return low + (high - low) * _sqrt(u * c)

    def normalvariate(self, mu=0.0, sigma=1.0):
        while True:
            u1 = random_float(self._which)
            u2 = 1.0 - random_float(self._which)
            z = _NV_MAGIC * (u1 - 0.5) / u2
            zz = z * z / 4.0
            if zz <= -_log(u2):
                break
        return mu + z * sigma

    def gauss(self, mu=0.0, sigma=1.0):
        z = self.gauss_next
        self.gauss_next = None
        if z is None:
            x2pi = random_float(self._which) * _TWOPI
            g2rad = _sqrt(-2.0 * _log(1.0 - random_float(self._which)))
            z = _cos(x2pi) * g2rad
            self.gauss_next = _sin(x2pi) * g2rad
        return mu + z * sigma

    def lognormvariate(self, mu=0.0, sigma=1.0):
        return _exp(self.normalvariate(mu, sigma))

    def expovariate(self, lambd=1.0):
        return -_log(1.0 - random_float(self._which)) / lambd

    def paretovariate(self, alpha):
        u = 1.0 - random_float(self._which)
        return u ** (-1.0 / alpha)

    def weibullvariate(self, alpha, beta):
        u = 1.0 - random_float(self._which)
        return alpha * (-_log(u)) ** (1.0 / beta)

    def gammavariate(self, alpha, beta):
        if alpha <= 0.0 or beta <= 0.0:
            raise ValueError("gammavariate: alpha and beta must be > 0.0")
        if alpha > 1.0:
            ainv = _sqrt(2.0 * alpha - 1.0)
            bbb = alpha - 1.3862943611198906
            ccc = alpha + ainv
            while True:
                u1 = random_float(self._which)
                if not 1e-7 < u1 < 0.9999999:
                    continue
                u2 = 1.0 - random_float(self._which)
                v = _log(u1 / (1.0 - u1)) / ainv
                x = alpha * _exp(v)
                z = u1 * u1 * u2
                r = bbb + ccc * v - x
                if r + 2.504077396776274 - 4.5 * z >= 0.0 or r >= _log(z):
                    return x * beta
        elif alpha == 1.0:
            return -_log(1.0 - random_float(self._which)) * beta
        while True:
            u = random_float(self._which)
            b = (2.718281828459045 + alpha) / 2.718281828459045
            p = b * u
            if p <= 1.0:
                x = p ** (1.0 / alpha)
            else:
                x = -_log((b - p) / alpha)
            u1 = random_float(self._which)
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
                return [population[_floor(random_float(self._which) * n)] for i in range(k)]
            cum_weights = []
            total = 0
            for w in weights:
                total += w
                cum_weights.append(total)
        total = cum_weights[-1] + 0.0
        out = []
        for i in range(k):
            x = random_float(self._which) * total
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

    def sample(self, population, k):
        n = len(population)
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

def _number(x):
    if x is None:
        return None
    if isinstance(x, int):
        return abs(x)
    return hash(x) & 0xFFFFFFFFFFFFFFF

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

def sample(population, k):
    return _inst.sample(population, k)

def randbytes(n):
    return _inst.randbytes(n)

def gammavariate(alpha, beta):
    return _inst.gammavariate(alpha, beta)

def betavariate(alpha, beta):
    return _inst.betavariate(alpha, beta)

class SystemRandom:
    # Takes all from the system's source of randomness.
    def __init__(self, x=None):
        pass

    def seed(self, *args, **kwds):
        return None

    def getstate(self, *args, **kwds):
        raise NotImplementedError("System entropy source does not have state.")

    def setstate(self, *args, **kwds):
        raise NotImplementedError("System entropy source does not have state.")

    def getrandbits(self, k):
        if k < 0:
            raise ValueError("number of bits must be non-negative")
        size = (k + 7) // 8
        return int.from_bytes(_urandom(size), "big") >> (size * 8 - k)

    def randbytes(self, n):
        return _urandom(n)

    def random(self):
        return (int.from_bytes(_urandom(7), "big") >> 3) * 2.0 ** -53

    def _randbelow(self, n):
        k = n.bit_length()
        r = self.getrandbits(k)
        while r >= n:
            r = self.getrandbits(k)
        return r

    def randrange(self, start, stop=None, step=1):
        choices = range(start) if stop is None else range(start, stop, step)
        if len(choices) == 0:
            raise ValueError(f"empty range for randrange()")
        return choices[self._randbelow(len(choices))]

    def randint(self, a, b):
        return self.randrange(a, b + 1)

    def uniform(self, a, b):
        return a + (b - a) * self.random()

    def choice(self, seq):
        if not len(seq):
            raise IndexError("Cannot choose from an empty sequence")
        return seq[self._randbelow(len(seq))]

    def shuffle(self, x):
        for i in reversed(range(1, len(x))):
            j = self._randbelow(i + 1)
            x[i], x[j] = x[j], x[i]

    def choices(self, population, weights=None, *, cum_weights=None, k=1):
        return Random(int.from_bytes(_urandom(8), "big")).choices(population, weights, cum_weights=cum_weights, k=k)

    def sample(self, population, k):
        items = list(population)
        if not 0 <= k <= len(items):
            raise ValueError("Sample larger than population or is negative")
        out = []
        for i in range(k):
            j = self._randbelow(len(items))
            out.append(items[j])
            items[j] = items[-1]
            items.pop()
        return out
