import types
from reprlib import recursive_repr as _recursive_repr

__all__ = ["dataclass", "field", "Field", "FrozenInstanceError", "InitVar", "KW_ONLY", "MISSING", "fields", "asdict", "astuple",
           "make_dataclass", "replace", "is_dataclass"]

class FrozenInstanceError(AttributeError):
    pass

class _Marker:
    def __init__(self, name):
        self.name = name

    def __repr__(self):
        return self.name

MISSING = _Marker("MISSING")
KW_ONLY = _Marker("KW_ONLY")
_HAS_DEFAULT_FACTORY = _Marker("<factory>")
_FIELD = _Marker("_FIELD")
_FIELD_CLASSVAR = _Marker("_FIELD_CLASSVAR")
_FIELD_INITVAR = _Marker("_FIELD_INITVAR")

class InitVar:
    def __init__(self, type):
        self.type = type

    def __class_getitem__(cls, type):
        return InitVar(type)

class Field:
    __slots__ = ("name", "type", "default", "default_factory", "repr", "hash", "init", "compare", "metadata", "kw_only",
                 "_field_type")

    def __init__(self, default, default_factory, init, repr, hash, compare, metadata, kw_only):
        self.name = None
        self.type = None
        self.default = default
        self.default_factory = default_factory
        self.init = init
        self.repr = repr
        self.hash = hash
        self.compare = compare
        self.metadata = {} if metadata is None else metadata
        self.kw_only = kw_only
        self._field_type = None

    def __repr__(self):
        return (f"Field(name={self.name!r},type={self.type!r},default={self.default!r},default_factory={self.default_factory!r},"
                f"init={self.init!r},repr={self.repr!r},hash={self.hash!r},compare={self.compare!r},metadata={self.metadata!r},"
                f"kw_only={self.kw_only!r},_field_type={self._field_type})")

    def __set_name__(self, owner, name):
        f = getattr(type(self.default), "__set_name__", None)
        if f:
            f(self.default, owner, name)

class _DataclassParams:
    __slots__ = ("init", "repr", "eq", "order", "unsafe_hash", "frozen", "match_args", "kw_only", "slots", "weakref_slot")

    def __init__(self, init, repr, eq, order, unsafe_hash, frozen, match_args, kw_only, slots, weakref_slot):
        self.init = init
        self.repr = repr
        self.eq = eq
        self.order = order
        self.unsafe_hash = unsafe_hash
        self.frozen = frozen
        self.match_args = match_args
        self.kw_only = kw_only
        self.slots = slots
        self.weakref_slot = weakref_slot

def field(*, default=MISSING, default_factory=MISSING, init=True, repr=True, hash=None, compare=True, metadata=None, kw_only=MISSING):
    if default is not MISSING and default_factory is not MISSING:
        raise ValueError("cannot specify both default and default_factory")
    return Field(default, default_factory, init, repr, hash, compare, metadata, kw_only)

def _is_type(type, *names):
    if isinstance(type, str):
        text = type.strip("\"'").split("[")[0].strip()
        return text.split(".")[-1] in names
    name = getattr(type, "__name__", None) or getattr(type, "_name", None)
    return name in names

def _get_field(cls, name, type, kw_only):
    default = getattr(cls, name, MISSING)
    if isinstance(default, Field):
        f = default
    else:
        if isinstance(default, types.MemberDescriptorType):
            default = MISSING
        f = field(default=default)
    f.name = name
    f.type = type
    f._field_type = _FIELD
    if _is_type(type, "ClassVar"):
        f._field_type = _FIELD_CLASSVAR
    elif isinstance(type, InitVar) or type is InitVar or _is_type(type, "InitVar"):
        f._field_type = _FIELD_INITVAR
    if f._field_type in (_FIELD_CLASSVAR, _FIELD_INITVAR):
        if f.default_factory is not MISSING:
            raise TypeError(f"field {f.name} cannot have a default factory")
    if f._field_type in (_FIELD, _FIELD_INITVAR):
        if f.kw_only is MISSING:
            f.kw_only = kw_only
    elif f.kw_only is not MISSING:
        raise TypeError(f"field {f.name} is a ClassVar but specifies kw_only")
    if f._field_type is _FIELD and isinstance(f.default, (list, dict, set)):
        raise ValueError(f"mutable default {f.default.__class__} for field {f.name} is not allowed: use default_factory")
    return f

