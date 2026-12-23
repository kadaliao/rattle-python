# What a compiled program can tell about its own functions and classes. There is no source, and there are no frames.

import sys
import types
import functools
from _rt import OrderedDict

CO_OPTIMIZED, CO_NEWLOCALS, CO_VARARGS, CO_VARKEYWORDS = 1, 2, 4, 8
CO_NESTED, CO_GENERATOR, CO_COROUTINE, CO_ITERABLE_COROUTINE, CO_ASYNC_GENERATOR = 16, 32, 128, 256, 512

def ismodule(object):
    return isinstance(object, types.ModuleType)

def isclass(object):
    return isinstance(object, type)

def ismethod(object):
    return isinstance(object, types.MethodType)

def isfunction(object):
    return isinstance(object, types.FunctionType)

def isbuiltin(object):
    return isinstance(object, types.BuiltinFunctionType)

def isroutine(object):
    return isinstance(object, (types.FunctionType, types.MethodType, types.BuiltinFunctionType))

def isabstract(object):
    return isinstance(object, type) and bool(getattr(object, "__abstractmethods__", None))

def ismethoddescriptor(object):
    if isclass(object) or ismethod(object) or isfunction(object):
        return False
    return hasattr(type(object), "__get__") and not hasattr(type(object), "__set__")

def isdatadescriptor(object):
    if isclass(object) or ismethod(object) or isfunction(object):
        return False
    return isinstance(object, property) or hasattr(type(object), "__set__") or hasattr(type(object), "__delete__")

def ismemberdescriptor(object):
    return isinstance(object, types.MemberDescriptorType)

def isgetsetdescriptor(object):
    return False

def _flags(f):
    f = unwrap_partial(f)
    if isinstance(f, types.MethodType):
        f = f.__func__
    code = getattr(f, "__code__", None)
    return 0 if code is None else code.co_flags

def unwrap_partial(func):
    while isinstance(func, functools.partial):
        func = func.func
    return func

def isgeneratorfunction(obj):
    return bool(_flags(obj) & CO_GENERATOR)

_is_coroutine_mark = object()

def markcoroutinefunction(func):
    func._is_coroutine_marker = _is_coroutine_mark
    return func

def iscoroutinefunction(obj):
    return bool(_flags(obj) & CO_COROUTINE) or getattr(obj, "_is_coroutine_marker", None) is _is_coroutine_mark

def isasyncgenfunction(obj):
    return bool(_flags(obj) & CO_ASYNC_GENERATOR)

def isgenerator(object):
    return isinstance(object, types.GeneratorType)

def iscoroutine(object):
    return isinstance(object, types.CoroutineType)

def isasyncgen(object):
    return isinstance(object, types.AsyncGeneratorType)

def isawaitable(object):
    return isinstance(object, types.CoroutineType) or hasattr(type(object), "__await__")

def istraceback(object):
    return isinstance(object, types.TracebackType)

def isframe(object):
    return isinstance(object, types.FrameType)

def iscode(object):
    return isinstance(object, types.CodeType)

def currentframe():
    return None

def stack(context=1):
    return []

def trace(context=1):
    return []

def getmro(cls):
    return cls.__mro__

def getmembers(object, predicate=None):
    names = dir(object)
    out = []
    for name in names:
        try:
            value = getattr(object, name)
        except AttributeError:
            continue
        if predicate is None or predicate(value):
            out.append((name, value))
    out.sort(key=lambda pair: pair[0])
    return out

def getmembers_static(object, predicate=None):
    out = []
    for name in dir(object):
        try:
            value = getattr_static(object, name)
        except AttributeError:
            continue
        if predicate is None or predicate(value):
            out.append((name, value))
    out.sort(key=lambda pair: pair[0])
    return out

_missing = object()

def getattr_static(obj, attr, default=_missing):
    if not isinstance(obj, type):
        try:
            own = object.__getattribute__(obj, "__dict__")
        except AttributeError:
            own = {}
        if attr in own:
            return own[attr]
        kind = type(obj)
    else:
        kind = obj
    for c in kind.__mro__:
        if attr in c.__dict__:
            return c.__dict__[attr]
    if default is not _missing:
        return default
    raise AttributeError(attr)

def unwrap(func, *, stop=None):
    f = func
    seen = {id(f)}
    while hasattr(func, "__wrapped__") and (stop is None or not stop(func)):
        func = func.__wrapped__
        if id(func) in seen:
            raise ValueError(f"wrapper loop when unwrapping {f!r}")
        seen.add(id(func))
    return func

