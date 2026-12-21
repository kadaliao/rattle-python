class ABCMeta(type):
    # Goes up with each register(), which makes the caches of all classes void.
    _abc_version = 0

    def __new__(mcls, name, bases, namespace, /, **kwargs):
        cls = super().__new__(mcls, name, bases, namespace, **kwargs)
        abstracts = {n for n, v in namespace.items() if getattr(v, "__isabstractmethod__", False)}
        for base in bases:
            for n in getattr(base, "__abstractmethods__", ()):
                if getattr(getattr(cls, n, None), "__isabstractmethod__", False):
                    abstracts.add(n)
        cls.__abstractmethods__ = frozenset(abstracts)
        cls._abc_registry = []
        cls._abc_cache = {}
        return cls

    def register(cls, subclass):
        if not isinstance(subclass, type):
            raise TypeError("Can only register classes")
        if issubclass(subclass, cls):
            return subclass
        if issubclass(cls, subclass):
            raise RuntimeError("Refusing to create an inheritance cycle")
        cls._abc_registry.append(subclass)
        ABCMeta._abc_version += 1
        return subclass

    def __instancecheck__(cls, instance):
        return cls.__subclasscheck__(type(instance))

    def __subclasscheck__(cls, subclass):
        if not isinstance(subclass, type):
            raise TypeError("issubclass() arg 1 must be a class")
        cache = cls._abc_cache
        known = cache.get(subclass)
        if known is not None and known[1] == ABCMeta._abc_version:
            return known[0]
        answer = cls._abc_check(subclass)
        cache[subclass] = (answer, ABCMeta._abc_version)
        return answer

    def _abc_check(cls, subclass):
        hook = getattr(cls, "__subclasshook__", None)
        if hook is not None:
            ok = hook(subclass)
            if ok is not NotImplemented:
                return ok
        if cls in subclass.__mro__:
            return True
        for c in cls._abc_registry:
            if issubclass(subclass, c):
                return True
        for c in cls.__subclasses__():
            if issubclass(subclass, c):
                return True
        return False

class ABC(metaclass=ABCMeta):
    __slots__ = ()

def abstractmethod(funcobj):
    funcobj.__isabstractmethod__ = True
    return funcobj

class abstractproperty(property):
    __isabstractmethod__ = True

class abstractclassmethod(classmethod):
    __isabstractmethod__ = True

class abstractstaticmethod(staticmethod):
    __isabstractmethod__ = True

def get_cache_token():
    return ABCMeta._abc_version

def update_abstractmethods(cls):
    if not hasattr(cls, "__abstractmethods__"):
        return cls
    abstracts = set()
    for base in cls.__bases__:
        for n in getattr(base, "__abstractmethods__", ()):
            if getattr(getattr(cls, n, None), "__isabstractmethod__", False):
                abstracts.add(n)
    for n, v in cls.__dict__.items():
        if getattr(v, "__isabstractmethod__", False):
            abstracts.add(n)
    cls.__abstractmethods__ = frozenset(abstracts)
    return cls
