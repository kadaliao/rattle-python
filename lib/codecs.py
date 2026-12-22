import io

BOM_UTF8 = b"\xef\xbb\xbf"
BOM_UTF16_LE = BOM_LE = b"\xff\xfe"
BOM_UTF16_BE = BOM_BE = b"\xfe\xff"
BOM_UTF32_LE = b"\xff\xfe\x00\x00"
BOM_UTF32_BE = b"\x00\x00\xfe\xff"
BOM = BOM_UTF16 = BOM_UTF16_LE
BOM_UTF32 = BOM_UTF32_LE

class CodecInfo(tuple):
    def __new__(cls, encode, decode, streamreader=None, streamwriter=None, incrementalencoder=None, incrementaldecoder=None,
                name=None, *, _is_text_encoding=None):
        self = tuple.__new__(cls, (encode, decode, streamreader, streamwriter))
        self.name = name
        self.encode = encode
        self.decode = decode
        self.incrementalencoder = incrementalencoder
        self.incrementaldecoder = incrementaldecoder
        self.streamreader = streamreader
        self.streamwriter = streamwriter
        return self

    def __repr__(self):
        return f"<codecs.CodecInfo object for encoding {self.name}>"

_found = {}
_searches = []
_names = {
    "utf_8": "utf-8", "utf8": "utf-8", "u8": "utf-8", "ascii": "ascii", "us_ascii": "ascii", "646": "ascii",
    "latin_1": "iso8859-1", "latin1": "iso8859-1", "iso_8859_1": "iso8859-1", "iso8859_1": "iso8859-1", "l1": "iso8859-1",
    "utf_16": "utf-16", "utf16": "utf-16", "utf_16_le": "utf-16-le", "utf_16_be": "utf-16-be", "utf_32": "utf-32",
    "utf32": "utf-32", "utf_32_le": "utf-32-le", "utf_32_be": "utf-32-be", "utf_8_sig": "utf-8-sig", "cp1252": "cp1252",
    "windows_1252": "cp1252", "raw_unicode_escape": "raw-unicode-escape", "unicode_escape": "unicode-escape",
}

class Codec:
    def encode(self, input, errors="strict"):
        raise NotImplementedError

    def decode(self, input, errors="strict"):
        raise NotImplementedError


class IncrementalEncoder:
    def __init__(self, errors="strict"):
        self.errors = errors

    def encode(self, input, final=False):
        return input.encode(self._name, self.errors)

    def reset(self):
        pass

    def getstate(self):
        return 0

    def setstate(self, state):
        pass

class IncrementalDecoder:
    def __init__(self, errors="strict"):
        self.errors = errors
        self.buffer = b""

    def decode(self, input, final=False):
        data = self.buffer + bytes(input)
        self.buffer = b""
        if final:
            return data.decode(self._name, self.errors)
        for keep in range(0, min(4, len(data)) + 1):
            try:
                out = data[:len(data) - keep].decode(self._name)
            except UnicodeDecodeError:
                continue
            self.buffer = data[len(data) - keep:]
            return out
        return data.decode(self._name, self.errors)

    def reset(self):
        self.buffer = b""

    def getstate(self):
        return (self.buffer, 0)

    def setstate(self, state):
        self.buffer = state[0]

class StreamWriter:
    encoding = "utf-8"

    def __init__(self, stream, errors="strict"):
        self.stream = stream
        self.errors = errors

    def write(self, object):
        self.stream.write(object.encode(self.encoding, self.errors))

    def writelines(self, list):
        self.write("".join(list))

    def reset(self):
        pass

    def __getattr__(self, name):
        return getattr(self.stream, name)

    def __enter__(self):
        return self

    def __exit__(self, type, value, tb):
        self.stream.close()

class StreamReader:
    encoding = "utf-8"

    def __init__(self, stream, errors="strict"):
        self.stream = stream
        self.errors = errors
        self._text = None

    def _all(self):
        if self._text is None:
            self._text = io.StringIO(self.stream.read().decode(self.encoding, self.errors))
        return self._text

    def read(self, size=-1, chars=-1, firstline=False):
        return self._all().read(size)

    def readline(self, size=None, keepends=True):
        line = self._all().readline()
        return line if keepends else line.splitlines()[0]

    def readlines(self, sizehint=None, keepends=True):
        return self._all().readlines()

    def __iter__(self):
        return self

    def __next__(self):
        line = self.readline()
        if line:
            return line
        raise StopIteration

    def reset(self):
        pass

    def __getattr__(self, name):
        return getattr(self.stream, name)

    def __enter__(self):
        return self

    def __exit__(self, type, value, tb):
        self.stream.close()

def _make(name):
    def encode(input, errors="strict"):
        return input.encode(name, errors), len(input)

    def decode(input, errors="strict"):
        return bytes(input).decode(name, errors), len(input)

    class Encoder(IncrementalEncoder):
        _name = name

    class Decoder(IncrementalDecoder):
        _name = name

    class Reader(StreamReader):
        encoding = name

    class Writer(StreamWriter):
        encoding = name

    return CodecInfo(encode, decode, Reader, Writer, Encoder, Decoder, name)

