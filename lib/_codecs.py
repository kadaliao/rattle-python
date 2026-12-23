# What codecs builds on. The codecs themselves are part of the runtime.
from _rt import codec_handler, codec_others

_found = {}
_searches = []
_handlers = {}

# The codecs whose text depends on where a stream begins have modules of their own.
_names = {
    "utf_8": "utf-8", "ascii": "ascii", "latin_1": "iso8859-1", "utf_16_le": "utf-16-le", "utf_16_be": "utf-16-be",
    "utf_32_le": "utf-32-le", "utf_32_be": "utf-32-be", "raw_unicode_escape": "raw-unicode-escape",
    "unicode_escape": "unicode-escape", "idna": "idna", "punycode": "punycode",
}
_bytes_codecs = ("hex_codec", "base64_codec", "zlib_codec", "rot_13", "quopri_codec", "uu_codec")

# The name with one underscore for each run of other characters
def _joined(encoding):
    if isinstance(encoding, bytes):
        encoding = str(encoding, "ascii")
    out = []
    gap = False
    for c in encoding:
        if c.isalnum() or c == ".":
            if gap and out:
                out.append("_")
            if c.isascii():
                out.append(c)
            gap = False
        else:
            gap = True
    return "".join(out)

def _normal(encoding):
    return _joined(encoding).lower()

def _whole(data, name, errors):
    return bytes(memoryview(data)).decode(name, errors or "strict")

def _part(data, name, errors, final):
    """The text of the bytes that are complete, and how many these are"""
    data = bytes(memoryview(data))
    n = len(data)
    if not final:
        if name == "utf-8":
            for back in range(1, min(4, n + 1)):
                b = data[n - back]
                if b >= 0xc2:
                    if back < (2 if b < 0xe0 else 3 if b < 0xf0 else 4 if b < 0xf5 else 0) and _may_go_on(data[n - back:]):
                        n -= back
                    break
                if b < 0x80:
                    break
        elif name[:6] == "utf-16":
            n -= n % 2
            if n >= 2 and data[n - 1 if name[-2:] == "le" else n - 2] & 0xfc == 0xd8:
                n -= 2
        elif name[:6] == "utf-32":
            n -= n % 4
        elif name in ("unicode-escape", "raw-unicode-escape"):
            n = _escape_end(data, name[0] == "r")
        elif name == "utf-7":
            n = _shift_start(data)
        elif name == "iso2022-jp":
            # The text is of ASCII after such an escape sequence only.
            if b"\x1b" in data and not data.endswith(b"\x1b(B"):
                n = max(data.rfind(b"\x1b(B") + 3, data.find(b"\x1b")) if b"\x1b(B" in data else data.find(b"\x1b")
        elif name in _wide_names:
            try:
                return data.decode(name, errors or "strict"), n
            except UnicodeDecodeError as e:
                if e.reason != "incomplete multibyte sequence" or e.end != n:
                    raise
                n = e.start
    return data[:n].decode(name, errors or "strict"), n

_wide_names = ("gbk", "gb2312", "gb18030", "big5", "cp950", "euc-kr", "cp949", "shift-jis", "cp932", "euc-jp")

def _shift_start(data):
    """Where the last characters in base64 of UTF-7 text start, if more of them may follow"""
    start = -1
    for i in range(len(data)):
        b = data[i:i + 1]
        if start < 0:
            if b == b"+":
                start = i
        elif not (b.isalnum() or b in b"+/"):
            start = -1
    return len(data) if start < 0 else start

def _may_go_on(data):
    """Whether the first bytes of a character can still become one"""
    if len(data) < 2:
        return True
    a, b = data[0], data[1]
    if b & 0xc0 != 0x80:
        return False
    if a == 0xe0 and b < 0xa0 or a == 0xed and b > 0x9f or a == 0xf0 and b < 0x90 or a == 0xf4 and b > 0x8f:
        return False
    return True

