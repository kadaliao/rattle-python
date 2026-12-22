# Parses and writes TOML with tomlkit, which keeps comments and layout.
import time
import tomlkit
text = "\n".join(f'[server{i}]\n# the server\nhost = "10.0.0.{i}"  # address\nport = {8000 + i}\nenabled = {"true" if i % 2 else "false"}\ntags = ["a", "b", {i}]\n[server{i}.limits]\ncpu = {i / 4}\n' for i in range(60))
start = time.perf_counter()
n = 0
for _ in range(8):
    doc = tomlkit.parse(text)
    doc["server3"]["port"] = 1
    n += len(tomlkit.dumps(doc))
print(n)
print(f"time {time.perf_counter() - start:.3f}")