def cleandoc(doc):
    lines = doc.expandtabs().split("\n")
    margin = sys.maxsize
    for line in lines[1:]:
        content = len(line.lstrip(" "))
        if content:
            margin = min(margin, len(line) - content)
    if lines:
        lines[0] = lines[0].lstrip(" ")
    if margin < sys.maxsize:
        for i in range(1, len(lines)):
            lines[i] = lines[i][margin:]
    while lines and not lines[-1]:
        lines.pop()
    while lines and not lines[0]:
        lines.pop(0)
    return "\n".join(lines)

def getdoc(object):
    doc = getattr(object, "__doc__", None)
    if doc is None and isinstance(object, type):
        for c in object.__mro__[1:]:
            if c.__doc__ is not None and c is not _object:
                doc = c.__doc__
                break
    return cleandoc(doc) if isinstance(doc, str) else None

_object = object

def getmodule(object, _filename=None):
    if ismodule(object):
        return object
    return sys.modules.get(getattr(object, "__module__", None))

def getmodulename(path):
    name = path.rsplit("/", 1)[-1]
    return name[:-3] if name.endswith(".py") else None

def getfile(object):
    if ismodule(object):
        file = getattr(object, "__file__", None)
        if file:
            return file
        raise TypeError(f"{object!r} is a built-in module")
    code = getattr(unwrap(object), "__code__", None)
    if code is not None:
        return code.co_filename
    raise TypeError(f"module, class, method, function, traceback, frame, or code object was expected, got {type(object).__name__}")

getsourcefile = getfile

def getsource(object):
    raise OSError("could not get source code")

def getsourcelines(object):
    raise OSError("could not get source code")

def getcomments(object):
    return None

class _empty:
    pass

class _ParameterKind(int):
    def __new__(cls, value, name, description):
        self = super().__new__(cls, value)
        self.name = name
        self.description = description
        return self

    def __str__(self):
        return self.name

    def __repr__(self):
        return f"<_ParameterKind.{self.name}: {int(self)}>"

_POSITIONAL_ONLY = _ParameterKind(0, "POSITIONAL_ONLY", "positional-only")
_POSITIONAL_OR_KEYWORD = _ParameterKind(1, "POSITIONAL_OR_KEYWORD", "positional or keyword")
_VAR_POSITIONAL = _ParameterKind(2, "VAR_POSITIONAL", "variadic positional")
_KEYWORD_ONLY = _ParameterKind(3, "KEYWORD_ONLY", "keyword-only")
_VAR_KEYWORD = _ParameterKind(4, "VAR_KEYWORD", "variadic keyword")

def formatannotation(annotation, base_module=None, *, quote_annotation_strings=True):
    if getattr(annotation, "__module__", None) == "typing":
        return repr(annotation).replace("typing.", "")
    if isinstance(annotation, type) and not hasattr(annotation, "__origin__"):
        if annotation.__module__ in ("builtins", base_module):
            return annotation.__qualname__
        return annotation.__module__ + "." + annotation.__qualname__
    return repr(annotation)

class Parameter:
    empty = _empty
    POSITIONAL_ONLY = _POSITIONAL_ONLY
    POSITIONAL_OR_KEYWORD = _POSITIONAL_OR_KEYWORD
    VAR_POSITIONAL = _VAR_POSITIONAL
    KEYWORD_ONLY = _KEYWORD_ONLY
    VAR_KEYWORD = _VAR_KEYWORD

    def __init__(self, name, kind, *, default=_empty, annotation=_empty):
        if not isinstance(name, str):
            raise TypeError(f"name must be a str, not a {type(name).__name__}")
        if not name.isidentifier():
            raise ValueError(f"{name!r} is not a valid parameter name")
        if default is not _empty and kind in (_VAR_POSITIONAL, _VAR_KEYWORD):
            raise ValueError(f"{kind.description} parameters cannot have default values")
        self._name = name
        self._kind = kind
        self._default = default
        self._annotation = annotation

    @property
    def name(self):
        return self._name

    @property
    def kind(self):
        return self._kind

    @property
    def default(self):
        return self._default

    @property
    def annotation(self):
        return self._annotation

    def replace(self, *, name=_empty, kind=_empty, annotation=_missing, default=_missing):
        return type(self)(
            self._name if name is _empty else name, self._kind if kind is _empty else kind,
            default=self._default if default is _missing else default,
            annotation=self._annotation if annotation is _missing else annotation)

    def __str__(self):
        out = self._name
        if self._annotation is not _empty:
            out = f"{out}: {formatannotation(self._annotation)}"
        if self._default is not _empty:
            out += (" = " if self._annotation is not _empty else "=") + repr(self._default)
        if self._kind == 2:
            return "*" + out
        if self._kind == 4:
            return "**" + out
        return out

    def __repr__(self):
        return f'<Parameter "{self}">'

    def __eq__(self, other):
        if not isinstance(other, Parameter):
            return NotImplemented
        return (self._name == other._name and self._kind == other._kind and self._default == other._default
                and self._annotation == other._annotation)

    def __hash__(self):
        return hash((self._name, int(self._kind)))

