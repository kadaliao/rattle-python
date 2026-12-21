d = {"a": 1, "b": 2}
d["c"] = 3
print(d, len(d), d["a"])
print(d.get("a"), d.get("z"), d.get("z", 0))
print(list(d.keys()), list(d.values()), list(d.items()))
print("a" in d, "z" in d, "z" not in d)
del d["b"]
print(d)
print(d.pop("a"), d.pop("zz", -1), d)
d.update({"x": 10, "c": 30})
print(d)
print(d.setdefault("y", 5), d.setdefault("x", 99), d)
d["x"] += 1
for k in d:
    print(k, d[k])
for k, v in d.items():
    print(f"{k}={v}")
counts = {}
for ch in "mississippi":
    counts[ch] = counts.get(ch, 0) + 1
print(counts)
for k in sorted(counts.keys()):
    print(k, counts[k], end="; ")
print()
nested = {"list": [1, 2], "inner": {"k": None}, "t": (1, 2), "f": 2.5, "b": True}
nested["list"].append(3)
nested["inner"]["k2"] = "v"
print(nested)
print(nested["inner"]["k2"], nested["list"][-1])
ids = {1: "one", 2: "two"}
ids[3] = "three"
print(ids, ids[2], 3 in ids, 4 in ids)
empty = {}
print(empty, len(empty), bool(empty), bool(d))
groups = {}
for w in ["apple", "avocado", "banana", "blueberry", "cherry"]:
    groups.setdefault(w[0], []).append(w)
print(groups)
total = 0
for v in counts.values():
    total += v
print(total, sum(counts.values()), max(counts.values()), sorted(counts.items()))
best = None
for k in counts:
    if best is None or counts[k] > counts[best]:
        best = k
print(best, counts[best])
inv = {}
for k, v in ids.items():
    inv[v] = k
print(inv)
people = [{"name": "Ann", "age": 30}, {"name": "Bob", "age": 25}]
people.sort(key=lambda p: p["age"])
for p in people:
    print(p["name"], p["age"])
