import struct
from struct import pack, unpack, calcsize, Struct, iter_unpack, pack_into, unpack_from

for order in "@=<>!":
    for code, values in (("b", (-128, 0, 127)), ("B", (0, 255)), ("h", (-32768, 32767)), ("H", (65535,)), ("i", (-2**31, 2**31 - 1)),
                         ("I", (2**32 - 1,)), ("q", (-2**63, 2**63 - 1)), ("Q", (2**64 - 1,)), ("f", (1.5, -0.0, float("inf"))),
                         ("d", (0.1, 1e300)), ("e", (0.5, 65504.0)), ("?", (True, False)), ("c", (b"a",))):
        for v in values:
            data = pack(order + code, v)
            assert unpack(order + code, data) == (v,), (order, code, v, data)
            print(order + code, data, end=" ")
    print()

print(calcsize("bhilq"), calcsize("=bhilq"), calcsize("3s2x4p"), calcsize("bi0q"), calcsize(">bq"))
print(pack("<3s5p2xH", b"abcd", b"xyz", 7), unpack("<3s5p2xH", pack("<3s5p2xH", b"ab", b"xyz123", 7)))
s = Struct(">IhB")
print(s.size, s.format, s.pack(1, -2, 3), s.unpack(s.pack(1, -2, 3)), list(s.iter_unpack(s.pack(1, 2, 3) + s.pack(4, 5, 6))))
buffer = bytearray(12)
pack_into("<HI", buffer, 3, 513, 99)
s.pack_into(buffer, 5, 7, 8, 9)
print(buffer, unpack_from("<H", buffer, 3), s.unpack_from(buffer, 5))
print([x for x in iter_unpack("<hh", bytes(range(8)))])
for bad in (lambda: pack("b", 200), lambda: pack("i", "x"), lambda: unpack("i", b"abc"), lambda: pack("2i", 1), lambda: pack("z", 1)):
    try:
        print(bad())
    except struct.error as e:
        print("error")
