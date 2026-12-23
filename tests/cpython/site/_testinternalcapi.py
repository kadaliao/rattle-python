# A small _testinternalcapi: what test_class imports from it.
import unittest


def _skip(*args, **kwargs):
    raise unittest.SkipTest("only for CPython")


has_inline_values = _skip