class BoundArguments:
    def __init__(self, signature, arguments):
        self.arguments = arguments
        self._signature = signature

    @property
    def signature(self):
        return self._signature

    @property
    def args(self):
        out = []
        for name, param in self._signature.parameters.items():
            if param.kind in (_VAR_KEYWORD, _KEYWORD_ONLY):
                break
            if name not in self.arguments:
                break
            if param.kind == _VAR_POSITIONAL:
                out.extend(self.arguments[name])
            else:
                out.append(self.arguments[name])
        return tuple(out)

    @property
    def kwargs(self):
        out = {}
        by_name = False
        for name, param in self._signature.parameters.items():
            if not by_name:
                if param.kind in (_VAR_KEYWORD, _KEYWORD_ONLY) or name not in self.arguments and param.kind != _VAR_POSITIONAL:
                    by_name = True
                else:
                    continue
            if name not in self.arguments:
                continue
            if param.kind == _VAR_KEYWORD:
                out.update(self.arguments[name])
            else:
                out[name] = self.arguments[name]
        return out

    def apply_defaults(self):
        full = {}
        for name, param in self._signature.parameters.items():
            if name in self.arguments:
                full[name] = self.arguments[name]
            elif param.default is not _empty:
                full[name] = param.default
            elif param.kind is _VAR_POSITIONAL:
                full[name] = ()
            elif param.kind is _VAR_KEYWORD:
                full[name] = {}
        self.arguments = full

    def __eq__(self, other):
        return isinstance(other, BoundArguments) and self._signature == other._signature and self.arguments == other.arguments

    def __repr__(self):
        return "<BoundArguments ({})>".format(", ".join(f"{k}={v!r}" for k, v in self.arguments.items()))

class Signature:
    empty = _empty

    def __init__(self, parameters=None, *, return_annotation=_empty, __validate_parameters__=True):
        found = OrderedDict()
        for p in parameters or ():
            if p.name in found:
                raise ValueError(f"duplicate parameter name: {p.name!r}")
            found[p.name] = p
        self._parameters = types.MappingProxyType(found)
        self._return_annotation = return_annotation

    @classmethod
    def from_callable(cls, obj, *, follow_wrapped=True, globals=None, locals=None, eval_str=False):
        return signature(obj, follow_wrapped=follow_wrapped)

    @property
    def parameters(self):
        return self._parameters

    @property
    def return_annotation(self):
        return self._return_annotation

    def replace(self, *, parameters=_missing, return_annotation=_missing):
        return type(self)(
            self._parameters.values() if parameters is _missing else parameters,
            return_annotation=self._return_annotation if return_annotation is _missing else return_annotation)

    def __eq__(self, other):
        return (isinstance(other, Signature) and list(self._parameters.items()) == list(other._parameters.items())
                and self._return_annotation == other._return_annotation)

    def __hash__(self):
        return hash(tuple(self._parameters.values()))

    def _bind(self, args, kwargs, partial=False):
        arguments = {}
        args = list(args)
        params = list(self._parameters.values())
        given = dict(kwargs)
        rest = None
        for param in params:
            kind = param.kind
            if kind == _VAR_POSITIONAL:
                if args:
                    arguments[param.name] = tuple(args)
                    args = []
            elif kind == _VAR_KEYWORD:
                rest = param
            elif kind != _KEYWORD_ONLY and args:
                if param.name in given and kind != _POSITIONAL_ONLY:
                    raise TypeError(f"multiple values for argument {param.name!r}")
                arguments[param.name] = args.pop(0)
            elif param.name in given and kind != _POSITIONAL_ONLY:
                arguments[param.name] = given.pop(param.name)
            elif param.default is _empty and not partial:
                raise TypeError(f"missing a required argument: {param.name!r}")
        if args:
            raise TypeError("too many positional arguments")
        if given:
            if rest is None:
                raise TypeError(f"got an unexpected keyword argument {next(iter(given))!r}")
            arguments[rest.name] = given
        return BoundArguments(self, arguments)

    def bind(self, /, *args, **kwargs):
        return self._bind(args, kwargs)

    def bind_partial(self, /, *args, **kwargs):
        return self._bind(args, kwargs, partial=True)

    def format(self, *, max_width=None, quote_annotation_strings=True):
        out = []
        slash = False
        star = True
        for param in self._parameters.values():
            if param.kind == _POSITIONAL_ONLY:
                slash = True
            elif slash:
                out.append("/")
                slash = False
            if param.kind == _VAR_POSITIONAL:
                star = False
            elif param.kind == _KEYWORD_ONLY and star:
                out.append("*")
                star = False
            out.append(str(param))
        if slash:
            out.append("/")
        text = "({})".format(", ".join(out))
        if self._return_annotation is not _empty:
            text += f" -> {formatannotation(self._return_annotation)}"
        return text

    def __str__(self):
        return self.format()

    def __repr__(self):
        return f"<{type(self).__name__} {self}>"

