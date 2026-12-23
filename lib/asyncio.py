# An event loop for tasks and timers. There are no sockets, processes or threads behind it.

import contextvars
import time as _time
from _rt import deque, heap_push, heap_pop
from types import CoroutineType as _CoroutineType, coroutine

FIRST_COMPLETED = "FIRST_COMPLETED"
FIRST_EXCEPTION = "FIRST_EXCEPTION"
ALL_COMPLETED = "ALL_COMPLETED"

class CancelledError(BaseException):
    pass

class InvalidStateError(Exception):
    pass

class QueueEmpty(Exception):
    pass

class QueueFull(Exception):
    pass

class QueueShutDown(Exception):
    pass

class BrokenBarrierError(RuntimeError):
    pass

TimeoutError = TimeoutError

class Handle:
    def __init__(self, callback, args, context):
        self._callback = callback
        self._args = args
        self._context = context
        self._cancelled = False

    def cancel(self):
        self._cancelled = True

    def cancelled(self):
        return self._cancelled

    def _run(self):
        if self._context is None:
            self._callback(*self._args)
        else:
            self._context.run(self._callback, *self._args)

class TimerHandle(Handle):
    def __init__(self, when, callback, args, context):
        super().__init__(callback, args, context)
        self._when = when

    def when(self):
        return self._when

class AbstractEventLoop:
    pass

class EventLoop(AbstractEventLoop):
    def __init__(self):
        self._ready = deque()
        self._timers = []
        self._count = 0
        self._running = False
        self._stopping = False
        self._closed = False
        self._debug = False
        self._handler = None
        self._factory = None
        self._generators = []

    def time(self):
        return _time.monotonic()

    def call_soon(self, callback, *args, context=None):
        handle = Handle(callback, args, context)
        self._ready.append(handle)
        return handle

    call_soon_threadsafe = call_soon

    def call_later(self, delay, callback, *args, context=None):
        return self.call_at(self.time() + delay, callback, *args, context=context)

    def call_at(self, when, callback, *args, context=None):
        handle = TimerHandle(when, callback, args, context)
        self._count += 1
        heap_push(self._timers, (when, self._count, handle))
        return handle

    def create_future(self):
        return Future(loop=self)

    def create_task(self, coro, *, name=None, context=None, eager_start=None):
        if self._factory is not None:
            return self._factory(self, coro)
        return Task(coro, loop=self, name=name, context=context)

    def set_task_factory(self, factory):
        self._factory = factory

    def get_task_factory(self):
        return self._factory

    def _run_once(self):
        ready = self._ready
        timers = self._timers
        if timers:
            if not ready:
                delay = timers[0][0] - self.time()
                if delay > 0:
                    _time.sleep(delay)
            now = self.time()
            while timers and timers[0][0] <= now:
                handle = heap_pop(timers)[2]
                ready.append(handle)
        elif not ready and not self._stopping:
            raise RuntimeError("the event loop waits for something that can't happen any more")
        for i in range(len(ready)):
            handle = ready.popleft()
            if handle._cancelled:
                continue
            try:
                handle._run()
            except Exception as e:
                self.call_exception_handler({"message": "Exception in callback", "exception": e})

    def run_forever(self):
        global _running_loop
        if self._running:
            raise RuntimeError("This event loop is already running")
        if _running_loop is not None:
            raise RuntimeError("Cannot run the event loop while another loop is running")
        self._running = True
        _running_loop = self
        try:
            while True:
                self._run_once()
                if self._stopping:
                    break
        finally:
            self._stopping = False
            self._running = False
            _running_loop = None

    def run_until_complete(self, future):
        future = ensure_future(future, loop=self)
        future.add_done_callback(self._stop_for)
        self.run_forever()
        future.remove_done_callback(self._stop_for)
        if not future.done():
            raise RuntimeError("Event loop stopped before Future completed.")
        return future.result()

    def _stop_for(self, future):
        self.stop()

    def stop(self):
        self._stopping = True

    def is_running(self):
        return self._running

    def is_closed(self):
        return self._closed

    def close(self):
        self._closed = True
        self._ready.clear()
        self._timers.clear()

    def get_debug(self):
        return self._debug

    def set_debug(self, enabled):
        self._debug = enabled

    def set_exception_handler(self, handler):
        self._handler = handler

    def default_exception_handler(self, context):
        import sys
        e = context.get("exception")
        print(context.get("message"), file=sys.stderr)
        if e is not None:
            print(f"{type(e).__name__}: {e}", file=sys.stderr)

    def call_exception_handler(self, context):
        if self._handler is None:
            self.default_exception_handler(context)
        else:
            self._handler(self, context)

    async def shutdown_asyncgens(self):
        pass

    async def shutdown_default_executor(self, timeout=None):
        pass

    async def run_in_executor(self, executor, func, *args):
        return func(*args)

