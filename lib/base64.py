import binascii
from _rt import base64_encode, base64_decode, base32_encode, base32_decode, hex_encode

__all__ = ["encode", "decode", "encodebytes", "decodebytes", "b64encode", "b64decode", "b32encode", "b32decode",
           "b32hexencode", "b32hexdecode", "b16encode", "b16decode", "standard_b64encode", "standard_b64decode",
           "urlsafe_b64encode", "urlsafe_b64decode"]

MAXLINESIZE = 76
MAXBINSIZE = 57

def _bytes_from_decode_data(s):
    _check(s)
    if isinstance(s, str):
        if not s.isascii():
            raise ValueError("string argument should contain only ASCII characters")
        return s.encode("ascii")
    return bytes(s)

def _check(s):
    if isinstance(s, (int, float, list, tuple, dict, set, type(None))):
        raise TypeError(f"argument should be a bytes-like object or ASCII string, not {type(s).__name__!r}")

def b64encode(s, altchars=None):
    return base64_encode(s, altchars, False)

def b64decode(s, altchars=None, validate=False):
    _check(s)
    return base64_decode(s, altchars, validate)

def standard_b64encode(s):
    return base64_encode(s, None, False)

def standard_b64decode(s):
    return b64decode(s)

def urlsafe_b64encode(s):
    return base64_encode(s, b"-_", False)

def urlsafe_b64decode(s):
    return b64decode(s, b"-_")

def b32encode(s):
    return base32_encode(s, False)

def b32decode(s, casefold=False, map01=None):
    if map01 is not None:
        s = _bytes_from_decode_data(s).replace(b"0", b"O").replace(b"1", _bytes_from_decode_data(map01))
    _check(s)
    return base32_decode(s, False, casefold)

def b32hexencode(s):
    return base32_encode(s, True)

def b32hexdecode(s, casefold=False):
    _check(s)
    return base32_decode(s, True, casefold)

def b16encode(s):
    return hex_encode(s, None, 1).upper()

def b16decode(s, casefold=False):
    s = _bytes_from_decode_data(s)
    if casefold:
        s = s.upper()
    if s.translate(None, b"0123456789ABCDEF"):
        raise binascii.Error("Non-base16 digit found")
    return binascii.unhexlify(s)

def encode(input, output):
    while s := input.read(MAXBINSIZE):
        while len(s) < MAXBINSIZE:
            more = input.read(MAXBINSIZE - len(s))
            if not more:
                break
            s += more
        output.write(base64_encode(s, None, True))

def decode(input, output):
    while line := input.readline():
        output.write(base64_decode(line, None, False))

def encodebytes(s):
    s = bytes(s)
    return b"".join([base64_encode(s[i:i + MAXBINSIZE], None, True) for i in range(0, len(s), MAXBINSIZE)])

def decodebytes(s):
    return base64_decode(s, None, False)
