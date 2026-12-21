# The classes of syntax trees. scripts/nodes.py wrote this file from what CPython 3.13 has.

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


class alias(AST):
    _fields = ('name', 'asname')
    __match_args__ = _fields
    _attributes = ('lineno', 'col_offset', 'end_lineno', 'end_col_offset')
    end_lineno = None
    end_col_offset = None
    asname = None


class arg(AST):
    _fields = ('arg', 'annotation', 'type_comment')
    __match_args__ = _fields
    _attributes = ('lineno', 'col_offset', 'end_lineno', 'end_col_offset')
    end_lineno = None
    end_col_offset = None
    annotation = None
    type_comment = None


class arguments(AST):
    _fields = ('posonlyargs', 'args', 'vararg', 'kwonlyargs', 'kw_defaults', 'kwarg', 'defaults')
    __match_args__ = _fields
    _field_types = {'posonlyargs': _items, 'args': _items, 'kwonlyargs': _items, 'kw_defaults': _items, 'defaults': _items}
    vararg = None
    kwarg = None


class boolop(AST):
    pass


class cmpop(AST):
    pass


class comprehension(AST):
    _fields = ('target', 'iter', 'ifs', 'is_async')
    __match_args__ = _fields
    _field_types = {'ifs': _items}


class excepthandler(AST):
    _attributes = ('lineno', 'col_offset', 'end_lineno', 'end_col_offset')
    end_lineno = None
    end_col_offset = None


class expr(AST):
    _attributes = ('lineno', 'col_offset', 'end_lineno', 'end_col_offset')
    end_lineno = None
    end_col_offset = None


class expr_context(AST):
    pass


class keyword(AST):
    _fields = ('arg', 'value')
    __match_args__ = _fields
    _attributes = ('lineno', 'col_offset', 'end_lineno', 'end_col_offset')
    end_lineno = None
    end_col_offset = None
    arg = None


class match_case(AST):
    _fields = ('pattern', 'guard', 'body')
    __match_args__ = _fields
    _field_types = {'body': _items}
    guard = None


class mod(AST):
    pass


class operator(AST):
    pass


class pattern(AST):
    _attributes = ('lineno', 'col_offset', 'end_lineno', 'end_col_offset')


class stmt(AST):
    _attributes = ('lineno', 'col_offset', 'end_lineno', 'end_col_offset')
    end_lineno = None
    end_col_offset = None


class type_ignore(AST):
    pass


class type_param(AST):
    _attributes = ('lineno', 'col_offset', 'end_lineno', 'end_col_offset')


class unaryop(AST):
    pass


class withitem(AST):
    _fields = ('context_expr', 'optional_vars')
    __match_args__ = _fields
    optional_vars = None


class Add(operator):
    pass


class And(boolop):
    pass


class AnnAssign(stmt):
    _fields = ('target', 'annotation', 'value', 'simple')
    __match_args__ = _fields
    value = None


class Assert(stmt):
    _fields = ('test', 'msg')
    __match_args__ = _fields
    msg = None


class Assign(stmt):
    _fields = ('targets', 'value', 'type_comment')
    __match_args__ = _fields
    _field_types = {'targets': _items}
    type_comment = None


class AsyncFor(stmt):
    _fields = ('target', 'iter', 'body', 'orelse', 'type_comment')
    __match_args__ = _fields
    _field_types = {'body': _items, 'orelse': _items}
    type_comment = None


class AsyncFunctionDef(stmt):
    _fields = ('name', 'args', 'body', 'decorator_list', 'returns', 'type_comment', 'type_params')
    __match_args__ = _fields
    _field_types = {'body': _items, 'decorator_list': _items, 'type_params': _items}
    returns = None
    type_comment = None


class AsyncWith(stmt):
    _fields = ('items', 'body', 'type_comment')
    __match_args__ = _fields
    _field_types = {'items': _items, 'body': _items}
    type_comment = None


class Attribute(expr):
    _fields = ('value', 'attr', 'ctx')
    __match_args__ = _fields


class AugAssign(stmt):
    _fields = ('target', 'op', 'value')
    __match_args__ = _fields


class Await(expr):
    _fields = ('value',)
    __match_args__ = _fields


class BinOp(expr):
    _fields = ('left', 'op', 'right')
    __match_args__ = _fields


class BitAnd(operator):
    pass


class BitOr(operator):
    pass


class BitXor(operator):
    pass


class BoolOp(expr):
    _fields = ('op', 'values')
    __match_args__ = _fields
    _field_types = {'values': _items}


