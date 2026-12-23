import builtins
from _rt import make_union, own_attr, running_module as _caller
import collections
import collections.abc
import contextlib
import functools
import operator
import re
import sys
import types
from abc import ABCMeta, abstractmethod
from types import GenericAlias

__all__ = [
    "Annotated", "Any", "Callable", "ClassVar", "Concatenate", "Final", "ForwardRef", "Generic", "Literal", "Optional", "ParamSpec",
    "Protocol", "Tuple", "Type", "TypeVar", "TypeVarTuple", "Union", "AbstractSet", "ByteString", "Container", "ContextManager",
    "Hashable", "ItemsView", "Iterable", "Iterator", "KeysView", "Mapping", "MappingView", "MutableMapping", "MutableSequence",
    "MutableSet", "Sequence", "Sized", "ValuesView", "Awaitable", "AsyncIterator", "AsyncIterable", "Coroutine", "Collection",
    "AsyncGenerator", "AsyncContextManager", "Reversible", "SupportsAbs", "SupportsBytes", "SupportsComplex", "SupportsFloat",
    "SupportsIndex", "SupportsInt", "SupportsRound", "ChainMap", "Counter", "Deque", "Dict", "DefaultDict", "List", "OrderedDict",
    "Set", "FrozenSet", "NamedTuple", "TypedDict", "Generator", "BinaryIO", "IO", "Match", "Pattern", "TextIO", "AnyStr",
    "assert_type", "assert_never", "cast", "clear_overloads", "dataclass_transform", "final", "get_args", "get_origin",
    "get_overloads", "get_protocol_members", "get_type_hints", "is_protocol", "is_typeddict", "LiteralString", "Never", "NewType",
    "no_type_check", "no_type_check_decorator", "NoDefault", "NoReturn", "NotRequired", "overload", "override", "ParamSpecArgs",
    "ParamSpecKwargs", "ReadOnly", "Required", "reveal_type", "runtime_checkable", "Self", "Text", "TYPE_CHECKING", "TypeAlias",
    "TypeGuard", "TypeIs", "TypeAliasType", "Unpack",
]

TYPE_CHECKING = False

class _Final:
    def __init_subclass__(cls, /, *args, _root=False, **kwargs):
        if not _root:
            raise TypeError("Cannot subclass special typing classes")

# What typing has as a name to put types in: a special form without an origin, or another name for a class. `count` is
# how many types that takes, or -1 for any number.
class _Form(_Final, _root=True):
    __iter__ = None

    def __init__(self, name, origin=None, count=-1, instance=True, defaults=()):
        self._name = name
        self._count = count
        self._inst = instance
        self._defaults = defaults
        self.__name__ = name
        self.__qualname__ = name
        self.__origin__ = origin

    def __getitem__(self, args):
        return _make(self, args)

    def __call__(self, *args, **kwargs):
        if self.__origin__ is None:
            raise TypeError(f"Cannot instantiate {self!r}")
        if not self._inst:
            raise TypeError(f"Type {self._name} cannot be instantiated; use {self.__origin__.__name__}() instead")
        return self.__origin__(*args, **kwargs)

    def __mro_entries__(self, bases):
        if self.__origin__ is None:
            raise TypeError(f"Cannot subclass {self!r}")
        return _with_generic(self, bases)

    def __getattr__(self, name):
        if name.startswith("__") and name.endswith("__") or self.__origin__ is None:
            raise AttributeError(name)
        return getattr(self.__origin__, name)

    def __instancecheck__(self, obj):
        if self.__origin__ is None:
            raise TypeError(f"{self!r} cannot be used with isinstance()")
        return isinstance(obj, self.__origin__)

    def __subclasscheck__(self, cls):
        if self.__origin__ is None:
            raise TypeError(f"{self!r} cannot be used with issubclass()")
        if isinstance(cls, _Form):
            cls = cls.__origin__
        elif isinstance(cls, _Alias):
            raise TypeError("Subscripted generics cannot be used with class and instance checks")
        return issubclass(cls, self.__origin__)

    def __or__(self, other):
        return make_union((self, _checked(other)))

    def __ror__(self, other):
        return make_union((_checked(other), self))

    def __reduce__(self):
        return self._name

    def __repr__(self):
        return f"typing.{self._name}"

# Whether it is one of these. A program that has none of them does without their classes.
def _is_a(x, *names):
    return type(x).__name__ in names and type(x).__module__ == "typing"

def _is_protocol_itself(b):
    return isinstance(b, type) and b.__name__ == "Protocol" and b.__module__ == "typing"

def _is_generic_itself(b):
    return isinstance(b, type) and b.__name__ == "Generic" and b.__module__ == "typing"

# The bases for one that is a type with types in it: its class, and Generic if no later base brings that along
def _with_generic(me, bases):
    out = [] if me.__origin__ in bases else [me.__origin__]
    for b in bases[bases.index(me) + 1:]:
        if isinstance(b, (_Alias, _Form)) or isinstance(b, type) and issubclass(b, Generic):
            return tuple(out)
        if not isinstance(b, type) and (more := getattr(b, "__mro_entries__", None)):
            more = more(bases)
            if isinstance(more, tuple) and any([isinstance(c, type) and issubclass(c, Generic) for c in more]):
                return tuple(out)
    out.append(Generic)
    return tuple(out)

