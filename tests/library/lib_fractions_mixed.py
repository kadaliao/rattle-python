from fractions import Fraction
import math

state = 12345
def rnd(limit):
    global state
    state = (state * 1103515245 + 12345) % 2147483648
    return (state >> 8) % limit

def number():
    size = rnd(7)
    n = Fraction(rnd(1000) - 500)
    ten = Fraction(8000000)
    for _ in range(size):
        n = n * ten + rnd(8000000)
    return n.numerator

def value():
    while True:
        d = number()
        if d:
            return Fraction(number(), d)

def main():
    digest = 0
    for i in range(6000):
        a, b = value(), value()
        if rnd(4) == 0:
            b = a + Fraction(1, rnd(1000) + 1)
        out = [a + b, a - b, a * b, a < b, a == b, hash(a), float(a), round(a), round(b, rnd(5)), math.floor(a), math.ceil(b), a.limit_denominator(1 + rnd(100000))]
        if b:
            out += [a / b, a // b, a % b, divmod(b, abs(b) + 1), b ** (rnd(7) - 3)]
        out += [format(a, ".%df" % rnd(30)), format(b, ".%de" % rnd(30)), format(b, "#.%dg" % rnd(30)), format(a, ",.%d%%" % rnd(10)), Fraction(str(a)), a > float(b), a <= rnd(5)]
        text = " ".join(str(x) for x in out)
        for x in out:
            digest = (digest * 31 + hash(x) % 1000003) % 1000000007 if not isinstance(x, str) else digest
        if i % 200 == 0:
            print(i, digest, text)
    print(digest)
main()
