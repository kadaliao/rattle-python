# A small test.support.script_helper: a compiled program can't start another.
import unittest


def _skip(*args, **kwargs):
    raise unittest.SkipTest("needs processes")


assert_python_ok = assert_python_failure = run_python_until_end = spawn_python = kill_python = _skip
make_script = make_pkg = make_zip_script = make_zip_pkg = run_test_script = interpreter_requires_environment = _skip