def _escape_end(data, raw):
    """Where an escape sequence begins that isn't complete"""
    i = 0
    n = len(data)
    while i < n:
        if data[i] != 92:
            i += 1
            continue
        if i + 1 == n:
            return i
        c = data[i + 1:i + 2]
        size = {b"u": 4, b"U": 8}.get(c, 0) if raw else {b"x": 2, b"u": 4, b"U": 8}.get(c, 0)
        j = i + 2
        if size:
            while j < n and j < i + 2 + size and data[j:j + 1] in b"0123456789abcdefABCDEF":
                j += 1
            if j == n and j < i + 2 + size:
                return i
        elif not raw and c == b"N":
            if j == n:
                return i
            if data[j] == 123:
                while j < n and data[j] != 125:
                    j += 1
                if j == n:
                    return i
                j += 1
        elif not raw and c in b"01234567":
            while j < n and j < i + 4 and data[j:j + 1] in b"01234567":
                j += 1
            if j == n and j < i + 4:
                return i
        i = j
    return n

def _encoded(text, name, errors):
    if not isinstance(text, str):
        raise TypeError(f"{name.replace('-', '_')}_encode() argument 1 must be str, not {type(text).__name__}")
    return text.encode(name, errors or "strict"), len(text)

def utf_8_encode(str, errors=None, /):
    return _encoded(str, "utf-8", errors)

def utf_8_decode(data, errors=None, final=False, /):
    return _part(data, "utf-8", errors, final)

def utf_7_encode(str, errors=None, /):
    return _encoded(str, "utf-7", errors)

def utf_7_decode(data, errors=None, final=False, /):
    return _part(data, "utf-7", errors, final)

def ascii_encode(str, errors=None, /):
    return _encoded(str, "ascii", errors)

def ascii_decode(data, errors=None, /):
    return _part(data, "ascii", errors, True)

def latin_1_encode(str, errors=None, /):
    return _encoded(str, "latin-1", errors)

def latin_1_decode(data, errors=None, /):
    return _part(data, "latin-1", errors, True)

def utf_16_le_encode(str, errors=None, /):
    return _encoded(str, "utf-16-le", errors)

def utf_16_le_decode(data, errors=None, final=False, /):
    return _part(data, "utf-16-le", errors, final)

def utf_16_be_encode(str, errors=None, /):
    return _encoded(str, "utf-16-be", errors)

def utf_16_be_decode(data, errors=None, final=False, /):
    return _part(data, "utf-16-be", errors, final)

def utf_32_le_encode(str, errors=None, /):
    return _encoded(str, "utf-32-le", errors)

def utf_32_le_decode(data, errors=None, final=False, /):
    return _part(data, "utf-32-le", errors, final)

def utf_32_be_encode(str, errors=None, /):
    return _encoded(str, "utf-32-be", errors)

def utf_32_be_decode(data, errors=None, final=False, /):
    return _part(data, "utf-32-be", errors, final)

def utf_16_encode(str, errors=None, byteorder=0, /):
    return _encoded(str, "utf-16-le" if byteorder < 0 else "utf-16-be" if byteorder > 0 else "utf-16", errors)

def utf_16_decode(data, errors=None, final=False, /):
    return utf_16_ex_decode(data, errors, 0, final)[:2]

def utf_16_ex_decode(data, errors=None, byteorder=0, final=False, /):
    data = bytes(memoryview(data))
    skip = 0
    if byteorder == 0 and len(data) >= 2:
        if data[:2] == b"\xff\xfe":
            byteorder, skip = -1, 2
        elif data[:2] == b"\xfe\xff":
            byteorder, skip = 1, 2
    text, used = _part(data[skip:], "utf-16-be" if byteorder > 0 else "utf-16-le", errors, final)
    return text, used + skip, byteorder

def utf_32_encode(str, errors=None, byteorder=0, /):
    return _encoded(str, "utf-32-le" if byteorder < 0 else "utf-32-be" if byteorder > 0 else "utf-32", errors)

def utf_32_decode(data, errors=None, final=False, /):
    return utf_32_ex_decode(data, errors, 0, final)[:2]

def utf_32_ex_decode(data, errors=None, byteorder=0, final=False, /):
    data = bytes(memoryview(data))
    skip = 0
    if byteorder == 0 and len(data) >= 4:
        if data[:4] == b"\xff\xfe\0\0":
            byteorder, skip = -1, 4
        elif data[:4] == b"\0\0\xfe\xff":
            byteorder, skip = 1, 4
    text, used = _part(data[skip:], "utf-32-be" if byteorder > 0 else "utf-32-le", errors, final)
    return text, used + skip, byteorder

