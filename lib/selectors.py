from collections import namedtuple as _namedtuple
from select import select as _select

EVENT_READ, EVENT_WRITE = 1, 2
SelectorKey = _namedtuple("SelectorKey", ["fileobj", "fd", "events", "data"])

class BaseSelector:
    def __init__(self):
        self._keys = {}

    def _number(self, fileobj):
        return fileobj if isinstance(fileobj, int) else fileobj.fileno()

    def register(self, fileobj, events, data=None):
        if not events or events & ~(EVENT_READ | EVENT_WRITE):
            raise ValueError(f"Invalid events: {events!r}")
        key = SelectorKey(fileobj, self._number(fileobj), events, data)
        if key.fd in self._keys:
            raise KeyError(f"{fileobj!r} (FD {key.fd}) is already registered")
        self._keys[key.fd] = key
        return key

    def unregister(self, fileobj):
        try:
            return self._keys.pop(self._number(fileobj))
        except KeyError:
            raise KeyError(f"{fileobj!r} is not registered") from None

    def modify(self, fileobj, events, data=None):
        self.unregister(fileobj)
        return self.register(fileobj, events, data)

    def select(self, timeout=None):
        keys = self._keys.values()
        readers, writers, _ = _select([k.fd for k in keys if k.events & EVENT_READ],
                                      [k.fd for k in keys if k.events & EVENT_WRITE], [],
                                      None if timeout is None else max(timeout, 0))
        out = []
        for key in keys:
            events = (EVENT_READ if key.fd in readers else 0) | (EVENT_WRITE if key.fd in writers else 0)
            if events:
                out.append((key, events))
        return out

    def close(self):
        self._keys.clear()

    def get_key(self, fileobj):
        try:
            return self._keys[self._number(fileobj)]
        except KeyError:
            raise KeyError(f"{fileobj!r} is not registered") from None

    def get_map(self):
        return self._keys

    def __enter__(self):
        return self

    def __exit__(self, *args):
        self.close()

class SelectSelector(BaseSelector):
    pass

class DefaultSelector(BaseSelector):
    pass
