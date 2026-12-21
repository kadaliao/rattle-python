from _rt import io_class

IOBase = io_class("IOBase")
RawIOBase = IOBase
TextIOBase = io_class("TextIOBase")
BufferedIOBase = io_class("BufferedIOBase")
TextIOWrapper = io_class("TextIOWrapper")
StringIO = io_class("StringIO")
BytesIO = io_class("BytesIO")
BufferedReader = io_class("BufferedReader")
BufferedWriter = BufferedReader
UnsupportedOperation = io_class("UnsupportedOperation")
DEFAULT_BUFFER_SIZE = 131072
SEEK_SET = 0
SEEK_CUR = 1
SEEK_END = 2
open = io_class("open")
FileIO = BufferedReader
BufferedRandom = BufferedReader

def open_code(path):
    return open(path, "rb")

def text_encoding(encoding, stacklevel=2, /):
    return "utf-8" if encoding is None else encoding