class _Alias(_Final, _root=True):
    def __init__(self, form, args, origin=None, metadata=()):
        self._form = form
        self.__args__ = args
        if isinstance(form, _Form):
            self._name = form._name
            self._inst = form._inst
            self.__name__ = self.__qualname__ = form._name
            self.__origin__ = origin or form.__origin__ or form
            self.__parameters__ = _parameters(args, form._name != "Generic" and form._name != "Protocol")
        else:
            self._name = None
            self._inst = True
            self.__name__ = getattr(form, "__name__", str(form))
            self.__qualname__ = getattr(form, "__qualname__", self.__name__)
            self.__origin__ = form
            self.__parameters__ = _parameters(args)
        self.__metadata__ = metadata

    def __getitem__(self, args):
        if self.__origin__ is Generic or getattr(self.__origin__, "__name__", "") == "Protocol":
            raise TypeError(f"Cannot subscript already-subscripted {self}")
        if not self.__parameters__:
            raise TypeError(f"{self} is not a generic class")
        if not isinstance(args, tuple):
            args = (args,)
        if self._name == "Unpack" and _is_a(self.__args__[0], "TypeVarTuple"):
            return args
        return self.copy_with(tuple(_replace(self, args)))

    # The same with other types in it
    def copy_with(self, args):
        name = self._name
        if name == "Annotated":
            return _annotated(args[0], self.__metadata__)
        if name == "Concatenate":
            last = args[-1]
            if isinstance(last, (list, tuple)):
                return (*args[:-1], *last)
            if isinstance(last, _ConcatenateGenericAlias):
                args = (*args[:-1], *last.__args__)
            return _ConcatenateGenericAlias(self._form, args)
        return _Alias(self._form, args)

    def __call__(self, *args, **kwargs):
        if not self._inst:
            raise TypeError(f"Type {self._name} cannot be instantiated; use {self.__origin__.__name__}() instead")
        out = self.__origin__(*args, **kwargs)
        try:
            out.__orig_class__ = self
        except Exception:
            pass
        return out

    def __mro_entries__(self, bases):
        if self._name == "Annotated" and isinstance(self.__origin__, (_Alias, GenericAlias)):
            return self.__origin__.__mro_entries__(bases)
        if self._name == "Generic":
            for b in bases:
                if _is_protocol_itself(b) or isinstance(b, _Alias) and b._name == "Protocol":
                    return ()
            for b in bases[bases.index(self) + 1:]:
                if isinstance(b, (_Alias, _Form)) and b is not self:
                    return ()
            return (Generic,)
        if self._name == "Protocol":
            return (self.__origin__,)
        if isinstance(self.__origin__, _Form):
            raise TypeError(f"Cannot subclass {self!r}")
        if self._name:
            return _with_generic(self, bases)
        return (self.__origin__,)

    def __iter__(self):
        if self._name in ("Callable", "Annotated", "Unpack"):
            raise TypeError(f"'{type(self).__name__}' object is not iterable")
        yield Unpack[self]

    def __instancecheck__(self, obj):
        return self.__subclasscheck__(type(obj))

    def __subclasscheck__(self, cls):
        raise TypeError("Subscripted generics cannot be used with class and instance checks")

    def __getattr__(self, name):
        if name.startswith("__") and name.endswith("__"):
            if self._name == "Unpack":
                if name == "__typing_is_unpacked_typevartuple__":
                    return _is_a(self.__args__[0], "TypeVarTuple")
                if name == "__typing_unpacked_tuple_args__":
                    arg = self.__args__[0]
                    if isinstance(arg, (_Alias, GenericAlias)):
                        if arg.__origin__ is not tuple:
                            raise TypeError("Unpack[...] must be used with a tuple type")
                        return arg.__args__
                    return None
            raise AttributeError(name)
        return getattr(self.__origin__, name)

    def __dir__(self):
        return list(set(super().__dir__() + [name for name in dir(self.__origin__) if not (name.startswith("__") and name.endswith("__"))]))

    def __eq__(self, other):
        if not isinstance(other, _Alias) or (self._name in _APART or other._name in _APART) and self._name != other._name:
            return NotImplemented
        if self._name == "Literal":
            return {(a, type(a)) for a in self.__args__} == {(a, type(a)) for a in other.__args__}
        return self.__origin__ == other.__origin__ and self.__args__ == other.__args__ and self.__metadata__ == other.__metadata__

    def __hash__(self):
        if self._name == "Literal":
            return hash(frozenset([(a, type(a)) for a in self.__args__]))
        if self._name == "Annotated":
            return hash((self.__origin__, self.__metadata__))
        return hash((self.__origin__, self.__args__))

    def __or__(self, other):
        return make_union((self, _checked(other)))

    def __ror__(self, other):
        return make_union((_checked(other), self))

    def __reduce__(self):
        args = get_args(self) if self._name in ("Callable", "Annotated") else self.__args__
        if len(args) == 1 and not isinstance(args[0], tuple):
            args = args[0]
        return operator.getitem, (self._form if self._name else self.__origin__, args)

    def __repr__(self):
        args = self.__args__
        name = self._name
        if name == "Literal":
            return f"typing.Literal[{', '.join(map(_shown, args))}]"
        if name == "Annotated":
            return f"typing.Annotated[{_shown(self.__origin__)}, {', '.join(map(repr, self.__metadata__))}]"
        if name == "Callable" and not (len(args) == 2 and _is_param_expr(args[0])):
            return f"typing.Callable[[{', '.join(map(_shown, args[:-1]))}], {_shown(args[-1])}]"
        return f"{'typing.' + name if name else _shown(self.__origin__)}[{', '.join(map(_shown, args)) or '()'}]"

# These differ from all others with the same origin.
_APART = ("Literal", "Annotated")

class _ConcatenateGenericAlias(_Alias, _root=True):
    pass

_BaseGenericAlias = _GenericAlias = _Alias
_SpecialGenericAlias = _SpecialForm = _Form

def _shown(t):
    if isinstance(t, type):
        return t.__qualname__ if t.__module__ == "builtins" else f"{t.__module__}.{t.__qualname__}"
    if t is Ellipsis:
        return "..."
    if isinstance(t, types.FunctionType):
        return t.__name__
    if isinstance(t, (tuple, list)):
        return f"[{', '.join(map(_shown, t))}]"
    return repr(t)

_type_repr = _shown

def _is_unpacked_typevartuple(x):
    return not isinstance(x, type) and getattr(x, "__typing_is_unpacked_typevartuple__", False)

def _is_param_expr(arg):
    return arg is Ellipsis or isinstance(arg, (tuple, list, _ConcatenateGenericAlias)) or _is_a(arg, "ParamSpec")

# The type parameters in types, in the order in which they come
def _parameters(args, check=True):
    out = []
    has_default = False
    after_tuple = False
    for a in args:
        if isinstance(a, type):
            continue
        if isinstance(a, tuple):
            for x in a:
                for t in _parameters((x,), check):
                    if t not in out:
                        out.append(t)
        elif hasattr(a, "__typing_subst__"):
            if a not in out:
                if check and hasattr(a, "has_default"):
                    if after_tuple and a.has_default():
                        raise TypeError("Type parameter with a default follows TypeVarTuple")
                    if a.has_default():
                        has_default = True
                    elif has_default:
                        raise TypeError(f"Type parameter {a!r} without a default follows type parameter with a default")
                out.append(a)
        else:
            if _is_unpacked_typevartuple(a):
                after_tuple = True
            for t in getattr(a, "__parameters__", ()):
                if t not in out:
                    out.append(t)
    return tuple(out)

def _collect_type_parameters(args, *, enforce_default_ordering=True):
    return _parameters(args, enforce_default_ordering)

def _unpack_args(*args):
    out = []
    for a in args:
        inside = getattr(a, "__typing_unpacked_tuple_args__", None)
        if inside is not None and not (inside and inside[-1] is Ellipsis):
            out.extend(inside)
        else:
            out.append(a)
    return out

# The types of an alias with others for its parameters
def _replace(alias, args):
    params = alias.__parameters__
    args = tuple(_unpack_args(*[_checked(a) for a in args]))
    for p in params:
        prepare = getattr(p, "__typing_prepare_subst__", None)
        if prepare is not None:
            args = prepare(alias, args)
    if len(args) != len(params):
        raise TypeError(f"Too {'many' if len(args) > len(params) else 'few'} arguments for {alias};"
                        f" actual {len(args)}, expected {len(params)}")
    return _put_in(alias, alias.__args__, params, args)

def _given(params, args, p):
    for i, known in enumerate(params):
        if known is p or known == p:
            return args[i]

def _put_in(alias, old, params, args):
    out = []
    for a in old:
        if isinstance(a, type):
            out.append(a)
            continue
        put = getattr(a, "__typing_subst__", None)
        if put:
            new = put(_given(params, args, a))
        else:
            own = getattr(a, "__parameters__", ())
            if own:
                inner = []
                for p in own:
                    if _is_a(p, "TypeVarTuple"):
                        inner.extend(_given(params, args, p))
                    else:
                        inner.append(_given(params, args, p))
                new = a[tuple(inner)]
            else:
                new = a
        if isinstance(new, tuple) and alias._name == "Callable" or _is_unpacked_typevartuple(a):
            out.extend(new)
        elif isinstance(a, tuple):
            out.append(tuple(_put_in(alias, a, params, args)))
        else:
            out.append(new)
    return out

def _checked(a, inside_class=False):
    if a is None:
        return type(None)
    if isinstance(a, str):
        return ForwardRef(a, is_class=inside_class)
    return a

# These special forms are types by themselves.
_PLAIN = ("LiteralString", "NoReturn", "Never", "Self", "TypeAlias")

