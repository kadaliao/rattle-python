import io
class D(io.BytesIO):
    def __init__(self, files, path):
        super().__init__(files.get(path, b"")); self.files = files; self.path = path
    def close(self):
        self.files[self.path] = self.getvalue(); super().close()
class S(io.StringIO): pass
f = {}
with D(f, "a") as x: x.write(b"abc")
print(f)
with D(f, "a") as x: print(x.read())
with S("q") as y: print(y.read())
print(y.closed)
def go(c, *a):
    with c(*a) as z: print(type(z).__name__); z.write(b"z")
go(D, f, "b"); print(f)
print(hasattr(D(f, "c"), "__enter__"), hasattr(io.BytesIO, "__exit__"), hasattr(D, "__enter__"))
