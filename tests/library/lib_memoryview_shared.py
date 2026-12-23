import array, struct, io, re, hashlib, pickle, copy, weakref
b = bytearray(b'abcdefgh')
m = memoryview(b)
p = m[2:6]
q = p[::2]
p[0] = 65
b[4] = 66
print(b, bytes(p), q.tolist(), p.obj is b, q.strides, q.shape, q.contiguous)
m[0:2] = b'zz'
q[:] = b'12'
print(b)
print(hash(memoryview(b'abc')) == hash(b'abc'), m == b, m == bytes(b), m != b'q', m == 5, m == memoryview(b)[:3])
a = array.array('i', [1, -2, 3])
v = memoryview(a)
print(v.format, v.itemsize, v.nbytes, len(v), v[1], v.tolist(), v.tobytes())
v[1] = 7
print(a)
try: a.append(4)
except BufferError as e: print(e)
v.release()
a.append(4)
print(a, repr(v)[:16])
try: v[0]
except ValueError as e: print(e)
c = memoryview(bytes(range(24))).cast('B', [2, 3, 4])
print(c.shape, c.strides, c.ndim, c[1, 2, 3], c.tolist(), c.nbytes, c.c_contiguous, c.f_contiguous)
print(c.tobytes('F')[:6], c.cast('B')[5], c.cast('B').cast('I', (3, 2)).tolist())
for f in (lambda: c[0], lambda: c[0, 0], lambda: list(c), lambda: c[0, 9, 0]):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
z = memoryview(b'\x01').cast('B', [])
print(z.ndim, z[()], z.tolist(), z.shape)
f = memoryview(bytearray(8)).cast('d')
f[0] = 1.5
print(f[0], bytes(f), f.cast('B')[7], 1.5 in f, list(reversed(memoryview(b'abc'))))
print(b'x' + memoryview(b'yz'), b''.join([memoryview(b'a'), b'b']), memoryview(b'bc') in [b'bc'], b'abc'.find(memoryview(b'c')), b'abc'.startswith(memoryview(b'ab')))
x = bytearray(b'a')
x += memoryview(b'bc')
x.extend(memoryview(b'd'))
x[0:1] = memoryview(b'QQ')
print(x, str(memoryview(b'hi'), 'utf-8'), int.from_bytes(memoryview(b'\x01\x02'), 'big'))
print(struct.unpack('<HH', memoryview(b'\x01\x00\x02\x00')), hashlib.md5(memoryview(b'abc')).hexdigest(), re.match(rb'a+', memoryview(b'aab')).group())
s = io.BytesIO()
s.write(memoryview(b'hello'))
g = s.getbuffer()
g[0] = 72
print(s.getvalue(), type(g).__name__)
g.release()
s.seek(0)
t = bytearray(3)
print(s.readinto(memoryview(t)[1:]), t)
u = array.array('h', [0, 0])
print(s.readinto(u), u)
w = bytearray(6)
struct.pack_into('<h', memoryview(w)[2:], 1, 513)
print(w)
with memoryview(b'ab') as mm: print(mm.readonly, mm.toreadonly().readonly, mm.hex(':'), mm.format)
r = weakref.ref(m)
print(r() is m, isinstance(m, memoryview), type(m), m.itemsize, bytes(m[::-1]))
class B:
    def __buffer__(self, flags): return memoryview(b'xyz')
n = memoryview(b'\xff\x01').cast('b')
print(n.tolist(), n == memoryview(b'\xff\x01'), memoryview(b'ab').cast('c').tolist(), memoryview(b'\0\1').cast('?').tolist())
