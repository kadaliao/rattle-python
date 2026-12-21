from _rt import struct_size, struct_pack, struct_pack_into, struct_unpack, struct_unpack_from, struct_unpack_all, library_error_class

__all__ = ["calcsize", "pack", "pack_into", "unpack", "unpack_from", "iter_unpack", "Struct", "error"]

error = library_error_class("struct.error")

def calcsize(format, /):
    return struct_size(format)

def pack(format, /, *v):
    return struct_pack(format, v)

def pack_into(format, buffer, offset, /, *v):
    struct_pack_into(format, buffer, offset, v)

def unpack(format, buffer, /):
    return struct_unpack(format, buffer)

def unpack_from(format, /, buffer, offset=0):
    return struct_unpack_from(format, buffer, offset)

def iter_unpack(format, buffer, /):
    return iter(struct_unpack_all(format, buffer))

class Struct:
    def __init__(self, format):
        self.size = struct_size(format)
        self.format = format.decode("latin-1") if isinstance(format, (bytes, bytearray)) else format

    def pack(self, *v):
        return struct_pack(self.format, v)

    def pack_into(self, buffer, offset, /, *v):
        struct_pack_into(self.format, buffer, offset, v)

    def unpack(self, buffer, /):
        return struct_unpack(self.format, buffer)

    def unpack_from(self, /, buffer, offset=0):
        return struct_unpack_from(self.format, buffer, offset)

    def iter_unpack(self, buffer, /):
        return iter(struct_unpack_all(self.format, buffer))

    def __repr__(self):
        return f"{type(self).__name__}({self.format!r})"
