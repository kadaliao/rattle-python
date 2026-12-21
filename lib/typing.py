import builtins
from _rt import make_union
import collections
import collections.abc
import functools
import operator
import types
from abc import ABCMeta, abstractmethod

TYPE_CHECKING = False

class _Form:
    def __init__(self, name, origin=None):
        self._name = name
        self.__name__ = name
        self.__origin__ = origin

    def __getitem__(self, args):
        return _make(self, args)

    def __call__(self, *args, **kwargs):
        if self.__origin__ is None or not callable(self.__origin__):
            raise TypeError(f"Cannot instantiate {self!r}")
        return self.__origin__(*args, **kwargs)

    def __mro_entries__(self, bases):
        if self._name == "Protocol":
            return (Protocol,)
        if self.__origin__ is None:
            raise TypeError(f"Cannot subclass {self!r}")
        if self._name == "Generic":
            return ()
        return (self.__origin__,)

    def __instancecheck__(self, obj):
        if self.__origin__ is None:
            raise TypeError(f"{self!r} cannot be used with isinstance()")
        return isinstance(obj, self.__origin__)

    def __subclasscheck__(self, cls):
        return issubclass(cls, self.__origin__)

    def __or__(self, other):
        return make_union((self, _checked(other)))

    def __ror__(self, other):
        return make_union((_checked(other), self))

    def __repr__(self):
        return f"typing.{self._name}"

class _Alias:
    def __init__(self, form, args):
        self._form = form
        self._name = form._name if isinstance(form, _Form) else getattr(form, "__name__", str(form))
        self.__origin__ = (form.__origin__ or form) if isinstance(form, _Form) else form
        self.__args__ = args
        self.__parameters__ = _parameters(args)

    def __getitem__(self, args):
        if not isinstance(args, tuple):
            args = (args,)
        given = dict(zip(self.__parameters__, args))
        return _Alias(self._form, tuple(_substitute(a, given) for a in self.__args__))

    def __call__(self, *args, **kwargs):
        return self.__origin__(*args, **kwargs)

    def __mro_entries__(self, bases):
        if isinstance(self._form, _Form):
            if self._name == "Generic":
                return () if any(isinstance(b, _Alias) and b is not self and b._name != "Generic" for b in bases) else (Generic,)
            return self._form.__mro_entries__(bases)
        return (self.__origin__,)

    def __instancecheck__(self, obj):
        return self.__subclasscheck__(type(obj))

    def __subclasscheck__(self, cls):
        raise TypeError("Subscripted generics cannot be used with class and instance checks")

    def __getattr__(self, name):
        if name.startswith("__") and name.endswith("__"):
            raise AttributeError(name)
        return getattr(self.__origin__, name)

    def __eq__(self, other):
        if not isinstance(other, _Alias):
            return NotImplemented
        return self.__origin__ == other.__origin__ and self.__args__ == other.__args__

    def __hash__(self):
        return hash((self.__origin__, self.__args__))

    def __or__(self, other):
        return make_union((self, _checked(other)))

    def __ror__(self, other):
        return make_union((_checked(other), self))

    def __repr__(self):
        module = "typing." if isinstance(self._form, _Form) else ""
        name = self._name if module else _shown(self.__origin__)
        args = self.__args__
        if self._name == "Literal":
            return f"typing.Literal[{', '.join(map(repr, args))}]"
        if self._name == "Callable" and len(args) > 1 and args[0] is not Ellipsis:
            return f"typing.Callable[[{', '.join(map(_shown, args[:-1]))}], {_shown(args[-1])}]"
        return f"{module}{name}[{', '.join(map(_shown, args)) or '()'}]"

_GenericAlias = _Alias
_SpecialForm = _Form

def _shown(t):
    if t is Ellipsis:
        return "..."
    if t is type(None):
        return "None"
    if isinstance(t, type):
        return t.__qualname__ if t.__module__ == "builtins" else f"{t.__module__}.{t.__qualname__}"
    return repr(t)

def _parameters(args):
    out = []
    for a in args:
        if isinstance(a, TypeVar):
            found = (a,)
        else:
            found = getattr(a, "__parameters__", ()) if not isinstance(a, type) else ()
        for t in found:
            if t not in out:
                out.append(t)
    return tuple(out)

def _substitute(a, given):
    if isinstance(a, TypeVar):
        return given.get(a, a)
    if isinstance(a, _Alias) and a.__parameters__:
        return _Alias(a._form, tuple(_substitute(x, given) for x in a.__args__))
    if not isinstance(a, type) and getattr(a, "__parameters__", None):
        return a[tuple(given.get(p, p) for p in a.__parameters__)]
    return a

