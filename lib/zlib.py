from _rt import zlib_crc32, zlib_adler32, zlib_decompress, library_error_class

error = library_error_class("zlib.error")
MAX_WBITS = 15
DEF_BUF_SIZE = 16384

def crc32(data, value=0, /):
    return zlib_crc32(data, value)

def adler32(data, value=1, /):
    return zlib_adler32(data, value)

def decompress(data, /, wbits=MAX_WBITS, bufsize=DEF_BUF_SIZE):
    return zlib_decompress(data, wbits)
