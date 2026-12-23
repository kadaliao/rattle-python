import zlib, random
random.seed(5)
text = (b"the quick brown fox jumps over the lazy dog. " * 300 + bytes(random.randrange(256) for _ in range(5000)) + b"abcabcabc" * 1000)
for level in range(-1, 10):
    for data in (b"", b"a", b"aaaa", text, text * 9):
        z = zlib.compress(data, level)
        assert zlib.decompress(z) == data, (level, len(data))
print("levels")
for wbits in (15, 9, 12, -15, -9, 31, 25):
    for strategy in range(5):
        c = zlib.compressobj(6, zlib.DEFLATED, wbits, 8, strategy)
        z = c.compress(text) + c.flush()
        assert zlib.decompress(z, wbits) == text
        d = zlib.decompressobj(wbits)
        out = b""
        for i in range(0, len(z), 100):
            out += d.decompress(z[i:i + 100])
        out += d.flush()
        assert out == text and d.eof, (wbits, strategy, len(out))
print("strategies")
c = zlib.compressobj()
parts = [c.compress(text[:5000]), c.flush(zlib.Z_SYNC_FLUSH), c.compress(text[5000:9000]), c.flush(zlib.Z_FULL_FLUSH), c.compress(text[9000:]), c.flush()]
assert zlib.decompress(b"".join(parts)) == text
d = zlib.decompressobj()
assert d.decompress(parts[0] + parts[1]) == text[:5000]
print("flush")
d = zlib.decompressobj()
z = zlib.compress(text) + b"rest"
out = d.decompress(z, 100)
while d.unconsumed_tail:
    out += d.decompress(d.unconsumed_tail, 1000)
print(out == text, d.unused_data, d.eof)
c = zlib.compressobj(zdict=text)
z = c.compress(text) + c.flush()
print(len(z) < 1500, zlib.decompressobj(zdict=text).decompress(z) == text)
for bad in (b"abc", b"", z, zlib.compress(text)[:-3], zlib.compress(text)[:-1] + b"\0"):
    try: print(len(zlib.decompress(bad)))
    except zlib.error as e: print(e)
    d = zlib.decompressobj()
    try: print(len(d.decompress(bad)), d.eof, d.unused_data)
    except zlib.error as e: print(e)