def _of_function(func):
    code = func.__code__
    names = code.co_varnames
    hints = getattr(func, "__annotations__", None) or {}
    made = getattr(func, "__init_fields__", None)
    if made is not None:
        # A dataclass has it.
        out = [Parameter("__dataclass_self__" if "self" in hints else "self", _POSITIONAL_OR_KEYWORD)]
        for name, named, known, default in made:
            out.append(Parameter(name, _KEYWORD_ONLY if named else _POSITIONAL_OR_KEYWORD, default=default if known else _empty,
                                 annotation=hints.get(name, _empty)))
        return Signature(out, return_annotation=None)
    defaults = func.__defaults__ or ()
    kwdefaults = func.__kwdefaults__ or {}
    count = code.co_argcount
    first = count - len(defaults)
    out = []
    for i in range(count):
        name = names[i]
        out.append(Parameter(
            name, _POSITIONAL_ONLY if i < code.co_posonlyargcount else _POSITIONAL_OR_KEYWORD,
            default=defaults[i - first] if i >= first else _empty, annotation=hints.get(name, _empty)))
    at = count + code.co_kwonlyargcount
    if code.co_flags & CO_VARARGS:
        out.append(Parameter(names[at], _VAR_POSITIONAL, annotation=hints.get(names[at], _empty)))
        at += 1
    for i in range(count, count + code.co_kwonlyargcount):
        name = names[i]
        out.append(Parameter(name, _KEYWORD_ONLY, default=kwdefaults.get(name, _empty), annotation=hints.get(name, _empty)))
    if code.co_flags & CO_VARKEYWORDS:
        out.append(Parameter(names[at], _VAR_KEYWORD, annotation=hints.get(names[at], _empty)))
    return Signature(out, return_annotation=hints.get("return", _empty))

def _without_first(sig):
    params = list(sig.parameters.values())
    if params and params[0].kind != _VAR_POSITIONAL:
        params = params[1:]
    return sig.replace(parameters=params)

def _of_partial(func, wrapped):
    bound = wrapped.bind_partial(*func.args, **(func.keywords or {}))
    out = []
    by_name = False
    for name, param in wrapped.parameters.items():
        if name in bound.arguments and param.kind not in (_VAR_POSITIONAL, _VAR_KEYWORD):
            if name in (func.keywords or {}):
                by_name = True
                out.append(param.replace(kind=_KEYWORD_ONLY, default=func.keywords[name]))
            continue
        if by_name and param.kind == _POSITIONAL_OR_KEYWORD:
            param = param.replace(kind=_KEYWORD_ONLY)
        if by_name and param.kind == _VAR_POSITIONAL:
            continue
        out.append(param)
    return wrapped.replace(parameters=out)

