from _rt import at_exit

_functions = at_exit()

class _Call:
    def __init__(self, func, args, kwargs):
        self.func = func
        self.args = args
        self.kwargs = kwargs

    def __call__(self):
        self.func(*self.args, **self.kwargs)

def register(func, /, *args, **kwargs):
    _functions.append(_Call(func, args, kwargs))
    return func

def unregister(func, /):
    _functions[:] = [c for c in _functions if c.func != func]

def _clear():
    _functions.clear()

def _run_exitfuncs():
    while _functions:
        _functions.pop()()

def _ncallbacks():
    return len(_functions)
