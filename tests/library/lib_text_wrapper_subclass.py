import io
class B(io.TextIOWrapper):
    def __init__(self, first='', newline='\n'):
        super().__init__(io.BufferedWriter(io.BytesIO(first.encode())), 'utf-8', newline=newline)
    def getvalue(self):
        self.flush()
        return self.buffer.raw.getvalue().decode('utf-8')
b = B()
b.write('héllo\n'); print('more', file=b)
print(repr(b.getvalue()))
print(b.encoding, b.errors, b.closed, isinstance(b, io.TextIOBase), b.line_buffering)
c = io.TextIOWrapper(io.BytesIO(b'a\r\nb\n'))
print(c.buffer.getvalue(), c.readlines(), c.newlines, c.encoding)
d = io.TextIOWrapper(io.BufferedWriter(io.BytesIO()), encoding='latin-1', newline='\r\n', write_through=True)
d.write('\xe9\n'); d.flush(); print(d.buffer.raw.getvalue())
raw = d.detach(); print(type(raw).__name__)
try: d.write('x')
except ValueError as e: print(e)