def _rot13(input, errors="strict"):
    out = []
    for c in input:
        if "a" <= c <= "z":
            c = chr((ord(c) - 84) % 26 + 97)
        elif "A" <= c <= "Z":
            c = chr((ord(c) - 52) % 26 + 65)
        out.append(c)
    return "".join(out), len(input)

def _make_bytes(name):
    import base64, binascii, zlib
    if name in ("hex", "hex_codec"):
        return CodecInfo(lambda b, errors="strict": (binascii.hexlify(b), len(b)),
                         lambda b, errors="strict": (binascii.unhexlify(b), len(b)), name="hex")
    if name in ("base64", "base64_codec"):
        return CodecInfo(lambda b, errors="strict": (base64.encodebytes(b), len(b)),
                         lambda b, errors="strict": (base64.decodebytes(b), len(b)), name="base64")
    if name in ("zlib", "zip", "zlib_codec"):
        return CodecInfo(lambda b, errors="strict": (zlib.compress(b), len(b)),
                         lambda b, errors="strict": (zlib.decompress(b), len(b)), name="zlib")
    return CodecInfo(_rot13, _rot13, name="rot-13")

def lookup(encoding, /):
    if not isinstance(encoding, str):
        raise TypeError(f"lookup() argument must be str, not {type(encoding).__name__}")
    key = encoding.lower().replace("-", "_").replace(" ", "_")
    if key in _found:
        return _found[key]
    if key in _names:
        info = _make(_names[key])
    elif key in ("hex", "hex_codec", "base64", "base64_codec", "zlib", "zip", "zlib_codec", "rot13", "rot_13"):
        info = _make_bytes(key)
    else:
        info = None
        for search in _searches:
            info = search(key)
            if info is not None:
                break
        if info is None:
            try:
                "".encode(encoding)
            except LookupError:
                raise LookupError(f"unknown encoding: {encoding}") from None
            info = _make(encoding.lower())
    _found[key] = info
    return info

def register(search_function, /):
    if not callable(search_function):
        raise TypeError("argument must be callable")
    _searches.append(search_function)

def unregister(search_function, /):
    if search_function in _searches:
        _searches.remove(search_function)
        _found.clear()

def getencoder(encoding):
    return lookup(encoding).encode

def getdecoder(encoding):
    return lookup(encoding).decode

def getincrementalencoder(encoding):
    return lookup(encoding).incrementalencoder

def getincrementaldecoder(encoding):
    return lookup(encoding).incrementaldecoder

def getreader(encoding):
    return lookup(encoding).streamreader

def getwriter(encoding):
    return lookup(encoding).streamwriter

def encode(obj, encoding="utf-8", errors="strict"):
    return lookup(encoding).encode(obj, errors)[0]

def decode(obj, encoding="utf-8", errors="strict"):
    return lookup(encoding).decode(obj, errors)[0]

def utf_8_encode(str, errors=None, /):
    return str.encode("utf-8", errors or "strict"), len(str)

def utf_8_decode(data, errors=None, final=False, /):
    return bytes(data).decode("utf-8", errors or "strict"), len(data)

def ascii_encode(str, errors=None, /):
    return str.encode("ascii", errors or "strict"), len(str)

def ascii_decode(data, errors=None, /):
    return bytes(data).decode("ascii", errors or "strict"), len(data)

def latin_1_encode(str, errors=None, /):
    return str.encode("latin-1", errors or "strict"), len(str)

def latin_1_decode(data, errors=None, /):
    return bytes(data).decode("latin-1", errors or "strict"), len(data)

def escape_decode(data, errors=None, /):
    if isinstance(data, str):
        data = data.encode("latin-1")
    return data.decode("unicode-escape").encode("latin-1"), len(data)

def open(filename, mode="r", encoding=None, errors="strict", buffering=-1):
    if encoding is not None and "b" in mode:
        mode = mode.replace("b", "")
    if encoding is None:
        return io.open(filename, mode, buffering)
    return io.open(filename, mode, buffering, encoding, errors, "")

def iterencode(iterator, encoding, errors="strict", **kwargs):
    for part in iterator:
        out = encode(part, encoding, errors)
        if out:
            yield out

def iterdecode(iterator, encoding, errors="strict", **kwargs):
    decoder = getincrementaldecoder(encoding)(errors)
    for part in iterator:
        out = decoder.decode(part)
        if out:
            yield out
    out = decoder.decode(b"", True)
    if out:
        yield out

_error_handlers = {}

def register_error(errors, handler, /):
    _error_handlers[errors] = handler

def lookup_error(errors, /):
    if errors in _error_handlers:
        return _error_handlers[errors]
    if errors in ("strict", "ignore", "replace", "xmlcharrefreplace", "backslashreplace", "namereplace", "surrogateescape"):
        return globals()[errors + "_errors"] if errors + "_errors" in globals() else strict_errors
    raise LookupError(f"unknown error handler name '{errors}'")

def strict_errors(exception):
    raise exception

def ignore_errors(exception):
    return ("", exception.end)

def replace_errors(exception):
    return ("\ufffd" if isinstance(exception, UnicodeDecodeError) else "?" * (exception.end - exception.start), exception.end)