def _make_init(cls, flds, frozen, has_post_init):
    std = [f for f in flds if f.init and not f.kw_only]
    seen_default = None
    for f in std:
        if f.default is not MISSING or f.default_factory is not MISSING:
            seen_default = f
        elif seen_default:
            raise TypeError(f"non-default argument {f.name!r} follows default argument {seen_default.name!r}")
    names = {f.name for f in flds if f.init}
    plan = [(f, f.name, f.default, f.default_factory, f._field_type is _FIELD) for f in flds]
    order = {f.name: i for i, f in enumerate(std)}

    def __init__(self, *args, **kwargs):
        if len(args) > len(std):
            least = len([f for f in std if f.default is MISSING and f.default_factory is MISSING]) + 1
            most = len(std) + 1
            takes = f"{most}" if least == most else f"from {least} to {most}"
            s = "" if most == 1 else "s"
            raise TypeError(f"{cls.__qualname__}.__init__() takes {takes} positional argument{s} but {len(args) + 1} were given")
        extra = []
        missing = []
        given = len(args)
        for f, name, default, factory, stored in plan:
            if f.init:
                at = order.get(name, given)
                if at < given:
                    value = args[at]
                    if name in kwargs:
                        raise TypeError(f"{cls.__qualname__}.__init__() got multiple values for argument {name!r}")
                elif name in kwargs:
                    value = kwargs.pop(name)
                elif factory is not MISSING:
                    value = factory()
                elif default is not MISSING:
                    value = default
                else:
                    missing.append(name)
                    continue
            elif factory is not MISSING:
                value = factory()
            elif default is not MISSING and stored:
                continue
            else:
                continue
            if stored:
                object.__setattr__(self, name, value)
            else:
                extra.append(value)
        if kwargs:
            raise TypeError(f"{cls.__qualname__}.__init__() got an unexpected keyword argument {next(iter(kwargs))!r}")
        if missing:
            shown = [repr(n) for n in missing]
            s = "" if len(shown) == 1 else "s"
            if len(shown) == 1:
                text = shown[0]
            elif len(shown) == 2:
                text = " and ".join(shown)
            else:
                text = ", ".join(shown[:-1]) + ", and " + shown[-1]
            raise TypeError(f"{cls.__qualname__}.__init__() missing {len(shown)} required positional argument{s}: {text}")
        if has_post_init:
            self.__post_init__(*extra)
    return __init__

def _values(self, names):
    return tuple([getattr(self, n) for n in names])