def _type_check(arg, msg, is_argument=True, module=None, *, allow_special_forms=False):
    if isinstance(arg, str) and module is not None:
        return ForwardRef(arg, module=module, is_class=allow_special_forms)
    arg = _checked(arg, allow_special_forms)
    if isinstance(arg, _Alias):
        name = arg._name
        if name in ("Generic", "Protocol") or not allow_special_forms and (name == "ClassVar" or name == "Final" and is_argument):
            raise TypeError(f"{arg} is not valid as type argument")
    elif isinstance(arg, _Form):
        if arg.__origin__ is None and arg._name not in _PLAIN and not (allow_special_forms and arg._name in ("ClassVar", "Final")):
            raise TypeError(f"Plain {arg} is not valid as type argument")
    elif isinstance(arg, type):
        if arg.__module__ == "typing" and arg.__name__ in ("Generic", "Protocol"):
            raise TypeError(f"Plain {arg} is not valid as type argument")
    elif type(arg) is tuple:
        raise TypeError(f"{msg} Got {arg!r:.100}.")
    return arg

def _annotated(origin, metadata):
    if isinstance(origin, _Alias) and origin._name == "Annotated":
        metadata = origin.__metadata__ + metadata
        origin = origin.__origin__
    return _Alias(Annotated, (origin,), origin, metadata)

# Without what comes twice
def _once(items):
    out = []
    for x in items:
        if x not in out:
            out.append(x)
    return out

def _make(form, args):
    name = form._name
    if form.__origin__ is not None:
        if name == "Callable":
            if not isinstance(args, tuple) or len(args) != 2:
                raise TypeError("Callable must be used as Callable[[arg, ...], result].")
            head, result = args
            result = _type_check(result, "Callable[args, result]: result must be a type.")
            if not isinstance(head, (list, tuple)):
                head = (head,)
            return _Alias(form, (*[_checked(a) for a in head], result))
        if not isinstance(args, tuple):
            args = (args,)
        if name == "Tuple" and len(args) >= 2 and args[-1] is Ellipsis:
            return _Alias(form, (*[_type_check(a, "Tuple[t, ...]: t must be a type.") for a in args[:-1]], Ellipsis))
        args = tuple([_type_check(a, "Parameters to generic types must be types.") for a in args])
        count = form._count
        if count >= 0:
            defaults = form._defaults
            if defaults and len(args) < count and len(args) + len(defaults) >= count:
                args += defaults[len(args) - count:]
            if len(args) != count:
                if not count:
                    raise TypeError(f"{form} is not a generic class")
                expected = f"at least {count - len(defaults)}" if defaults else str(count)
                raise TypeError(f"Too {'many' if len(args) > count else 'few'} arguments for {form};"
                                f" actual {len(args)}, expected {expected}")
        return _Alias(form, args)
    if name in _PLAIN:
        raise TypeError(f"{form} is not subscriptable")
    if name == "Optional":
        return make_union((_type_check(args, f"{form} requires a single type."), None))
    if name == "Literal":
        out = []
        for a in args if isinstance(args, tuple) else (args,):
            for x in a.__args__ if isinstance(a, _Alias) and a._name == "Literal" else (a,):
                if not any([x == y and type(x) is type(y) for y in out]):
                    out.append(x)
        return _Alias(form, tuple(out))
    if name == "Annotated":
        if not isinstance(args, tuple) or len(args) < 2:
            raise TypeError("Annotated[...] should be used with at least two arguments (a type and an annotation).")
        if _is_unpacked_typevartuple(args[0]):
            raise TypeError("Annotated[...] should not be used with an unpacked TypeVarTuple")
        return _annotated(_type_check(args[0], "Annotated[t, ...]: t must be a type.", allow_special_forms=True), args[1:])
    if name == "Concatenate":
        if args == ():
            raise TypeError("Cannot take a Concatenate of no types.")
        if not isinstance(args, tuple):
            args = (args,)
        if not (args[-1] is Ellipsis or _is_a(args[-1], "ParamSpec")):
            raise TypeError("The last parameter to Concatenate should be a ParamSpec variable or ellipsis.")
        return _ConcatenateGenericAlias(form, (*[_type_check(a, "Concatenate[arg, ...]: each arg must be a type.") for a in args[:-1]], args[-1]))
    if name in ("Required", "NotRequired", "ReadOnly"):
        return _Alias(form, (_type_check(args, f"{name} accepts only a single type."),))
    return _Alias(form, (_type_check(args, f"{form} accepts only single type.", allow_special_forms=name in ("ClassVar", "Final")),))

class ForwardRef(_Final, _root=True):
    def __init__(self, arg, is_argument=True, module=None, *, is_class=False):
        if not isinstance(arg, str):
            raise TypeError(f"Forward reference must be a string -- got {arg!r}")
        self.__forward_arg__ = arg
        self.__forward_evaluated__ = False
        self.__forward_value__ = None
        self.__forward_is_argument__ = is_argument
        self.__forward_is_class__ = is_class
        self.__forward_module__ = module

    def __eq__(self, other):
        if not isinstance(other, ForwardRef):
            return NotImplemented
        if self.__forward_arg__ != other.__forward_arg__:
            return False
        if self.__forward_evaluated__ and other.__forward_evaluated__:
            return self.__forward_value__ == other.__forward_value__
        return self.__forward_module__ == other.__forward_module__

    def __hash__(self):
        return hash((self.__forward_arg__, self.__forward_module__))

    def __or__(self, other):
        return make_union((self, _checked(other)))

    def __ror__(self, other):
        return make_union((_checked(other), self))

    def __repr__(self):
        module = "" if self.__forward_module__ is None else f", module={self.__forward_module__!r}"
        return f"ForwardRef({self.__forward_arg__!r}{module})"

class NoDefaultType:
    def __new__(cls, *args, **kwargs):
        if args or kwargs:
            raise TypeError("NoDefaultType takes no arguments")
        return NoDefault

    def __init_subclass__(cls, **kwargs):
        raise TypeError("type 'NoDefaultType' is not an acceptable base type")

    def __setattr__(self, name, value):
        raise AttributeError(f"'NoDefaultType' object has no attribute {name!r}")

    def __repr__(self):
        return "typing.NoDefault"

    def __reduce__(self):
        return "NoDefault"

NoDefault = object.__new__(NoDefaultType)

