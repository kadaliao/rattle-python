import codecs, io, binascii, re, array, pickle, quopri
for name in ("utf-8", "UTF8", "latin1", "ascii", "utf-16", "utf-16-le", "utf-32", "utf-8-sig", "cp1252", "koi8-r", "unicode-escape", "raw-unicode-escape", "hex", "base64", "zlib", "rot13", "iso8859-15"):
    c = codecs.lookup(name); print(name, c.name)
for name in ("utf-8", "utf-16", "utf-16-be", "utf-32", "utf-8-sig", "unicode-escape", "raw-unicode-escape"):
    s = "a\xe9\u20ac\U0001f600\n z"
    b = s.encode(name)
    d = codecs.getincrementaldecoder(name)()
    out = [d.decode(bytes([x])) for x in b] + [d.decode(b"", True)]
    print(name, "".join(out) == s, codecs.getreader(name)(io.BytesIO(b)).read() == s, [x for x in codecs.getreader(name)(io.BytesIO(b))] == s.splitlines(True))
    e = codecs.getincrementalencoder(name)()
    print(b"".join(e.encode(c) for c in s) == b)
def h(e): return "[%d]" % ord(e.object[e.start]) if isinstance(e, UnicodeEncodeError) else "<%02x>" % e.object[e.start], e.end
codecs.register_error("test.h", h)
print("a\u20acb".encode("ascii", "test.h"), b"a\xffb".decode("utf-8", "test.h"), b"a\xffb".decode("ascii", "test.h"))
try: "a\u20ac".encode("ascii", "test.none")
except LookupError as e: print(e)
def search(name):
    if name == "my_up": return codecs.CodecInfo(lambda s, e="strict": (s.upper().encode(), len(s)), lambda b, e="strict": (bytes(b).decode().lower(), len(b)), name="my_up")
codecs.register(search)
print("abc".encode("my_up"), b"ABC".decode("My-Up") if 0 else b"ABC".decode("my_up"), codecs.encode("q", "my_up"))
try: "x".encode("nope")
except LookupError as e: print(e)
print(codecs.encode(b"hi", "hex"), codecs.decode("uryyb", "rot13"), codecs.decode(codecs.encode(b"z" * 50, "zlib"), "zlib") == b"z" * 50)
print(codecs.escape_decode(rb"\x41\n\101\q"), codecs.escape_encode(b"a\n\xff'"))
print(codecs.charmap_encode("ab", "strict", {97: 1, 98: b"zz"}), codecs.charmap_decode(b"\x00\x01", "replace", "x"))
f = io.BytesIO()
w = codecs.getwriter("utf-16")(f)
w.write("ab")
w.write("c")
print(f.getvalue())
print(list(codecs.iterencode(["a", "\u20ac"], "utf-8")), "".join(codecs.iterdecode([b"\xe2", b"\x82\xac"], "utf-8")))
print(binascii.b2a_uu(b"hello world"), binascii.a2b_uu(binascii.b2a_uu(b"hello world")), binascii.b2a_qp(b"a=b \t\nc\xff" * 9), binascii.a2b_qp(b"a=3Db=\n c=FF"))
s = re.Scanner([(r"[a-zA-Z_]\w*", lambda s, t: "id:" + t), (r"\d+\.\d*", lambda s, t: float(t)), (r"\d+", lambda s, t: int(t)), (r"=|\+|-|\*|/", lambda s, t: "op" + t), (r"\s+", None)])
print(s.scan("sum = 3*foo + 312.50+bar"))
a = array.array("i", [1, -2, 3])
print(pickle.loads(pickle.dumps(a)), array._array_reconstructor(array.array, "h", 5, b"\0\1\xff\xff"))