class Break(stmt):
    pass


class Call(expr):
    _fields = ('func', 'args', 'keywords')
    __match_args__ = _fields
    _field_types = {'args': _items, 'keywords': _items}


class ClassDef(stmt):
    _fields = ('name', 'bases', 'keywords', 'body', 'decorator_list', 'type_params')
    __match_args__ = _fields
    _field_types = {'bases': _items, 'keywords': _items, 'body': _items, 'decorator_list': _items, 'type_params': _items}


class Compare(expr):
    _fields = ('left', 'ops', 'comparators')
    __match_args__ = _fields
    _field_types = {'ops': _items, 'comparators': _items}


class Constant(expr):
    _fields = ('value', 'kind')
    __match_args__ = _fields
    kind = None


class Continue(stmt):
    pass


class Del(expr_context):
    pass


class Delete(stmt):
    _fields = ('targets',)
    __match_args__ = _fields
    _field_types = {'targets': _items}


class Dict(expr):
    _fields = ('keys', 'values')
    __match_args__ = _fields
    _field_types = {'keys': _items, 'values': _items}


class DictComp(expr):
    _fields = ('key', 'value', 'generators')
    __match_args__ = _fields
    _field_types = {'generators': _items}


class Div(operator):
    pass


class Eq(cmpop):
    pass


class ExceptHandler(excepthandler):
    _fields = ('type', 'name', 'body')
    __match_args__ = _fields
    _field_types = {'body': _items}
    type = None
    name = None


class Expr(stmt):
    _fields = ('value',)
    __match_args__ = _fields


class Expression(mod):
    _fields = ('body',)
    __match_args__ = _fields


class FloorDiv(operator):
    pass


class For(stmt):
    _fields = ('target', 'iter', 'body', 'orelse', 'type_comment')
    __match_args__ = _fields
    _field_types = {'body': _items, 'orelse': _items}
    type_comment = None


class FormattedValue(expr):
    _fields = ('value', 'conversion', 'format_spec')
    __match_args__ = _fields
    format_spec = None


class FunctionDef(stmt):
    _fields = ('name', 'args', 'body', 'decorator_list', 'returns', 'type_comment', 'type_params')
    __match_args__ = _fields
    _field_types = {'body': _items, 'decorator_list': _items, 'type_params': _items}
    returns = None
    type_comment = None


class FunctionType(mod):
    _fields = ('argtypes', 'returns')
    __match_args__ = _fields
    _field_types = {'argtypes': _items}


class GeneratorExp(expr):
    _fields = ('elt', 'generators')
    __match_args__ = _fields
    _field_types = {'generators': _items}


class Global(stmt):
    _fields = ('names',)
    __match_args__ = _fields
    _field_types = {'names': _items}


class Gt(cmpop):
    pass


class GtE(cmpop):
    pass


class If(stmt):
    _fields = ('test', 'body', 'orelse')
    __match_args__ = _fields
    _field_types = {'body': _items, 'orelse': _items}


class IfExp(expr):
    _fields = ('test', 'body', 'orelse')
    __match_args__ = _fields


class Import(stmt):
    _fields = ('names',)
    __match_args__ = _fields
    _field_types = {'names': _items}


class ImportFrom(stmt):
    _fields = ('module', 'names', 'level')
    __match_args__ = _fields
    _field_types = {'names': _items}
    module = None
    level = None


class In(cmpop):
    pass


class Interactive(mod):
    _fields = ('body',)
    __match_args__ = _fields
    _field_types = {'body': _items}


class Invert(unaryop):
    pass


class Is(cmpop):
    pass


class IsNot(cmpop):
    pass


class JoinedStr(expr):
    _fields = ('values',)
    __match_args__ = _fields
    _field_types = {'values': _items}


class LShift(operator):
    pass


class Lambda(expr):
    _fields = ('args', 'body')
    __match_args__ = _fields


class List(expr):
    _fields = ('elts', 'ctx')
    __match_args__ = _fields
    _field_types = {'elts': _items}


class ListComp(expr):
    _fields = ('elt', 'generators')
    __match_args__ = _fields
    _field_types = {'generators': _items}


class Load(expr_context):
    pass


class Lt(cmpop):
    pass


class LtE(cmpop):
    pass


class MatMult(operator):
    pass


class Match(stmt):
    _fields = ('subject', 'cases')
    __match_args__ = _fields
    _field_types = {'cases': _items}


class MatchAs(pattern):
    _fields = ('pattern', 'name')
    __match_args__ = _fields
    pattern = None
    name = None


