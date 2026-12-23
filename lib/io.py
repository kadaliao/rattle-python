from _rt import io_class, file_class
from abc import ABCMeta

TextIOWrapper = io_class("TextIOWrapper")
StringIO = io_class("StringIO")
BytesIO = io_class("BytesIO")
UnsupportedOperation = io_class("UnsupportedOperation")
DEFAULT_BUFFER_SIZE = 131072
SEEK_SET = 0
SEEK_CUR = 1
SEEK_END = 2
open = io_class("open")

__all__ = ["BlockingIOError", "open", "open_code", "IOBase", "RawIOBase", "FileIO", "BytesIO", "StringIO", "BufferedIOBase",
           "BufferedReader", "BufferedWriter", "BufferedRWPair", "BufferedRandom", "TextIOBase", "TextIOWrapper",
           "UnsupportedOperation", "SEEK_SET", "SEEK_CUR", "SEEK_END", "DEFAULT_BUFFER_SIZE", "IncrementalNewlineDecoder"]

BlockingIOError = BlockingIOError

def open_code(path):
    return open(path, "rb")

def text_encoding(encoding, stacklevel=2, /):
    return "utf-8" if encoding is None else encoding

# The classes that programs make their own files from
class IOBase(metaclass=ABCMeta):
    __closed = False

    def _unsupported(self, name):
        raise UnsupportedOperation(f"{type(self).__name__}.{name}() not supported")

    def seek(self, pos, whence=0):
        self._unsupported("seek")

    def tell(self):
        return self.seek(0, 1)

    def truncate(self, pos=None):
        self._unsupported("truncate")

    def flush(self):
        self._checkClosed()

    def close(self):
        if not self.__closed:
            try:
                self.flush()
            finally:
                self.__closed = True

    def seekable(self):
        return False

    def readable(self):
        return False

    def writable(self):
        return False

    @property
    def closed(self):
        return self.__closed

    def _checkClosed(self, msg=None):
        if self.closed:
            raise ValueError("I/O operation on closed file." if msg is None else msg)

    def __enter__(self):
        self._checkClosed()
        return self

    def __exit__(self, *args):
        self.close()

    def __del__(self):
        try:
            closed = self.closed
        except AttributeError:
            # The object never came to be.
            return
        if not closed:
            self.close()

    def fileno(self):
        self._unsupported("fileno")

    def isatty(self):
        self._checkClosed()
        return False

    def readline(self, size=-1):
        if size is None:
            size = -1
        parts = bytearray()
        while size < 0 or len(parts) < size:
            b = self.read(1)
            if not b:
                break
            parts += b
            if parts.endswith(b"\n"):
                break
        return bytes(parts)

    def __iter__(self):
        self._checkClosed()
        return self

    def __next__(self):
        line = self.readline()
        if not line:
            raise StopIteration
        return line

    def readlines(self, hint=None):
        if hint is None or hint <= 0:
            return list(self)
        n = 0
        lines = []
        for line in self:
            lines.append(line)
            n += len(line)
            if n >= hint:
                break
        return lines

    def writelines(self, lines):
        self._checkClosed()
        for line in lines:
            self.write(line)

class RawIOBase(IOBase):
    def read(self, size=-1):
        if size is None:
            size = -1
        if size < 0:
            return self.readall()
        b = bytearray(size)
        n = self.readinto(b)
        if n is None:
            return None
        return bytes(b[:n])

    def readall(self):
        parts = bytearray()
        while data := self.read(DEFAULT_BUFFER_SIZE):
            parts += data
        return bytes(parts)

    def readinto(self, b):
        self._unsupported("readinto")

    def write(self, b):
        self._unsupported("write")

class BufferedIOBase(IOBase):
    def read(self, size=-1):
        self._unsupported("read")

    def read1(self, size=-1):
        self._unsupported("read1")

    def readinto(self, b):
        data = self.read(len(b))
        n = len(data)
        b[:n] = data
        return n

    def readinto1(self, b):
        return self.readinto(b)

    def write(self, b):
        self._unsupported("write")

    def detach(self):
        self._unsupported("detach")

class TextIOBase(IOBase):
    encoding = None
    newlines = None
    errors = None

    def read(self, size=-1):
        self._unsupported("read")

    def write(self, s):
        self._unsupported("write")

    def readline(self):
        self._unsupported("readline")

    def detach(self):
        self._unsupported("detach")

BufferedIOBase.register(BytesIO)
TextIOBase.register(StringIO)
TextIOBase.register(TextIOWrapper)

# Files that are open are objects of the runtime. Those around any other object are of the classes that _pyio has.
import _pyio
from _pyio import IncrementalNewlineDecoder, BufferedRWPair

_Reader = io_class("BufferedReader")
_Writer = io_class("BufferedWriter")
_Random = io_class("BufferedRandom")
_Raw = io_class("FileIO")
_Text = TextIOWrapper

class _PyReader(_pyio.BufferedReader, _Reader):
    __module__ = "_io"

class _PyWriter(_pyio.BufferedWriter, _Writer):
    __module__ = "_io"

class _PyText(_pyio.TextIOWrapper, _Text):
    __module__ = "_io"

    @property
    def buffer(self):
        if self._buffer is None:
            raise ValueError("underlying buffer has been detached")
        return self._buffer

    def __del__(self):
        if self._buffer is not None:
            super().__del__()

class _PyRandom(_pyio.BufferedRandom, _Random):
    __module__ = "_io"

class _PyRaw(_pyio.FileIO, _Raw):
    __module__ = "_io"

    def __new__(cls, *args, **kwargs):
        if cls is _PyRaw:
            return _raw_file(*args, **kwargs)
        return _Raw.__new__(cls)

def _raw_file(file, mode="r", closefd=True, opener=None):
    if isinstance(file, float):
        raise TypeError("integer argument expected, got float")
    if not isinstance(mode, str):
        raise TypeError(f"FileIO() argument 2 must be str, not {type(mode).__name__}")
    if mode.strip("rwaxb+"):
        raise ValueError(f"invalid mode: {mode}")
    if sum(map(mode.count, "rwax")) != 1 or mode.count("+") > 1:
        raise ValueError("Must have exactly one of create/read/write/append mode and at most one plus")
    if "b" not in mode:
        mode += "b"
    return open(file, mode, 0, None, None, None, closefd, opener)

def _named(cls, own):
    cls.__name__ = cls.__qualname__ = own.__name__
    return file_class(own, cls)

BufferedReader = _named(_PyReader, _Reader)
BufferedWriter = _named(_PyWriter, _Writer)
BufferedRandom = _named(_PyRandom, _Random)
FileIO = _named(_PyRaw, _Raw)
TextIOWrapper = _named(_PyText, _Text)
BufferedIOBase.register(_Reader)
BufferedIOBase.register(_Writer)
BufferedIOBase.register(_Random)
RawIOBase.register(_Raw)