def unicode_escape_encode(str, errors=None, /):
    return _encoded(str, "unicode-escape", errors)

def unicode_escape_decode(data, errors=None, final=True, /):
    return _part(data.encode() if isinstance(data, str) else data, "unicode-escape", errors, final)

def raw_unicode_escape_encode(str, errors=None, /):
    return _encoded(str, "raw-unicode-escape", errors)

def raw_unicode_escape_decode(data, errors=None, final=True, /):
    return _part(data.encode() if isinstance(data, str) else data, "raw-unicode-escape", errors, final)

def readbuffer_encode(data, errors=None, /):
    return data.encode() if isinstance(data, str) else bytes(memoryview(data)), len(data)

def escape_encode(data, errors=None, /):
    if not isinstance(data, bytes):
        raise TypeError(f"escape_encode() argument 1 must be bytes, not {type(data).__name__}")
    out = bytearray()
    for b in data:
        if b in (39, 92):
            out += b"\\" + bytes((b,))
        elif b in (9, 10, 13):
            out += {9: b"\\t", 10: b"\\n", 13: b"\\r"}[b]
        elif 32 <= b < 127:
            out.append(b)
        else:
            out += f"\\x{b:02x}".encode()
    return bytes(out), len(data)

def escape_decode(data, errors=None, /):
    if isinstance(data, str):
        data = data.encode()
    data = bytes(memoryview(data))
    out = bytearray()
    i = 0
    n = len(data)
    plain = {10: b"", 92: b"\\", 39: b"'", 34: b'"', 98: b"\b", 102: b"\f", 116: b"\t", 110: b"\n", 114: b"\r", 118: b"\v", 97: b"\a"}
    while i < n:
        if data[i] != 92:
            out.append(data[i])
            i += 1
            continue
        i += 1
        if i == n:
            raise ValueError("Trailing \\ in string")
        c = data[i]
        i += 1
        if c in plain:
            out += plain[c]
        elif 48 <= c <= 55:
            code = c - 48
            j = i
            while j < n and j < i + 2 and 48 <= data[j] <= 55:
                code = code * 8 + data[j] - 48
                j += 1
            i = j
            out.append(code & 255)
        elif c == 120:
            digits = data[i:i + 2]
            if len(digits) == 2 and all([d in b"0123456789abcdefABCDEF" for d in digits]):
                out.append(int(digits, 16))
                i += 2
                continue
            if not errors or errors == "strict":
                raise ValueError(f"invalid \\x escape at position {i - 2}")
            if errors == "replace":
                out += b"?"
            elif errors != "ignore":
                raise ValueError(f"decoding error; unknown error handling code: {errors}")
            if digits and digits[:1] in b"0123456789abcdefABCDEF":
                i += 1
        else:
            out += b"\\"
            i -= 1
    return bytes(out), n

def charmap_build(map, /):
    return {ord(c): i for i, c in enumerate(map) if c != "\ufffe"}

def charmap_encode(str, errors=None, mapping=None, /):
    if mapping is None:
        return _encoded(str, "latin-1", errors)
    out = bytearray()
    i = 0
    while i < len(str):
        try:
            found = mapping[ord(str[i])]
        except LookupError:
            found = None
        if isinstance(found, int):
            if not 0 <= found < 256:
                raise TypeError("character mapping must be in range(256)")
            out.append(found)
            i += 1
        elif isinstance(found, bytes):
            out += found
            i += 1
        elif found is None:
            end = i + 1
            while end < len(str) and _missing(mapping, str[end]):
                end += 1
            new, i = _handle(errors, UnicodeEncodeError("charmap", str, i, end, "character maps to <undefined>"))
            out += new if isinstance(new, bytes) else charmap_encode(new, "strict", mapping)[0]
        else:
            raise TypeError(f"character mapping must return integer, bytes or None, not {type(found).__name__}")
    return bytes(out), len(str)

def _missing(mapping, c):
    try:
        return mapping[ord(c)] is None
    except LookupError:
        return True

