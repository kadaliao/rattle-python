# A package reads a file that comes with it, as certifi and many others do.
from importlib.resources import files, as_file, read_text
import resdata
p = files("resdata")
print(type(p).__name__, p.name, (p / "greeting.txt").name)
print((p / "greeting.txt").read_text().splitlines())
print(read_text("resdata", "greeting.txt").count("line"))
with as_file(p / "greeting.txt") as q:
    print(q.name, q.exists())
print(sorted(x.name for x in p.iterdir() if x.suffix == ".txt"))
