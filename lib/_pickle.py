# pickle itself is in Python here; what it takes from this module is PickleBuffer.

class PickleBuffer:
    """A wrapper for potentially out-of-band buffers"""

    def __init__(self, object, /):
        self._view = memoryview(object)

    def _open(self):
        if self._view is None:
            raise ValueError("operation forbidden on released PickleBuffer object")
        return self._view

    def __buffer__(self, flags, /):
        return self._open()

    def __bytes__(self):
        return bytes(self._open())

    def raw(self):
        view = self._open()
        if not view.contiguous:
            raise BufferError("cannot extract raw buffer from non-contiguous buffer")
        return view.cast("B")

    def release(self):
        self._view = None

def __getattr__(name):
    if name in ("PickleError", "PicklingError", "UnpicklingError", "Pickler", "Unpickler", "dump", "dumps", "load", "loads"):
        import pickle
        return getattr(pickle, name)
    raise AttributeError(f"module '_pickle' has no attribute '{name}'")
