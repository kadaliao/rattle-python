import math, hmac, json.decoder, inspect, os, codecs, io
def t(f, *a, **k):
    try: return f(*a, **k)
    except Exception as e: return type(e).__name__ + ": " + str(e)
print(t(type(None), 1), t(type(None)), t(type(...), 1), t(type(NotImplemented)))
class B:
    x = 1
    def f(self): pass
    @property
    def p(self): return 1
    @staticmethod
    def s(): pass
    @classmethod
    def c(cls): pass
print(math.fma(2.0, 3.0, 4.0), t(math.fma, math.inf, 0.0, 1.0), math.fma(0.1, 10.0, -1.0), t(math.fma, 1e300, 1e300, 0.0))
print(t(json.decoder.scanstring, '"abc\\n" tail', 1), t(json.decoder.scanstring, '["x"]', 2), t(json.decoder.scanstring, '"abc', 1))
print(hmac.new(b"k", b"m", "sha256").hexdigest()[:16])
print(t(os.rmdir, "/proc/1/none"), t(os.rename, "/nonexist/a", "/nonexist/b"))
def swap(exc):
    exc.object = b""
    return ("\u4242", 0)
codecs.register_error("test.swap", swap)
for enc, d in (("ascii", b"\xff"), ("utf-8", b"\xff"), ("utf-16", b"\xff"), ("utf-32", b"\xff"), ("utf-7", b"++"), ("unicode-escape", b"\\u123g"), ("raw-unicode-escape", b"\\u123g")):
    print(enc, t(d.decode, enc, "test.swap"))
print(t(hex, None), t(oct, "a"), t(bin, 1.5))
e = UnicodeTranslateError("abc", 1, 2, "why")
print(e.object, e.start, e.end, e.reason, e.args, e)
class P(int):
    def __new__(cls, x): return int.__new__(cls, x)
print(isinstance(P(3), int), P(3).__class__ is P)
d = {1: 2, 3: 4}
def grow():
    for k in d: d[k + 10] = 1
print(t(grow))
