import io
import sys
from io import StringIO, BytesIO

def err(f):
    try:
        print("no error", repr(f()))
    except Exception as e:
        print(type(e).__name__, e)

P = "/tmp/rattle-python-test-2.txt"
s = StringIO()
print("a", 1, file=s)
s.write("é\n")
s.writelines(["x\n", "y"])
print(repr(s.getvalue()), s.tell() > 5)
s.seek(0)
print(s.read(3), repr(s.readline()), [x for x in s], repr(s.read()))
s = StringIO("one\ntwo\r\nthree\rfour")
print(list(s), s.read(), s.closed)
s.close()
err(s.read)
err(s.getvalue)
err(lambda: StringIO(5))
err(lambda: StringIO().write(5))
b = BytesIO(b"abc\ndef")
print(b.read(2), b.readline(), b.read(), b.read(), b.getvalue(), b.seek(1), b.write(b"ZZZZ"), b.getvalue(), b.tell())
print(b.seek(0, 2), b.write(bytearray(b"!")), b.getvalue(), bytes(b.getbuffer()))
b.seek(2)
b.truncate()
print(b.getvalue())
err(lambda: b.write("x"))
buf = bytearray(4)
b.seek(0)
print(b.readinto(buf), buf)
print(isinstance(s, io.StringIO), isinstance(b, io.BytesIO), isinstance(b, io.StringIO), isinstance(s, io.TextIOBase), isinstance(b, io.IOBase), type(s).__name__, type(b).__name__)
with open(P, "w") as f:
    print(f.write("line1\nline2\n"), f.writable(), f.readable(), f.name == P, f.mode)
    err(f.read)
    print(isinstance(f, io.TextIOWrapper), isinstance(f, io.TextIOBase), f.encoding.lower().replace("-", ""))
with open(P) as f:
    print(f.readlines())
with open(P, "a") as f:
    f.write("line3")
with open(P) as f:
    print([x.rstrip() for x in f], f.read() == "")
with open(P, "rb") as f:
    print(f.read(4), f.readline(), f.readline(3), f.tell(), f.read())
with open(P, "wb") as f:
    f.write(b"a\r\nb\rc\nd")
with open(P) as f:
    print(f.readlines())
with open(P, newline="") as f:
    print(f.readlines())
with open(P, newline="\n") as f:
    print(f.readlines())
with open(P, newline="\r") as f:
    print(f.readlines())
with open(P) as f:
    print(repr(f.read()))
with open(P, "w", newline="\r\n") as f:
    f.write("a\nb\n")
with open(P, "rb") as f:
    print(f.read())
with open(P, "w", encoding="latin-1") as f:
    f.write("é1\n")
with open(P, "a", encoding="latin-1") as f:
    f.write("ü2\n")
with open(P, "rb") as f:
    print(f.read())
err(lambda: open(P).read())
print(repr(open(P, errors="replace").read()), repr(open(P, errors="ignore").read()), open(P, encoding="latin-1").readlines())
with open(P, "w", encoding="ascii", errors="backslashreplace") as f:
    f.write("é1")
print(open(P).read())
err(lambda: open(P, encoding="nope"))
err(lambda: open(P, "q"))
err(lambda: open(P, "rw"))
err(lambda: open(P, "rb", encoding="utf-8"))
err(lambda: open("/nonexistent/x"))
err(lambda: open(P, "x"))
with open(P, "w+") as f:
    f.write("hello world")
    f.seek(0)
    print(f.read(5), f.tell())
    f.seek(6)
    f.write("W")
    f.seek(0)
    print(f.read())
with open(P, "r+b") as f:
    f.seek(2)
    f.write(b"LL")
    f.truncate(5)
print(open(P).read())
sys.stdout.flush()
sys.stdout.buffer.write(b"raw bytes\n")
sys.stdout.buffer.flush()
w = io.TextIOWrapper(io.BytesIO(b"caf\xe9\nx"), encoding="latin-1")
print(w.read())
sys.stdout.flush()

class Log(io.StringIO):
    def write(self, s):
        return super().write(s.upper())
x = Log()
x.write("abc")
print("def", file=x)
print(x.getvalue())
err(lambda: f.read())
print(io.SEEK_END, io.DEFAULT_BUFFER_SIZE > 0)
