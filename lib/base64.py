import binascii
from _rt import base64_encode, base64_decode, base32_encode, base32_decode, hex_encode

__all__ = ["encode", "decode", "encodebytes", "decodebytes", "b64encode", "b64decode", "b32encode", "b32decode",
           "b32hexencode", "b32hexdecode", "b16encode", "b16decode", "standard_b64encode", "standard_b64decode",
           "urlsafe_b64encode", "urlsafe_b64decode", "a85encode", "a85decode", "b85encode", "b85decode", "z85encode",
           "z85decode"]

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

# Four bytes are the five digits of a number in base 85.
_A85_DIGITS = bytes(range(33, 118))
_B85_DIGITS = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz!#$%&()*+-;<=>?@^_`{|}~"
_Z85_DIGITS = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ.-:+=^!/*?&<>()[]{}@%$#"
_POWERS_OF_85 = (52200625, 614125, 7225, 85, 1)

def _encode_85(b, digits, pad, zeros=False, spaces=False):
    if not isinstance(b, bytes):
        b = memoryview(b).tobytes()
    missing = -len(b) % 4
    b += bytes(missing)
    out = bytearray()
    for i in range(0, len(b), 4):
        word = int.from_bytes(b[i:i + 4], "big")
        if zeros and word == 0:
            out += b"z"
        elif spaces and word == 0x20202020:
            out += b"y"
        else:
            for power in _POWERS_OF_85:
                out.append(digits[word // power % 85])
    if missing and not pad:
        if zeros and out[-1] == 122:
            out[-1:] = digits[:1] * 5
        del out[-missing:]
    return bytes(out)

def a85encode(b, *, foldspaces=False, wrapcol=0, pad=False, adobe=False):
    out = _encode_85(b, _A85_DIGITS, pad, True, foldspaces)
    if adobe:
        out = b"<~" + out
    if wrapcol:
        wrapcol = max(2 if adobe else 1, wrapcol)
        lines = [out[i:i + wrapcol] for i in range(0, len(out), wrapcol)]
        if adobe and len(lines[-1]) + 2 > wrapcol:
            lines.append(b"")
        out = b"\n".join(lines)
    return out + b"~>" if adobe else out

def a85decode(b, *, foldspaces=False, adobe=False, ignorechars=b" \t\n\r\v"):
    b = _bytes_from_decode_data(b)
    if adobe:
        if not b.endswith(b"~>"):
            raise ValueError("Ascii85 encoded byte sequences must end with b'~>'")
        b = b[2:-2] if b.startswith(b"<~") else b[:-2]
    out = bytearray()
    digits = 0
    word = 0
    for c in b + b"uuuu":
        if 33 <= c <= 117:
            word = word * 85 + c - 33
            digits += 1
            if digits == 5:
                if word > 0xffffffff:
                    raise ValueError("Ascii85 overflow")
                out += word.to_bytes(4, "big")
                digits = word = 0
        elif c == 122:
            if digits:
                raise ValueError("z inside Ascii85 5-tuple")
            out += bytes(4)
        elif foldspaces and c == 121:
            if digits:
                raise ValueError("y inside Ascii85 5-tuple")
            out += b"    "
        elif c not in ignorechars:
            raise ValueError("Non-Ascii85 digit found: %c" % c)
    # What is left over is of the last four digits, which only fill up.
    return bytes(out[:len(out) - 4 + digits]) if digits < 4 else bytes(out)

def _decode_85(b, digits, name):
    b = _bytes_from_decode_data(b)
    values = [-1] * 256
    for i, c in enumerate(digits):
        values[c] = i
    missing = -len(b) % 5
    b += digits[-1:] * missing
    out = bytearray()
    for i in range(0, len(b), 5):
        word = 0
        for j in range(i, i + 5):
            value = values[b[j]]
            if value < 0:
                raise ValueError(f"bad {name} character at position {j}")
            word = word * 85 + value
        if word > 0xffffffff:
            raise ValueError(f"{name} overflow in hunk starting at byte {i}")
        out += word.to_bytes(4, "big")
    return bytes(out[:len(out) - missing])

def b85encode(b, pad=False):
    return _encode_85(b, _B85_DIGITS, pad)

def b85decode(b):
    return _decode_85(b, _B85_DIGITS, "base85")

def z85encode(s):
    return _encode_85(s, _Z85_DIGITS, False)

def z85decode(s):
    return _decode_85(s, _Z85_DIGITS, "z85")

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

def _input_type_check(s):
    try:
        m = memoryview(s)
    except TypeError as err:
        raise TypeError(f"expected bytes-like object, not {s.__class__.__name__}") from err
    if m.format not in ("c", "b", "B"):
        raise TypeError(f"expected single byte elements, not {m.format!r} from {s.__class__.__name__}")
    if m.ndim != 1:
        raise TypeError(f"expected 1-D data, not {m.ndim}-D data from {s.__class__.__name__}")

def encodebytes(s):
    _input_type_check(s)
    s = bytes(s)
    return b"".join([base64_encode(s[i:i + MAXBINSIZE], None, True) for i in range(0, len(s), MAXBINSIZE)])

def decodebytes(s):
    _input_type_check(s)
    return base64_decode(s, None, False)
