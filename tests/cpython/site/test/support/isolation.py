# A small test.support.isolation
import unittest


def runInSubprocess():
    return unittest.skip("needs processes")
