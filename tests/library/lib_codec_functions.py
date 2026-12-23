import codecs
def enc(s, e="strict"): return s.encode("ascii"), len(s)
def dec(b, e="strict"): return bytes(b).decode("ascii"), len(b)
info = codecs.CodecInfo(enc, dec, name="mine")
def search(name):
    if name == "mine": return info
codecs.register(search)
print(len(info), codecs.lookup("mine").name, "ab".encode("mine"), b"cd".decode("mine"))
def boom(*a, **k): raise RuntimeError("x")
info2 = codecs.CodecInfo(boom, boom, name="bad")
codecs.register(lambda n: info2 if n == "bad" else None)
for f in (lambda: "a".encode("bad"), lambda: codecs.encode("a", "bad"), lambda: b"a".decode("bad")):
    try: f()
    except RuntimeError as e: print(e, e.__notes__)
