import binascii, random
r = random.Random(3); n = 0
for i in range(3000):
    d = bytes(r.choice(b" \t\n\r=_.ab\xff\x00z") for _ in range(r.choice((0, 1, 2, 3, 5, 9, 80, 160))))
    k = {x: r.random() < .5 for x in ("quotetabs", "istext", "header")}
    e = binascii.b2a_qp(d, **k); n = binascii.crc32(e + binascii.a2b_qp(d, header=k["header"]), n)
    if i < 40 or i % 100 == 0: print(k, d[:20], e[:40], n)
print(n)
m = memoryview(b"abcdef")[::2]
for f in (binascii.hexlify, binascii.unhexlify, binascii.crc32, binascii.b2a_base64, binascii.a2b_base64, binascii.b2a_uu, binascii.a2b_uu, binascii.b2a_qp, binascii.a2b_qp, lambda x: binascii.crc_hqx(x, 1)):
    try: print(f(m))
    except Exception as e: print(type(e), e)
d = {"a": 1, "b": 2}; f = frozenset("ab"); s = {"a"}
for x in (d.keys(), d.items(), f, s, [1], ("a", 1)):
    for y in (d.keys(), d.items(), f, s):
        for op in ("&", "|", "-", "^"):
            try: v = eval(f"x {op} y"); print(type(v).__name__, sorted(map(str, v)), end=" ")
            except TypeError as e: print(e, end=" ")
    print()
