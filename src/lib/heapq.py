from _rt import heap_push, heap_pop, heap_make, heap_replace, heap_push_pop

__all__ = ["heappush", "heappop", "heapify", "heapreplace", "merge", "nlargest", "nsmallest", "heappushpop"]

heappush = heap_push
heappop = heap_pop
heapify = heap_make
heapreplace = heap_replace
heappushpop = heap_push_pop

def merge(*iterables, key=None, reverse=False):
    items = []
    for order, it in enumerate(map(iter, iterables)):
        for value in it:
            items.append((value if key is None else key(value), order, value, it))
            break
    sign = -1 if reverse else 1
    while items:
        best = items[0]
        for x in items:
            if (best[0] < x[0]) if reverse else (x[0] < best[0]):
                best = x
        yield best[2]
        at = items.index(best)
        for value in best[3]:
            items[at] = (value if key is None else key(value), best[1], value, best[3])
            break
        else:
            del items[at]

def nsmallest(n, iterable, key=None):
    if n == 1:
        found = list(iterable)
        if not found:
            return []
        return [min(found) if key is None else min(found, key=key)]
    return sorted(iterable, key=key)[:max(n, 0)]

def nlargest(n, iterable, key=None):
    if n == 1:
        found = list(iterable)
        if not found:
            return []
        return [max(found) if key is None else max(found, key=key)]
    return sorted(iterable, key=key, reverse=True)[:max(n, 0)]
