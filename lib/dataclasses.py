import types
from _rt import give_slots as _give_slots, running_module as _running_module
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

class _MISSING_TYPE:
    pass

class _KW_ONLY_TYPE:
    pass

MISSING = _MISSING_TYPE()
KW_ONLY = _KW_ONLY_TYPE()
_HAS_DEFAULT_FACTORY = _Marker("<factory>")
_FIELD = _Marker("_FIELD")
_FIELD_CLASSVAR = _Marker("_FIELD_CLASSVAR")
_FIELD_INITVAR = _Marker("_FIELD_INITVAR")

class InitVar:
    __slots__ = ("type",)

    def __init__(self, type):
        self.type = type

    def __repr__(self):
        return f"dataclasses.InitVar[{self.type.__name__ if isinstance(self.type, type) else repr(self.type)}]"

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
        self.metadata = types.MappingProxyType({} if metadata is None else metadata)
        self.kw_only = kw_only
        self._field_type = None

    @_recursive_repr()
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

    def __repr__(self):
        return "_DataclassParams(" + ",".join([f"{n}={getattr(self, n)!r}" for n in self.__slots__]) + ")"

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
    if f._field_type is _FIELD and f.default.__class__.__hash__ is None:
        raise ValueError(f"mutable default {f.default.__class__} for field {f.name} is not allowed: use default_factory")
    return f

def _make_init(cls, flds, frozen, has_post_init, slots):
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
            elif default is not MISSING and stored and slots:
                value = default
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
    # What inspect.signature() shows: the name, whether it needs its name, whether it can be left out, and the default
    __init__.__init_fields__ = [
        (f.name, bool(f.kw_only), f.default is not MISSING or f.default_factory is not MISSING,
         _HAS_DEFAULT_FACTORY if f.default is MISSING else f.default) for f in std + [f for f in flds if f.init and f.kw_only]]
    __init__.__annotations__ = {f.name: f.type for f in flds if f.init} | {"return": None}
    return __init__

def _shown_type(hint):
    if getattr(hint, "__module__", None) == "typing":
        return repr(hint).replace("typing.", "")
    if isinstance(hint, type) and not isinstance(hint, types.GenericAlias):
        return hint.__qualname__ if hint.__module__ == "builtins" else f"{hint.__module__}.{hint.__qualname__}"
    return repr(hint)

def _shown_field(f):
    text = f"{f.name}: {_shown_type(f.type)}"
    if f.default is not MISSING:
        return f"{text} = {f.default!r}"
    return text + " = <factory>" if f.default_factory is not MISSING else text

def _slots_of(cls):
    slots = cls.__dict__.get("__slots__")
    if slots is None:
        return ["__weakref__", "__dict__"] if cls.__module__ != "builtins" else []
    if isinstance(slots, str):
        return [slots]
    if hasattr(slots, "__next__"):
        raise TypeError(f"Slots of '{cls.__name__}' cannot be determined")
    return list(slots)

def _dataclass_getstate(self):
    return [getattr(self, f.name) for f in fields(self)]

def _dataclass_setstate(self, state):
    for field, value in zip(fields(self), state):
        object.__setattr__(self, field.name, value)

def _values(self, names):
    return tuple([getattr(self, n) for n in names])

