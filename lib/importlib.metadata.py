# A compiled program has no installed packages around it.

class PackageNotFoundError(ModuleNotFoundError):
    def __str__(self):
        return f"No package metadata was found for {self.name}"

    @property
    def name(self):
        return self.args[0]

class EntryPoint:
    def __init__(self, name, value, group):
        self.name = name
        self.value = value
        self.group = group

    def load(self):
        from importlib import import_module
        module, _, attrs = self.value.partition(":")
        out = import_module(module)
        for name in filter(None, attrs.split(".")):
            out = getattr(out, name)
        return out

class EntryPoints(tuple):
    def select(self, **params):
        return EntryPoints(ep for ep in self if all(getattr(ep, k) == v for k, v in params.items()))

    @property
    def names(self):
        return {ep.name for ep in self}

    @property
    def groups(self):
        return {ep.group for ep in self}

def entry_points(**params):
    return EntryPoints(()).select(**params)

def distribution(name):
    raise PackageNotFoundError(name)

def distributions(**kwargs):
    return iter(())

def metadata(name):
    raise PackageNotFoundError(name)

def version(name):
    raise PackageNotFoundError(name)

def requires(name):
    raise PackageNotFoundError(name)

def files(name):
    raise PackageNotFoundError(name)