def charmap_decode(data, errors=None, mapping=None, /):
    if mapping is None:
        return latin_1_decode(data, errors)
    data = bytes(memoryview(data))
    out = []
    i = 0
    while i < len(data):
        try:
            found = mapping[data[i]]
        except LookupError:
            found = None
        if isinstance(found, int):
            if not 0 <= found < 0x110000:
                raise TypeError("character mapping must be in range(0x110000)")
            found = None if found == 0xfffe else chr(found)
        if found is None or found == "\ufffe":
            new, i = _handle(errors, UnicodeDecodeError("charmap", data, i, i + 1, "character maps to <undefined>"))
            out.append(new)
        elif isinstance(found, str):
            out.append(found)
            i += 1
        else:
            raise TypeError("character mapping must return integer, None or str")
    return "".join(out), len(data)

def _handle(errors, exception):
    new, at = lookup_error(errors or "strict")(exception)
    return new, at + len(exception.object) if at < 0 else at

def register_error(errors, handler, /):
    if not callable(handler):
        raise TypeError("handler must be callable")
    _handlers[errors] = handler
    if errors not in _known_handlers:
        codec_handler(errors, handler)

def lookup_error(errors, /):
    if errors in _handlers:
        return _handlers[errors]
    if errors in _known_handlers:
        return _known_handlers[errors]
    raise LookupError(f"unknown error handler name '{errors}'")

def _check(exception):
    if not isinstance(exception, (UnicodeEncodeError, UnicodeDecodeError, UnicodeTranslateError)):
        raise TypeError(f"don't know how to handle {type(exception).__name__} in error callback")

def _span(exception):
    size = len(exception.object)
    start = min(max(exception.start, 0), max(size - 1, 0))
    return start, max(min(exception.end, size), 1)

def strict_errors(exception, /):
    if isinstance(exception, Exception):
        raise exception
    raise TypeError("codec must pass exception instance")

def ignore_errors(exception, /):
    _check(exception)
    return "", _span(exception)[1]

def replace_errors(exception, /):
    _check(exception)
    start, end = _span(exception)
    if isinstance(exception, UnicodeDecodeError):
        return "\ufffd", end
    return ("?" if isinstance(exception, UnicodeEncodeError) else "\ufffd") * (end - start), end

def xmlcharrefreplace_errors(exception, /):
    if not isinstance(exception, UnicodeEncodeError):
        raise TypeError(f"don't know how to handle {type(exception).__name__} in error callback")
    start, end = _span(exception)
    return "".join([f"&#{ord(c)};" for c in exception.object[start:end]]), end

def _escaped(c):
    code = ord(c)
    return f"\\x{code:02x}" if code < 256 else f"\\u{code:04x}" if code < 65536 else f"\\U{code:08x}"

def backslashreplace_errors(exception, /):
    _check(exception)
    start, end = _span(exception)
    if isinstance(exception, UnicodeDecodeError):
        return "".join([f"\\x{b:02x}" for b in exception.object[start:end]]), end
    return "".join([_escaped(c) for c in exception.object[start:end]]), end

def namereplace_errors(exception, /):
    if not isinstance(exception, UnicodeEncodeError):
        raise TypeError(f"don't know how to handle {type(exception).__name__} in error callback")
    from unicodedata import name
    start, end = _span(exception)
    out = []
    for c in exception.object[start:end]:
        found = name(c, None)
        out.append(_escaped(c) if found is None else f"\\N{{{found}}}")
    return "".join(out), end

def surrogateescape_errors(exception, /):
    if isinstance(exception, UnicodeEncodeError):
        start, end = _span(exception)
        out = bytearray()
        for c in exception.object[start:end]:
            if not 0xdc80 <= ord(c) <= 0xdcff:
                raise exception
            out.append(ord(c) - 0xdc00)
        return bytes(out), end
    if isinstance(exception, UnicodeDecodeError):
        start, end = _span(exception)
        out = []
        for b in exception.object[start:min(end, start + 4)]:
            if b < 128:
                break
            out.append(chr(0xdc00 + b))
        if not out:
            raise exception
        return "".join(out), start + len(out)
    raise TypeError(f"don't know how to handle {type(exception).__name__} in error callback")

def surrogatepass_errors(exception, /):
    if isinstance(exception, UnicodeEncodeError):
        start, end = _span(exception)
        return exception.object[start:end].encode(exception.encoding, "surrogatepass"), end
    if isinstance(exception, UnicodeDecodeError):
        start, end = _span(exception)
        size = 4 if "32" in exception.encoding else 2 if "16" in exception.encoding else 3
        try:
            text = exception.object[start:start + size].decode(exception.encoding, "surrogatepass")
        except UnicodeDecodeError:
            raise exception from None
        if len(text) != 1:
            raise exception
        return text, start + size
    raise TypeError(f"don't know how to handle {type(exception).__name__} in error callback")

