# The files that come with a package are where its source was when the program was compiled.

import contextlib
import os
import pathlib
import types
from importlib import import_module

Package = str | types.ModuleType
Anchor = Package


def _folder(anchor):
    module = import_module(anchor) if isinstance(anchor, str) else anchor
    file = getattr(module, "__file__", None)
    if file is None:
        raise TypeError(f"{module.__name__!r} is not a package")
    return pathlib.Path(os.path.dirname(file))


def files(anchor=None):
    if anchor is None:
        raise TypeError("files() needs a package in a compiled program")
    return _folder(anchor)


@contextlib.contextmanager
def as_file(path):
    yield pathlib.Path(path)


def path(package, resource):
    return as_file(_folder(package) / resource)


def open_binary(package, resource):
    return open(_folder(package) / resource, "rb")


def open_text(package, resource, encoding="utf-8", errors="strict"):
    return open(_folder(package) / resource, encoding=encoding, errors=errors)


def read_binary(package, resource):
    with open_binary(package, resource) as f:
        return f.read()


def read_text(package, resource, encoding="utf-8", errors="strict"):
    with open_text(package, resource, encoding, errors) as f:
        return f.read()


def is_resource(package, name):
    return (_folder(package) / name).is_file()


def contents(package):
    return [p.name for p in _folder(package).iterdir()]
