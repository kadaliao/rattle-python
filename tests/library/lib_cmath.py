import cmath, math
v = [-math.inf, -1e308, -710.2, -2.5, -1.0, -1e-310, -0.0, 0.0, 1e-310, 0.3, 1.0, 2.5, 710.2, 1e308, math.inf, math.nan]
for a in v:
    for b in v:
        try: r = cmath.rect(a, b); print(a, b, f"{r.real:.12g} {r.imag:.12g}")
        except (ValueError, OverflowError) as e: print(a, b, e)
for x in ("a", None, b"1", [1]):
    try: cmath.sin(x)
    except TypeError as e: print(e)
print(cmath.sqrt(2), cmath.sqrt(True), cmath.log(4, 2), cmath.isclose(1, 1 + 1e-12), cmath.isinf(complex(1, math.inf)), cmath.infj, cmath.nanj)
