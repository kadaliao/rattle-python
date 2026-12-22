# Threads that run one after another: a thread does all its work in start(). A thread that would have to wait for
# another one raises RuntimeError, as nothing could wake it. A daemon thread stops there instead, as if it still waited
# when the program ended.

import sys as _sys
from collections import deque as _deque
from time import monotonic as _time, sleep as _sleep

TIMEOUT_MAX = 4294967.0
ThreadError = RuntimeError

class _Stuck(RuntimeError):
    pass

def _stuck(what):
    raise _Stuck(f"{what} would wait forever: threads run one after another in this program")

# Waits for another thread to do something, which in a daemon thread ends it
def _wait(timeout):
    if _current is not None and getattr(_current, "_daemonic", False):
        raise _Stuck("a daemon thread waits")
    _sleep(timeout)

class Lock:
    def __init__(self):
        self._held = False

    def acquire(self, blocking=True, timeout=-1):
        if self._held:
            if not blocking:
                return False
            if timeout >= 0:
                _wait(timeout)
                return False
            _stuck("Lock.acquire()")
        self._held = True
        return True

    acquire_lock = acquire

    def release(self):
        if not self._held:
            raise RuntimeError("release unlocked lock")
        self._held = False

    release_lock = release

    def locked(self):
        return self._held

    def __enter__(self):
        return self.acquire()

    def __exit__(self, *exc):
        self.release()

    def _at_fork_reinit(self):
        self._held = False

class RLock:
    def __init__(self):
        self._count = 0
        self._owner = None

    def acquire(self, blocking=True, timeout=-1):
        me = _current
        if self._count and self._owner is not me:
            if not blocking:
                return False
            _stuck("RLock.acquire()")
        self._owner = me
        self._count += 1
        return True

    def release(self):
        if not self._count or self._owner is not _current:
            raise RuntimeError("cannot release un-acquired lock")
        self._count -= 1
        if not self._count:
            self._owner = None

    def __enter__(self):
        return self.acquire()

    def __exit__(self, *exc):
        self.release()

    def _is_owned(self):
        return self._owner is _current

    def _at_fork_reinit(self):
        self._count = 0
        self._owner = None

class Condition:
    def __init__(self, lock=None):
        self._lock = RLock() if lock is None else lock
        self.acquire = self._lock.acquire
        self.release = self._lock.release

    def __enter__(self):
        return self._lock.__enter__()

    def __exit__(self, *exc):
        return self._lock.__exit__(*exc)

    def wait(self, timeout=None):
        if timeout is None:
            _stuck("Condition.wait()")
        _wait(timeout)
        return False

    def wait_for(self, predicate, timeout=None):
        result = predicate()
        if not result:
            self.wait(timeout)
            result = predicate()
        return result

    def notify(self, n=1):
        pass

    def notify_all(self):
        pass

    notifyAll = notify_all

class Semaphore:
    def __init__(self, value=1):
        if value < 0:
            raise ValueError("semaphore initial value must be >= 0")
        self._value = value

    def acquire(self, blocking=True, timeout=None):
        if not blocking and timeout is not None:
            raise ValueError("can't specify timeout for non-blocking acquire")
        if self._value == 0:
            if not blocking:
                return False
            if timeout is None:
                _stuck("Semaphore.acquire()")
            _wait(timeout)
            return False
        self._value -= 1
        return True

    def release(self, n=1):
        if n < 1:
            raise ValueError("n must be one or more")
        self._value += n

    def __enter__(self):
        return self.acquire()

    def __exit__(self, *exc):
        self.release()

class BoundedSemaphore(Semaphore):
    def __init__(self, value=1):
        super().__init__(value)
        self._initial_value = value

    def release(self, n=1):
        if self._value + n > self._initial_value:
            raise ValueError("Semaphore released too many times")
        super().release(n)

class Event:
    def __init__(self):
        self._flag = False

    def is_set(self):
        return self._flag

    isSet = is_set

    def set(self):
        self._flag = True

    def clear(self):
        self._flag = False

    def wait(self, timeout=None):
        if not self._flag:
            if timeout is None:
                _stuck("Event.wait()")
            _wait(timeout)
        return self._flag

class BrokenBarrierError(RuntimeError):
    pass

class Barrier:
    def __init__(self, parties, action=None, timeout=None):
        if parties < 1:
            raise ValueError("parties must be >= 1")
        self.parties = parties
        self.n_waiting = 0
        self.broken = False
        self._action = action

    def wait(self, timeout=None):
        if self.parties > 1:
            _stuck("Barrier.wait()")
        if self._action is not None:
            self._action()
        return 0

    def reset(self):
        self.broken = False

    def abort(self):
        self.broken = True

_counter = 0
_ident = 1000
_active = []

class ExceptHookArgs:
    def __init__(self, args):
        self.exc_type, self.exc_value, self.exc_traceback, self.thread = args

