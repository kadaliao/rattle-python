from _codecs import _found as _cache, _joined as normalize_encoding

_MAXCACHE = 2000

class CodecRegistryError(LookupError, SystemError):
    pass
