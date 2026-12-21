from _rt import hex_encode, hex_decode, base64_encode, base64_decode, zlib_crc32, library_error_class

Error = library_error_class("binascii.Error")

def hexlify(data, sep=None, bytes_per_sep=1):
    return hex_encode(data, sep, bytes_per_sep)

b2a_hex = hexlify

def unhexlify(hexstr, /):
    return hex_decode(hexstr)

a2b_hex = unhexlify

def crc32(data, crc=0, /):
    return zlib_crc32(data, crc)

def crc_hqx(data, crc, /):
    crc &= 0xffff
    for b in bytes(data):
        crc ^= b << 8
        for _ in range(8):
            crc = (crc << 1 ^ 0x1021) & 0xffff if crc & 0x8000 else crc << 1
    return crc

def a2b_base64(data, /, *, strict_mode=False):
    return base64_decode(data, None, strict_mode)

def b2a_base64(data, /, *, newline=True):
    return base64_encode(data, None, newline)
