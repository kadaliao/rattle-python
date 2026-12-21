from decimal import *
def check(prec, seed):
    with localcontext(prec=prec, Emax=MAX_EMAX, Emin=MIN_EMIN):
        x = Decimal(seed)
        a = x.sqrt()
        b = (x + 1).sqrt()
        out = [a, a * b, a / b, 1 / a, b / 3, (a * b) / b, a * 0 + 1 / b]
        with localcontext(prec=prec // 3):
            c = (x + 2).sqrt()
        out += [a / c, c / a, (a * c) / c]
        with localcontext(prec=2 * prec):
            p = (a * b) * Decimal(10) ** prec
            q = p // c if prec < 200 else (a * b).quantize(Decimal(10) ** (-prec // 2)) / c
            out += [p, q, (p * p) / (b * c), Decimal("9" * prec) * Decimal("9" * prec) / Decimal("9" * (prec // 2) + "8")]
        h = 0
        for v in out:
            h = (h * 31 + hash(v)) % 1000000007
        return h, str(sum(out))[:40], str(out[2])[-20:]
for prec in [30, 57, 100, 333, 700, 1000, 1500, 2222, 5000, 9999, 20000]:
    for seed in [2, 3, 5, 7, 99, 12345]:
        if prec < 6000 or seed == 2:
            print(prec, seed, *check(prec, seed))
