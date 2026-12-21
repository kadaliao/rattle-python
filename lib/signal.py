# Signals can't be handled here: handlers are kept, and never run.

from enum import IntEnum

class Signals(IntEnum):
    SIGHUP = 1
    SIGINT = 2
    SIGQUIT = 3
    SIGILL = 4
    SIGABRT = 6
    SIGFPE = 8
    SIGKILL = 9
    SIGUSR1 = 10
    SIGSEGV = 11
    SIGUSR2 = 12
    SIGPIPE = 13
    SIGALRM = 14
    SIGTERM = 15
    SIGCHLD = 17
    SIGCONT = 18
    SIGSTOP = 19

SIGHUP, SIGINT, SIGQUIT, SIGILL, SIGABRT, SIGFPE = (
    Signals.SIGHUP, Signals.SIGINT, Signals.SIGQUIT, Signals.SIGILL, Signals.SIGABRT, Signals.SIGFPE)
SIGKILL, SIGUSR1, SIGSEGV, SIGUSR2, SIGPIPE, SIGALRM = (
    Signals.SIGKILL, Signals.SIGUSR1, Signals.SIGSEGV, Signals.SIGUSR2, Signals.SIGPIPE, Signals.SIGALRM)
SIGTERM, SIGCHLD, SIGCONT, SIGSTOP = Signals.SIGTERM, Signals.SIGCHLD, Signals.SIGCONT, Signals.SIGSTOP

class Handlers(IntEnum):
    SIG_DFL = 0
    SIG_IGN = 1

SIG_DFL, SIG_IGN = Handlers.SIG_DFL, Handlers.SIG_IGN

def default_int_handler(signum, frame):
    raise KeyboardInterrupt

_handlers = {SIGINT: default_int_handler}

def signal(signalnum, handler, /):
    old = _handlers.get(signalnum, SIG_DFL)
    _handlers[signalnum] = handler
    return old

def getsignal(signalnum, /):
    return _handlers.get(signalnum, SIG_DFL)

def strsignal(signalnum, /):
    return {1: "Hangup", 2: "Interrupt", 9: "Killed", 15: "Terminated"}.get(signalnum)

def alarm(seconds, /):
    return 0

def valid_signals():
    return set(Signals)