_known_handlers = {
    "strict": strict_errors, "ignore": ignore_errors, "replace": replace_errors, "xmlcharrefreplace": xmlcharrefreplace_errors,
    "backslashreplace": backslashreplace_errors, "namereplace": namereplace_errors, "surrogateescape": surrogateescape_errors,
    "surrogatepass": surrogatepass_errors,
}

def _make(name, label):
    """The CodecInfo of a codec of the runtime"""
    import codecs
    own = {"iso8859-1": "latin-1"}.get(name, name)

    def encode(input, errors="strict"):
        return _encoded(input, own, errors)

    def decode(input, errors="strict"):
        return _part(input, own, errors, True)

    def decode_part(input, errors="strict", final=False):
        return _part(input, own, errors, final)

    class IncrementalEncoder(codecs.IncrementalEncoder):
        def encode(self, input, final=False):
            return encode(input, self.errors)[0]

    class IncrementalDecoder(codecs.BufferedIncrementalDecoder):
        def _buffer_decode(self, input, errors, final):
            return _part(input, own, errors, final)

    class StreamWriter(codecs.StreamWriter):
        def encode(self, input, errors="strict"):
            return encode(input, errors)

    class StreamReader(codecs.StreamReader):
        def decode(self, input, errors="strict"):
            return _part(input, own, errors, False)

    return codecs.CodecInfo(encode, decode, StreamReader, StreamWriter, IncrementalEncoder, IncrementalDecoder, label)

def _make_bytes(name):
    """The codecs from bytes to bytes, and rot13"""
    import codecs
    if name == "hex_codec":
        from binascii import b2a_hex as pack, a2b_hex as unpack
    elif name == "base64_codec":
        from base64 import encodebytes as pack, decodebytes as unpack
    elif name == "zlib_codec":
        from zlib import compress as pack, decompress as unpack
    elif name == "quopri_codec":
        import quopri

        def pack(data):
            return quopri.encodestring(data, quotetabs=True)

        unpack = quopri.decodestring
    elif name == "uu_codec":
        from binascii import b2a_uu, a2b_uu

        def pack(data):
            lines = [b2a_uu(data[i:i + 45]) for i in range(0, len(data), 45)]
            return b"begin 666 <data>\n" + b"".join(lines) + b" \nend\n"

        def unpack(data):
            lines = data.split(b"\n")
            while lines and not lines[0].startswith(b"begin"):
                lines.pop(0)
            if not lines:
                raise ValueError('Missing "begin" line in input data')
            out = []
            for line in lines[1:]:
                if not line or line == b"end":
                    break
                out.append(a2b_uu(line))
            return b"".join(out)
    else:
        def pack(text):
            out = []
            for c in text:
                if "a" <= c <= "z":
                    c = chr((ord(c) - 84) % 26 + 97)
                elif "A" <= c <= "Z":
                    c = chr((ord(c) - 52) % 26 + 65)
                out.append(c)
            return "".join(out)

        unpack = pack

    def encode(input, errors="strict"):
        assert errors == "strict"
        return pack(input), len(input)

    def decode(input, errors="strict"):
        assert errors == "strict"
        return unpack(input), len(input)

    class IncrementalEncoder(codecs.IncrementalEncoder):
        def encode(self, input, final=False):
            return encode(input, self.errors)[0]

    class IncrementalDecoder(codecs.IncrementalDecoder):
        def decode(self, input, final=False):
            return decode(input, self.errors)[0]

    class StreamWriter(codecs.StreamWriter):
        charbuffertype = bytes

        def encode(self, input, errors="strict"):
            return encode(input, errors)

    class StreamReader(codecs.StreamReader):
        charbuffertype = bytes

        def decode(self, input, errors="strict"):
            return decode(input, errors)

    label = {"hex_codec": "hex", "base64_codec": "base64", "zlib_codec": "zlib", "quopri_codec": "quopri", "uu_codec": "uu"}
    return codecs.CodecInfo(encode, decode, StreamReader, StreamWriter, IncrementalEncoder, IncrementalDecoder,
                            label.get(name, "rot-13"), _is_text_encoding=False)

