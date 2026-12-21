from _rt import copy_shallow, copy_deep

class Error(Exception):
    pass

error = Error
copy = copy_shallow

def deepcopy(x, memo=None, _nil=[]):
    return copy_deep(x, memo)

def replace(obj, /, **changes):
    func = getattr(obj.__class__, "__replace__", None)
    if func is None:
        raise TypeError(f"replace() does not support {obj.__class__.__name__} objects")
    return func(obj, **changes)

__all__ = ["Error", "copy", "deepcopy", "replace"]
