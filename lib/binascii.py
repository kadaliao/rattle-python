from _rt import hex_encode, hex_decode, base64_encode, base64_decode, zlib_crc32, library_error_class

Error = library_error_class("binascii.Error")

# The value, unless it is a memoryview that skips bytes
def _solid(data, text=False):
    if isinstance(data, memoryview) and not data.c_contiguous:
        if text:
            raise TypeError("argument should be bytes, buffer or ASCII string, not 'memoryview'")
        raise BufferError("memoryview: underlying buffer is not C-contiguous")
    return data

def hexlify(data, sep=None, bytes_per_sep=1):
    return hex_encode(_solid(data), sep, bytes_per_sep)

b2a_hex = hexlify

def unhexlify(hexstr, /):
    return hex_decode(_solid(hexstr, True))

a2b_hex = unhexlify

def crc32(data, crc=0, /):
    return zlib_crc32(_solid(data), crc)

def crc_hqx(data, crc, /):
    crc &= 0xffff
    for b in bytes(_solid(data)):
        crc ^= b << 8
        for _ in range(8):
            crc = (crc << 1 ^ 0x1021) & 0xffff if crc & 0x8000 else crc << 1
    return crc

def a2b_base64(data, /, *, strict_mode=False):
    return base64_decode(_solid(data, True), None, strict_mode)

def b2a_base64(data, /, *, newline=True):
    return base64_encode(_solid(data), None, newline)

class Incomplete(Exception):
    __module__ = "binascii"

def _data(data):
    if isinstance(data, str):
        if not data.isascii():
            raise ValueError("string argument should contain only ASCII characters")
        return data.encode()
    return memoryview(_solid(data, True)).tobytes()

def b2a_uu(data, /, *, backtick=False):
    data = memoryview(_solid(data)).tobytes()
    if len(data) > 45:
        raise Error("At most 45 bytes at once")
    zero = 96 if backtick else 32
    out = [32 + len(data) if data else zero]
    for i in range(0, len(data), 3):
        a, b, c = (data[i:i + 3] + b"\0\0")[:3]
        for n in (a >> 2, (a & 3) << 4 | b >> 4, (b & 15) << 2 | c >> 6, c & 63):
            out.append(n + 32 if n else zero)
    out.append(10)
    return bytes(out)

def a2b_uu(data, /):
    data = _data(data)
    if not data:
        raise Error("Missing length byte")
    size = data[0] - 32 & 63
    out = bytearray()
    acc = bits = 0
    i = 1
    while len(out) < size:
        c = data[i] if i < len(data) else 10
        i += 1
        if c in (10, 13):
            n = 0
        elif c < 32 or c > 96:
            raise Error("Illegal char")
        else:
            n = c - 32 & 63
        acc = (acc << 6 | n) & 0xffff
        bits += 6
        if bits >= 8:
            bits -= 8
            out.append(acc >> bits & 255)
    for c in data[i:]:
        if c not in (32, 96, 10, 13):
            raise Error("Trailing garbage")
    return bytes(out)

def b2a_qp(data, quotetabs=False, istext=True, header=False):
    data = memoryview(_solid(data)).tobytes()
    crlf = data.find(b"\n") > 0 and data[data.find(b"\n") - 1] == 13
    out = bytearray()
    line = 0
    n = len(data)
    i = 0
    while i < n:
        c = data[i]
        if (c > 126 or c == 61 or header and c == 95 or c == 46 and line == 0 and
                (i + 1 == n or data[i + 1] in (10, 13, 0)) or
                not istext and c in (10, 13) or c in (9, 32) and i + 1 == n or
                c < 33 and c not in (9, 10, 13, 32) or c < 33 and (quotetabs and c in (9, 32))):
            if line + 3 >= 76:
                out += b"=\r\n" if crlf else b"=\n"
                line = 0
            out += b"=%02X" % c
            line += 3
            i += 1
        elif istext and (c == 10 or c == 13 and i + 1 < n and data[i + 1] == 10):
            line = 0
            # A space or a tab at the end of a line
            if out and out[-1] in (9, 32):
                last = out[-1]
                out[-1:] = b"=%02X" % last
            out += b"\r\n" if crlf else b"\n"
            i += 2 if c == 13 else 1
        else:
            if i + 1 != n and data[i + 1] != 10 and line + 1 >= 76:
                out += b"=\r\n" if crlf else b"=\n"
                line = 0
            line += 1
            out.append(95 if header and c == 32 else c)
            i += 1
    return bytes(out)

def a2b_qp(data, header=False):
    data = _data(data)
    out = bytearray()
    i = 0
    n = len(data)
    while i < n:
        c = data[i]
        if c == 61:
            i += 1
            if i >= n:
                break
            if data[i] in (10, 13):
                if data[i] != 10:
                    while i < n and data[i] != 10:
                        i += 1
                i += 1
            elif data[i] == 61:
                out.append(61)
                i += 1
            elif i + 1 < n and data[i:i + 1] in b"0123456789abcdefABCDEF" and data[i + 1:i + 2] in b"0123456789abcdefABCDEF":
                out.append(int(data[i:i + 2], 16))
                i += 2
            else:
                out.append(61)
        else:
            out.append(32 if header and c == 95 else c)
            i += 1
    return bytes(out)
