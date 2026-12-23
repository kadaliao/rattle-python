# A small test.support.pty_helper
import unittest


def run_pty(script, input=b"", env=None):
    raise unittest.SkipTest("needs processes")