BaseEventLoop = EventLoop
SelectorEventLoop = EventLoop
_running_loop = None
_current_loop = None
_current_task = None
_tasks = []

def get_running_loop():
    if _running_loop is None:
        raise RuntimeError("no running event loop")
    return _running_loop

def _get_running_loop():
    return _running_loop

def get_event_loop():
    global _current_loop
    if _running_loop is not None:
        return _running_loop
    if _current_loop is None:
        _current_loop = EventLoop()
    return _current_loop

def new_event_loop():
    return EventLoop()

class AbstractEventLoopPolicy:
    def get_event_loop(self):
        raise NotImplementedError

    def set_event_loop(self, loop):
        raise NotImplementedError

    def new_event_loop(self):
        raise NotImplementedError

class DefaultEventLoopPolicy(AbstractEventLoopPolicy):
    def get_event_loop(self):
        return get_event_loop()

    def set_event_loop(self, loop):
        set_event_loop(loop)

    def new_event_loop(self):
        return new_event_loop()

_policy = None

def get_event_loop_policy():
    global _policy
    if _policy is None:
        _policy = DefaultEventLoopPolicy()
    return _policy

def set_event_loop_policy(policy):
    global _policy
    if policy is not None and not isinstance(policy, AbstractEventLoopPolicy):
        raise TypeError(f"policy must be an instance of AbstractEventLoopPolicy or None, not '{type(policy).__name__}'")
    _policy = policy

def set_event_loop(loop):
    global _current_loop
    _current_loop = loop

class Future:
    _asyncio_future_blocking = False

    def __init__(self, *, loop=None):
        self._loop = get_event_loop() if loop is None else loop
        self._state = "PENDING"
        self._result = None
        self._exception = None
        self._callbacks = []
        self._message = None

    def get_loop(self):
        return self._loop

    def done(self):
        return self._state != "PENDING"

    def cancelled(self):
        return self._state == "CANCELLED"

    def cancel(self, msg=None):
        if self._state != "PENDING":
            return False
        self._state = "CANCELLED"
        self._message = msg
        self._wake()
        return True

    def _wake(self):
        callbacks = self._callbacks
        if callbacks:
            self._callbacks = []
            loop = self._loop
            for callback, context in callbacks:
                loop.call_soon(callback, self, context=context)

    def _cancelled_error(self):
        return CancelledError() if self._message is None else CancelledError(self._message)

    def result(self):
        if self._state == "CANCELLED":
            raise self._cancelled_error()
        if self._state == "PENDING":
            raise InvalidStateError("Result is not ready.")
        if self._exception is not None:
            raise self._exception
        return self._result

    def exception(self):
        if self._state == "CANCELLED":
            raise self._cancelled_error()
        if self._state == "PENDING":
            raise InvalidStateError("Exception is not set.")
        return self._exception

    def set_result(self, result):
        if self._state != "PENDING":
            raise InvalidStateError(f"{self._state}: {self!r}")
        self._result = result
        self._state = "FINISHED"
        self._wake()

    def set_exception(self, exception):
        if self._state != "PENDING":
            raise InvalidStateError(f"{self._state}: {self!r}")
        if isinstance(exception, type):
            exception = exception()
        self._exception = exception
        self._state = "FINISHED"
        self._wake()

    def add_done_callback(self, fn, *, context=None):
        if self._state != "PENDING":
            self._loop.call_soon(fn, self, context=context)
        else:
            self._callbacks.append((fn, context))

    def remove_done_callback(self, fn):
        kept = [(f, c) for f, c in self._callbacks if f != fn]
        removed = len(self._callbacks) - len(kept)
        self._callbacks[:] = kept
        return removed

    def __await__(self):
        if self._state == "PENDING":
            yield self
        if self._state == "PENDING":
            raise RuntimeError("await wasn't used with future")
        return self.result()

    __iter__ = __await__

    def __repr__(self):
        if self._state == "FINISHED":
            if self._exception is not None:
                return f"<{type(self).__name__} finished exception={self._exception!r}>"
            return f"<{type(self).__name__} finished result={self._result!r}>"
        return f"<{type(self).__name__} {self._state.lower()}>"