def _make_charmap():
    import codecs

    class IncrementalEncoder(codecs.IncrementalEncoder):
        def __init__(self, errors="strict", mapping=None):
            codecs.IncrementalEncoder.__init__(self, errors)
            self.mapping = mapping

        def encode(self, input, final=False):
            return charmap_encode(input, self.errors, self.mapping)[0]

    class IncrementalDecoder(codecs.IncrementalDecoder):
        def __init__(self, errors="strict", mapping=None):
            codecs.IncrementalDecoder.__init__(self, errors)
            self.mapping = mapping

        def decode(self, input, final=False):
            return charmap_decode(input, self.errors, self.mapping)[0]

    return codecs.CodecInfo(charmap_encode, charmap_decode, codecs.StreamReader, codecs.StreamWriter,
                            IncrementalEncoder, IncrementalDecoder, "charmap")

def _builtin(encoding):
    from encodings.aliases import aliases
    name = _normal(encoding)
    name = aliases.get(name) or aliases.get(name.replace(".", "_")) or name
    if name == "utf_16":
        from encodings.utf_16 import getregentry
        return getregentry()
    if name == "utf_32":
        from encodings.utf_32 import getregentry as made
        return made()
    if name == "utf_8_sig":
        from encodings.utf_8_sig import getregentry as made_sig
        return made_sig()
    if name == "idna":
        from encodings.idna import getregentry as made_idna
        return made_idna()
    if name == "undefined":
        from encodings.undefined import getregentry as made_undefined
        return made_undefined()
    if name == "charmap":
        return _make_charmap()
    if name in _bytes_codecs:
        return _make_bytes(name)
    if name in _names:
        return _make(_names[name], _names[name])
    label = name.replace("_", "-")
    try:
        "".encode(label)
    except LookupError:
        return None
    return _make(label, name if label in _wide_names or name == "iso2022_jp" else label)

def lookup(encoding, /):
    if not isinstance(encoding, str):
        raise TypeError(f"lookup() argument must be str, not {type(encoding).__name__}")
    if "\0" in encoding:
        raise ValueError("embedded null character")
    key = "".join([c.lower() if c.isascii() else c for c in encoding]).replace(" ", "_")
    if key in _found:
        return _found[key]
    if len(_found) > 2000:
        _found.clear()
    asked = key.replace("_", "-")
    if asked in _asking:
        raise LookupError(f"unknown encoding: {encoding}")
    _asking.append(asked)
    try:
        info = _builtin(key)
    finally:
        _asking.remove(asked)
    if info is None:
        for search in _searches:
            info = search(key)
            if info is not None:
                if not isinstance(info, tuple) or len(info) != 4:
                    raise TypeError("codec search functions must return 4-tuples")
                break
    if info is None:
        raise LookupError(f"unknown encoding: {encoding}")
    _found[key] = info
    return info

# Names that lookup() is at, as the runtime asks it for those that it doesn't know
_asking = []

def _from_runtime(way, object, encoding, errors):
    info = lookup(encoding)
    if not getattr(info, "_is_text_encoding", True):
        raise LookupError(f"{encoding!r} is not a text encoding; use codecs.{way}() to handle arbitrary codecs")
    return _run(info, way, object, encoding, errors)

def _run(info, way, object, encoding, errors):
    try:
        out = (info[0] if way == "encode" else info[1])(object, errors)
    except Exception as e:
        e.add_note(f"{'encoding' if way == 'encode' else 'decoding'} with '{encoding}' codec failed")
        raise
    if not isinstance(out, tuple) or len(out) != 2:
        raise TypeError("encoder must return a tuple (object, integer)" if way == "encode" else "decoder must return a tuple (object,integer)")
    return out[0]

def register(search_function, /):
    if not callable(search_function):
        raise TypeError("argument must be callable")
    _searches.append(search_function)
    codec_others(_from_runtime)

def unregister(search_function, /):
    if search_function in _searches:
        _searches.remove(search_function)
        _found.clear()

def encode(obj, encoding="utf-8", errors="strict"):
    return _run(lookup(encoding), "encode", obj, encoding, errors)

def decode(obj, encoding="utf-8", errors="strict"):
    return _run(lookup(encoding), "decode", obj, encoding, errors)