class MatchClass(pattern):
    _fields = ('cls', 'patterns', 'kwd_attrs', 'kwd_patterns')
    __match_args__ = _fields
    _field_types = {'patterns': _items, 'kwd_attrs': _items, 'kwd_patterns': _items}


class MatchMapping(pattern):
    _fields = ('keys', 'patterns', 'rest')
    __match_args__ = _fields
    _field_types = {'keys': _items, 'patterns': _items}
    rest = None


class MatchOr(pattern):
    _fields = ('patterns',)
    __match_args__ = _fields
    _field_types = {'patterns': _items}


class MatchSequence(pattern):
    _fields = ('patterns',)
    __match_args__ = _fields
    _field_types = {'patterns': _items}


class MatchSingleton(pattern):
    _fields = ('value',)
    __match_args__ = _fields


class MatchStar(pattern):
    _fields = ('name',)
    __match_args__ = _fields
    name = None


class MatchValue(pattern):
    _fields = ('value',)
    __match_args__ = _fields


class Mod(operator):
    pass


class Module(mod):
    _fields = ('body', 'type_ignores')
    __match_args__ = _fields
    _field_types = {'body': _items, 'type_ignores': _items}


class Mult(operator):
    pass


class Name(expr):
    _fields = ('id', 'ctx')
    __match_args__ = _fields


class NamedExpr(expr):
    _fields = ('target', 'value')
    __match_args__ = _fields


class Nonlocal(stmt):
    _fields = ('names',)
    __match_args__ = _fields
    _field_types = {'names': _items}


class Not(unaryop):
    pass


class NotEq(cmpop):
    pass


class NotIn(cmpop):
    pass


class Or(boolop):
    pass


class ParamSpec(type_param):
    _fields = ('name', 'default_value')
    __match_args__ = _fields
    default_value = None


class Pass(stmt):
    pass


class Pow(operator):
    pass


class RShift(operator):
    pass


class Raise(stmt):
    _fields = ('exc', 'cause')
    __match_args__ = _fields
    exc = None
    cause = None


class Return(stmt):
    _fields = ('value',)
    __match_args__ = _fields
    value = None


class Set(expr):
    _fields = ('elts',)
    __match_args__ = _fields
    _field_types = {'elts': _items}


class SetComp(expr):
    _fields = ('elt', 'generators')
    __match_args__ = _fields
    _field_types = {'generators': _items}


class Slice(expr):
    _fields = ('lower', 'upper', 'step')
    __match_args__ = _fields
    lower = None
    upper = None
    step = None


class Starred(expr):
    _fields = ('value', 'ctx')
    __match_args__ = _fields


class Store(expr_context):
    pass


class Sub(operator):
    pass


class Subscript(expr):
    _fields = ('value', 'slice', 'ctx')
    __match_args__ = _fields


class Try(stmt):
    _fields = ('body', 'handlers', 'orelse', 'finalbody')
    __match_args__ = _fields
    _field_types = {'body': _items, 'handlers': _items, 'orelse': _items, 'finalbody': _items}


class TryStar(stmt):
    _fields = ('body', 'handlers', 'orelse', 'finalbody')
    __match_args__ = _fields
    _field_types = {'body': _items, 'handlers': _items, 'orelse': _items, 'finalbody': _items}


class Tuple(expr):
    _fields = ('elts', 'ctx')
    __match_args__ = _fields
    _field_types = {'elts': _items}


class TypeAlias(stmt):
    _fields = ('name', 'type_params', 'value')
    __match_args__ = _fields
    _field_types = {'type_params': _items}


class TypeIgnore(type_ignore):
    _fields = ('lineno', 'tag')
    __match_args__ = _fields


class TypeVar(type_param):
    _fields = ('name', 'bound', 'default_value')
    __match_args__ = _fields
    bound = None
    default_value = None


class TypeVarTuple(type_param):
    _fields = ('name', 'default_value')
    __match_args__ = _fields
    default_value = None


class UAdd(unaryop):
    pass


class USub(unaryop):
    pass


class UnaryOp(expr):
    _fields = ('op', 'operand')
    __match_args__ = _fields


class While(stmt):
    _fields = ('test', 'body', 'orelse')
    __match_args__ = _fields
    _field_types = {'body': _items, 'orelse': _items}


class With(stmt):
    _fields = ('items', 'body', 'type_comment')
    __match_args__ = _fields
    _field_types = {'items': _items, 'body': _items}
    type_comment = None


