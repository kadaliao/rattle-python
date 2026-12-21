import json
print(json.dumps({"a": 1, "b": [1, 2.5, None, True, False, "x\ny\"\\é😀\x7f"], "c": {}, "d": [], "e": (1, "2")}))
print(json.dumps({"a": 1, "b": [1, 2.5, None, {"z": 1, "y": 2}]}, indent=2, sort_keys=True))
print(json.loads('{"a": [1, 2.5, -3e10, "x\\u00e9\\n"], "b": {"c": null, "d": true}}'))
try:
    json.loads('[1, 2,]')
except json.JSONDecodeError as e:
    print(e, e.pos, e.lineno, e.colno, e.msg)
class P:
    def __init__(self, x):
        self.x = x
def enc(o):
    if isinstance(o, P):
        return {"p": o.x}
    raise TypeError("no " + type(o).__name__)
print(json.dumps([P(1), P([2, 3])], default=enc))
class E(json.JSONEncoder):
    def default(self, o):
        if isinstance(o, P):
            return [o.x]
        return super().default(o)
print(json.dumps([P(1), P([2, 3])], cls=E))
print(E(indent=1).encode({"k": P(5)}))
try:
    print(json.dumps([P(1), {3, 4}], cls=E))
except TypeError as e:
    print(e, e.__notes__)
print(json.loads("[1.5, 2, NaN, {\"a\": 1}]", parse_float=str, parse_int=float, parse_constant=lambda s: "<" + s + ">", object_hook=lambda d: list(d.items())))
print(json.JSONDecoder().raw_decode("  [1, 2] tail", 2))
