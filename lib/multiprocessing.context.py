# The contexts that start processes, which this program can't: they give what the multiprocessing module has.

from multiprocessing import ProcessError, TimeoutError, AuthenticationError, Process

class BaseContext:
    ProcessError = ProcessError
    TimeoutError = TimeoutError
    AuthenticationError = AuthenticationError
    _name = None

    def get_context(self, method=None):
        if method is None:
            return self
        try:
            return _concrete[method]
        except KeyError:
            raise ValueError(f"cannot find context for {method!r}") from None

    def get_start_method(self, allow_none=False):
        return self._name or "spawn"

    def set_start_method(self, method, force=False):
        if method is not None and method not in _concrete:
            raise ValueError(f"cannot find context for {method!r}")

    def get_all_start_methods(self):
        return list(_concrete)

    def __getattr__(self, name):
        import multiprocessing
        return getattr(multiprocessing, name)

class DefaultContext(BaseContext):
    def __init__(self, context):
        self._actual_context = context

class SpawnContext(BaseContext):
    _name = "spawn"

class ForkContext(BaseContext):
    _name = "fork"

class ForkServerContext(BaseContext):
    _name = "forkserver"

_concrete = {"spawn": SpawnContext(), "fork": ForkContext(), "forkserver": ForkServerContext()}
_default_context = DefaultContext(_concrete["spawn"])