_task_count = 0

class Task(Future):
    def __init__(self, coro, *, loop=None, name=None, context=None, eager_start=False):
        global _task_count
        super().__init__(loop=loop)
        if not iscoroutine(coro):
            raise TypeError(f"a coroutine was expected, got {coro!r}")
        _task_count += 1
        self._name = f"Task-{_task_count}" if name is None else str(name)
        self._coro = coro
        self._must_cancel = False
        self._waits_for = None
        self._requests = 0
        self._context = contextvars.copy_context() if context is None else context
        _tasks.append(self)
        self._loop.call_soon(self._step, context=self._context)

    def get_coro(self):
        return self._coro

    def get_context(self):
        return self._context

    def get_name(self):
        return self._name

    def set_name(self, value):
        self._name = str(value)

    def set_result(self, result):
        raise RuntimeError("Task does not support set_result operation")

    def set_exception(self, exception):
        raise RuntimeError("Task does not support set_exception operation")

    def cancel(self, msg=None):
        if self._state != "PENDING":
            return False
        self._requests += 1
        if self._waits_for is not None and self._waits_for.cancel(msg=msg):
            return True
        self._must_cancel = True
        self._message = msg
        return True

    def cancelling(self):
        return self._requests

    def uncancel(self):
        if self._requests > 0:
            self._requests -= 1
            if self._requests == 0:
                self._must_cancel = False
        return self._requests

    def _finish(self, state, result, exception):
        self._state = state
        self._result = result
        self._exception = exception
        _tasks.remove(self)
        self._wake()

    def _step(self, exc=None):
        global _current_task
        if self._state != "PENDING":
            return
        if self._must_cancel:
            if not isinstance(exc, CancelledError):
                exc = self._cancelled_error()
            self._must_cancel = False
        self._waits_for = None
        before = _current_task
        _current_task = self
        try:
            if exc is None:
                result = self._coro.send(None)
            else:
                result = self._coro.throw(exc)
        except StopIteration as e:
            if self._must_cancel:
                self._must_cancel = False
                self._finish("CANCELLED", None, None)
            else:
                self._finish("FINISHED", e.value, None)
        except CancelledError as e:
            self._finish("CANCELLED", None, None)
        except (KeyboardInterrupt, SystemExit) as e:
            self._finish("FINISHED", None, e)
            raise
        except BaseException as e:
            self._finish("FINISHED", None, e)
        else:
            if result is None:
                self._loop.call_soon(self._step, context=self._context)
            elif isinstance(result, Future):
                if result is self:
                    e = RuntimeError(f"Task cannot await on itself: {self!r}")
                    self._loop.call_soon(self._step, e, context=self._context)
                else:
                    result.add_done_callback(self._wakeup, context=self._context)
                    self._waits_for = result
                    if self._must_cancel and result.cancel(msg=self._message):
                        self._must_cancel = False
            else:
                e = RuntimeError(f"Task got bad yield: {result!r}")
                self._loop.call_soon(self._step, e, context=self._context)
        finally:
            _current_task = before

    def _wakeup(self, future):
        if future._state == "CANCELLED":
            self._step(future._cancelled_error())
        elif future._exception is not None:
            self._step(future._exception)
        else:
            self._step()

    def __repr__(self):
        state = "cancelled" if self._state == "CANCELLED" else self._state.lower()
        return f"<Task {state} name={self._name!r}>"

def eager_task_factory(loop, coro, *, name=None, context=None):
    return Task(coro, loop=loop, name=name, context=context)

def create_eager_task_factory(constructor):
    return lambda loop, coro, **kwargs: constructor(coro, loop=loop, **kwargs)

def iscoroutine(obj):
    return isinstance(obj, _CoroutineType)

def iscoroutinefunction(func):
    import inspect
    return inspect.iscoroutinefunction(func)

def isfuture(obj):
    return isinstance(obj, Future)

async def _wrap(awaitable):
    return await awaitable

def ensure_future(coro_or_future, *, loop=None):
    if isinstance(coro_or_future, Future):
        return coro_or_future
    if not iscoroutine(coro_or_future):
        if not hasattr(coro_or_future, "__await__"):
            raise TypeError("An asyncio.Future, a coroutine or an awaitable is required")
        coro_or_future = _wrap(coro_or_future)
    if loop is None:
        loop = get_event_loop()
    return loop.create_task(coro_or_future)

