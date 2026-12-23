import io, pickle, copy
def t(f, *a, **k):
    try: return f(*a, **k)
    except Exception as e: return type(e).__name__ + ": " + str(e)
for nl in (None, "", "\n", "\r", "\r\n"):
    s = io.StringIO("a\nb\r\nc\rd", newline=nl)
    print(repr(nl), repr(s.getvalue()), s.newlines, list(s), s.tell(), s.newlines)
    s = io.StringIO(newline=nl)
    print(s.write("x\ny\r\n"), s.write("z\rw"), repr(s.getvalue()), s.newlines); s.seek(0); print(repr(s.readline()), repr(s.read(2)), s.tell(), repr(s.read()))
    for c in (copy.copy(s), copy.deepcopy(s), pickle.loads(pickle.dumps(s))):
        print(type(c), repr(c.getvalue()), c.tell(), c.__getstate__(), c.newlines)
w = io.StringIO("é漢\U0001f600z")
b = io.BytesIO(b"12345")
print(b.seek(9), b.read(), b.tell(), b.seek(-2, 2), b.read(), b.seek(1), b.seek(1, 1), b.read(1), t(b.seek, -1), t(b.seek, 0, 5), b.truncate(3), b.getvalue(), b.tell(), b.write(b"zz"), b.getvalue())
print(b.__getstate__(), t(b.__setstate__, (b"abc", 1)), b.__setstate__((b"abc", 1, {"x": 5})), b.x, b.read(), t(b.__setstate__, (b"a", -1, None)), t(b.__setstate__, (b"a", "1", None)))
print(t(io.StringIO, 1), t(io.StringIO, "a", "b"), t(io.StringIO, "a", 5), t(io.StringIO, "a", "\n", 1), t(io.StringIO, x=1), t(io.BytesIO, "a"), t(io.BytesIO, b"a", b"b"), t(io.BytesIO, initial_bytes=b"q").read(), io.StringIO(initial_value="k", newline="").read())
print(t(w.seek, 1, 1), t(w.seek, 1, 2), t(w.seek, -1), t(w.seek, 0, 7), w.seek(0, 2), w.seek(0, 1), t(w.seek, "a"))
b.__init__(b"new")
print(b.read())
b.__init__()
print(b.read())
w.__init__("n\r", None)
print(repr(w.read()))
class S(io.StringIO):
    def __init__(self, a): super().__init__(a, newline=None); self.k = 1
class B(io.BytesIO): pass
x = S("a\r\nb")
print(repr(x.read()), x.k, x.tell(), x.newlines)
y = B(b"abc")
y.read(1)
print(y.read(), y.tell())
import sys
with open("/tmp/rattle_python_lines", "wb") as f: f.write(b"a\r\nb\rc\n")
for nl in (None, "", "\n", "\r"):
    with open("/tmp/rattle_python_lines", newline=nl) as f: print(f.newlines, f.readlines(), f.newlines, f.readable(), f.writable())
print(t(f.readable), t(f.flush), t(f.tell))
import os
os.remove("/tmp/rattle_python_lines")
