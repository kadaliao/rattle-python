# getpass. What is typed is shown, since the terminal can't be changed.
import os as _os
import sys as _sys
import warnings as _warnings

__all__ = ["getpass", "getuser", "GetPassWarning"]

class GetPassWarning(UserWarning):
    pass

def getpass(prompt="Password: ", stream=None, *, echo_char=None):
    _warnings.warn("Can not control echo on the terminal.", GetPassWarning, stacklevel=2)
    stream = stream or _sys.stderr
    stream.write(str(prompt))
    stream.flush()
    line = _sys.stdin.readline()
    if not line:
        raise EOFError
    return line.removesuffix("\n")

def getuser():
    for name in ("LOGNAME", "USER", "LNAME", "USERNAME"):
        user = _os.environ.get(name)
        if user:
            return user
    raise OSError("No username set in the environment")