def _process_class(cls, init, repr, eq, order, unsafe_hash, frozen, match_args, kw_only, slots, weakref_slot):
    flds = {}
    any_frozen_base = False
    has_dataclass_bases = False
    for b in cls.__mro__[-1:0:-1]:
        base_fields = getattr(b, "__dataclass_fields__", None)
        if base_fields is not None:
            has_dataclass_bases = True
            for f in base_fields.values():
                flds[f.name] = f
            if b.__dataclass_params__.frozen:
                any_frozen_base = True
    cls.__dataclass_params__ = _DataclassParams(init, repr, eq, order, unsafe_hash, frozen, match_args, kw_only, slots, weakref_slot)
    own = []
    seen_kw_only = False
    for name, hint in cls.__dict__.get("__annotations__", {}).items():
        if hint is KW_ONLY or _is_type(hint, "KW_ONLY"):
            if seen_kw_only:
                raise TypeError(f"{name!r} is KW_ONLY, but KW_ONLY has already been specified")
            seen_kw_only = True
            kw_only = True
        else:
            own.append(_get_field(cls, name, hint, kw_only))
    for f in own:
        flds[f.name] = f
        if isinstance(cls.__dict__.get(f.name, None), Field):
            if f.default is MISSING:
                delattr(cls, f.name)
            else:
                setattr(cls, f.name, f.default)
    for name, value in cls.__dict__.items():
        if isinstance(value, Field) and name not in cls.__dict__.get("__annotations__", {}):
            raise TypeError(f"{name!r} is a field but has no type annotation")
    if has_dataclass_bases:
        if any_frozen_base and not frozen:
            raise TypeError("cannot inherit non-frozen dataclass from a frozen one")
        if not any_frozen_base and frozen:
            raise TypeError("cannot inherit frozen dataclass from a non-frozen one")
    cls.__dataclass_fields__ = flds
    space = cls.__dict__
    explicit_hash = not (space.get("__hash__", MISSING) is MISSING or (space["__hash__"] is None and "__eq__" in space))
    if order and not eq:
        raise ValueError("eq must be true if order is true")
    stored = [f for f in flds.values() if f._field_type is _FIELD]
    if init:
        inits = [f for f in flds.values() if f._field_type in (_FIELD, _FIELD_INITVAR)]
        _set(cls, "__init__", _make_init(cls, inits, frozen, hasattr(cls, "__post_init__")), True)
    if repr:
        shown = [f.name for f in stored if f.repr]

        def __repr__(self):
            return self.__class__.__qualname__ + "(" + ", ".join([f"{n}={getattr(self, n)!r}" for n in shown]) + ")"
        _set(cls, "__repr__", _recursive_repr()(__repr__), False)
    compared = [f.name for f in stored if f.compare]
    if eq:
        def __eq__(self, other):
            if self is other:
                return True
            if other.__class__ is self.__class__:
                for n in compared:
                    if not getattr(self, n) == getattr(other, n):
                        return False
                return True
            return NotImplemented
        _set(cls, "__eq__", __eq__, False)
    if order:
        def __lt__(self, other):
            if other.__class__ is self.__class__:
                return _values(self, compared) < _values(other, compared)
            return NotImplemented

        def __le__(self, other):
            if other.__class__ is self.__class__:
                return _values(self, compared) <= _values(other, compared)
            return NotImplemented

        def __gt__(self, other):
            if other.__class__ is self.__class__:
                return _values(self, compared) > _values(other, compared)
            return NotImplemented

        def __ge__(self, other):
            if other.__class__ is self.__class__:
                return _values(self, compared) >= _values(other, compared)
            return NotImplemented
        for name, f in (("__lt__", __lt__), ("__le__", __le__), ("__gt__", __gt__), ("__ge__", __ge__)):
            if name in cls.__dict__:
                raise TypeError(f"Cannot overwrite attribute {name} in class {cls.__name__}. Consider using functools.total_ordering")
            _set(cls, name, f, True)
    if frozen:
        names = {f.name for f in stored}

        def __setattr__(self, name, value):
            if type(self) is cls or name in names:
                raise FrozenInstanceError(f"cannot assign to field {name!r}")
            super(cls, self).__setattr__(name, value)

        def __delattr__(self, name):
            if type(self) is cls or name in names:
                raise FrozenInstanceError(f"cannot delete field {name!r}")
            super(cls, self).__delattr__(name)
        _set(cls, "__setattr__", __setattr__, True)
        _set(cls, "__delattr__", __delattr__, True)
    hashed = [f.name for f in stored if (f.compare if f.hash is None else f.hash)]

    def __hash__(self):
        return hash(_values(self, hashed))
    if unsafe_hash:
        if explicit_hash:
            raise TypeError(f"Cannot overwrite attribute __hash__ in class {cls.__name__}")
        cls.__hash__ = __hash__
    elif eq and frozen and not explicit_hash:
        cls.__hash__ = __hash__
    elif eq and not explicit_hash:
        cls.__hash__ = None
    if match_args and "__match_args__" not in cls.__dict__:
        cls.__match_args__ = tuple([f.name for f in flds.values() if f.init and not f.kw_only and f._field_type is not _FIELD_CLASSVAR])
    if not getattr(cls, "__doc__"):
        cls.__doc__ = cls.__name__
    return cls

def _set(cls, name, value, always):
    if name in cls.__dict__ and (not always or name == "__init__"):
        return
    value.__qualname__ = f"{cls.__qualname__}.{name}"
    setattr(cls, name, value)

def dataclass(cls=None, /, *, init=True, repr=True, eq=True, order=False, unsafe_hash=False, frozen=False, match_args=True,
              kw_only=False, slots=False, weakref_slot=False):
    def wrap(cls):
        return _process_class(cls, init, repr, eq, order, unsafe_hash, frozen, match_args, kw_only, slots, weakref_slot)
    if cls is None:
        return wrap
    return wrap(cls)

def fields(class_or_instance):
    try:
        found = getattr(class_or_instance, "__dataclass_fields__")
    except AttributeError:
        raise TypeError("must be called with a dataclass type or instance") from None
    return tuple([f for f in found.values() if f._field_type is _FIELD])

