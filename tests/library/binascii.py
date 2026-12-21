b = bytes(range(0, 256, 7))
print(b.hex(), b.hex(":"), b.hex("-", 3), b.hex(b"_", -4), bytearray(b"ab").hex(), b"".hex(), b.hex(sep=" ", bytes_per_sep=2))
for a in [("ab",), ("é",), ("",), (":", 0), (":", 100)]:
    try:
        print(b.hex(*a))
    except Exception as e:
        print(type(e).__name__, e)