def excepthook(args, /):
    if args.exc_type is SystemExit:
        return
    from traceback import print_exception
    print(f"Exception in thread {args.thread.name}:", file=_sys.stderr)
    print_exception(args.exc_type, args.exc_value, args.exc_traceback)

__excepthook__ = excepthook

class Thread:
    def __init__(self, group=None, target=None, name=None, args=(), kwargs=None, *, daemon=None, context=None):
        global _counter
        if name is None:
            _counter += 1
            name = f"Thread-{_counter}"
            if target is not None:
                try:
                    name += f" ({target.__name__})"
                except AttributeError:
                    pass
        self._name = str(name)
        self._target = target
        self._args = args
        self._kwargs = {} if kwargs is None else kwargs
        self._daemonic = _current.daemon if daemon is None else daemon
        self._ident = None
        self._started = False
        self._running = False
        self._initialized = True

    def start(self):
        global _current, _ident
        if not self._initialized:
            raise RuntimeError("thread.__init__() not called")
        if self._started:
            raise RuntimeError("threads can only be started once")
        self._started = True
        self._running = True
        _ident += 1
        self._ident = _ident
        before = _current
        _current = self
        _active.append(self)
        try:
            self.run()
        except _Stuck as e:
            if not self._daemonic:
                excepthook(ExceptHookArgs((type(e), e, e.__traceback__, self)))
        except BaseException as e:
            excepthook(ExceptHookArgs((type(e), e, e.__traceback__, self)))
        finally:
            _current = before
            _active.remove(self)
            self._running = False

    def run(self):
        try:
            if self._target is not None:
                self._target(*self._args, **self._kwargs)
        finally:
            self._target = None
            self._args = ()
            self._kwargs = {}

    def join(self, timeout=None):
        if not self._started:
            raise RuntimeError("cannot join thread before it is started")
        if self is _current:
            raise RuntimeError("cannot join current thread")

    @property
    def name(self):
        return self._name

    @name.setter
    def name(self, name):
        self._name = str(name)

    def getName(self):
        return self._name

    def setName(self, name):
        self._name = str(name)

    @property
    def ident(self):
        return self._ident

    @property
    def native_id(self):
        return self._ident

    def is_alive(self):
        return self._running

    @property
    def daemon(self):
        return self._daemonic

    @daemon.setter
    def daemon(self, daemonic):
        if self._started:
            raise RuntimeError("cannot set daemon status of active thread")
        self._daemonic = daemonic

    def isDaemon(self):
        return self._daemonic

    def setDaemon(self, daemonic):
        self.daemon = daemonic

    def __repr__(self):
        status = "started" if self._running else "stopped" if self._started else "initial"
        if self._daemonic:
            status += " daemon"
        if self._ident is not None:
            status += f" {self._ident}"
        return f"<{type(self).__name__}({self._name}, {status})>"

class _MainThread(Thread):
    def __init__(self):
        self._name = "MainThread"
        self._target = None
        self._args = ()
        self._kwargs = {}
        self._daemonic = False
        self._ident = _ident
        self._started = True
        self._running = True
        self._initialized = True

_main = _MainThread()
_current = _main
_active.append(_main)

class Timer(Thread):
    def __init__(self, interval, function, args=None, kwargs=None):
        super().__init__()
        self.interval = interval
        self.function = function
        self.args = [] if args is None else args
        self.kwargs = {} if kwargs is None else kwargs
        self.finished = Event()

    def cancel(self):
        self.finished.set()

    def run(self):
        self.finished.wait(self.interval)
        if not self.finished.is_set():
            self.function(*self.args, **self.kwargs)
        self.finished.set()

class local:
    def __new__(cls, /, *args, **kwargs):
        self = object.__new__(cls)
        object.__setattr__(self, "_by_thread", {})
        return self

    def _values(self):
        return object.__getattribute__(self, "_by_thread").setdefault(_current._ident, {})

    def __getattr__(self, name):
        values = self._values()
        if name in values:
            return values[name]
        raise AttributeError(f"'{type(self).__name__}' object has no attribute '{name}'")

    def __setattr__(self, name, value):
        self._values()[name] = value

    def __delattr__(self, name):
        values = self._values()
        if name not in values:
            raise AttributeError(f"'{type(self).__name__}' object has no attribute '{name}'")
        del values[name]

def current_thread():
    return _current

currentThread = current_thread

def main_thread():
    return _main

def get_ident():
    return _current._ident

get_native_id = get_ident

def active_count():
    return len(_active)

activeCount = active_count

def enumerate():
    return list(_active)

def stack_size(size=0):
    return 0

def settrace(func):
    pass

def setprofile(func):
    pass

def gettrace():
    return None

def getprofile():
    return None

def _register_atexit(func, *args, **kwargs):
    import atexit
    atexit.register(func, *args, **kwargs)
