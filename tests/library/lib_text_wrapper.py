import contextlib
import io
import sys

below = io.BytesIO()
text = io.TextIOWrapper(below, encoding="utf-8")
text.write("é\n")
text.flush()
print(below.getvalue(), text.buffer is below, text.encoding)

class Loud(io.BytesIO):
    def __init__(self, other):
        super().__init__()
        self.other = other

    def write(self, b):
        self.other.write(b.upper())
        return super().write(b)

all_of_it = io.BytesIO()
loud = Loud(all_of_it)
out = io.TextIOWrapper(loud, encoding="latin-1", errors="replace")
with contextlib.redirect_stdout(out):
    print("héllo", "→")
    sys.stdout.flush()
print(loud.getvalue(), all_of_it.getvalue())

source = io.TextIOWrapper(io.BytesIO("one\r\ntwo\nthree".encode("utf-16")), encoding="utf-16")
print(source.readline(), source.read())
source.seek(0)
print(list(source))
source.close()
print(source.closed, source.buffer.closed)
try:
    io.TextIOWrapper(3)
except AttributeError as e:
    print(e)

class Named(io.TextIOWrapper):
    def __init__(self, buffer, name, **more):
        super().__init__(buffer, **more)
        self._name = name

    @property
    def name(self):
        return self._name

n = Named(io.BytesIO(b"abc"), "<here>", encoding="utf-8")
print(n.name, n.read())
