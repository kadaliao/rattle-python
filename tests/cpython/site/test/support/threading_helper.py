# A small test.support.threading_helper: here each thread runs to its end when it starts.
import contextlib
import unittest

requires_working_threading = lambda *, module=False: unittest.skip("needs threads that run at the same time")
can_start_thread = False


def reap_threads(func):
    return func


def threading_setup():
    return ()


def threading_cleanup(*original):
    pass


def join_thread(thread, timeout=None):
    thread.join(timeout)


@contextlib.contextmanager
def wait_threads_exit(timeout=None):
    yield


@contextlib.contextmanager
def start_threads(threads, unlock=None):
    raise unittest.SkipTest("needs threads that run at the same time")
    yield


@contextlib.contextmanager
def catch_threading_exception():
    raise unittest.SkipTest("needs threads that run at the same time")
    yield


def run_concurrently(*args, **kwargs):
    raise unittest.SkipTest("needs threads that run at the same time")