class TypeVar:
    __iter__ = None

    def __init__(self, name, *constraints, bound=None, default=NoDefault, covariant=False, contravariant=False, infer_variance=False):
        if covariant and contravariant:
            raise ValueError("Bivariant type variables are not supported.")
        if infer_variance and (covariant or contravariant):
            raise ValueError("Variance cannot be specified with infer_variance.")
        if len(constraints) == 1:
            raise TypeError("A single constraint is not allowed")
        if constraints and bound is not None:
            raise TypeError("Constraints cannot be combined with bound=...")
        self.__name__ = name
        self._constraints = tuple(map(_checked, constraints))
        self._bound = None if bound is None else _type_check(bound, "Bound must be a type.")
        # What gives them when they are asked for
        self._later = None
        self._later_default = None
        self.__covariant__ = bool(covariant)
        self.__contravariant__ = bool(contravariant)
        self.__infer_variance__ = bool(infer_variance)
        self._default = default
        self.__module__ = _caller()

    def __init_subclass__(cls, _root=False):
        if not _root:
            raise TypeError(f"type 'typing.{cls.__mro__[1].__name__}' is not an acceptable base type")

    def _settle(self):
        if self._later is not None:
            found = self._later()
            if self._constrained:
                self._constraints = found
            else:
                self._bound = _checked(found)
            self._later = None

    @property
    def __constraints__(self):
        if self._later is not None:
            self._settle()
        return self._constraints

    @property
    def __bound__(self):
        if self._later is not None:
            self._settle()
        return self._bound

    @property
    def __default__(self):
        if self._later_default is not None:
            self._default = self._later_default()
            self._later_default = None
        return self._default

    def has_default(self):
        return self._later_default is not None or self._default is not NoDefault

    def __typing_subst__(self, arg):
        arg = _type_check(arg, "Parameters to generic types must be types.")
        if isinstance(arg, _Alias) and arg._name == "Unpack" or isinstance(arg, GenericAlias) and arg.__unpacked__:
            raise TypeError(f"{arg} is not valid as type argument")
        return arg

    def __typing_prepare_subst__(self, alias, args):
        if type(self) is not TypeVar:
            return _prepare_many(self, alias, args)
        params = alias.__parameters__
        i = params.index(self)
        if i < len(args) and (args[i] is not NoDefault or not self.has_default()):
            return args
        if i == len(args) and self.has_default():
            return (*args, self.__default__)
        if i > len(args) or self.has_default():
            raise TypeError(f"Too few arguments for {alias}")
        return args

    def __mro_entries__(self, bases):
        raise TypeError(f"Cannot subclass an instance of {type(self).__name__}")

    def __or__(self, other):
        return make_union((self, _checked(other)))

    def __ror__(self, other):
        return make_union((_checked(other), self))

    def __copy__(self):
        return self

    def __deepcopy__(self, memo):
        return self

    def __reduce__(self):
        return self.__name__

    def __repr__(self):
        if self.__infer_variance__:
            return self.__name__
        return ("+" if self.__covariant__ else "-" if self.__contravariant__ else "~") + self.__name__

class ParamSpec(TypeVar, _root=True):
    @property
    def args(self):
        return ParamSpecArgs(self)

    @property
    def kwargs(self):
        return ParamSpecKwargs(self)

    def __typing_subst__(self, arg):
        if isinstance(arg, (list, tuple)):
            return tuple([_type_check(a, "Expected a type.") for a in arg])
        if not _is_param_expr(arg):
            raise TypeError(f"Expected a list of types, an ellipsis, ParamSpec, or Concatenate. Got {arg}")
        return arg

class TypeVarTuple(TypeVar, _root=True):
    def __init__(self, name, *, default=NoDefault):
        super().__init__(name, default=default)

    def __iter__(self):
        yield Unpack[self]

    def __typing_subst__(self, arg):
        raise TypeError("Substitution of bare TypeVarTuple is not supported")

    def __repr__(self):
        return self.__name__

def _prepare_many(me, alias, args):
    params = alias.__parameters__
    i = params.index(me)
    if isinstance(me, ParamSpec):
        if i == len(args) and me.has_default():
            args = (*args, me.__default__)
        if i >= len(args):
            raise TypeError(f"Too few arguments for {alias}")
        # Z[[int, str]] is the same as Z[int, str].
        if len(params) == 1 and not _is_param_expr(args[0]):
            return (args,)
        if isinstance(args[i], list):
            return (*args[:i], tuple(args[i]), *args[i + 1:])
        return args
    if any([isinstance(p, TypeVarTuple) for p in params[i + 1:]]):
        raise TypeError(f"More than one TypeVarTuple parameter in {alias}")
    count = len(args)
    left = i
    right = len(params) - i - 1
    many = fill = None
    for k, arg in enumerate(args):
        if not isinstance(arg, type):
            inside = getattr(arg, "__typing_unpacked_tuple_args__", None)
            if inside and len(inside) == 2 and inside[-1] is Ellipsis:
                if many is not None:
                    raise TypeError("More than one unpacked arbitrary-length tuple argument")
                many = k
                fill = inside[0]
    if many is not None:
        left = min(left, many)
        right = min(right, count - many - 1)
    elif left + right > count:
        raise TypeError(f"Too few arguments for {alias}; actual {count}, expected at least {len(params) - 1}")
    own = tuple(_unpack_args(me.__default__)) if left == count - right and me.has_default() else args[left:count - right]
    return (*args[:left], *([fill] * (i - left)), own, *([fill] * (len(params) - right - left - i - 1)), *args[count - right:])

class ParamSpecArgs:
    def __init__(self, origin):
        self.__origin__ = origin

    def __init_subclass__(cls):
        raise TypeError(f"type 'typing.{cls.__mro__[1].__name__}' is not an acceptable base type")

    def __mro_entries__(self, bases):
        raise TypeError(f"Cannot subclass an instance of {type(self).__name__}")

    def __eq__(self, other):
        return isinstance(other, ParamSpecArgs) and self.__origin__ == other.__origin__

    def __hash__(self):
        return hash(("args", self.__origin__))

    def __repr__(self):
        return f"{self.__origin__.__name__}.args"

class ParamSpecKwargs:
    def __init__(self, origin):
        self.__origin__ = origin

    def __init_subclass__(cls):
        raise TypeError(f"type 'typing.{cls.__mro__[1].__name__}' is not an acceptable base type")

    def __mro_entries__(self, bases):
        raise TypeError(f"Cannot subclass an instance of {type(self).__name__}")

    def __eq__(self, other):
        return isinstance(other, ParamSpecKwargs) and self.__origin__ == other.__origin__

    def __hash__(self):
        return hash(("kwargs", self.__origin__))

    def __repr__(self):
        return f"{self.__origin__.__name__}.kwargs"

# The type parameter of a function, a class or an alias: a type variable (0), one with constraints (1), a TypeVarTuple (2)
# or a ParamSpec (3)
def _type_param(name, kind, bound, default):
    if kind == 2:
        made = TypeVarTuple(name)
    elif kind == 3:
        made = ParamSpec(name, infer_variance=True)
    else:
        made = TypeVar(name, infer_variance=True)
        made._constrained = kind == 1
        made._later = bound
    made._later_default = default
    return made

class TypeAliasType:
    def __init__(self, name, value, *, type_params=()):
        if not isinstance(type_params, tuple):
            raise TypeError("type_params must be a tuple")
        self._name = name
        self._value = value
        self._later = None
        self._type_params = type_params
        self.__module__ = _caller()

    @property
    def __name__(self):
        return self._name

    @property
    def __value__(self):
        if self._later is not None:
            self._value = self._later()
            self._later = None
        return self._value

    @property
    def __type_params__(self):
        return self._type_params

    @property
    def __parameters__(self):
        return tuple([Unpack[t] if isinstance(t, TypeVarTuple) else t for t in self._type_params])

    def __getitem__(self, args):
        if not self._type_params:
            raise TypeError("Only generic type aliases are subscriptable")
        return types.GenericAlias(self, args)

    def __or__(self, other):
        return make_union((self, _checked(other)))

    def __ror__(self, other):
        return make_union((_checked(other), self))

    def __mro_entries__(self, bases):
        raise TypeError("Cannot subclass an instance of TypeAliasType")

    def __reduce__(self):
        return self._name

    def __repr__(self):
        return self._name

# `type name[types] = value()`
def _type_alias(name, value, type_params):
    made = TypeAliasType(name, None, type_params=type_params)
    made._later = value
    return made

class NewType:
    def __init__(self, name, tp):
        self.__qualname__ = name
        self.__name__ = name.rpartition(".")[-1]
        self.__supertype__ = tp
        self.__module__ = _caller()

    def __call__(self, x, /):
        return x

    def __mro_entries__(self, bases):
        above = self.__name__

        class Dummy:
            def __init_subclass__(cls):
                name = cls.__name__
                raise TypeError(f"Cannot subclass an instance of NewType. Perhaps you were looking for: `{name} = NewType({name!r}, {above})`")

        return (Dummy,)

    def __or__(self, other):
        return make_union((self, _checked(other)))

    def __ror__(self, other):
        return make_union((_checked(other), self))

    def __reduce__(self):
        return self.__qualname__

    def __repr__(self):
        return f"{self.__module__}.{self.__qualname__}"

