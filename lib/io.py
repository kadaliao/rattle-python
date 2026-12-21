from _rt import memory_file
from builtins import open
from abc import ABC, ABCMeta

DEFAULT_BUFFER_SIZE = 8192
SEEK_SET = 0
SEEK_CUR = 1
SEEK_END = 2
_File = type(memory_file(None, False))

class UnsupportedOperation(OSError, ValueError):
    pass

class IOBase(metaclass=ABCMeta):
    def close(self):
        pass

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()

    def flush(self):
        pass

    def readable(self):
        return False

    def writable(self):
        return False

    def seekable(self):
        return False

    def isatty(self):
        return False

class RawIOBase(IOBase):
    pass

class BufferedIOBase(IOBase):
    pass

class TextIOBase(IOBase):
    pass

IOBase.register(_File)
TextIOBase.register(_File)
BufferedIOBase.register(_File)
TextIOWrapper = _File
BufferedReader = _File
BufferedWriter = _File
FileIO = _File

def StringIO(initial_value="", newline="\n"):
    return memory_file(initial_value, False)

def BytesIO(initial_bytes=b""):
    return memory_file(initial_bytes, True)

def text_encoding(encoding, stacklevel=2):
    return encoding or "utf-8"
