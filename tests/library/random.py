import random
r = random.Random(5); print(r.randbytes(5), r.getrandbits(100), r.getrandbits(64), r.randbytes(8), r.getrandbits(40))
print([round(r.gammavariate(a, 2.0), 9) for a in (0.5, 1.0, 3.0)], round(r.betavariate(2, 3), 9))
random.seed(1); print(random.randbytes(3), random.randrange(10), random.choice("abc"), random.uniform(1, 2))
