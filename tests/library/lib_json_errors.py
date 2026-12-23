import json
for t in ('{"a": 1,}', '[1,]', '{', 'x', '"a', '{"a" 1}', '[1 2]', '', '1 2', '{"a":1}}', '"\\x"', '"\n"', "[1,\n 2,\n x]"):
    try: json.loads(t)
    except Exception as e: print(type(e).__name__, e)
try: json.loads("nul")
except ValueError as e: print(e, isinstance(e, ValueError), type(e).__mro__)
json.loads("{'a': 1}")
