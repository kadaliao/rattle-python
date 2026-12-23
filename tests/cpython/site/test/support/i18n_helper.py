# A small test.support.i18n_helper
import unittest


class TestTranslationsBase(unittest.TestCase):
    def assertMsgidsEqual(self, module):
        raise unittest.SkipTest("needs processes")


def update_translation_snapshots(module):
    pass