def wrap_future(future, *, loop=None):
    return future

def create_task(coro, *, name=None, context=None):
    return get_running_loop().create_task(coro, name=name, context=context)

def current_task(loop=None):
    if loop is None:
        get_running_loop()
    return _current_task

def all_tasks(loop=None):
    if loop is None:
        loop = get_running_loop()
    return {t for t in _tasks if t._loop is loop and not t.done()}

@coroutine
def _bare_yield():
    yield

def _give_result(future, result):
    if not future.done():
        future.set_result(result)

async def sleep(delay, result=None):
    if delay <= 0:
        await _bare_yield()
        return result
    loop = get_running_loop()
    future = loop.create_future()
    handle = loop.call_later(delay, _give_result, future, result)
    try:
        return await future
    finally:
        handle.cancel()

class _Gathering(Future):
    def __init__(self, children, *, loop=None):
        super().__init__(loop=loop)
        self._children = children
        self._asked = False

    def cancel(self, msg=None):
        if self.done():
            return False
        done = False
        for child in self._children:
            if child.cancel(msg=msg):
                done = True
        if done:
            self._asked = True
        return done

def gather(*coros_or_futures, return_exceptions=False):
    loop = get_event_loop()
    if not coros_or_futures:
        outer = loop.create_future()
        outer.set_result([])
        return outer
    known = {}
    children = []
    for arg in coros_or_futures:
        key = id(arg)
        if key not in known:
            known[key] = ensure_future(arg, loop=loop)
        children.append(known[key])
    outer = _Gathering(children, loop=loop)
    left = len(known)

    def done(child):
        nonlocal left
        left -= 1
        if outer.done():
            if not child.cancelled():
                child.exception()
            return
        if not return_exceptions:
            if child.cancelled():
                outer.set_exception(child._cancelled_error())
                return
            e = child.exception()
            if e is not None:
                outer.set_exception(e)
                return
        if left == 0:
            results = []
            for c in children:
                if c.cancelled():
                    results.append(c._cancelled_error())
                else:
                    results.append(c._result if c._exception is None else c._exception)
            if outer._asked:
                outer.set_exception(CancelledError())
            else:
                outer.set_result(results)

    for child in known.values():
        child.add_done_callback(done)
    return outer

def shield(arg):
    inner = ensure_future(arg)
    if inner.done():
        return inner
    outer = inner.get_loop().create_future()

    def done(inner):
        if outer.cancelled():
            return
        if inner.cancelled():
            outer.cancel()
        elif inner._exception is not None:
            outer.set_exception(inner._exception)
        else:
            outer.set_result(inner._result)

    inner.add_done_callback(done)
    return outer

async def wait(fs, *, timeout=None, return_when=ALL_COMPLETED):
    fs = set(fs)
    if any(iscoroutine(f) for f in fs):
        raise TypeError("Passing coroutines is forbidden, use tasks explicitly.")
    if not fs:
        raise ValueError("Set of Tasks/Futures is empty.")
    if return_when not in (FIRST_COMPLETED, FIRST_EXCEPTION, ALL_COMPLETED):
        raise ValueError(f"Invalid return_when value: {return_when}")
    loop = get_running_loop()
    left = len([f for f in fs if not f.done()])
    found = any(f.done() for f in fs) if return_when == FIRST_COMPLETED else (
        return_when == FIRST_EXCEPTION and any(f.done() and not f.cancelled() and f.exception() is not None for f in fs))
    if left and not found:
        waiter = loop.create_future()
        handle = None if timeout is None else loop.call_later(timeout, _give_result, waiter, None)

        def done(f):
            nonlocal left
            left -= 1
            if (left <= 0 or return_when == FIRST_COMPLETED
                    or return_when == FIRST_EXCEPTION and not f.cancelled() and f.exception() is not None):
                _give_result(waiter, None)

        for f in fs:
            f.add_done_callback(done)
        try:
            await waiter
        finally:
            if handle is not None:
                handle.cancel()
            for f in fs:
                f.remove_done_callback(done)
    ready, pending = set(), set()
    for f in fs:
        (ready if f.done() else pending).add(f)
    return ready, pending

