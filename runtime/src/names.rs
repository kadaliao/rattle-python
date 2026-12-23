// Written by scripts/names.py: the attribute names that the runtime knows, with a number for each.

#[allow(non_upper_case_globals, dead_code)]
pub mod n {
    pub const capitalize: u32 = 0;
    pub const casefold: u32 = 1;
    pub const center: u32 = 2;
    pub const count: u32 = 3;
    pub const encode: u32 = 4;
    pub const endswith: u32 = 5;
    pub const expandtabs: u32 = 6;
    pub const find: u32 = 7;
    pub const format: u32 = 8;
    pub const format_map: u32 = 9;
    pub const index: u32 = 10;
    pub const isalnum: u32 = 11;
    pub const isalpha: u32 = 12;
    pub const isascii: u32 = 13;
    pub const isdecimal: u32 = 14;
    pub const isdigit: u32 = 15;
    pub const isidentifier: u32 = 16;
    pub const islower: u32 = 17;
    pub const isnumeric: u32 = 18;
    pub const isprintable: u32 = 19;
    pub const isspace: u32 = 20;
    pub const istitle: u32 = 21;
    pub const isupper: u32 = 22;
    pub const join: u32 = 23;
    pub const ljust: u32 = 24;
    pub const lower: u32 = 25;
    pub const lstrip: u32 = 26;
    pub const maketrans: u32 = 27;
    pub const partition: u32 = 28;
    pub const removeprefix: u32 = 29;
    pub const removesuffix: u32 = 30;
    pub const replace: u32 = 31;
    pub const rfind: u32 = 32;
    pub const rindex: u32 = 33;
    pub const rjust: u32 = 34;
    pub const rpartition: u32 = 35;
    pub const rsplit: u32 = 36;
    pub const rstrip: u32 = 37;
    pub const split: u32 = 38;
    pub const splitlines: u32 = 39;
    pub const startswith: u32 = 40;
    pub const strip: u32 = 41;
    pub const swapcase: u32 = 42;
    pub const title: u32 = 43;
    pub const translate: u32 = 44;
    pub const upper: u32 = 45;
    pub const zfill: u32 = 46;
    pub const append: u32 = 47;
    pub const clear: u32 = 48;
    pub const copy: u32 = 49;
    pub const extend: u32 = 50;
    pub const insert: u32 = 51;
    pub const pop: u32 = 52;
    pub const remove: u32 = 53;
    pub const reverse: u32 = 54;
    pub const sort: u32 = 55;
    pub const fromkeys: u32 = 56;
    pub const get: u32 = 57;
    pub const items: u32 = 58;
    pub const keys: u32 = 59;
    pub const popitem: u32 = 60;
    pub const setdefault: u32 = 61;
    pub const update: u32 = 62;
    pub const values: u32 = 63;
    pub const add: u32 = 64;
    pub const difference: u32 = 65;
    pub const difference_update: u32 = 66;
    pub const discard: u32 = 67;
    pub const intersection: u32 = 68;
    pub const intersection_update: u32 = 69;
    pub const isdisjoint: u32 = 70;
    pub const issubset: u32 = 71;
    pub const issuperset: u32 = 72;
    pub const symmetric_difference: u32 = 73;
    pub const symmetric_difference_update: u32 = 74;
    pub const union: u32 = 75;
    pub const decode: u32 = 76;
    pub const hex: u32 = 77;
    pub const fromhex: u32 = 78;
    pub const bit_length: u32 = 79;
    pub const bit_count: u32 = 80;
    pub const to_bytes: u32 = 81;
    pub const from_bytes: u32 = 82;
    pub const conjugate: u32 = 83;
    pub const real: u32 = 84;
    pub const imag: u32 = 85;
    pub const numerator: u32 = 86;
    pub const denominator: u32 = 87;
    pub const as_integer_ratio: u32 = 88;
    pub const is_integer: u32 = 89;
    pub const send: u32 = 90;
    pub const throw: u32 = 91;
    pub const close: u32 = 92;
    pub const args: u32 = 93;
    pub const with_traceback: u32 = 94;
    pub const add_note: u32 = 95;
    pub const value: u32 = 96;
    pub const code: u32 = 97;
    pub const errno: u32 = 98;
    pub const strerror: u32 = 99;
    pub const filename: u32 = 100;
    pub const start: u32 = 101;
    pub const stop: u32 = 102;
    pub const step: u32 = 103;
    pub const read: u32 = 104;
    pub const readline: u32 = 105;
    pub const readlines: u32 = 106;
    pub const write: u32 = 107;
    pub const writelines: u32 = 108;
    pub const flush: u32 = 109;
    pub const fileno: u32 = 110;
    pub const isatty: u32 = 111;
    pub const name: u32 = 112;
    pub const mode: u32 = 113;
    pub const closed: u32 = 114;
    pub const seek: u32 = 115;
    pub const tell: u32 = 116;
    pub const truncate: u32 = 117;
    pub const getvalue: u32 = 118;
    pub const encoding: u32 = 119;
    pub const fget: u32 = 120;
    pub const fset: u32 = 121;
    pub const fdel: u32 = 122;
    pub const getter: u32 = 123;
    pub const setter: u32 = 124;
    pub const deleter: u32 = 125;
    pub const default_factory: u32 = 126;
    pub const move_to_end: u32 = 127;
    pub const appendleft: u32 = 128;
    pub const popleft: u32 = 129;
    pub const extendleft: u32 = 130;
    pub const rotate: u32 = 131;
    pub const maxlen: u32 = 132;
    pub const __name__: u32 = 133;
    pub const __qualname__: u32 = 134;
    pub const __doc__: u32 = 135;
    pub const __module__: u32 = 136;
    pub const __dict__: u32 = 137;
    pub const __wrapped__: u32 = 138;
    pub const __defaults__: u32 = 139;
    pub const __annotations__: u32 = 140;
    pub const __self__: u32 = 141;
    pub const __func__: u32 = 142;
    pub const __class__: u32 = 143;
    pub const __bases__: u32 = 144;
    pub const __mro__: u32 = 145;
    pub const __init__: u32 = 146;
    pub const __new__: u32 = 147;
    pub const __del__: u32 = 148;
    pub const __repr__: u32 = 149;
    pub const __str__: u32 = 150;
    pub const __bytes__: u32 = 151;
    pub const __format__: u32 = 152;
    pub const __lt__: u32 = 153;
    pub const __le__: u32 = 154;
    pub const __eq__: u32 = 155;
    pub const __ne__: u32 = 156;
    pub const __gt__: u32 = 157;
    pub const __ge__: u32 = 158;
    pub const __hash__: u32 = 159;
    pub const __bool__: u32 = 160;
    pub const __getattr__: u32 = 161;
    pub const __getattribute__: u32 = 162;
    pub const __setattr__: u32 = 163;
    pub const __delattr__: u32 = 164;
    pub const __dir__: u32 = 165;
    pub const __get__: u32 = 166;
    pub const __set__: u32 = 167;
    pub const __delete__: u32 = 168;
    pub const __set_name__: u32 = 169;
    pub const __slots__: u32 = 170;
    pub const __init_subclass__: u32 = 171;
    pub const __class_getitem__: u32 = 172;
    pub const __call__: u32 = 173;
    pub const __len__: u32 = 174;
    pub const __length_hint__: u32 = 175;
    pub const __getitem__: u32 = 176;
    pub const __setitem__: u32 = 177;
    pub const __delitem__: u32 = 178;
    pub const __missing__: u32 = 179;
    pub const __iter__: u32 = 180;
    pub const __reversed__: u32 = 181;
    pub const __next__: u32 = 182;
    pub const __contains__: u32 = 183;
    pub const __add__: u32 = 184;
    pub const __radd__: u32 = 185;
    pub const __iadd__: u32 = 186;
    pub const __sub__: u32 = 187;
    pub const __rsub__: u32 = 188;
    pub const __isub__: u32 = 189;
    pub const __mul__: u32 = 190;
    pub const __rmul__: u32 = 191;
    pub const __imul__: u32 = 192;
    pub const __matmul__: u32 = 193;
    pub const __rmatmul__: u32 = 194;
    pub const __imatmul__: u32 = 195;
    pub const __truediv__: u32 = 196;
    pub const __rtruediv__: u32 = 197;
    pub const __itruediv__: u32 = 198;
    pub const __floordiv__: u32 = 199;
    pub const __rfloordiv__: u32 = 200;
    pub const __ifloordiv__: u32 = 201;
    pub const __mod__: u32 = 202;
    pub const __rmod__: u32 = 203;
    pub const __imod__: u32 = 204;
    pub const __divmod__: u32 = 205;
    pub const __rdivmod__: u32 = 206;
    pub const __pow__: u32 = 207;
    pub const __rpow__: u32 = 208;
    pub const __ipow__: u32 = 209;
    pub const __lshift__: u32 = 210;
    pub const __rlshift__: u32 = 211;
    pub const __ilshift__: u32 = 212;
    pub const __rshift__: u32 = 213;
    pub const __rrshift__: u32 = 214;
    pub const __irshift__: u32 = 215;
    pub const __and__: u32 = 216;
    pub const __rand__: u32 = 217;
    pub const __iand__: u32 = 218;
    pub const __or__: u32 = 219;
    pub const __ror__: u32 = 220;
    pub const __ior__: u32 = 221;
    pub const __xor__: u32 = 222;
    pub const __rxor__: u32 = 223;
    pub const __ixor__: u32 = 224;
    pub const __neg__: u32 = 225;
    pub const __pos__: u32 = 226;
    pub const __abs__: u32 = 227;
    pub const __invert__: u32 = 228;
    pub const __complex__: u32 = 229;
    pub const __int__: u32 = 230;
    pub const __float__: u32 = 231;
    pub const __index__: u32 = 232;
    pub const __round__: u32 = 233;
    pub const __trunc__: u32 = 234;
    pub const __floor__: u32 = 235;
    pub const __ceil__: u32 = 236;
    pub const __enter__: u32 = 237;
    pub const __exit__: u32 = 238;
    pub const __await__: u32 = 239;
    pub const __aiter__: u32 = 240;
    pub const __anext__: u32 = 241;
    pub const __aenter__: u32 = 242;
    pub const __aexit__: u32 = 243;
    pub const __instancecheck__: u32 = 244;
    pub const __subclasscheck__: u32 = 245;
    pub const __cause__: u32 = 246;
    pub const __context__: u32 = 247;
    pub const __traceback__: u32 = 248;
    pub const __suppress_context__: u32 = 249;
    pub const __notes__: u32 = 250;
    pub const __copy__: u32 = 251;
    pub const __deepcopy__: u32 = 252;
    pub const __reduce__: u32 = 253;
    pub const __getstate__: u32 = 254;
    pub const __setstate__: u32 = 255;
    pub const __match_args__: u32 = 256;
    pub const __post_init__: u32 = 257;
    pub const __file__: u32 = 258;
    pub const __path__: u32 = 259;
    pub const __all__: u32 = 260;
    pub const __fspath__: u32 = 261;
    pub const __objclass__: u32 = 262;
    pub const __subclasses__: u32 = 263;
    pub const __prepare__: u32 = 264;
    pub const mro: u32 = 265;
    pub const __sizeof__: u32 = 266;
    pub const __reduce_ex__: u32 = 267;
    pub const __package__: u32 = 268;
    pub const __spec__: u32 = 269;
    pub const __loader__: u32 = 270;
    pub const __type_params__: u32 = 271;
    pub const __kwdefaults__: u32 = 272;
    pub const __code__: u32 = 273;
    pub const __globals__: u32 = 274;
    pub const __closure__: u32 = 275;
    pub const __builtins__: u32 = 276;
    pub const __version__: u32 = 277;
    pub const __main__: u32 = 278;
    pub const __abstractmethods__: u32 = 279;
    pub const __isabstractmethod__: u32 = 280;
    pub const __orig_bases__: u32 = 281;
    pub const __static_attributes__: u32 = 282;
    pub const __firstlineno__: u32 = 283;
    pub const __next_in_mro__: u32 = 284;
    pub const asend: u32 = 285;
    pub const athrow: u32 = 286;
    pub const aclose: u32 = 287;
    pub const object: u32 = 288;
    pub const reason: u32 = 289;
    pub const end: u32 = 290;
    pub const co_name: u32 = 291;
    pub const co_qualname: u32 = 292;
    pub const co_varnames: u32 = 293;
    pub const co_argcount: u32 = 294;
    pub const co_posonlyargcount: u32 = 295;
    pub const co_kwonlyargcount: u32 = 296;
    pub const co_flags: u32 = 297;
    pub const co_filename: u32 = 298;
    pub const co_firstlineno: u32 = 299;
    pub const co_consts: u32 = 300;
    pub const co_names: u32 = 301;
    pub const co_freevars: u32 = 302;
    pub const co_nlocals: u32 = 303;
    pub const __callback__: u32 = 304;
    pub const tobytes: u32 = 305;
    pub const tolist: u32 = 306;
    pub const release: u32 = 307;
    pub const toreadonly: u32 = 308;
    pub const cast: u32 = 309;
    pub const readable: u32 = 310;
    pub const writable: u32 = 311;
    pub const seekable: u32 = 312;
    pub const readinto: u32 = 313;
    pub const detach: u32 = 314;
    pub const __getnewargs__: u32 = 315;
    pub const __getnewargs_ex__: u32 = 316;
    pub const __classcell__: u32 = 317;
    pub const __base__: u32 = 318;
    pub const __buffer__: u32 = 319;
    pub const nbytes: u32 = 320;
    pub const resize: u32 = 321;
    pub const indices: u32 = 322;
    pub const peek: u32 = 323;
    pub const read1: u32 = 324;
    pub const readall: u32 = 325;
    pub const readinto1: u32 = 326;
    pub const getbuffer: u32 = 327;
    pub const reconfigure: u32 = 328;
    pub const __parameters__: u32 = 329;
    pub const __mro_entries__: u32 = 330;
    pub const obj: u32 = 331;
}

