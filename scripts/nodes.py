#!/usr/bin/env python3.13
"""usage: scripts/nodes.py > lib/_ast.py

Writes the module _ast, with the classes that CPython 3.13 has: run it with that version.
"""
import _ast

HEAD = '''# The classes of syntax trees. scripts/nodes.py wrote this file from what CPython 3.13 has.

from _rt import syntax_tree

PyCF_ONLY_AST = 0x400
PyCF_TYPE_COMMENTS = 0x1000
PyCF_ALLOW_TOP_LEVEL_AWAIT = 0x2000
PyCF_OPTIMIZED_AST = 0x8400

_items = list[object]


class AST:
    _fields = ()
    _attributes = ()
    __match_args__ = ()
    _field_types = {}

    def __init__(self, *args, **kwargs):
        cls = type(self)
        fields = cls._fields
        if len(args) > len(fields):
            raise TypeError(f"{cls.__name__} constructor takes at most {len(fields)} positional argument{'' if len(fields) == 1 else 's'}")
        for name, value in zip(fields, args):
            setattr(self, name, value)
        for name, value in kwargs.items():
            if name in fields[:len(args)]:
                raise TypeError(f"{cls.__name__} got multiple values for argument '{name}'")
            setattr(self, name, value)
        for name in fields[len(args):]:
            if name not in kwargs:
                if name in cls._field_types:
                    setattr(self, name, [])
                elif name == "ctx":
                    self.ctx = _single["Load"]

    def __reduce_ex__(self, protocol):
        return type(self), (), self.__dict__
'''

TAIL = '''

def _node(t):
    name = t[0]
    if len(t) == 2 and name in _single:
        return _single[name]
    cls = _classes[name]
    node = cls.__new__(cls)
    for i, field in enumerate(cls._fields):
        value = t[i + 2]
        if type(value) is tuple:
            value = _node(value)
        elif type(value) is list:
            value = [_node(x) if type(x) is tuple else x for x in value]
        setattr(node, field, value)
    if cls._attributes:
        node.lineno = node.end_lineno = t[1] or 1
        node.col_offset = node.end_col_offset = 0
    return node


def _parse(source, filename, mode):
    if isinstance(source, AST):
        return source
    body = [_node(t) for t in syntax_tree(source, filename, mode)]
    if mode == "eval":
        return Expression(body[0].value)
    if mode == "single":
        return Interactive(body)
    return Module(body, [])
'''

def main():
    print(HEAD)
    classes = [c for c in vars(_ast).values() if isinstance(c, type) and issubclass(c, _ast.AST) and c is not _ast.AST]
    classes.sort(key=lambda c: (c.__base__ is not _ast.AST, c.__name__))
    for c in classes:
        base = c.__base__
        lines = []
        if c._fields != base._fields:
            lines += [f"_fields = {c._fields}", "__match_args__ = _fields"]
        if c._attributes != base._attributes:
            lines.append(f"_attributes = {c._attributes}")
            lines += [f"{a} = None" for a in c._attributes if getattr(c, a, 0) is None]
        lists = [n for n, t in getattr(c, "_field_types", {}).items() if getattr(t, "__origin__", None) is list]
        if lists:
            lines.append("_field_types = {" + ", ".join(f"{n!r}: _items" for n in lists) + "}")
        lines += [f"{n} = None" for n in c._fields if getattr(c, n, 0) is None]
        print(f"\nclass {c.__name__}({base.__name__}):")
        print("\n".join("    " + line for line in lines or ["pass"]))
        print()
    print("\n_classes = {")
    for c in classes:
        if c.__base__ is not _ast.AST or c._fields:
            print(f'    "{c.__name__}": {c.__name__},')
    print("}")
    names = [c.__name__ for c in classes if c.__base__ is not _ast.AST and not c._fields and not c._attributes]
    print("_single = {" + ", ".join(f'"{n}": {n}()' for n in names) + "}")
    print(TAIL, end="")


main()