async def wait_for(fut, timeout):
    if timeout is None:
        return await fut
    if timeout <= 0:
        fut = ensure_future(fut)
        if fut.done():
            return fut.result()
        fut.cancel()
        try:
            return await fut
        except CancelledError as e:
            raise TimeoutError from e
    async with _Timeout(get_running_loop().time() + timeout):
        return await fut

class _Timeout:
    def __init__(self, when):
        self._when = when
        self._handle = None
        self._task = None
        self._expired = False
        self._before = 0

    def when(self):
        return self._when

    def expired(self):
        return self._expired

    def reschedule(self, when):
        if self._handle is not None:
            self._handle.cancel()
            self._handle = None
        self._when = when
        if when is not None:
            self._handle = get_running_loop().call_at(when, self._on_timeout)

    def _on_timeout(self):
        self._expired = True
        self._task.cancel()

    async def __aenter__(self):
        self._task = current_task()
        if self._task is None:
            raise RuntimeError("Timeout should be used inside a task")
        self._before = self._task.cancelling()
        self.reschedule(self._when)
        return self

    async def __aexit__(self, exc_type, exc_val, exc_tb):
        if self._handle is not None:
            self._handle.cancel()
        if self._expired and self._task.uncancel() <= self._before and exc_type is not None:
            if issubclass(exc_type, CancelledError):
                raise TimeoutError from exc_val

Timeout = _Timeout

def timeout(delay):
    return _Timeout(None if delay is None else get_running_loop().time() + delay)

def timeout_at(when):
    return _Timeout(when)

class _AsCompleted:
    def __init__(self, fs, timeout):
        self._todo = [ensure_future(f) for f in set(fs)]
        self._done = Queue()
        self._left = len(self._todo)
        self._timeout = timeout
        for f in self._todo:
            f.add_done_callback(self._done.put_nowait)

    async def _next(self):
        f = await (self._done.get() if self._timeout is None else wait_for(self._done.get(), self._timeout))
        return f.result()

    def __iter__(self):
        return self

    def __next__(self):
        if self._left == 0:
            raise StopIteration
        self._left -= 1
        return self._next()

    def __aiter__(self):
        return self

    async def __anext__(self):
        if self._left == 0:
            raise StopAsyncIteration
        self._left -= 1
        return await self._done.get()

def as_completed(fs, *, timeout=None):
    return _AsCompleted(fs, timeout)

class TaskGroup:
    def __init__(self):
        self._entered = False
        self._tasks = set()
        self._errors = []
        self._parent = None
        self._waiter = None
        self._aborting = False
        self._asked = False

    async def __aenter__(self):
        if self._entered:
            raise RuntimeError(f"TaskGroup {self!r} has already been entered")
        self._entered = True
        self._parent = current_task()
        return self

    async def __aexit__(self, et, exc, tb):
        cancelled = exc if et is not None and issubclass(et, CancelledError) else None
        if self._asked and self._parent.uncancel() == 0:
            cancelled = None
        if et is not None and not self._aborting:
            self._abort()
        while self._tasks:
            self._waiter = get_running_loop().create_future()
            try:
                await self._waiter
            except CancelledError as e:
                if not self._aborting:
                    cancelled = e
                    self._abort()
            self._waiter = None
        if cancelled is not None and not self._errors:
            raise cancelled
        if et is not None and not issubclass(et, CancelledError):
            self._errors.append(exc)
        if self._errors:
            raise BaseExceptionGroup("unhandled errors in a TaskGroup", self._errors) from None
        return et is not None and self._asked

    def create_task(self, coro, *, name=None, context=None):
        if not self._entered:
            raise RuntimeError(f"TaskGroup {self!r} has not been entered")
        if self._aborting:
            coro.close()
            raise RuntimeError(f"TaskGroup {self!r} is shutting down")
        task = get_running_loop().create_task(coro, name=name, context=context)
        self._tasks.add(task)
        task.add_done_callback(self._done)
        return task

    def _abort(self):
        self._aborting = True
        for t in self._tasks:
            if not t.done():
                t.cancel()

    def _done(self, task):
        self._tasks.discard(task)
        if self._waiter is not None and not self._tasks:
            _give_result(self._waiter, None)
        if task.cancelled():
            return
        e = task.exception()
        if e is None:
            return
        self._errors.append(e)
        if not self._aborting and not self._asked:
            self._abort()
            self._asked = True
            self._parent.cancel()

