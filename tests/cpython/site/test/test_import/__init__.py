# What test_types imports from here
import unittest


def no_rerun(reason):
    return unittest.skip(reason)
