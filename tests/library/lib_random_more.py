import random, copy, pickle
random.seed(42)
print(random.random(), random.randint(1, 100), random.choice([1, 2, 3]), random.getrandbits(100), random.getrandbits(40), random.randbytes(5))
x = list(range(10))
random.shuffle(x)
print(x)
for s in ("abc", b"xyz", bytearray(b"q"), 2.5, -7, 2**80, None, 0):
    random.seed(s)
    if s is not None: print(s, random.random(), random.randrange(10**30), random.randrange(5, 100, 7))
for s in ("abc", b"xyz", ""):
    random.seed(s, 1); print(random.random())
random.seed(3)
print(random.sample(range(1000), 5), random.sample(["a", "b"], counts=[3, 4], k=5), random.choices("abc", [1, 2, 3], k=4), random.choices("abc", cum_weights=[1, 2, 9], k=4))
print(random.vonmisesvariate(1.0, 2.0), random.binomialvariate(100, 0.3), random.binomialvariate(5, 0.7), random.triangular(1, 2, 1.5), random.gauss(), random.gammavariate(2, 3), random.betavariate(1, 2), random.expovariate(2), random.paretovariate(3), random.weibullvariate(1, 2), random.lognormvariate(0, 1), random.normalvariate(1, 2))
r = random.Random(5)
q = copy.deepcopy(r)
print(r.random() == q.random(), pickle.loads(pickle.dumps(r)).random() == r.random(), r.random() == r.random())
st = random.getstate()
a = random.random()
random.setstate(st)
print(a == random.random(), len(st), len(st[1]), type(st[1]))
class R(random.Random):
    def random(self): return 0.25
print(R().uniform(1, 2), R().random(), isinstance(random.SystemRandom(), random.Random), 0 <= random.SystemRandom().randrange(10) < 10)
import statistics as s
print(s._sum([1, 2.5]), s._exact_ratio(0.5), s._coerce(int, float), s.kde([1.0, 2.0, 5.0], h=1.5)(2.0), s.fmean([1, 2], weights=[3, 4]))
from email.mime.image import MIMEImage
print(MIMEImage(b"\x89PNG\r\n\x1a\nabc").get_content_type())
import io, _pyio
print(io.StringIO.__module__, _pyio.BufferedRandom(io.BytesIO(b"abc")).read(2))
