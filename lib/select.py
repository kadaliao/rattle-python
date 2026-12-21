# select() for the sockets that this program has: it asks one after another, and never waits to write.

from time import monotonic as _time, sleep as _sleep
from _rt import net_ready

error = OSError

def _number(file):
    return file if isinstance(file, int) else file.fileno()

def select(rlist, wlist, xlist, timeout=None, /):
    writable = list(wlist)
    readers = list(rlist)
    if not readers:
        if not writable and timeout:
            _sleep(timeout)
        return [], writable, []
    if len(readers) == 1 and not writable:
        ready = net_ready(_number(readers[0]), -1.0 if timeout is None else timeout)
        return (readers if ready else []), [], []
    end = None if timeout is None else _time() + timeout
    while True:
        ready = [r for r in readers if net_ready(_number(r), 0.0)]
        if ready or writable or (end is not None and _time() >= end):
            return ready, writable, []
        _sleep(0.0005)