def signature(obj, *, follow_wrapped=True, globals=None, locals=None, eval_str=False):
    if not callable(obj):
        raise TypeError(f"{obj!r} is not a callable object")
    if isinstance(obj, types.MethodType):
        return _without_first(signature(obj.__func__, follow_wrapped=follow_wrapped))
    if follow_wrapped:
        obj = unwrap(obj, stop=lambda f: hasattr(f, "__signature__") or isinstance(f, types.MethodType))
        if isinstance(obj, types.MethodType):
            return signature(obj)
    sig = getattr(obj, "__signature__", None)
    if isinstance(sig, Signature):
        return sig
    if isinstance(obj, functools.partial):
        return _of_partial(obj, signature(obj.func))
    if isinstance(obj, type):
        meta_call = getattr_static(type(obj), "__call__", None)
        if isfunction(meta_call):
            return _without_first(signature(meta_call))
        for name in ("__init__", "__new__"):
            found = getattr_static(obj, name, None)
            if isinstance(found, staticmethod):
                found = found.__func__
            if isfunction(found):
                return _without_first(signature(found))
        if obj.__init__ is object.__init__:
            return Signature()
        raise ValueError(f"no signature found for builtin type {obj!r}")
    if isfunction(obj):
        return _of_function(obj)
    if isinstance(obj, (types.FunctionType, types.BuiltinFunctionType)):
        raise ValueError(f"no signature found for builtin {obj!r}")
    return signature(type(obj).__call__.__get__(obj))

class FullArgSpec(tuple):
    _fields = ("args", "varargs", "varkw", "defaults", "kwonlyargs", "kwonlydefaults", "annotations")

    def __new__(cls, *values):
        return super().__new__(cls, values)

    args = property(lambda self: self[0])
    varargs = property(lambda self: self[1])
    varkw = property(lambda self: self[2])
    defaults = property(lambda self: self[3])
    kwonlyargs = property(lambda self: self[4])
    kwonlydefaults = property(lambda self: self[5])
    annotations = property(lambda self: self[6])

    def __repr__(self):
        return "FullArgSpec({})".format(", ".join(f"{k}={v!r}" for k, v in zip(self._fields, self)))

def getfullargspec(func):
    try:
        sig = signature(func, follow_wrapped=False)
    except Exception as e:
        raise TypeError("unsupported callable") from e
    args, kwonly, defaults, kwdefaults, hints = [], [], [], {}, {}
    varargs = varkw = None
    if isinstance(func, types.MethodType):
        args.append(func.__func__.__code__.co_varnames[0])
    for name, p in sig.parameters.items():
        if p.kind in (_POSITIONAL_ONLY, _POSITIONAL_OR_KEYWORD):
            args.append(name)
            if p.default is not _empty:
                defaults.append(p.default)
        elif p.kind == _VAR_POSITIONAL:
            varargs = name
        elif p.kind == _KEYWORD_ONLY:
            kwonly.append(name)
            if p.default is not _empty:
                kwdefaults[name] = p.default
        else:
            varkw = name
        if p.annotation is not _empty:
            hints[name] = p.annotation
    if sig.return_annotation is not _empty:
        hints["return"] = sig.return_annotation
    return FullArgSpec(args, varargs, varkw, tuple(defaults) or None, kwonly, kwdefaults or None, hints)

def get_annotations(obj, *, globals=None, locals=None, eval_str=False):
    return dict(getattr(obj, "__annotations__", None) or {})

def getcallargs(func, /, *positional, **named):
    bound = signature(func).bind(*positional, **named)
    bound.apply_defaults()
    return dict(bound.arguments)

GEN_CREATED, GEN_RUNNING, GEN_SUSPENDED, GEN_CLOSED = "GEN_CREATED", "GEN_RUNNING", "GEN_SUSPENDED", "GEN_CLOSED"

# What few programs use
from _pyinspect import (
    AGEN_CLOSED, AGEN_CREATED, AGEN_RUNNING, AGEN_SUSPENDED, CORO_CLOSED, CORO_CREATED, CORO_RUNNING, CORO_SUSPENDED, GEN_CLOSED,
    GEN_CREATED, GEN_RUNNING, GEN_SUSPENDED, ArgInfo, Attribute, ClosureVars, Traceback, _finddoc, _signature_strip_non_python_syntax,
    classify_class_attrs, findsource, formatannotationrelativeto, formatargvalues, getabsfile, getargvalues, getasyncgenlocals,
    getasyncgenstate, getclasstree, getclosurevars, getcoroutinelocals, getcoroutinestate, getframeinfo, getgeneratorlocals,
    getgeneratorstate, getouterframes, getsourcefile, indentsize, ismethodwrapper, walktree)