def _checked(a):
    if a is None:
        return type(None)
    if isinstance(a, str):
        return ForwardRef(a)
    return a

def _make(form, args):
    if not isinstance(args, tuple):
        args = (args,)
    name = form._name
    if name == "Optional":
        return make_union((_checked(args[0]), None))
    if name == "Literal":
        return _Alias(form, args)
    if name == "Callable" and len(args) == 2:
        head = args[0]
        first = tuple(map(_checked, head)) if isinstance(head, (list, tuple)) else (head,)
        return _Alias(form, first + (_checked(args[1]),))
    if name == "Annotated":
        out = _Alias(form, (_checked(args[0]),))
        out.__origin__ = args[0]
        out.__metadata__ = args[1:]
        return out
    return _Alias(form, tuple(map(_checked, args)))

class ForwardRef:
    def __init__(self, arg, is_argument=True, module=None, *, is_class=False):
        self.__forward_arg__ = arg

    def __eq__(self, other):
        return isinstance(other, ForwardRef) and self.__forward_arg__ == other.__forward_arg__

    def __hash__(self):
        return hash(self.__forward_arg__)

    def __repr__(self):
        return f"ForwardRef({self.__forward_arg__!r})"

class TypeVar:
    def __init__(self, name, *constraints, bound=None, covariant=False, contravariant=False, infer_variance=False, default=None):
        self.__name__ = name
        self.__constraints__ = constraints
        self.__bound__ = bound
        self.__covariant__ = covariant
        self.__contravariant__ = contravariant
        self.__default__ = default

    def __or__(self, other):
        return make_union((self, _checked(other)))

    def __ror__(self, other):
        return make_union((_checked(other), self))

    def __repr__(self):
        return ("+" if self.__covariant__ else "-" if self.__contravariant__ else "~") + self.__name__

class ParamSpec(TypeVar):
    @property
    def args(self):
        return ParamSpecArgs(self)

    @property
    def kwargs(self):
        return ParamSpecKwargs(self)

class ParamSpecArgs:
    def __init__(self, origin):
        self.__origin__ = origin

class ParamSpecKwargs:
    def __init__(self, origin):
        self.__origin__ = origin

class TypeVarTuple(TypeVar):
    def __iter__(self):
        yield Unpack[self]

class TypeAliasType:
    def __init__(self, name, value, *, type_params=()):
        self.__name__ = name
        self.__value__ = value
        self.__type_params__ = type_params

    def __repr__(self):
        return self.__name__

class NewType:
    def __init__(self, name, tp):
        self.__name__ = name
        self.__qualname__ = name
        self.__supertype__ = tp

    def __call__(self, x):
        return x

    def __or__(self, other):
        return make_union((self, _checked(other)))

    def __ror__(self, other):
        return make_union((_checked(other), self))

    def __repr__(self):
        return f"{self.__name__}"

class Generic:
    __slots__ = ()

    def __class_getitem__(cls, params):
        if cls is Generic:
            return _Alias(_generic, params if isinstance(params, tuple) else (params,))
        return _Alias(cls, params if isinstance(params, tuple) else (params,))

_generic = _Form("Generic", Generic)

Any = _Form("Any")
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

List = _Form("List", list)
Dict = _Form("Dict", dict)
Set = _Form("Set", set)
FrozenSet = _Form("FrozenSet", frozenset)
Tuple = _Form("Tuple", tuple)
Type = _Form("Type", type)
DefaultDict = _Form("DefaultDict", collections.defaultdict)
OrderedDict = _Form("OrderedDict", collections.OrderedDict)
Counter = _Form("Counter", collections.Counter)
ChainMap = _Form("ChainMap", collections.ChainMap)
Deque = _Form("Deque", collections.deque)
Callable = _Form("Callable", collections.abc.Callable)
Iterable = _Form("Iterable", collections.abc.Iterable)
Iterator = _Form("Iterator", collections.abc.Iterator)
Generator = _Form("Generator", collections.abc.Generator)
Reversible = _Form("Reversible", collections.abc.Reversible)
Container = _Form("Container", collections.abc.Container)
Collection = _Form("Collection", collections.abc.Collection)
Hashable = _Form("Hashable", collections.abc.Hashable)
Sized = _Form("Sized", collections.abc.Sized)
Sequence = _Form("Sequence", collections.abc.Sequence)
MutableSequence = _Form("MutableSequence", collections.abc.MutableSequence)
AbstractSet = _Form("AbstractSet", collections.abc.Set)
MutableSet = _Form("MutableSet", collections.abc.MutableSet)
Mapping = _Form("Mapping", collections.abc.Mapping)
MutableMapping = _Form("MutableMapping", collections.abc.MutableMapping)
MappingView = _Form("MappingView", collections.abc.MappingView)
KeysView = _Form("KeysView", collections.abc.KeysView)
ItemsView = _Form("ItemsView", collections.abc.ItemsView)
ValuesView = _Form("ValuesView", collections.abc.ValuesView)
Awaitable = _Form("Awaitable", collections.abc.Awaitable)
Coroutine = _Form("Coroutine", collections.abc.Coroutine)
AsyncIterable = _Form("AsyncIterable", collections.abc.AsyncIterable)
AsyncIterator = _Form("AsyncIterator", collections.abc.AsyncIterator)
AsyncGenerator = _Form("AsyncGenerator", collections.abc.AsyncGenerator)
ContextManager = _Form("ContextManager", None)
AsyncContextManager = _Form("AsyncContextManager", None)
ByteString = _Form("ByteString", bytes)
Text = str
AnyStr = TypeVar("AnyStr", bytes, str)
Hashable = collections.abc.Hashable
Sized = collections.abc.Sized
Pattern = _Form("Pattern")
Match = _Form("Match")

