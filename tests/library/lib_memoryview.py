data = bytearray(b"hello world")
view = memoryview(data)
print(type(view).__name__, isinstance(view, memoryview), isinstance(data, memoryview), len(view), view[0], view[-1])
print(bytes(view[2:5]), view[::2].tobytes(), view[6:].tolist(), view.nbytes, view.itemsize, view.format, view.readonly, view.shape)
view[0:5] = b"HELLO"
print(data)
part = view[6:]
part[0] = ord("W")
part[1:3] = b"OR"
rest = part[2:]
rest[:] = b"rld"
print(data, bytes(part), bytes(rest))
view[::5] = b"---"
print(data)
for bad in (lambda: view.__setitem__(slice(0, 2), b"abc"), lambda: memoryview(b"ab").__setitem__(0, 1), lambda: memoryview("x")):
    try:
        bad()
    except (TypeError, ValueError) as e:
        print(type(e).__name__, e)
print(view == data, view == b"no", memoryview(b"ab") == b"ab", b"ab" == memoryview(b"ab"), b"-".join([memoryview(b"a"), b"b"]))
with memoryview(b"abc") as m:
    print(m.nbytes, m.hex(), list(m), 98 in m, m.obj, m.readonly, m.tobytes().upper())
try:
    m[0]
except ValueError as e:
    print(e)
import struct, io, zlib
print(struct.unpack("<H", memoryview(b"\x01\x02\x03")[1:]), zlib.crc32(memoryview(b"abc")) == zlib.crc32(b"abc"))
buffer = io.BytesIO(b"0123456789")
room = bytearray(8)
print(buffer.readinto(memoryview(room)[2:6]), room, hasattr(view, "decode"), str(view[1:3], "ascii"))