class Generic:
    __slots__ = ()

    def __class_getitem__(cls, params):
        return _generic_item(cls, params)

    def __init_subclass__(cls, *args, **kwargs):
        super().__init_subclass__(*args, **kwargs)
        _find_parameters(cls)

def _generic_item(cls, args):
    if not isinstance(args, tuple):
        args = (args,)
    args = tuple(map(_checked, args))
    name = cls.__name__
    if cls is Generic or _is_protocol_itself(cls):
        if not args:
            raise TypeError(f"Parameter list to {cls.__qualname__}[...] cannot be empty")
        if not all([_is_a(a, "TypeVar", "ParamSpec", "TypeVarTuple") or _is_unpacked_typevartuple(a) for a in args]):
            raise TypeError(f"Parameters to {name}[...] must all be type variables or parameter specification variables.")
        if len(_once(args)) != len(args):
            raise TypeError(f"Parameters to {name}[...] must all be unique")
        return _Alias(_generic if cls is Generic else _protocol, args, cls)
    params = cls.__parameters__
    for p in params:
        prepare = getattr(p, "__typing_prepare_subst__", None)
        if prepare is not None:
            args = prepare(cls, args)
    if not params:
        raise TypeError(f"{cls} is not a generic class")
    if len(args) != len(params):
        needed = sum([not p.has_default() for p in params])
        raise TypeError(f"Too {'many' if len(args) > len(params) else 'few'} arguments for {cls}; actual {len(args)}, "
                        f"expected {'at least ' if len(args) < needed < len(params) else ''}{needed if len(args) < needed else len(params)}")
    out = []
    for p, a in zip(params, args):
        if _is_a(p, "TypeVarTuple"):
            out.extend(a)
        else:
            out.append(a)
    return _Alias(cls, tuple(out))

_generic_class_getitem = _generic_item

def _find_parameters(cls):
    bases = cls.__dict__.get("__orig_bases__")
    if bases is None:
        if Generic in cls.__bases__ and cls.__name__ != "Protocol" and type(cls).__name__ != "_TypedDictMeta":
            raise TypeError("Cannot inherit from plain Generic")
        cls.__parameters__ = ()
        return
    if Generic in bases:
        raise TypeError("Cannot inherit from plain Generic")
    found = _parameters(bases)
    own = None
    for b in bases:
        if isinstance(b, _Alias) and b._name == "Generic":
            if own is not None:
                raise TypeError("Cannot inherit from Generic[...] multiple times.")
            own = b.__parameters__
    if own is not None:
        missing = [t for t in found if t not in own]
        if missing:
            raise TypeError(f"Some type variables ({', '.join(map(str, missing))}) are not listed in Generic[{', '.join(map(str, own))}]")
        found = own
    cls.__parameters__ = found

_generic = _Form("Generic", Generic)
_protocol = _Form("Protocol")

class _AnyMeta(type):
    def __instancecheck__(self, obj):
        if self is Any:
            raise TypeError("typing.Any cannot be used with isinstance()")
        return super().__instancecheck__(obj)

    def __repr__(self):
        if self is Any:
            return "typing.Any"
        return super().__repr__()

class Any(metaclass=_AnyMeta):
    def __new__(cls, *args, **kwargs):
        if cls is Any:
            raise TypeError("Any cannot be instantiated")
        return super().__new__(cls)

Union = type(int | str)
Optional = _Form("Optional")
Literal = _Form("Literal")
ClassVar = _Form("ClassVar")
Final = _Form("Final")
Annotated = _Form("Annotated")
Concatenate = _Form("Concatenate")
TypeAlias = _Form("TypeAlias")
TypeGuard = _Form("TypeGuard")
TypeIs = _Form("TypeIs")
Unpack = _Form("Unpack")
Required = _Form("Required")
NotRequired = _Form("NotRequired")
ReadOnly = _Form("ReadOnly")
Self = _Form("Self")
Never = _Form("Never")
NoReturn = _Form("NoReturn")
LiteralString = _Form("LiteralString")

List = _Form("List", list, 1, False)
Dict = _Form("Dict", dict, 2, False)
Set = _Form("Set", set, 1, False)
FrozenSet = _Form("FrozenSet", frozenset, 1, False)
Tuple = _Form("Tuple", tuple, -1, False)
Type = _Form("Type", type, 1, False)
DefaultDict = _Form("DefaultDict", collections.defaultdict, 2)
OrderedDict = _Form("OrderedDict", collections.OrderedDict, 2)
Counter = _Form("Counter", collections.Counter, 1)
ChainMap = _Form("ChainMap", collections.ChainMap, 2)
Deque = _Form("Deque", collections.deque, 1)
Callable = _Form("Callable", collections.abc.Callable)
Iterable = _Form("Iterable", collections.abc.Iterable, 1)
Iterator = _Form("Iterator", collections.abc.Iterator, 1)
Generator = _Form("Generator", collections.abc.Generator, 3, defaults=(type(None), type(None)))
Reversible = _Form("Reversible", collections.abc.Reversible, 1)
Container = _Form("Container", collections.abc.Container, 1)
Collection = _Form("Collection", collections.abc.Collection, 1)
Hashable = _Form("Hashable", collections.abc.Hashable, 0)
Sized = _Form("Sized", collections.abc.Sized, 0)
Sequence = _Form("Sequence", collections.abc.Sequence, 1)
MutableSequence = _Form("MutableSequence", collections.abc.MutableSequence, 1)
AbstractSet = _Form("AbstractSet", collections.abc.Set, 1)
MutableSet = _Form("MutableSet", collections.abc.MutableSet, 1)
Mapping = _Form("Mapping", collections.abc.Mapping, 2)
MutableMapping = _Form("MutableMapping", collections.abc.MutableMapping, 2)
MappingView = _Form("MappingView", collections.abc.MappingView, 1)
KeysView = _Form("KeysView", collections.abc.KeysView, 1)
ItemsView = _Form("ItemsView", collections.abc.ItemsView, 2)
ValuesView = _Form("ValuesView", collections.abc.ValuesView, 1)
Awaitable = _Form("Awaitable", collections.abc.Awaitable, 1)
Coroutine = _Form("Coroutine", collections.abc.Coroutine, 3)
AsyncIterable = _Form("AsyncIterable", collections.abc.AsyncIterable, 1)
AsyncIterator = _Form("AsyncIterator", collections.abc.AsyncIterator, 1)
AsyncGenerator = _Form("AsyncGenerator", collections.abc.AsyncGenerator, 2, defaults=(type(None),))
ContextManager = _Form("ContextManager", contextlib.AbstractContextManager, 2, defaults=(bool | None,))
AsyncContextManager = _Form("AsyncContextManager", contextlib.AbstractAsyncContextManager, 2, defaults=(bool | None,))
Pattern = _Form("Pattern", re.Pattern, 1)
Match = _Form("Match", re.Match, 1)
ByteString = _Form("ByteString", collections.abc.ByteString, 0)
Text = str
T = TypeVar("T")
KT = TypeVar("KT")
VT = TypeVar("VT")
T_co = TypeVar("T_co", covariant=True)
V_co = TypeVar("V_co", covariant=True)
VT_co = TypeVar("VT_co", covariant=True)
T_contra = TypeVar("T_contra", contravariant=True)
CT_co = TypeVar("CT_co", covariant=True, bound=type)
AnyStr = TypeVar("AnyStr", bytes, str)
_cleanups = []