class Yield(expr):
    _fields = ('value',)
    __match_args__ = _fields
    value = None


class YieldFrom(expr):
    _fields = ('value',)
    __match_args__ = _fields


_classes = {
    "alias": alias,
    "arg": arg,
    "arguments": arguments,
    "comprehension": comprehension,
    "keyword": keyword,
    "match_case": match_case,
    "withitem": withitem,
    "Add": Add,
    "And": And,
    "AnnAssign": AnnAssign,
    "Assert": Assert,
    "Assign": Assign,
    "AsyncFor": AsyncFor,
    "AsyncFunctionDef": AsyncFunctionDef,
    "AsyncWith": AsyncWith,
    "Attribute": Attribute,
    "AugAssign": AugAssign,
    "Await": Await,
    "BinOp": BinOp,
    "BitAnd": BitAnd,
    "BitOr": BitOr,
    "BitXor": BitXor,
    "BoolOp": BoolOp,
    "Break": Break,
    "Call": Call,
    "ClassDef": ClassDef,
    "Compare": Compare,
    "Constant": Constant,
    "Continue": Continue,
    "Del": Del,
    "Delete": Delete,
    "Dict": Dict,
    "DictComp": DictComp,
    "Div": Div,
    "Eq": Eq,
    "ExceptHandler": ExceptHandler,
    "Expr": Expr,
    "Expression": Expression,
    "FloorDiv": FloorDiv,
    "For": For,
    "FormattedValue": FormattedValue,
    "FunctionDef": FunctionDef,
    "FunctionType": FunctionType,
    "GeneratorExp": GeneratorExp,
    "Global": Global,
    "Gt": Gt,
    "GtE": GtE,
    "If": If,
    "IfExp": IfExp,
    "Import": Import,
    "ImportFrom": ImportFrom,
    "In": In,
    "Interactive": Interactive,
    "Invert": Invert,
    "Is": Is,
    "IsNot": IsNot,
    "JoinedStr": JoinedStr,
    "LShift": LShift,
    "Lambda": Lambda,
    "List": List,
    "ListComp": ListComp,
    "Load": Load,
    "Lt": Lt,
    "LtE": LtE,
    "MatMult": MatMult,
    "Match": Match,
    "MatchAs": MatchAs,
    "MatchClass": MatchClass,
    "MatchMapping": MatchMapping,
    "MatchOr": MatchOr,
    "MatchSequence": MatchSequence,
    "MatchSingleton": MatchSingleton,
    "MatchStar": MatchStar,
    "MatchValue": MatchValue,
    "Mod": Mod,
    "Module": Module,
    "Mult": Mult,
    "Name": Name,
    "NamedExpr": NamedExpr,
    "Nonlocal": Nonlocal,
    "Not": Not,
    "NotEq": NotEq,
    "NotIn": NotIn,
    "Or": Or,
    "ParamSpec": ParamSpec,
    "Pass": Pass,
    "Pow": Pow,
    "RShift": RShift,
    "Raise": Raise,
    "Return": Return,
    "Set": Set,
    "SetComp": SetComp,
    "Slice": Slice,
    "Starred": Starred,
    "Store": Store,
    "Sub": Sub,
    "Subscript": Subscript,
    "Try": Try,
    "TryStar": TryStar,
    "Tuple": Tuple,
    "TypeAlias": TypeAlias,
    "TypeIgnore": TypeIgnore,
    "TypeVar": TypeVar,
    "TypeVarTuple": TypeVarTuple,
    "UAdd": UAdd,
    "USub": USub,
    "UnaryOp": UnaryOp,
    "While": While,
    "With": With,
    "Yield": Yield,
    "YieldFrom": YieldFrom,
}
_single = {"Add": Add(), "And": And(), "BitAnd": BitAnd(), "BitOr": BitOr(), "BitXor": BitXor(), "Del": Del(), "Div": Div(), "Eq": Eq(), "FloorDiv": FloorDiv(), "Gt": Gt(), "GtE": GtE(), "In": In(), "Invert": Invert(), "Is": Is(), "IsNot": IsNot(), "LShift": LShift(), "Load": Load(), "Lt": Lt(), "LtE": LtE(), "MatMult": MatMult(), "Mod": Mod(), "Mult": Mult(), "Not": Not(), "NotEq": NotEq(), "NotIn": NotIn(), "Or": Or(), "Pow": Pow(), "RShift": RShift(), "Store": Store(), "Sub": Sub(), "UAdd": UAdd(), "USub": USub()}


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
