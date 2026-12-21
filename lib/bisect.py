from _rt import list_bisect

def bisect_left(a, x, lo=0, hi=None, *, key=None):
    if key is None and isinstance(a, list):
        return list_bisect(a, x, lo, hi, False)
    return _search(a, x, lo, hi, key, False)

def bisect_right(a, x, lo=0, hi=None, *, key=None):
    if key is None and isinstance(a, list):
        return list_bisect(a, x, lo, hi, True)
    return _search(a, x, lo, hi, key, True)

def _search(a, x, lo, hi, key, right):
    if lo < 0:
        raise ValueError("lo must be non-negative")
    if hi is None:
        hi = len(a)
    while lo < hi:
        mid = (lo + hi) // 2
        y = a[mid] if key is None else key(a[mid])
        if (not x < y) if right else (y < x):
            lo = mid + 1
        else:
            hi = mid
    return lo

def insort_right(a, x, lo=0, hi=None, *, key=None):
    a.insert(bisect_right(a, x if key is None else key(x), lo, hi, key=key), x)

def insort_left(a, x, lo=0, hi=None, *, key=None):
    a.insert(bisect_left(a, x if key is None else key(x), lo, hi, key=key), x)

bisect = bisect_right
insort = insort_right