class IO(Generic[AnyStr]):
    pass

class TextIO(IO[str]):
    pass

class BinaryIO(IO[bytes]):
    pass

_NOT_MEMBERS = {"__abstractmethods__", "__annotations__", "__dict__", "__doc__", "__init__", "__module__", "__new__", "__slots__",
                "__subclasshook__", "__weakref__", "__class_getitem__", "__match_args__", "__static_attributes__",
                "__firstlineno__", "__orig_bases__", "__parameters__", "__qualname__", "_is_protocol", "_is_runtime_protocol",
                "__protocol_attrs__", "__non_callable_proto_members__", "_abc_registry", "_abc_cache", "__hash__", "_abc_version"}

def _protocol_members(cls):
    out = set()
    for base in cls.__mro__[:-1]:
        if base.__name__ in ("Protocol", "Generic"):
            continue
        for name in list(base.__dict__) + list(base.__dict__.get("__annotations__", ())):
            if name not in _NOT_MEMBERS and not name.startswith("_abc_"):
                out.add(name)
    return out

_MISSING = object()

class _ProtocolMeta(ABCMeta):
    def __init__(cls, *args, **kwargs):
        if cls.__dict__.get("_is_protocol", False):
            cls.__protocol_attrs__ = _protocol_members(cls)

    def __subclasscheck__(cls, other):
        if cls is Protocol:
            return type.__subclasscheck__(cls, other)
        if cls.__dict__.get("_is_protocol", False):
            if not getattr(cls, "_is_runtime_protocol", False):
                raise TypeError("Instance and class checks can only be used with @runtime_checkable protocols")
            data = cls.__non_callable_proto_members__
            if data:
                raise TypeError("Protocols with non-method members don't support issubclass(). "
                                f"Non-method members: {str(sorted(data))[1:-1]}.")
        return super().__subclasscheck__(other)

    def __instancecheck__(cls, instance):
        if cls is Protocol:
            return type.__instancecheck__(cls, instance)
        if not cls.__dict__.get("_is_protocol", False):
            return super().__instancecheck__(instance)
        if not getattr(cls, "_is_runtime_protocol", False):
            raise TypeError("Instance and class checks can only be used with @runtime_checkable protocols")
        if ABCMeta.__subclasscheck__(cls, type(instance)):
            return True
        for attr in cls.__protocol_attrs__:
            val = getattr(instance, attr, _MISSING)
            if val is _MISSING or (val is None and attr not in cls.__non_callable_proto_members__):
                return False
        return True

def _protocol_hook(cls, other):
    if not cls.__dict__.get("_is_protocol", False):
        return NotImplemented
    for attr in cls.__protocol_attrs__:
        for base in other.__mro__:
            if attr in base.__dict__:
                if base.__dict__[attr] is None:
                    return NotImplemented
                break
            if attr in base.__dict__.get("__annotations__", {}) and base.__dict__.get("_is_protocol", False):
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

def runtime_checkable(cls):
    if not getattr(cls, "_is_protocol", False):
        raise TypeError(f"@runtime_checkable can be only applied to protocol classes, got {cls!r}")
    cls._is_runtime_protocol = True
    cls.__non_callable_proto_members__ = {a for a in cls.__protocol_attrs__ if not callable(getattr(cls, a, None))}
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

def _named_tuple(name, fields, defaults, space):
    nt = collections.namedtuple(name, [n for n, t in fields], defaults=defaults, module=space.get("__module__"))
    nt.__annotations__ = dict(fields)
    for key, value in space.items():
        if key not in ("__annotations__", "__orig_bases__") and key not in nt._fields:
            setattr(nt, key, value)
    return nt