def _is_dataclass_instance(obj):
    return hasattr(type(obj), "__dataclass_fields__")

def is_dataclass(obj):
    cls = obj if isinstance(obj, type) else type(obj)
    return hasattr(cls, "__dataclass_fields__")

_ATOMS = (type(None), bool, int, float, str, complex, bytes, type(...), type(NotImplemented), type)

def asdict(obj, *, dict_factory=dict):
    if not _is_dataclass_instance(obj):
        raise TypeError("asdict() should be called on dataclass instances")
    return _asdict_inner(obj, dict_factory)

def _asdict_inner(obj, dict_factory):
    kind = type(obj)
    if kind in _ATOMS:
        return obj
    if hasattr(kind, "__dataclass_fields__"):
        if dict_factory is dict:
            return {f.name: _asdict_inner(getattr(obj, f.name), dict) for f in fields(obj)}
        return dict_factory([(f.name, _asdict_inner(getattr(obj, f.name), dict_factory)) for f in fields(obj)])
    if isinstance(obj, tuple):
        if hasattr(obj, "_fields"):
            return kind(*[_asdict_inner(v, dict_factory) for v in obj])
        return kind([_asdict_inner(v, dict_factory) for v in obj])
    if isinstance(obj, list):
        return kind([_asdict_inner(v, dict_factory) for v in obj])
    if isinstance(obj, dict):
        items = [(_asdict_inner(k, dict_factory), _asdict_inner(v, dict_factory)) for k, v in obj.items()]
        if hasattr(kind, "default_factory"):
            out = kind(getattr(obj, "default_factory"))
            for k, v in items:
                out[k] = v
            return out
        return kind(items)
    import copy
    return copy.deepcopy(obj)

def astuple(obj, *, tuple_factory=tuple):
    if not _is_dataclass_instance(obj):
        raise TypeError("astuple() should be called on dataclass instances")
    return _astuple_inner(obj, tuple_factory)

def _astuple_inner(obj, tuple_factory):
    kind = type(obj)
    if kind in _ATOMS:
        return obj
    if hasattr(kind, "__dataclass_fields__"):
        return tuple_factory([_astuple_inner(getattr(obj, f.name), tuple_factory) for f in fields(obj)])
    if isinstance(obj, tuple) and hasattr(obj, "_fields"):
        return kind(*[_astuple_inner(v, tuple_factory) for v in obj])
    if isinstance(obj, (list, tuple)):
        return kind([_astuple_inner(v, tuple_factory) for v in obj])
    if isinstance(obj, dict):
        return kind([(_astuple_inner(k, tuple_factory), _astuple_inner(v, tuple_factory)) for k, v in obj.items()])
    import copy
    return copy.deepcopy(obj)

def make_dataclass(cls_name, fields, *, bases=(), namespace=None, init=True, repr=True, eq=True, order=False, unsafe_hash=False,
                   frozen=False, match_args=True, kw_only=False, slots=False, weakref_slot=False, module=None):
    space = dict(namespace or {})
    annotations = {}
    for item in fields:
        if isinstance(item, str):
            annotations[item] = "typing.Any"
        elif len(item) == 2:
            annotations[item[0]] = item[1]
        elif len(item) == 3:
            annotations[item[0]] = item[1]
            space[item[0]] = item[2]
        else:
            raise TypeError(f"Invalid field: {item!r}")
    space["__annotations__"] = annotations
    if module is not None:
        space["__module__"] = module
    cls = type(cls_name, tuple(bases), space)
    return _process_class(cls, init, repr, eq, order, unsafe_hash, frozen, match_args, kw_only, slots, weakref_slot)

def replace(obj, /, **changes):
    if not _is_dataclass_instance(obj):
        raise TypeError("replace() should be called on dataclass instances")
    for f in getattr(obj, "__dataclass_fields__").values():
        if f._field_type is _FIELD_CLASSVAR:
            continue
        if not f.init:
            if f.name in changes:
                raise TypeError(f"field {f.name} is declared with init=False, it cannot be specified with replace()")
            continue
        if f.name not in changes:
            if f._field_type is _FIELD_INITVAR and f.default is MISSING:
                raise TypeError(f"InitVar {f.name!r} must be specified with replace()")
            changes[f.name] = getattr(obj, f.name)
    return obj.__class__(**changes)
