from _rt import random_new, random_seed, random_float, random_bits, random_state, random_restore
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
        return random_bits(self._which, k)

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
