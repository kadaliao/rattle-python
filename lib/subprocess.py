# The names of subprocess. A compiled program can't start another one.
from os import fspath as _fspath

PIPE = -1
STDOUT = -2
DEVNULL = -3

class SubprocessError(Exception):
    pass

class CalledProcessError(SubprocessError):
    def __init__(self, returncode, cmd, output=None, stderr=None):
        self.returncode = returncode
        self.cmd = cmd
        self.output = output
        self.stderr = stderr

    def __str__(self):
        if self.returncode and self.returncode < 0:
            return f"Command '{self.cmd}' died with signal {-self.returncode}."
        return f"Command '{self.cmd}' returned non-zero exit status {self.returncode}."

    @property
    def stdout(self):
        return self.output

    @stdout.setter
    def stdout(self, value):
        self.output = value

class TimeoutExpired(SubprocessError):
    def __init__(self, cmd, timeout, output=None, stderr=None):
        self.cmd = cmd
        self.timeout = timeout
        self.output = output
        self.stderr = stderr

    def __str__(self):
        return f"Command '{self.cmd}' timed out after {self.timeout} seconds"

class CompletedProcess:
    def __init__(self, args, returncode, stdout=None, stderr=None):
        self.args = args
        self.returncode = returncode
        self.stdout = stdout
        self.stderr = stderr

    def __repr__(self):
        parts = [f"args={self.args!r}", f"returncode={self.returncode!r}"]
        if self.stdout is not None:
            parts.append(f"stdout={self.stdout!r}")
        if self.stderr is not None:
            parts.append(f"stderr={self.stderr!r}")
        return f"{type(self).__name__}({', '.join(parts)})"

    def check_returncode(self):
        if self.returncode:
            raise CalledProcessError(self.returncode, self.args, self.stdout, self.stderr)

class Popen:
    def __init__(self, args, *more, **options):
        name = args if isinstance(args, str) or not args else _fspath(list(args)[0])
        raise OSError(38, "A compiled program can't start another program", name)

def run(*args, **options):
    options.pop("check", None)
    options.pop("input", None)
    options.pop("timeout", None)
    options.pop("capture_output", None)
    return Popen(*args, **options)

def call(*args, **options):
    return run(*args, **options).returncode

def check_call(*args, **options):
    return run(*args, **options).returncode

def check_output(*args, **options):
    return run(*args, **options).stdout

def getstatusoutput(cmd):
    return run(cmd)

def getoutput(cmd):
    return run(cmd)

def list2cmdline(seq):
    result = []
    needquote = False
    for arg in map(_fspath, seq):
        bs_buf = []
        if result:
            result.append(" ")
        needquote = " " in arg or "\t" in arg or not arg
        if needquote:
            result.append('"')
        for c in arg:
            if c == "\\":
                bs_buf.append(c)
            elif c == '"':
                result.append("\\" * len(bs_buf) * 2)
                bs_buf = []
                result.append('\\"')
            else:
                if bs_buf:
                    result.extend(bs_buf)
                    bs_buf = []
                result.append(c)
        if bs_buf:
            result.extend(bs_buf)
        if needquote:
            result.extend(bs_buf)
            result.append('"')
    return "".join(result)