class Lock:
    def __init__(self):
        self._waiters = deque()
        self._locked = False

    def locked(self):
        return self._locked

    async def acquire(self):
        if not self._locked and all(w.cancelled() for w in self._waiters):
            self._locked = True
            return True
        fut = get_running_loop().create_future()
        self._waiters.append(fut)
        try:
            await fut
        except CancelledError:
            self._waiters.remove(fut)
            if not self._locked:
                self._wake()
            raise
        self._waiters.remove(fut)
        self._locked = True
        return True

    def release(self):
        if not self._locked:
            raise RuntimeError("Lock is not acquired.")
        self._locked = False
        self._wake()

    def _wake(self):
        if self._waiters and not self._waiters[0].done():
            self._waiters[0].set_result(True)

    async def __aenter__(self):
        await self.acquire()

    async def __aexit__(self, exc_type, exc, tb):
        self.release()

class Event:
    def __init__(self):
        self._waiters = []
        self._value = False

    def is_set(self):
        return self._value

    def set(self):
        if not self._value:
            self._value = True
            for f in self._waiters:
                _give_result(f, True)

    def clear(self):
        self._value = False

    async def wait(self):
        if self._value:
            return True
        fut = get_running_loop().create_future()
        self._waiters.append(fut)
        try:
            await fut
            return True
        finally:
            self._waiters.remove(fut)

class Condition:
    def __init__(self, lock=None):
        self._lock = Lock() if lock is None else lock
        self._waiters = deque()
        self.locked = self._lock.locked
        self.acquire = self._lock.acquire
        self.release = self._lock.release

    async def wait(self):
        if not self.locked():
            raise RuntimeError("cannot wait on un-acquired lock")
        self.release()
        try:
            fut = get_running_loop().create_future()
            self._waiters.append(fut)
            try:
                await fut
                return True
            finally:
                self._waiters.remove(fut)
        finally:
            await self.acquire()

    async def wait_for(self, predicate):
        result = predicate()
        while not result:
            await self.wait()
            result = predicate()
        return result

    def notify(self, n=1):
        if not self.locked():
            raise RuntimeError("cannot notify on un-acquired lock")
        for fut in list(self._waiters):
            if n <= 0:
                break
            if not fut.done():
                n -= 1
                fut.set_result(False)

    def notify_all(self):
        self.notify(len(self._waiters))

    async def __aenter__(self):
        await self.acquire()

    async def __aexit__(self, exc_type, exc, tb):
        self.release()

class Semaphore:
    def __init__(self, value=1):
        if value < 0:
            raise ValueError("Semaphore initial value must be >= 0")
        self._waiters = deque()
        self._value = value

    def locked(self):
        return self._value == 0 or any(not w.cancelled() for w in self._waiters)

    async def acquire(self):
        if not self.locked():
            self._value -= 1
            return True
        fut = get_running_loop().create_future()
        self._waiters.append(fut)
        try:
            await fut
        except CancelledError:
            if fut in self._waiters:
                self._waiters.remove(fut)
            if fut.done() and not fut.cancelled():
                self._value += 1
                self._wake()
            raise
        return True

    def release(self):
        self._value += 1
        self._wake()

    def _wake(self):
        while self._value > 0 and self._waiters:
            fut = self._waiters.popleft()
            if not fut.done():
                self._value -= 1
                fut.set_result(True)

    async def __aenter__(self):
        await self.acquire()

    async def __aexit__(self, exc_type, exc, tb):
        self.release()

class BoundedSemaphore(Semaphore):
    def __init__(self, value=1):
        super().__init__(value)
        self._bound = value

    def release(self):
        if self._value >= self._bound:
            raise ValueError("BoundedSemaphore released too many times")
        super().release()

class Barrier:
    def __init__(self, parties):
        if parties < 1:
            raise ValueError("parties must be >= 1")
        self.parties = parties
        self.n_waiting = 0
        self.broken = False
        self._event = Event()

    async def wait(self):
        if self.broken:
            raise BrokenBarrierError("Barrier aborted")
        index = self.n_waiting
        self.n_waiting += 1
        event = self._event
        if self.n_waiting == self.parties:
            self._event = Event()
            self.n_waiting = 0
            event.set()
        else:
            await event.wait()
            if self.broken:
                raise BrokenBarrierError("Barrier aborted")
        return index

    async def abort(self):
        self.broken = True
        self._event.set()

