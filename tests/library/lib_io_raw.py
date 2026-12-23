import io, os, tempfile
class Raw(io.RawIOBase):
    def __init__(self, data): self.data = data; self.at = 0; self.out = []
    def readable(self): return True
    def writable(self): return True
    def seekable(self): return False
    def readinto(self, b):
        n = min(len(b), 5, len(self.data) - self.at)
        b[:n] = self.data[self.at:self.at + n]; self.at += n
        return n
    def write(self, b): self.out.append(bytes(b)); return len(b)
r = io.BufferedReader(Raw(b"hello\nworld\nlast"))
print(r.peek(3)[:3], r.read(3), r.readline(), list(r))
print(isinstance(r, io.BufferedReader), isinstance(r, io.BufferedIOBase), isinstance(r, io.IOBase), type(r).__name__, r.closed)
r.close(); print(r.closed)
raw = Raw(b"")
w = io.BufferedWriter(raw, 8)
print(w.write(b"abc"), w.write(b"defghijkl")); w.flush(); print(b"".join(raw.out))
t = io.TextIOWrapper(io.BufferedReader(Raw("žluť\nkůň\n".encode())), encoding="utf-8")
print(t.readline(), t.read())
t = io.TextIOWrapper(Raw(b"plain\r\nlines\r\n"), newline=None)
b = io.BytesIO(b"0123456789")
q = io.BufferedRandom(b)
print(q.read(2), q.write(b"XY"), q.tell(), q.seek(0), q.read()); q.flush(); print(b.getvalue())
p = io.BufferedRWPair(Raw(b"in"), Raw(b""))
print(p.read(), p.write(b"z"))
class R2(io.BufferedReader):
    def read(self, n=-1): return b"<" + super().read(n) + b">"
print(R2(io.BytesIO(b"abc")).read(), R2(Raw(b"xyz")).read(2))
d = tempfile.mkdtemp(); f = os.path.join(d, "f")
with open(f, "wb") as h: print(type(h).__name__, h.write(b"data\n"))
with open(f, "rb") as h: print(type(h).__name__, isinstance(h, io.BufferedReader), isinstance(h, io.RawIOBase))
with open(f, "rb", 0) as h: print(type(h).__name__, isinstance(h, io.FileIO), isinstance(h, io.RawIOBase), h.read())
with open(f, "r+b") as h: print(type(h).__name__)
with io.FileIO(f, "r") as h: print(io.BufferedReader(h).read(), h.mode)
try: open(f, "r", 0)
except ValueError as e: print(e)
try: io.BufferedReader(5)
except AttributeError as e: print(e)
os.remove(f); os.rmdir(d)
d = tempfile.mkdtemp(); f = os.path.join(d, "f")
open(f, "w").write("kept"); print(open(f).read())
h = open(f, "w"); h.write("later"); del h; print(open(f).read())
def g():
    h = open(f, "a"); h.write("!")
g(); print(open(f).read(), os.path.getsize(f))
os.remove(f); os.rmdir(d)
