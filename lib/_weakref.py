from _rt import weak_hold, weak_watch, weak_all

class ReferenceType:
    __module__ = "weakref"

    def __new__(cls, object, callback=None, /, *args):
        if cls is ReferenceType and callback is None:
            for r in weak_all(object):
                if type(r) is ReferenceType and r.__callback__ is None:
                    return r
        hold = weak_hold(object)
        self = super().__new__(cls)
        self._hold = hold
        self.__callback__ = callback
        self._hash = None
        weak_watch(object, self)
        return self

    def __init__(self, object, callback=None, /):
        pass

    def __call__(self):
        return self._hold()

    def __eq__(self, other):
        if not isinstance(other, ReferenceType):
            return NotImplemented
        a, b = self._hold(), other._hold()
        if a is None or b is None:
            return self is other
        return a == b

    def __ne__(self, other):
        if not isinstance(other, ReferenceType):
            return NotImplemented
        return not ReferenceType.__eq__(self, other)

    def __hash__(self):
        if self._hash is None:
            object = self._hold()
            if object is None:
                raise TypeError("weak object has gone away")
            self._hash = hash(object)
        return self._hash

    def __repr__(self):
        object = self._hold()
        if object is None:
            return f"<weakref at {id(self):#x}; dead>"
        return f"<weakref at {id(self):#x}; to '{type(object).__name__}' at {id(object):#x}>"

    def __class_getitem__(cls, item):
        from types import GenericAlias
        return GenericAlias(cls, item)

ref = ReferenceType

def _strong(proxy):
    object = _get(proxy, "_hold")()
    if object is None:
        raise ReferenceError("weakly-referenced object no longer exists")
    return object

_get = object.__getattribute__

class ProxyType:
    __module__ = "weakref"

    def __init__(self, object, callback=None):
        _set(self, "_hold", weak_hold(object))
        _set(self, "_callback", callback)
        _set(self, "__callback__", callback)
        if callback is not None:
            weak_watch(object, self)

    def __getattribute__(self, name):
        if name == "__callback__":
            return _get(self, "_callback")
        return getattr(_strong(self), name)

    def __setattr__(self, name, value):
        setattr(_strong(self), name, value)

    def __delattr__(self, name):
        delattr(_strong(self), name)

    def __str__(self):
        return str(_strong(self))

    def __repr__(self):
        object = _get(self, "_hold")()
        return f"<weakproxy at {id(self):#x}; to '{type(object).__name__}' at {id(object):#x}>"

    def __bool__(self):
        return bool(_strong(self))

    def __len__(self):
        return len(_strong(self))

    def __getitem__(self, key):
        return _strong(self)[key]

    def __setitem__(self, key, value):
        _strong(self)[key] = value

    def __delitem__(self, key):
        del _strong(self)[key]

    def __contains__(self, item):
        return item in _strong(self)

    def __iter__(self):
        return iter(_strong(self))

    def __next__(self):
        return next(_strong(self))

    def __lt__(self, other): return _strong(self) < _plain(other)
    def __le__(self, other): return _strong(self) <= _plain(other)
    def __gt__(self, other): return _strong(self) > _plain(other)
    def __ge__(self, other): return _strong(self) >= _plain(other)
    def __eq__(self, other): return _strong(self) == _plain(other)
    def __ne__(self, other): return _strong(self) != _plain(other)
    __hash__ = None

    def __add__(self, other): return _strong(self) + _plain(other)
    def __radd__(self, other): return _plain(other) + _strong(self)
    def __sub__(self, other): return _strong(self) - _plain(other)
    def __rsub__(self, other): return _plain(other) - _strong(self)
    def __mul__(self, other): return _strong(self) * _plain(other)
    def __rmul__(self, other): return _plain(other) * _strong(self)
    def __truediv__(self, other): return _strong(self) / _plain(other)
    def __rtruediv__(self, other): return _plain(other) / _strong(self)
    def __floordiv__(self, other): return _strong(self) // _plain(other)
    def __rfloordiv__(self, other): return _plain(other) // _strong(self)
    def __mod__(self, other): return _strong(self) % _plain(other)
    def __rmod__(self, other): return _plain(other) % _strong(self)
    def __pow__(self, other): return _strong(self) ** _plain(other)
    def __neg__(self): return -_strong(self)
    def __abs__(self): return abs(_strong(self))
    def __int__(self): return int(_strong(self))
    def __float__(self): return float(_strong(self))
    def __index__(self): return _strong(self).__index__()

class CallableProxyType(ProxyType):
    def __call__(self, *args, **kwargs):
        return _strong(self)(*args, **kwargs)

_set = object.__setattr__

def _plain(x):
    return _strong(x) if isinstance(x, ProxyType) else x

def proxy(object, callback=None, /):
    return (CallableProxyType if callable(object) else ProxyType)(object, callback)

def getweakrefs(object, /):
    return weak_all(object)

def getweakrefcount(object, /):
    return len(weak_all(object))

def _remove_dead_weakref(dct, key, /):
    wr = dct.get(key)
    if wr is not None and wr() is None:
        del dct[key]
