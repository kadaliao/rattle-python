# Telephone billing as in the telco benchmark, with numbers that the program makes itself
from decimal import ROUND_HALF_EVEN, ROUND_DOWN, Decimal, getcontext, Context

def numbers(count):
    seed = 12345
    out = []
    for i in range(count):
        seed = (seed * 1103515245 + 12345) % 2147483648
        out.append(seed % 60000)
    return out

def bench_telco(data, rate, twodig, banker, basictax, disttax):
    getcontext().rounding = ROUND_DOWN
    sum_t = Decimal(0)
    sum_b = Decimal(0)
    sum_d = Decimal(0)
    lines = []
    for n in data:
        calltype = n & 1
        r = rate[calltype]
        p = banker.quantize(r * n, twodig)
        b = p * basictax
        b = b.quantize(twodig)
        sum_b += b
        t = p + b
        if calltype:
            d = p * disttax
            d = d.quantize(twodig)
            sum_d += d
            t += d
        sum_t += t
        lines.append(str(t))
    return sum_t, sum_b, sum_d, len("".join(lines))

def main():
    rates = [Decimal("0.0013"), Decimal("0.00894")]
    twodig = Decimal("0.01")
    banker = Context(rounding=ROUND_HALF_EVEN)
    basictax = Decimal("0.0675")
    disttax = Decimal("0.0341")
    data = numbers(100000)
    out = None
    for _ in range(5):
        out = bench_telco(data, rates, twodig, banker, basictax, disttax)
    print(*out)

main()