def _idfunc(x):
    return x

class IO(Generic[AnyStr]):
    pass

class TextIO(IO[str]):
    pass

class BinaryIO(IO[bytes]):
    pass

_NOT_MEMBERS = {"__abstractmethods__", "__annotations__", "__dict__", "__doc__", "__init__", "__module__", "__new__", "__slots__",
                "__subclasshook__", "__weakref__", "__class_getitem__", "__match_args__", "__static_attributes__", "__type_params__",
                "__firstlineno__", "__orig_bases__", "__parameters__", "__qualname__", "_is_protocol", "_is_runtime_protocol",
                "__protocol_attrs__", "__non_callable_proto_members__", "_own_hook", "_MutableMapping__marker", "__orig_class__", "_abc_registry", "_abc_cache", "__hash__", "_abc_version"}

def _get_protocol_attrs(cls):
    out = set()
    for base in cls.__mro__[:-1]:
        if base.__name__ in ("Protocol", "Generic"):
            continue
        for name in list(base.__dict__) + list(base.__dict__.get("__annotations__", ())):
            if name not in _NOT_MEMBERS and not name.startswith("_abc_"):
                out.add(name)
    return out

_MISSING = object()

# What else a protocol can be based on
_ALLOWED = {
    "collections.abc": ("Callable", "Awaitable", "Iterable", "Iterator", "AsyncIterable", "AsyncIterator", "Hashable", "Sized", "Container",
                        "Collection", "Reversible", "Buffer"),
    "contextlib": ("AbstractContextManager", "AbstractAsyncContextManager"),
}

class _ProtocolMeta(ABCMeta):
    def __new__(mcls, name, bases, namespace, /, **kwargs):
        if name != "Protocol" and Protocol in bases:
            for b in bases:
                if not (b is object or b is Generic or b.__name__ in _ALLOWED.get(b.__module__, ())
                        or issubclass(b, Generic) and getattr(b, "_is_protocol", False)):
                    raise TypeError(f"Protocols can only inherit from other protocols, got {b!r}")
        return super().__new__(mcls, name, bases, namespace, **kwargs)

    def __init__(cls, *args, **kwargs):
        if own_attr(cls, "_is_protocol", False):
            cls.__protocol_attrs__ = _get_protocol_attrs(cls)

    def __subclasscheck__(cls, other):
        if cls is Protocol:
            return type.__subclasscheck__(cls, other)
        if own_attr(cls, "_is_protocol", False):
            if not getattr(cls, "_is_runtime_protocol", False):
                if not isinstance(other, type):
                    raise TypeError("issubclass() arg 1 must be a class")
                raise TypeError("Instance and class checks can only be used with @runtime_checkable protocols")
            data = cls.__non_callable_proto_members__
            if not isinstance(other, type):
                raise TypeError("issubclass() arg 1 must be a class")
            if data and own_attr(cls, "_own_hook", True):
                raise TypeError("Protocols with non-method members don't support issubclass(). "
                                f"Non-method members: {str(sorted(data))[1:-1]}.")
        return super().__subclasscheck__(other)

    def __instancecheck__(cls, instance):
        if cls is Protocol:
            return type.__instancecheck__(cls, instance)
        if not own_attr(cls, "_is_protocol", False):
            return super().__instancecheck__(instance)
        if not getattr(cls, "_is_runtime_protocol", False):
            raise TypeError("Instance and class checks can only be used with @runtime_checkable protocols")
        if ABCMeta.__subclasscheck__(cls, type(instance)):
            return True
        for attr in cls.__protocol_attrs__:
            val = _static_attribute(instance, attr)
            if val is _MISSING or (val is None and attr not in cls.__non_callable_proto_members__):
                return False
        return True

# What an object has under the name, without running code of the program for it
def _static_attribute(obj, name):
    own = getattr(obj, "__dict__", None)
    if type(own) is dict and name in own:
        return own[name]
    for b in type(obj).__mro__:
        found = own_attr(b, name, _MISSING)
        if found is not _MISSING:
            return found
    if isinstance(obj, type):
        for b in obj.__mro__:
            found = own_attr(b, name, _MISSING)
            if found is not _MISSING:
                return found
    return _MISSING

def _protocol_hook(cls, other):
    if not own_attr(cls, "_is_protocol", False):
        return NotImplemented
    for attr in cls.__protocol_attrs__:
        for base in other.__mro__:
            found = own_attr(base, attr, _MISSING)
            if found is not _MISSING:
                if found is None:
                    return NotImplemented
                break
            if own_attr(base, "_is_protocol", False) and attr in own_attr(base, "__annotations__", {}):
                break
        else:
            return NotImplemented
    return True

class Protocol(Generic, metaclass=_ProtocolMeta):
    __slots__ = ()
    _is_protocol = True
    _is_runtime_protocol = False

    def __init_subclass__(cls, *args, **kwargs):
        super().__init_subclass__(*args, **kwargs)
        if not cls.__dict__.get("_is_protocol", False):
            cls._is_protocol = any(b is Protocol for b in cls.__bases__)
        if "__subclasshook__" not in cls.__dict__:
            cls.__subclasshook__ = classmethod(_protocol_hook)
        else:
            cls._own_hook = False
        if cls._is_protocol and not any(["__init__" in b.__dict__ for b in cls.__mro__ if b is not object]):
            cls.__init__ = _no_protocol

# __init__() of a protocol without one. Its subclasses take the next one behind it.
def _no_protocol(self, *args, **kwargs):
    cls = type(self)
    if cls._is_protocol:
        raise TypeError("Protocols cannot be instantiated")
    if cls.__init__ is not _no_protocol:
        return
    for b in cls.__mro__:
        init = b.__dict__.get("__init__", _no_protocol)
        if init is not _no_protocol:
            break
    cls.__init__ = init
    init(self, *args, **kwargs)

def runtime_checkable(cls):
    if not (isinstance(cls, type) and issubclass(cls, Generic) and getattr(cls, "_is_protocol", False)):
        raise TypeError(f"@runtime_checkable can be only applied to protocol classes, got {cls!r}")
    cls._is_runtime_protocol = True
    data = set()
    for a in cls.__protocol_attrs__:
        try:
            if not callable(getattr(cls, a, None)):
                data.add(a)
        except Exception as e:
            raise TypeError(f"Failed to determine whether protocol member {a!r} is a method member") from e
    cls.__non_callable_proto_members__ = data
    return cls

runtime = runtime_checkable

@runtime_checkable
class SupportsInt(Protocol):
    @abstractmethod
    def __int__(self): pass

@runtime_checkable
class SupportsFloat(Protocol):
    @abstractmethod
    def __float__(self): pass

@runtime_checkable
class SupportsComplex(Protocol):
    @abstractmethod
    def __complex__(self): pass

@runtime_checkable
class SupportsBytes(Protocol):
    @abstractmethod
    def __bytes__(self): pass

@runtime_checkable
class SupportsIndex(Protocol):
    @abstractmethod
    def __index__(self): pass

@runtime_checkable
class SupportsAbs(Protocol):
    @abstractmethod
    def __abs__(self): pass

@runtime_checkable
class SupportsRound(Protocol):
    @abstractmethod
    def __round__(self, ndigits=0): pass

_prohibited = ("__new__", "__init__", "__slots__", "__getnewargs__", "_fields", "_field_defaults", "_make", "_replace", "_asdict", "_source")

