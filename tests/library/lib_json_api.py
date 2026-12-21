import io
import json
from json import JSONDecodeError
from json.decoder import JSONDecoder
from json.encoder import encode_basestring, encode_basestring_ascii, JSONEncoder

def err(f):
    try:
        r = f()
        print("no error", repr(r))
    except Exception as e:
        print(type(e).__name__, str(e), getattr(e, "__notes__", None))

class Point:
    def __init__(self, x, y):
        self.x = x
        self.y = y

class D(dict):
    pass

class L(list):
    pass

class S(str):
    def __repr__(self):
        return "S!"

class I(int):
    def __repr__(self):
        return "I!"

class F(float):
    def __repr__(self):
        return "F!"

class T(tuple):
    pass

class Items(dict):
    def items(self):
        return [("z", 1), ("y", 2)]

print(json.dumps(D(a=1)), json.dumps(L([1, 2])), json.dumps(S("x")), json.dumps(I(5)), json.dumps(F(2.5)), json.dumps(T((1, 2))))
print(json.dumps({S("k"): I(1), I(3): S("v"), F(1.5): None}))
print(json.dumps(Items(a=1)), json.dumps([Items(q=1)]))
print(json.dumps({1: 2, 1.5: 3, None: 4, True: 5, "s": 6, float("inf"): 7, json.loads("1" + "0" * 30): 8}))
err(lambda: json.dumps({(1, 2): 3}))
err(lambda: json.dumps({"a": {b"x": 3}}))
print(json.dumps({(1, 2): 3, "a": 1, b"q": 4}, skipkeys=True))
print(json.dumps({(1, 2): 3}, skipkeys=True), json.dumps({(1, 2): 3}, skipkeys=True, indent=2))
print(json.dumps({"b": 1, "a": {"d": 1, "c": 2}}, sort_keys=True))
print(json.dumps({3: 1, 1: 2, 2.5: 3}, sort_keys=True))
err(lambda: json.dumps({"b": 1, 2: 3}, sort_keys=True))
err(lambda: json.dumps([1, {"k": [Point(1, 2)]}]))
err(lambda: json.dumps({1, 2}))
err(lambda: json.dumps({"k": b"bytes"}))
err(lambda: json.dumps([float("nan")], allow_nan=False))
err(lambda: json.dumps({"x": {"y": float("-inf")}}, allow_nan=False))
err(lambda: json.dumps({float("inf"): 1}, allow_nan=False))
print(json.dumps([float("nan"), float("inf"), float("-inf")]))
a = []
a.append(a)
err(lambda: json.dumps(a))
d = {}
d["k"] = [1, d]
err(lambda: json.dumps(d))
shared = [1]
print(json.dumps([shared, shared, {"a": shared}]))
print(json.dumps([1, 2, {"a": [], "b": {}, "c": [[]]}], indent=4))
print(json.dumps([1, 2, {"a": [], "b": {}}], indent=0))
print(json.dumps([1, 2, {"a": [], "b": {}}], indent="--"))
print(json.dumps([1, 2, {"a": 3}], indent=-3))
print(json.dumps([1, 2, {"a": 3}], separators=(";", "=")))
print(json.dumps([1, 2, {"a": 3}], separators=("é", "=")))
print(json.dumps("é\u2028\U0001f600\x00\x1f\x7f\\\"/", ensure_ascii=False))
print(json.dumps("é\u2028\U0001f600\x00\x1f\x7f\\\"/"))
print(encode_basestring("a\"é"), encode_basestring_ascii("a\"é"))
print(json.dumps(1), json.dumps(None), json.dumps(True), json.dumps(1.0), json.dumps(-0.0), json.dumps(json.loads("1" + "0" * 40)), json.dumps(-2**62 * 2))

def default(o):
    if isinstance(o, Point):
        return {"x": o.x, "y": o.y}
    if isinstance(o, set):
        return sorted(o)
    if isinstance(o, complex):
        return o
    raise TypeError(f"not {type(o).__name__}")
print(json.dumps([Point(1, Point(2, 3)), {3, 1, 2}], default=default))
print(json.dumps({"p": Point(1, 2)}, default=default, indent=2))
err(lambda: json.dumps([Point(1, b"")], default=default))
err(lambda: json.dumps([1j], default=default))
print(json.dumps([Point(1, 2)], default=lambda o: o.x + 0.5), json.dumps(Point(1, 2), default=str)[:20])
err(lambda: json.dumps(Point(1, 2), default=lambda o: 1 / 0))

class Enc(JSONEncoder):
    def default(self, o):
        if isinstance(o, Point):
            return (o.x, o.y)
        return JSONEncoder.default(self, o)

class Enc2(json.JSONEncoder):
    def __init__(self, *args, **kw):
        super().__init__(*args, **kw)
        self.count = 0
    def default(self, o):
        self.count += 1
        return self.count

