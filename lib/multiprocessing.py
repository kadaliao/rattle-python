# A program can't start others here: Process and Pool raise OSError. What only shares values within one works.

import threading as _threading
from queue import Queue, Empty, Full
from threading import Barrier, BoundedSemaphore, Condition, Event, Lock, RLock, Semaphore

class ProcessError(Exception):
    pass

class TimeoutError(ProcessError):
    pass

class AuthenticationError(ProcessError):
    pass

def cpu_count():
    return 1

class _MainProcess:
    name = "MainProcess"
    daemon = False
    exitcode = None
    ident = pid = 1

    def is_alive(self):
        return True

    def __repr__(self):
        return "<_MainProcess name='MainProcess' parent=None started>"

_main = _MainProcess()

def current_process():
    return _main

def parent_process():
    return None

def active_children():
    return []

def _cannot(what):
    raise OSError(1, f"{what} needs another process, which this program can't start")

class Process:
    def __init__(self, group=None, target=None, name=None, args=(), kwargs={}, *, daemon=None):
        self.name = name or "Process-1"
        self.daemon = bool(daemon)
        self.pid = self.exitcode = None

    def start(self):
        _cannot("Process.start()")

    def is_alive(self):
        return False

def Pool(processes=None, initializer=None, initargs=(), maxtasksperchild=None):
    _cannot("Pool()")

def Manager():
    _cannot("Manager()")

def Pipe(duplex=True):
    _cannot("Pipe()")

class _Value:
    def __init__(self, value, lock):
        self.value = value
        self._lock = lock

    def get_lock(self):
        return self._lock

    def get_obj(self):
        return self

    def __enter__(self):
        return self._lock.__enter__()

    def __exit__(self, *args):
        return self._lock.__exit__(*args)

def Value(typecode_or_type, *args, lock=True):
    zero = 0.0 if typecode_or_type in ("f", "d") else b"\0" if typecode_or_type == "c" else 0
    return _Value(args[0] if args else zero, RLock())

def Array(typecode_or_type, size_or_initializer, *, lock=True):
    from array import array
    items = [0] * size_or_initializer if isinstance(size_or_initializer, int) else size_or_initializer
    return array(typecode_or_type, items)

RawValue, RawArray = Value, Array
SimpleQueue = JoinableQueue = Queue

def get_context(method=None):
    from multiprocessing.context import _default_context
    return _default_context.get_context(method)

def get_start_method(allow_none=False):
    return "spawn"

def set_start_method(method, force=False):
    pass

def get_all_start_methods():
    return ["spawn"]

def freeze_support():
    pass
