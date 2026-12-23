import base64, os, tokenize, tempfile, linecache, array
def show(f):
    try: print(f())
    except ValueError: print("ValueError")
    except Exception as e: print(type(e).__name__)
data = [b"", b"a", b"ab", b"abc", b"abcd", b"hello world", bytes(range(256)), b"\0\0\0\0", b"\0\0\0", b"    ab  ", b"\0" * 9, b"\xff" * 5]
for d in data:
    for f in (base64.a85encode, base64.b85encode, base64.z85encode): print(f(d))
    print(base64.a85encode(d, foldspaces=True, wrapcol=7, adobe=True), base64.a85encode(d, pad=True), base64.b85encode(d, pad=True), base64.a85encode(d, wrapcol=1))
    print(base64.a85decode(base64.a85encode(d)) == d, base64.b85decode(base64.b85encode(d)) == d, base64.z85decode(base64.z85encode(d)) == d, base64.a85decode(base64.a85encode(d, foldspaces=True, wrapcol=7, adobe=True), foldspaces=True, adobe=True) == d)
for b in (b"uuuuu", b"zz!z", b"y!", b"!!!!!z", b"~~~~~", "87cURD]i,\"Ebo80", "é", 3): show(lambda: base64.a85decode(b)); show(lambda: base64.b85decode(b"|NsC1")); show(lambda: base64.a85decode(b, adobe=True))
for f in (base64.encodebytes, base64.decodebytes): show(lambda: f("abc")); show(lambda: f(memoryview(b"1234").cast("B", (2, 2)))); show(lambda: f(memoryview(b"abcd")))
p = os.path.join(tempfile.mkdtemp(), "x.py")
with open(p, "w") as f: f.write("# -*- coding: latin-1 -*-\nx = 1\n")
with tokenize.open(p) as f: print(f.mode, f.encoding, f.read())
print(repr(linecache.getline(p, 2)))
with open(p) as f:
    f.mode = "q"; print(f.mode)
class P:
    def __fspath__(self): return "x"
print(os._fspath(P()), os._fspath("a"), os._fspath(b"a")); show(lambda: os._fspath(3))
