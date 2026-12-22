# A package whose part `moves` no file has: a finder in sys.meta_path makes it, as six does.
import sys

class _Finder:
    def find_spec(self, name, path, target=None):
        if name == __name__ + ".moves":
            import importlib.util
            return importlib.util.spec_from_loader(name, self)
        return None

    def create_module(self, spec):
        return None

    def exec_module(self, module):
        module.answer = 42
        module.name_of = lambda: module.__name__

sys.meta_path.append(_Finder())
