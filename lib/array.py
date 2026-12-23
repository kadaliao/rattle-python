from _rt import array_class, array_rebuild

array = array_class()
ArrayType = array
typecodes = "bBuwhHiIlLqQfd"

def _array_reconstructor(arraytype, typecode, mformat_code, items, /):
    """Internal. Used for pickling support."""
    from struct import calcsize, unpack
    if not isinstance(arraytype, type):
        raise TypeError(f"first argument must be a type object, not {type(arraytype).__name__}")
    if not issubclass(arraytype, array):
        raise TypeError(f"{arraytype.__name__} is not a subtype of array.array")
    if not isinstance(typecode, str) or len(typecode) != 1:
        raise TypeError("array_reconstructor() argument 2 must be a unicode character")
    if typecode not in "bBuwhHiIlLqQfd":
        raise ValueError("second parameter must be a valid type code")
    if not isinstance(mformat_code, int):
        raise TypeError(f"'{type(mformat_code).__name__}' object cannot be interpreted as an integer")
    if not 0 <= mformat_code <= 21:
        raise ValueError("third parameter must be a valid machine format code.")
    if not isinstance(items, bytes):
        raise TypeError(f"fourth argument should be bytes, not {type(items).__name__}")
    if mformat_code >= 18:
        encoding = ("utf-16-le", "utf-16-be", "utf-32-le", "utf-32-be")[mformat_code - 18]
        return arraytype(typecode, items.decode(encoding))
    code = "BbHHhhIIiiQQqqffdd"[mformat_code]
    how = ">" if mformat_code >= 2 and mformat_code % 2 else "<"
    size = calcsize(how + code)
    if len(items) % size:
        raise ValueError("bytes length not a multiple of item size")
    return arraytype(typecode, list(unpack(f"{how}{len(items) // size}{code}", items)))

array_rebuild(_array_reconstructor)
