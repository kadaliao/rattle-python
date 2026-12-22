# Parses and writes YAML with the pure-Python PyYAML.
import time
import yaml
doc = {"services": [{"name": f"svc{i}", "port": 8000 + i, "env": {"DEBUG": i % 2 == 0, "LEVEL": "info"}, "tags": ["a", "b", f"t{i}"],
                     "limits": {"cpu": 0.5 + i / 10, "memory": f"{128 * i}Mi"}} for i in range(40)], "version": "3.9"}
text = yaml.dump(doc, sort_keys=False)
start = time.perf_counter()
n = 0
for _ in range(15):
    back = yaml.safe_load(text)
    n += len(yaml.dump(back, sort_keys=True))
print(n, back["services"][3]["limits"])
print(f"time {time.perf_counter() - start:.3f}")
