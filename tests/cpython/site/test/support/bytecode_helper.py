# A small test.support.bytecode_helper: there is no bytecode.
import unittest


def instructions_with_positions(instrs, co_positions):
    raise unittest.SkipTest("only for CPython")


class BytecodeTestCase(unittest.TestCase):
    def setUp(self):
        raise unittest.SkipTest("only for CPython")