class Queue:
    def __init__(self, maxsize=0):
        self._maxsize = maxsize
        self._getters = deque()
        self._putters = deque()
        self._unfinished = 0
        self._finished = Event()
        self._finished.set()
        self._closed = False
        self._init(maxsize)

    def _init(self, maxsize):
        self._queue = deque()

    def _get(self):
        return self._queue.popleft()

    def _put(self, item):
        self._queue.append(item)

    def _wake(self, waiters):
        while waiters:
            waiter = waiters.popleft()
            if not waiter.done():
                waiter.set_result(None)
                break

    def qsize(self):
        return len(self._queue)

    @property
    def maxsize(self):
        return self._maxsize

    def empty(self):
        return not self._queue

    def full(self):
        return self._maxsize > 0 and len(self._queue) >= self._maxsize

    async def put(self, item):
        while self.full():
            if self._closed:
                raise QueueShutDown
            putter = get_running_loop().create_future()
            self._putters.append(putter)
            try:
                await putter
            except BaseException:
                putter.cancel()
                if putter in self._putters:
                    self._putters.remove(putter)
                if not self.full() and not putter.cancelled():
                    self._wake(self._putters)
                raise
        return self.put_nowait(item)

    def put_nowait(self, item):
        if self._closed:
            raise QueueShutDown
        if self.full():
            raise QueueFull
        self._put(item)
        self._unfinished += 1
        self._finished.clear()
        self._wake(self._getters)

    async def get(self):
        while self.empty():
            if self._closed:
                raise QueueShutDown
            getter = get_running_loop().create_future()
            self._getters.append(getter)
            try:
                await getter
            except BaseException:
                getter.cancel()
                if getter in self._getters:
                    self._getters.remove(getter)
                if not self.empty() and not getter.cancelled():
                    self._wake(self._getters)
                raise
        return self.get_nowait()

    def get_nowait(self):
        if self.empty():
            if self._closed:
                raise QueueShutDown
            raise QueueEmpty
        item = self._get()
        self._wake(self._putters)
        return item

    def task_done(self):
        if self._unfinished <= 0:
            raise ValueError("task_done() called too many times")
        self._unfinished -= 1
        if self._unfinished == 0:
            self._finished.set()

    async def join(self):
        if self._unfinished > 0:
            await self._finished.wait()

    def shutdown(self, immediate=False):
        self._closed = True
        if immediate:
            while not self.empty():
                self._get()
                if self._unfinished > 0:
                    self._unfinished -= 1
            if self._unfinished == 0:
                self._finished.set()
        for waiters in (self._getters, self._putters):
            while waiters:
                waiter = waiters.popleft()
                if not waiter.done():
                    waiter.set_result(None)

class PriorityQueue(Queue):
    def _init(self, maxsize):
        self._queue = []

    def _put(self, item):
        heap_push(self._queue, item)

    def _get(self):
        return heap_pop(self._queue)

class LifoQueue(Queue):
    def _init(self, maxsize):
        self._queue = []

    def _put(self, item):
        self._queue.append(item)

    def _get(self):
        return self._queue.pop()

class Runner:
    def __init__(self, *, debug=None, loop_factory=None):
        self._factory = loop_factory
        self._loop = None

    def get_loop(self):
        if self._loop is None:
            self._loop = new_event_loop() if self._factory is None else self._factory()
        return self._loop

    def run(self, coro, *, context=None):
        loop = self.get_loop()
        if not iscoroutine(coro):
            if not hasattr(coro, "__await__"):
                raise ValueError(f"a coroutine was expected, got {coro!r}")
            coro = _wrap(coro)
        task = loop.create_task(coro, context=context)
        return loop.run_until_complete(task)

    def close(self):
        if self._loop is None:
            return
        left = all_tasks(self._loop)
        if left:
            for t in left:
                t.cancel()
            self._loop.run_until_complete(_quiet(left))
        self._loop.close()
        self._loop = None

    def __enter__(self):
        return self

    def __exit__(self, exc_type, exc_val, exc_tb):
        self.close()

async def _quiet(tasks):
    await gather(*tasks, return_exceptions=True)

def run(main, *, debug=None, loop_factory=None):
    if _running_loop is not None:
        raise RuntimeError("asyncio.run() cannot be called from a running event loop")
    with Runner(debug=debug, loop_factory=loop_factory) as runner:
        return runner.run(main)

async def to_thread(func, /, *args, **kwargs):
    return func(*args, **kwargs)
