import codecs
def show(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e, getattr(e, "__notes__", None))
def search(name):
    if name == "test.x1": return codecs.CodecInfo(enc, dec, None, None, name="x1")
    if name == "test.x2": return (enc, dec, None, None)
    if name == "test.x3": return (enc,)
def enc(s, errors="strict"): raise RuntimeError("boom")
def dec(s, errors="strict"): raise MyE("boom", 1)
class MyE(Exception):
    def __init__(self, a, b): super().__init__(a, b)
codecs.register(search)
show(lambda: "a".encode("test.x1"))
show(lambda: b"a".decode("test.x1"))
show(lambda: codecs.encode("a", "test.x2"))
show(lambda: codecs.decode(b"a", "test.x2"))
show(lambda: "a".encode("test.x3"))
show(lambda: "a".encode("test.x4"))
show(lambda: "a".encode("test.x2"))
