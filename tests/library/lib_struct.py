import json
nested = [[[i, [i]], {"a": {"b": {}}}] for i in range(500)]
text = json.dumps(nested)
for i in range(100000):
    json.loads(text)
