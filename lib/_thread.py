error = RuntimeError
TIMEOUT_MAX = 9223372036.0

class LockType:
    def __init__(self):
        self._held = False

    def acquire(self, blocking=True, timeout=-1):
        if self._held:
            if blocking:
                raise RuntimeError("deadlock: this program has one thread")
            return False
        self._held = True
        return True

    def release(self):
        if not self._held:
            raise RuntimeError("release unlocked lock")
        self._held = False

    def locked(self):
        return self._held

    def __enter__(self):
        return self.acquire()

    def __exit__(self, *args):
        self.release()

class RLock:
    def __init__(self):
        self._count = 0

    def acquire(self, blocking=True, timeout=-1):
        self._count += 1
        return True

    def release(self):
        if self._count == 0:
            raise RuntimeError("cannot release un-acquired lock")
        self._count -= 1

    def __enter__(self):
        return self.acquire()

    def __exit__(self, *args):
        self.release()

    def _is_owned(self):
        return self._count > 0

def allocate_lock():
    return LockType()

def get_ident():
    return 1

def get_native_id():
    return 1

def start_new_thread(function, args=(), kwargs={}, /):
    """Runs the function at once: threads run one after another in a compiled program."""
    function(*args, **kwargs)
    return 1

start_new = start_new_thread

def exit():
    raise SystemExit

def stack_size(size=0, /):
    return 0

def _count():
    return 0

def __getattr__(name):
    if name == "_local":
        from _threading_local import local
        return local
    raise AttributeError(f"module '_thread' has no attribute '{name}'")