def _named_tuple(name, fields, defaults, module, bases=(tuple,), written=None):
    types = {}
    for n, t in fields:
        if type(t) is tuple:
            raise TypeError(f"field {n} annotation must be a type Got {t!r:.100}.")
        types[n] = _checked(t)
    space = collections._tuple_space(name, [n for n, t in fields], False, defaults, module)
    space["__annotations__"] = types
    if written is not None:
        space["__orig_bases__"] = written
    return type(name, bases, space)

class _NamedTupleMeta(type):
    def __new__(cls, typename, bases, ns, **kwargs):
        if ns.get("_root", False):
            return super().__new__(cls, typename, bases, ns)
        for b in bases:
            if b is not NamedTuple and not _is_generic_itself(b):
                raise TypeError("can only inherit from a NamedTuple type and Generic")
        types = ns.get("__annotations__", {})
        defaults = []
        for name in types:
            if name in ns:
                defaults.append(name)
            elif defaults:
                raise TypeError(f"Non-default namedtuple field {name} cannot follow default field{'s' if len(defaults) > 1 else ''} "
                                f"{', '.join(defaults)}")
        nt = _named_tuple(typename, list(types.items()), [ns[n] for n in defaults], ns.get("__module__"),
                          tuple([tuple if b is NamedTuple else b for b in bases]), ns.get("__orig_bases__", bases))
        for key, value in ns.items():
            if key in _prohibited:
                raise AttributeError("Cannot overwrite NamedTuple attribute " + key)
            if key in ("__module__", "__name__", "__annotations__"):
                continue
            if key not in nt._fields:
                setattr(nt, key, value)
            hook = getattr(type(value), "__set_name__", None)
            if hook is not None:
                try:
                    hook(value, nt, key)
                except BaseException as e:
                    e.add_note(f"Error calling __set_name__ on {type(value).__name__!r} instance {key!r} in {typename!r}")
                    raise
        return nt

class NamedTuple(metaclass=_NamedTupleMeta):
    _root = True

    def __new__(*args, **kwargs):
        if len(args) < 2:
            raise TypeError("NamedTuple() missing 1 required positional argument: 'typename'")
        if len(args) > 3:
            raise TypeError(f"NamedTuple() takes from 1 to 2 positional arguments but {len(args) - 1} were given")
        fields = args[2] if len(args) == 3 else None
        if kwargs and len(args) == 3:
            raise TypeError("Cannot pass `None` as the 'fields' parameter and also specify fields using keyword arguments" if fields is None
                            else "Either list of fields or keywords can be provided to NamedTuple, not both")
        nt = _named_tuple(args[1], list(kwargs.items() if fields is None else fields), (), None)
        nt.__orig_bases__ = (NamedTuple,)
        return nt

# Whether a key with such a type is required, as far as the type says, and whether it is only to be read
def _qualifiers(hint):
    required = None
    only_read = False
    while isinstance(hint, _Alias):
        if hint._name == "Required":
            required = True
        elif hint._name == "NotRequired":
            required = False
        elif hint._name == "ReadOnly":
            only_read = True
        elif hint._name != "Annotated":
            break
        hint = hint.__args__[0]
    return required, only_read

class _TypedDictMeta(type):
    def __new__(cls, name, bases, ns, total=True):
        for b in bases:
            if type(b) is not _TypedDictMeta and not _is_generic_itself(b):
                raise TypeError("cannot inherit from both a TypedDict type and a non-TypedDict base class")
        generic = [c for b in bases for c in b.__mro__ if _is_generic_itself(c)]
        out = super().__new__(cls, name, (generic[0], dict) if generic else (dict,), ns)
        annotations = {}
        required = set()
        optional = set()
        fixed = set()
        mutable = set()
        for b in bases:
            space = b.__dict__
            annotations.update(space.get("__annotations__", {}))
            theirs = space.get("__required_keys__", frozenset())
            required |= theirs
            optional -= theirs
            theirs = space.get("__optional_keys__", frozenset())
            required -= theirs
            optional |= theirs
            fixed |= space.get("__readonly_keys__", frozenset())
            mutable |= space.get("__mutable_keys__", frozenset())
        for key, hint in ns.get("__annotations__", {}).items():
            hint = _type_check(hint, "TypedDict('Name', {f0: t0, f1: t1, ...}); each t must be a type", module=out.__module__)
            annotations[key] = hint
            needed, only_read = _qualifiers(hint)
            if needed is None:
                needed = total
            (required if needed else optional).add(key)
            (optional if needed else required).discard(key)
            if only_read:
                if key in mutable:
                    raise TypeError(f"Cannot override mutable key {key!r} with read-only key")
                fixed.add(key)
            else:
                mutable.add(key)
                fixed.discard(key)
        out.__annotations__ = annotations
        out.__total__ = total
        if "__orig_bases__" not in ns:
            out.__orig_bases__ = bases
        out.__required_keys__ = frozenset(required)
        out.__optional_keys__ = frozenset(optional)
        out.__readonly_keys__ = frozenset(fixed)
        out.__mutable_keys__ = frozenset(mutable)
        return out

    def __call__(cls, *args, **kwargs):
        if cls is TypedDict:
            return _typed_dict(*args, **kwargs)
        return dict(*args, **kwargs)

    def __subclasscheck__(cls, other):
        raise TypeError("TypedDict does not support instance and class checks")

    def __instancecheck__(cls, obj):
        raise TypeError("TypedDict does not support instance and class checks")

class TypedDict(metaclass=_TypedDictMeta):
    pass

def _typed_dict(typename, fields=None, /, *, total=True):
    out = _TypedDictMeta(typename, (), {"__annotations__": dict(fields or {}), "__module__": _caller()}, total=total)
    out.__orig_bases__ = (TypedDict,)
    return out

def cast(typ, val):
    return val

def assert_type(val, typ, /):
    return val

_ASSERT_NEVER_REPR_MAX_LENGTH = 100

def assert_never(arg, /):
    value = repr(arg)
    if len(value) > _ASSERT_NEVER_REPR_MAX_LENGTH:
        value = value[:_ASSERT_NEVER_REPR_MAX_LENGTH] + "..."
    raise AssertionError(f"Expected code to be unreachable, but got: {value}")

def reveal_type(obj, /):
    print(f"Runtime type is {type(obj).__name__!r}", file=sys.stderr)
    return obj

def _overload_dummy(*args, **kwds):
    raise NotImplementedError("You should not call an overloaded function. A series of @overload-decorated functions outside a stub "
                              "module should always be followed by an implementation that is not @overload-ed.")

_overload_registry = collections.defaultdict(functools.partial(collections.defaultdict, dict))

def overload(func):
    f = getattr(func, "__func__", func)
    try:
        _overload_registry[f.__module__][f.__qualname__][f.__code__.co_firstlineno] = func
    except AttributeError:
        pass
    return _overload_dummy

def get_overloads(func):
    f = getattr(func, "__func__", func)
    if f.__module__ not in _overload_registry:
        return []
    return list(_overload_registry[f.__module__].get(f.__qualname__, {}).values())

def clear_overloads():
    _overload_registry.clear()

def final(f):
    try:
        f.__final__ = True
    except (AttributeError, TypeError):
        pass
    return f

def override(method, /):
    try:
        method.__override__ = True
    except (AttributeError, TypeError):
        pass
    return method

