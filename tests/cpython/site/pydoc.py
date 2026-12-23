# A small pydoc: too much code for each program that imports it.
import unittest


def _skip(*args, **kwargs):
    raise unittest.SkipTest("needs pydoc")


Helper = render_doc = plain = getdoc = _skip