def _process_class(cls, init, repr, eq, order, unsafe_hash, frozen, match_args, kw_only, slots, weakref_slot):
    flds = {}
    any_frozen_base = False
    all_frozen_bases = True
    has_dataclass_bases = False
    for b in cls.__mro__[-1:0:-1]:
        base_fields = getattr(b, "__dataclass_fields__", None)
        if base_fields is not None:
            has_dataclass_bases = True
            for f in base_fields.values():
                flds[f.name] = f
            if b.__dataclass_params__.frozen:
                any_frozen_base = True
            else:
                all_frozen_bases = False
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
        if not all_frozen_bases and frozen:
            raise TypeError("cannot inherit frozen dataclass from a non-frozen one")
    cls.__dataclass_fields__ = flds
    space = cls.__dict__
    explicit_hash = not (space.get("__hash__", MISSING) is MISSING or (space["__hash__"] is None and "__eq__" in space))
    if order and not eq:
        raise ValueError("eq must be true if order is true")
    stored = [f for f in flds.values() if f._field_type is _FIELD]
    inits = [f for f in flds.values() if f._field_type in (_FIELD, _FIELD_INITVAR)]
    if init:
        _set(cls, "__init__", _make_init(cls, inits, frozen, hasattr(cls, "__post_init__"), slots))
    if repr:
        shown = [f.name for f in stored if f.repr]

        def __repr__(self):
            return self.__class__.__qualname__ + "(" + ", ".join([f"{n}={getattr(self, n)!r}" for n in shown]) + ")"
        _set(cls, "__repr__", _recursive_repr()(__repr__))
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
        _set(cls, "__eq__", __eq__)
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
            if _set(cls, name, f):
                raise TypeError(f"Cannot overwrite attribute {name} in class {cls.__name__}. Consider using functools.total_ordering")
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
        for name, f in (("__setattr__", __setattr__), ("__delattr__", __delattr__)):
            if _set(cls, name, f):
                raise TypeError(f"Cannot overwrite attribute {name} in class {cls.__name__}")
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
        parts = []
        if init and "__init__" not in space:
            named = [_shown_field(f) for f in inits if f.init and f.kw_only]
            parts = [_shown_field(f) for f in inits if f.init and not f.kw_only] + (["*"] if named else []) + named
        cls.__doc__ = f"{cls.__name__}({', '.join(parts)})"
    if slots:
        if "__slots__" in space:
            raise TypeError(f"{cls.__name__} already specifies __slots__")
        above = set()
        for b in cls.__mro__[1:-1]:
            above.update(_slots_of(b))
        _give_slots(cls, tuple([n for n in [f.name for f in stored] + (["__weakref__"] if weakref_slot else []) if n not in above]))
        if frozen:
            if "__getstate__" not in space:
                cls.__getstate__ = _dataclass_getstate
            if "__setstate__" not in space:
                cls.__setstate__ = _dataclass_setstate
    elif weakref_slot:
        raise TypeError("weakref_slot is True but slots is False")
    return cls

# Gives a class a method that it doesn't have. Says whether it has one.
def _set(cls, name, value):
    if name in cls.__dict__:
        return True
    value.__qualname__ = f"{cls.__qualname__}.{name}"
    setattr(cls, name, value)
    return False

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
        items = [(_astuple_inner(k, tuple_factory), _astuple_inner(v, tuple_factory)) for k, v in obj.items()]
        return kind(getattr(obj, "default_factory"), items) if hasattr(kind, "default_factory") else kind(items)
    import copy
    return copy.deepcopy(obj)

def make_dataclass(cls_name, fields, *, bases=(), namespace=None, init=True, repr=True, eq=True, order=False, unsafe_hash=False,
                   frozen=False, match_args=True, kw_only=False, slots=False, weakref_slot=False, module=None):
    from keyword import iskeyword
    space = dict(namespace or {})
    annotations = {}
    for item in fields:
        if isinstance(item, str):
            name, hint = item, "typing.Any"
        elif len(item) == 2:
            name, hint = item
        elif len(item) == 3:
            name, hint, space[item[0]] = item
        else:
            raise TypeError(f"Invalid field: {item!r}")
        if not isinstance(name, str) or not name.isidentifier():
            raise TypeError(f"Field names must be valid identifiers: {name!r}")
        if iskeyword(name):
            raise TypeError(f"Field names must not be keywords: {name!r}")
        if name in annotations:
            raise TypeError(f"Field name duplicated: {name!r}")
        annotations[name] = hint
    space["__annotations__"] = annotations
    space["__module__"] = _running_module() if module is None else module
    cls = types.new_class(cls_name, tuple(bases), {}, lambda ns: ns.update(space))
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
