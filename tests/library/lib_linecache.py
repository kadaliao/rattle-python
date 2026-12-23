import io, tempfile, os, tokenize, linecache
p = os.path.join(tempfile.mkdtemp(), "x.py")
with open(p, "wb") as f: f.write(b"# -*- coding: latin-1 -*-\nx = '\xe9'\n")
b = open(p, "rb"); t = io.TextIOWrapper(b, "iso-8859-1"); print(t.encoding, ascii(t.read())); t.close()
b = open(p, "rb"); t = io.TextIOWrapper(b, "iso-8859-1", line_buffering=True); print(t.encoding, ascii(t.read()), t.line_buffering); t.close()
b = open(p, "rb"); print(tokenize.detect_encoding(b.readline)); b.seek(0); t = io.TextIOWrapper(b, "iso-8859-1", line_buffering=True); print(t.encoding, ascii(t.read())); t.close()
with tokenize.open(p) as f: print(f.mode, f.encoding, ascii(f.read()))
print(ascii(linecache.getline(p, 2)))
print(open(p, encoding="latin-1").encoding, open(p, encoding="ISO-8859-1").encoding, io.TextIOWrapper(io.BytesIO(b"a"), "iso-8859-1").encoding)
d = os.path.dirname(p)
def put(n, b):
    with open(os.path.join(d, n), "wb") as f: f.write(b)
    return os.path.join(d, n)
for i, b in enumerate([b"", b"\n", b"a\nb", b"a\r\nb\r", b"\xef\xbb\xbfx = 1\n", b"#!/bin/python\n# vim: set fileencoding=cp1251 :\n\xe0\n", b"x\n# coding: latin-1\n\xe9\n", b"# coding: zz\na\n"]):
    q = put(f"f{i}.py", b); print(i, ascii(linecache.getlines(q)), q in linecache.cache)
q = put("g.py", b"one\n"); print(linecache.getlines(q)); q = put("g.py", b"one two\n"); print(linecache.getlines(q)); linecache.checkcache(q); print(linecache.getlines(q), [type(x).__name__ for x in linecache.cache[q]])
class L:
    def get_source(self, name): return f"source of {name}\nx"
print(linecache.lazycache("nn.py", {"__name__": "a.b", "__loader__": L()}), linecache.getline("nn.py", 2), linecache.getlines("nn.py"), linecache.lazycache("nn.py", {}), linecache.getlines("zz.py", {"__name__": "q", "__loader__": L()}), linecache.getline("none.py", 1) == "", linecache.getline("<x>", 1) == "")
linecache.checkcache(); print(len(linecache.cache)); linecache.clearcache(); print(linecache.cache)