class _NamedTupleMeta(type):
    def __new__(cls, typename, bases, ns, **kwargs):
        if ns.get("_root", False):
            return super().__new__(cls, typename, bases, ns)
        types = ns.get("__annotations__", {})
        defaults = []
        for name in types:
            if name in ns:
                defaults.append(ns[name])
            elif defaults:
                raise TypeError(f"Non-default namedtuple field {name} cannot follow default fields")
        return _named_tuple(typename, list(types.items()), defaults, ns)

class NamedTuple(metaclass=_NamedTupleMeta):
    _root = True

    def __new__(cls, typename, fields=(), **kwargs):
        return _named_tuple(typename, [(n, t) for n, t in fields] or list(kwargs.items()), (), {})

class _TypedDictMeta(type):
    def __new__(cls, name, bases, ns, total=True, **kwargs):
        out = super().__new__(cls, name, (dict,), ns)
        annotations = {}
        required = set()
        optional = set()
        for b in bases:
            annotations.update(getattr(b, "__annotations__", {}))
            required |= getattr(b, "__required_keys__", frozenset())
            optional |= getattr(b, "__optional_keys__", frozenset())
        for key, hint in ns.get("__annotations__", {}).items():
            annotations[key] = hint
            needed = total
            if isinstance(hint, _Alias):
                needed = hint._name == "Required" or total and hint._name != "NotRequired"
            elif isinstance(hint, str):
                needed = hint.startswith("Required[") or total and not hint.startswith("NotRequired[")
            (required if needed else optional).add(key)
            (optional if needed else required).discard(key)
        out.__annotations__ = annotations
        out.__total__ = total
        out.__orig_bases__ = ns.get("__orig_bases__", bases)
        out.__required_keys__ = frozenset(required)
        out.__optional_keys__ = frozenset(optional)
        return out

    def __call__(cls, *args, **kwargs):
        if cls is TypedDict:
            return _typed_dict(*args, **kwargs)
        return dict(*args, **kwargs)

    def __instancecheck__(cls, obj):
        raise TypeError("TypedDict does not support instance and class checks")

class TypedDict(metaclass=_TypedDictMeta):
    pass

def _typed_dict(typename, fields={}, /, *, total=True):
    return _TypedDictMeta(typename, (), {"__annotations__": dict(fields), "__module__": "__main__"}, total=total)

def cast(typ, val):
    return val

def assert_type(val, typ, /):
    return val

def assert_never(arg, /):
    raise AssertionError(f"Expected code to be unreachable, but got: {arg!r}")

def reveal_type(obj, /):
    return obj

def overload(func):
    return func

def get_overloads(func):
    return []

def clear_overloads():
    pass

def final(f):
    return f

def override(method, /):
    return method

def no_type_check(arg):
    return arg

def no_type_check_decorator(decorator):
    return decorator

def dataclass_transform(**kwargs):
    return lambda cls: cls

def get_type_hints(obj, globalns=None, localns=None, include_extras=False):
    hints = {}
    if isinstance(obj, type):
        for base in reversed(obj.__mro__):
            hints.update(base.__dict__.get("__annotations__", {}))
    else:
        hints.update(getattr(obj, "__annotations__", None) or {})
    for name, hint in hints.items():
        if isinstance(hint, str):
            hints[name] = _named_type(hint, globalns, localns)
        elif hint is None:
            hints[name] = type(None)
    return hints

def _named_type(text, globalns, localns):
    for names in (localns, globalns):
        if names and text in names:
            return names[text]
    if text == "None":
        return type(None)
    return getattr(builtins, text, text)

def get_origin(tp):
    if isinstance(tp, _Alias):
        if tp._name == "Annotated":
            return Annotated
        return tp.__origin__
    if tp is Generic:
        return Generic
    return getattr(tp, "__origin__", None)

def get_args(tp):
    if isinstance(tp, _Alias):
        args = tp.__args__
        if tp._name == "Annotated":
            return args + tp.__metadata__
        if tp._name == "Callable" and args and args[0] is not Ellipsis:
            return (list(args[:-1]), args[-1])
        return args
    if isinstance(tp, tuple):
        return tp
    return getattr(tp, "__args__", ())

def is_typeddict(tp):
    return isinstance(tp, _TypedDictMeta)

def is_protocol(tp, /):
    return isinstance(tp, type) and getattr(tp, "_is_protocol", False) and tp is not Protocol

def get_protocol_members(tp, /):
    return frozenset(tp.__protocol_attrs__)