pub const NAME_COUNT: usize = 332;

pub const NAME_TEXTS: [&str; NAME_COUNT] = [
    "capitalize", "casefold", "center", "count", "encode", "endswith", "expandtabs", "find", "format", "format_map",
    "index", "isalnum", "isalpha", "isascii", "isdecimal", "isdigit", "isidentifier", "islower", "isnumeric",
    "isprintable", "isspace", "istitle", "isupper", "join", "ljust", "lower", "lstrip", "maketrans", "partition",
    "removeprefix", "removesuffix", "replace", "rfind", "rindex", "rjust", "rpartition", "rsplit", "rstrip", "split",
    "splitlines", "startswith", "strip", "swapcase", "title", "translate", "upper", "zfill", "append", "clear",
    "copy", "extend", "insert", "pop", "remove", "reverse", "sort", "fromkeys", "get", "items", "keys", "popitem",
    "setdefault", "update", "values", "add", "difference", "difference_update", "discard", "intersection",
    "intersection_update", "isdisjoint", "issubset", "issuperset", "symmetric_difference",
    "symmetric_difference_update", "union", "decode", "hex", "fromhex", "bit_length", "bit_count", "to_bytes",
    "from_bytes", "conjugate", "real", "imag", "numerator", "denominator", "as_integer_ratio", "is_integer", "send",
    "throw", "close", "args", "with_traceback", "add_note", "value", "code", "errno", "strerror", "filename", "start",
    "stop", "step", "read", "readline", "readlines", "write", "writelines", "flush", "fileno", "isatty", "name",
    "mode", "closed", "seek", "tell", "truncate", "getvalue", "encoding", "fget", "fset", "fdel", "getter", "setter",
    "deleter", "default_factory", "move_to_end", "appendleft", "popleft", "extendleft", "rotate", "maxlen",
    "__name__", "__qualname__", "__doc__", "__module__", "__dict__", "__wrapped__", "__defaults__", "__annotations__",
    "__self__", "__func__", "__class__", "__bases__", "__mro__", "__init__", "__new__", "__del__", "__repr__",
    "__str__", "__bytes__", "__format__", "__lt__", "__le__", "__eq__", "__ne__", "__gt__", "__ge__", "__hash__",
    "__bool__", "__getattr__", "__getattribute__", "__setattr__", "__delattr__", "__dir__", "__get__", "__set__",
    "__delete__", "__set_name__", "__slots__", "__init_subclass__", "__class_getitem__", "__call__", "__len__",
    "__length_hint__", "__getitem__", "__setitem__", "__delitem__", "__missing__", "__iter__", "__reversed__",
    "__next__", "__contains__", "__add__", "__radd__", "__iadd__", "__sub__", "__rsub__", "__isub__", "__mul__",
    "__rmul__", "__imul__", "__matmul__", "__rmatmul__", "__imatmul__", "__truediv__", "__rtruediv__", "__itruediv__",
    "__floordiv__", "__rfloordiv__", "__ifloordiv__", "__mod__", "__rmod__", "__imod__", "__divmod__", "__rdivmod__",
    "__pow__", "__rpow__", "__ipow__", "__lshift__", "__rlshift__", "__ilshift__", "__rshift__", "__rrshift__",
    "__irshift__", "__and__", "__rand__", "__iand__", "__or__", "__ror__", "__ior__", "__xor__", "__rxor__",
    "__ixor__", "__neg__", "__pos__", "__abs__", "__invert__", "__complex__", "__int__", "__float__", "__index__",
    "__round__", "__trunc__", "__floor__", "__ceil__", "__enter__", "__exit__", "__await__", "__aiter__", "__anext__",
    "__aenter__", "__aexit__", "__instancecheck__", "__subclasscheck__", "__cause__", "__context__", "__traceback__",
    "__suppress_context__", "__notes__", "__copy__", "__deepcopy__", "__reduce__", "__getstate__", "__setstate__",
    "__match_args__", "__post_init__", "__file__", "__path__", "__all__", "__fspath__", "__objclass__",
    "__subclasses__", "__prepare__", "mro", "__sizeof__", "__reduce_ex__", "__package__", "__spec__", "__loader__",
    "__type_params__", "__kwdefaults__", "__code__", "__globals__", "__closure__", "__builtins__", "__version__",
    "__main__", "__abstractmethods__", "__isabstractmethod__", "__orig_bases__", "__static_attributes__",
    "__firstlineno__", "__next_in_mro__", "asend", "athrow", "aclose", "object", "reason", "end", "co_name",
    "co_qualname", "co_varnames", "co_argcount", "co_posonlyargcount", "co_kwonlyargcount", "co_flags", "co_filename",
    "co_firstlineno", "co_consts", "co_names", "co_freevars", "co_nlocals", "__callback__", "tobytes", "tolist",
    "release", "toreadonly", "cast", "readable", "writable", "seekable", "readinto", "detach", "__getnewargs__",
    "__getnewargs_ex__", "__classcell__", "__base__", "__buffer__", "nbytes", "resize", "indices", "peek", "read1",
    "readall", "readinto1", "getbuffer", "reconfigure", "__parameters__", "__mro_entries__", "obj",
];
