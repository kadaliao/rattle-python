import io, lzma, os, random, tarfile, tempfile, zipfile

random.seed(4)
text = b"".join(random.choice([b"foo ", b"bar", b"quux\n", b"1234"]) for _ in range(3000)) + bytes(5000)
for form in (lzma.FORMAT_XZ, lzma.FORMAT_ALONE):
    packed = lzma.compress(text, form)
    print(len(packed) < len(text) / 4, lzma.decompress(packed) == text)
    d = lzma.LZMADecompressor()
    out = b""
    for i in range(0, len(packed), 100):
        out += d.decompress(packed[i:i + 100])
    print(out == text, d.eof, d.check, d.unused_data)

# This came from the library xz.
print(lzma.decompress(bytes.fromhex(
    "fd377a585a000004e6d6b4460200210116000000742fe5a3e0006600145d00180c42926a67bc0ed13333766a2f9062eea043"
    "60009fb772273181dbef000130672377162c1fb6f37d010000000004595a")))

def jumps(n):
    return bytes(random.choices([0xE8, 0xE9, 0, 0xFF, 1, 0xEB, 0xF0, 0xF8, 0x48, 0x40, 0x7F, 0xC0], k=n))

code = jumps(5000)
for kind in (lzma.FILTER_X86, lzma.FILTER_POWERPC, lzma.FILTER_IA64, lzma.FILTER_ARM, lzma.FILTER_ARMTHUMB, lzma.FILTER_SPARC):
    chain = [{"id": kind}, {"id": lzma.FILTER_DELTA, "dist": 3}, {"id": lzma.FILTER_LZMA2, "preset": 1}]
    print(lzma.decompress(lzma.compress(code, filters=chain, check=lzma.CHECK_SHA256)) == code,
          lzma.decompress(lzma.compress(code, lzma.FORMAT_RAW, filters=chain), lzma.FORMAT_RAW, filters=chain) == code)

for bad in (b"no xz at all", lzma.compress(b"abc")[:-1] + b"?"):
    try:
        lzma.decompress(bad)
    except lzma.LZMAError as e:
        print(e)
try:
    lzma.decompress(lzma.compress(b"abc" * 100)[:-10])
except lzma.LZMAError as e:
    print(e)

with tempfile.TemporaryDirectory() as folder:
    name = os.path.join(folder, "a.xz")
    with lzma.open(name, "wt") as f:
        f.write("one\ntwo\n" * 100)
    with lzma.open(name, "rt") as f:
        print(f.readline(), len(f.readlines()))
    with tarfile.open(os.path.join(folder, "t.tar.xz"), "w:xz") as t:
        t.add(name, "inner")
    with tarfile.open(os.path.join(folder, "t.tar.xz")) as t:
        print(t.getnames())
    with zipfile.ZipFile(os.path.join(folder, "z.zip"), "w", zipfile.ZIP_LZMA) as z:
        z.writestr("x", text)
    with zipfile.ZipFile(os.path.join(folder, "z.zip")) as z:
        print(z.read("x") == text)
