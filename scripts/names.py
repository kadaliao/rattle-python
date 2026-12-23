#!/usr/bin/env python3
"""Writes the attribute names that the runtime knows: runtime/src/names.rs, with a number for each, and src/names.rs for the compiler."""
import pathlib

NAMES = """
capitalize casefold center count encode endswith expandtabs find format format_map index isalnum isalpha isascii
isdecimal isdigit isidentifier islower isnumeric isprintable isspace istitle isupper join ljust lower lstrip maketrans
partition removeprefix removesuffix replace rfind rindex rjust rpartition rsplit rstrip split splitlines startswith
strip swapcase title translate upper zfill append clear copy extend insert pop remove reverse sort fromkeys get items
keys popitem setdefault update values add difference difference_update discard intersection intersection_update
isdisjoint issubset issuperset symmetric_difference symmetric_difference_update union decode hex fromhex bit_length
bit_count to_bytes from_bytes conjugate real imag numerator denominator as_integer_ratio is_integer send throw close
args with_traceback add_note value code errno strerror filename start stop step read readline readlines write
writelines flush fileno isatty name mode closed seek tell truncate getvalue encoding fget fset fdel getter setter
deleter default_factory move_to_end appendleft popleft extendleft rotate maxlen
__name__ __qualname__ __doc__ __module__ __dict__ __wrapped__ __defaults__ __annotations__ __self__ __func__ __class__
__bases__ __mro__ __init__ __new__ __del__ __repr__ __str__ __bytes__ __format__ __lt__ __le__ __eq__ __ne__ __gt__
__ge__ __hash__ __bool__ __getattr__ __getattribute__ __setattr__ __delattr__ __dir__ __get__ __set__ __delete__
__set_name__ __slots__ __init_subclass__ __class_getitem__ __call__ __len__ __length_hint__ __getitem__ __setitem__
__delitem__ __missing__ __iter__ __reversed__ __next__ __contains__ __add__ __radd__ __iadd__ __sub__ __rsub__
__isub__ __mul__ __rmul__ __imul__ __matmul__ __rmatmul__ __imatmul__ __truediv__ __rtruediv__ __itruediv__
__floordiv__ __rfloordiv__ __ifloordiv__ __mod__ __rmod__ __imod__ __divmod__ __rdivmod__ __pow__ __rpow__ __ipow__
__lshift__ __rlshift__ __ilshift__ __rshift__ __rrshift__ __irshift__ __and__ __rand__ __iand__ __or__ __ror__ __ior__
__xor__ __rxor__ __ixor__ __neg__ __pos__ __abs__ __invert__ __complex__ __int__ __float__ __index__ __round__
__trunc__ __floor__ __ceil__ __enter__ __exit__ __await__ __aiter__ __anext__ __aenter__ __aexit__ __instancecheck__
__subclasscheck__ __cause__ __context__ __traceback__ __suppress_context__ __notes__ __copy__ __deepcopy__ __reduce__
__getstate__ __setstate__ __match_args__ __post_init__ __file__ __path__ __all__ __fspath__ __objclass__ __subclasses__
__prepare__ mro __sizeof__ __reduce_ex__ __package__ __spec__ __loader__ __type_params__ __kwdefaults__ __code__
__globals__ __closure__ __builtins__ __version__ __main__ __abstractmethods__ __isabstractmethod__ __orig_bases__
__static_attributes__ __firstlineno__ __next_in_mro__ asend athrow aclose object reason end
co_name co_qualname co_varnames co_argcount co_posonlyargcount co_kwonlyargcount co_flags co_filename co_firstlineno
co_consts co_names co_freevars co_nlocals __callback__ tobytes tolist release toreadonly cast readable writable seekable readinto detach
__getnewargs__ __getnewargs_ex__ __classcell__ __base__ __buffer__ nbytes resize indices
peek read1 readall readinto1 getbuffer reconfigure
__parameters__ __mro_entries__ obj
""".split()

assert len(set(NAMES)) == len(NAMES)
out = ["// Written by scripts/names.py: the attribute names that the runtime knows, with a number for each.", ""]
out.append("#[allow(non_upper_case_globals, dead_code)]")
out.append("pub mod n {")
for i, name in enumerate(NAMES):
    out.append(f"    pub const {name}: u32 = {i};")
out.append("}")
out.append("")
out.append(f"pub const NAME_COUNT: usize = {len(NAMES)};")
out.append("")
table = ["pub const NAME_TEXTS: [&str; NAME_COUNT] = ["]
line = "   "
for name in NAMES:
    item = f' "{name}",'
    if len(line) + len(item) > 118:
        table.append(line)
        line = "   "
    line += item
table.append(line)
table.append("];")
root = pathlib.Path(__file__).parent.parent
(root / "runtime/src/names.rs").write_text("\n".join(out + table) + "\n")
head = ["// Written by scripts/names.py: the attribute names that the runtime knows.", "", f"const NAME_COUNT: usize = {len(NAMES)};", ""]
(root / "src/names.rs").write_text("\n".join(head + table) + "\n")