print(json.dumps([Point(1, 2)], cls=Enc), json.dumps({"b": Point(1, 2), "a": 1}, cls=Enc, sort_keys=True, indent=1))
err(lambda: json.dumps([1j], cls=Enc))
print(json.dumps([Point(1, 2), 1j, {4: 1j}], cls=Enc2))
print(Enc().encode([1, Point(3, 4)]), "".join(Enc(separators=(",", ":")).iterencode({"a": [1, 2]})))
print(JSONEncoder(indent=2).item_separator == ",", JSONEncoder().item_separator, JSONEncoder(default=str).encode([Point])[:9])

f = io.StringIO()
json.dump({"a": [1, 2]}, f, indent=1)
print(f.getvalue())
print(json.load(io.StringIO('{"a": [1, 2]}')), json.load(io.BytesIO(b'[1, "\xc3\xa9"]')))

print(json.loads(b'{"a": "\xc3\xa9"}'), json.loads(bytearray(b"[1]")), json.loads("[1, 2]".encode("utf-16")), json.loads("[1]".encode("utf-16-le")), json.loads("[1, 23]".encode("utf-16-be")), json.loads(b"\xef\xbb\xbf[5]"))
print(json.loads(b"[\0\0\0" + b"1\0\0\0" + b"]\0\0\0"))
err(lambda: json.loads(5))
err(lambda: json.loads(None))
err(lambda: json.loads("\ufeff[]"))
err(lambda: json.loads(""))
err(lambda: json.loads("   "))
err(lambda: json.loads("[1,\n 2,\n  x]"))
err(lambda: json.loads('{"é": é}'))
err(lambda: json.loads("[] []"))
err(lambda: json.loads('"a\nb"'))
print(json.loads('"a\nb\tc"', strict=False))
for doc in ["{", "{1", '{"a"', '{"a":', '{"a":1', '{"a":1,', '{"a":1,}', '{"a" 1}', "[", "[1", "[1,", "[1,]", "[,", "[1 2]", "nul", "-", "+1", "01", "1.", ".5", "1e", "1e+", "-01", "--1", '"', '"\\', '"\\u', '"\\u123', '"\\u123g"', '"\\x"', '"abc', "tru", "Nan", "Infinit", "-Infinity", "-Inf", "{'a': 1}", "[1]x", "[1] ]", "\x00", "[\x00]"]:
    err(lambda: json.loads(doc))
try:
    json.loads("[1,\n2,\n nope]")
except JSONDecodeError as e:
    print(e.msg, e.pos, e.lineno, e.colno, repr(e.doc), isinstance(e, ValueError), e.args)
print(json.loads("[1.5, 2, -3, 1e3]", parse_float=lambda s: "f" + s, parse_int=lambda s: "i" + s))
print(json.loads("[NaN, Infinity, -Infinity]", parse_constant=lambda s: s.lower()))
print(json.loads('{"a": {"b": 1}, "a": 2, "c": {}}', object_pairs_hook=lambda p: p))
print(json.loads('{"a": {"b": 1}, "a": 2, "c": {}}', object_hook=lambda d: sorted(d)))
print(json.loads('{"a": {"b": 1}, "a": 2, "c": {}}', object_hook=len, object_pairs_hook=dict))
err(lambda: json.loads("[1]", parse_int=lambda s: 1 / 0))

class Dec(JSONDecoder):
    def __init__(self, **kw):
        JSONDecoder.__init__(self, object_hook=self.hook, **kw)
    def hook(self, d):
        return ("H", d)
print(json.loads('{"a": {"b": 1}}', cls=Dec), Dec().decode(" [1] "))
dec = JSONDecoder()
print(dec.raw_decode('[1, "é"] rest'), dec.raw_decode('éé{"é": 1}é', 2), dec.raw_decode("12 34", 3))
err(lambda: dec.raw_decode(" 1"))
err(lambda: dec.raw_decode("1", 5))
err(lambda: dec.raw_decode("1", -1))
print(json.loads("12345678901234567890"), json.loads("-123456789012345678"), json.loads("9223372036854775807"), json.loads("9223372036854775808"), json.loads("-9223372036854775808"))
print(json.loads("[0.1, 1e400, -1e400, 1e-400, 123456789012345678901234567890.5, 1E5, 0e10, -0, -0.0, 5e-324, 1.7976931348623157e308, 9007199254740993, 9007199254740993.0, 0.30000000000000004]"))
print(json.loads('"\\u00e9\\ud83d\\ude00\\n\\/\\b\\f\\r\\t\\\\\\""') == "é😀\n/\b\f\r\t\\\"")
x = "[" * 500 + "]" * 500
print(json.dumps(json.loads(x)) == x)
print(json.dumps({"a" * 30: "b" * 30, "é" * 12: "c" * 21 + "\n", "": ""}), json.loads('{"' + "a" * 30 + '": 1, "' + "b" * 22 + '": 2, "' + "b" * 23 + '": 3}'))