def no_type_check(arg):
    if isinstance(arg, type):
        for key in dir(arg):
            obj = getattr(arg, key)
            if (not hasattr(obj, "__qualname__") or obj.__qualname__ != f"{arg.__qualname__}.{obj.__name__}"
                    or getattr(obj, "__module__", None) != arg.__module__):
                continue
            if isinstance(obj, types.FunctionType):
                obj.__no_type_check__ = True
            if isinstance(obj, types.MethodType):
                obj.__func__.__no_type_check__ = True
            if isinstance(obj, type):
                no_type_check(obj)
    try:
        arg.__no_type_check__ = True
    except TypeError:
        pass
    return arg

def no_type_check_decorator(decorator):
    import warnings
    warnings._deprecated("typing.no_type_check_decorator", remove=(3, 15))

    @functools.wraps(decorator)
    def wrapped_decorator(*args, **kwds):
        return no_type_check(decorator(*args, **kwds))
    return wrapped_decorator

def dataclass_transform(*, eq_default=True, order_default=False, kw_only_default=False, frozen_default=False, field_specifiers=(), **kwargs):
    def decorator(cls_or_fn):
        cls_or_fn.__dataclass_transform__ = {
            "eq_default": eq_default, "order_default": order_default, "kw_only_default": kw_only_default, "frozen_default": frozen_default,
            "field_specifiers": field_specifiers, "kwargs": kwargs,
        }
        return cls_or_fn
    return decorator

# What the text of an annotation says
def _run_text(text, globalns, localns):
    if text.isidentifier():
        for names in (localns, globalns):
            if text in names:
                return names[text]
        if text != "None" and hasattr(builtins, text):
            return getattr(builtins, text)
    try:
        return eval(f"({text},)[0]" if text.startswith("*") else text, globalns, localns)
    except SyntaxError:
        raise SyntaxError(f"Forward reference must be an expression -- got {text!r}")

def _eval_type(t, globalns, localns, type_params=(), *, recursive_guard=frozenset()):
    if isinstance(t, ForwardRef):
        text = t.__forward_arg__
        if text in recursive_guard:
            return t
        if t.__forward_evaluated__ and localns is globalns:
            return t.__forward_value__
        if globalns is None:
            globalns = {} if localns is None else localns
        if localns is None:
            localns = globalns
        if t.__forward_module__ is not None:
            globalns = getattr(sys.modules.get(t.__forward_module__, None), "__dict__", globalns)
        if type_params:
            globalns, localns = dict(globalns), dict(localns)
            for p in type_params:
                if not t.__forward_is_class__ or p.__name__ not in globalns:
                    globalns[p.__name__] = p
                    localns.pop(p.__name__, None)
        found = _type_check(_run_text(text, globalns, localns), "Forward references must evaluate to types.",
                            is_argument=t.__forward_is_argument__, allow_special_forms=t.__forward_is_class__)
        t.__forward_value__ = _eval_type(found, globalns, localns, type_params, recursive_guard=recursive_guard | {text})
        t.__forward_evaluated__ = True
        return t.__forward_value__
    if not isinstance(t, (_Alias, GenericAlias, types.UnionType)):
        return t
    if isinstance(t, GenericAlias) and any([isinstance(a, str) for a in t.__args__]):
        args = tuple([ForwardRef(a) if isinstance(a, str) else a for a in t.__args__])
        starred = t.__unpacked__
        t = GenericAlias(t.__origin__, args)
        if starred:
            t = Unpack[t]
    args = tuple([_eval_type(a, globalns, localns, type_params, recursive_guard=recursive_guard) for a in t.__args__])
    if args == t.__args__:
        return t
    return _with_args(t, args)

def _with_args(t, args):
    if isinstance(t, GenericAlias):
        return GenericAlias(t.__origin__, args)
    if isinstance(t, _Alias):
        return t.copy_with(args)
    return make_union(args)

def _strip_annotations(t):
    if isinstance(t, _Alias) and t._name in ("Annotated", "Required", "NotRequired", "ReadOnly"):
        return _strip_annotations(t.__args__[0])
    if isinstance(t, (_Alias, GenericAlias, types.UnionType)):
        args = tuple([_strip_annotations(a) for a in t.__args__])
        if args != t.__args__:
            return _with_args(t, args)
    return t

def get_type_hints(obj, globalns=None, localns=None, include_extras=False):
    if getattr(obj, "__no_type_check__", None):
        return {}
    hints = {}
    if isinstance(obj, type):
        for base in reversed(obj.__mro__):
            found = base.__dict__.get("__annotations__", {})
            if not found:
                continue
            own = globalns
            if own is None:
                own = getattr(sys.modules.get(base.__module__, None), "__dict__", {})
            names = dict(vars(base)) if localns is None else localns
            if localns is None and globalns is None:
                # The names of the class come behind those of the module.
                own, names = names, own
            for name, value in found.items():
                if isinstance(value, str):
                    value = ForwardRef(value, is_argument=False, is_class=True)
                hints[name] = _eval_type(type(None) if value is None else value, own, names, getattr(base, "__type_params__", ()))
    else:
        is_module = isinstance(obj, types.ModuleType)
        if globalns is None:
            if is_module:
                globalns = obj.__dict__
            else:
                inside = obj
                seen = {id(inside)}
                while hasattr(inside, "__wrapped__"):
                    inside = inside.__wrapped__
                    if id(inside) in seen:
                        raise ValueError(f"wrapper loop when unwrapping {obj!r}")
                    seen.add(id(inside))
                globalns = getattr(inside, "__globals__", None) or getattr(sys.modules.get(getattr(inside, "__module__", None)), "__dict__", {})
            if localns is None:
                localns = globalns
        elif localns is None:
            localns = globalns
        found = getattr(obj, "__annotations__", None)
        if found is None:
            if is_module or callable(obj) and isinstance(obj, (types.FunctionType, types.BuiltinFunctionType, types.MethodType,
                                                               types.WrapperDescriptorType, types.MethodWrapperType, types.MethodDescriptorType)):
                return {}
            raise TypeError(f"{obj!r} is not a module, class, method, or function.")
        type_params = getattr(obj, "__type_params__", ())
        for name, value in dict(found).items():
            if isinstance(value, str):
                value = ForwardRef(value, is_argument=not is_module)
            hints[name] = _eval_type(type(None) if value is None else value, globalns, localns, type_params)
    return hints if include_extras else {name: _strip_annotations(t) for name, t in hints.items()}

def get_origin(tp):
    if isinstance(tp, _Alias):
        return Annotated if tp._name == "Annotated" else tp.__origin__
    if isinstance(tp, (_Form, GenericAlias, ParamSpecArgs, ParamSpecKwargs)):
        return tp.__origin__
    if tp is Generic:
        return Generic
    if isinstance(tp, types.UnionType):
        return types.UnionType
    return None

def get_args(tp):
    if isinstance(tp, (_Alias, GenericAlias)):
        args = tp.__args__
        if isinstance(tp, _Alias) and tp._name == "Annotated":
            return args + tp.__metadata__
        if tp.__origin__.__name__ == "Callable" and tp.__origin__.__module__ == "collections.abc" and not (len(args) == 2 and _is_param_expr(args[0])):
            return (list(args[:-1]), args[-1])
        return args
    if isinstance(tp, types.UnionType):
        return tp.__args__
    return ()

def is_typeddict(tp):
    return isinstance(tp, _TypedDictMeta) and tp is not TypedDict

def is_protocol(tp, /):
    return isinstance(tp, type) and getattr(tp, "_is_protocol", False) and tp is not Protocol

def get_protocol_members(tp, /):
    if not is_protocol(tp):
        raise TypeError(f"{tp!r} is not a Protocol")
    return frozenset(tp.__protocol_attrs__)
