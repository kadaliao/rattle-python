# A small dis: there is no bytecode.
import collections
import unittest


def _skip(*args, **kwargs):
    raise unittest.SkipTest("needs bytecode")


dis = get_instructions = findlinestarts = Bytecode = stack_effect = _skip
hasjump = haslocal = hasarg = []
opmap = {}
opname = []
Positions = collections.namedtuple("Positions", "lineno end_lineno col_offset end_col_offset", defaults=[None] * 4)


# inspect makes its CO_ names from this.
COMPILER_FLAG_NAMES = {
    1: "OPTIMIZED", 2: "NEWLOCALS", 4: "VARARGS", 8: "VARKEYWORDS", 16: "NESTED", 32: "GENERATOR", 64: "NOFREE",
    128: "COROUTINE", 256: "ITERABLE_COROUTINE", 512: "ASYNC_GENERATOR",
}
