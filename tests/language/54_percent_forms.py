# flags: --big-ints
class M:
    def __getitem__(self, k): return k * 2
    def __str__(self): return "<M>"
print("%s and %d, %i%%" % ("é漢", 5, -3), "%(a)s-%(b)05d-%(a)r" % {"a": "x", "b": 42}, "%(k)s" % M(), "%s" % M())
print("%5s|%-5s|%.2s|%+d|% d|%x|%#o|%e|%.3f|%c|%c" % ("a", "b", "xyz", 5, 5, 255, 8, 1.5, 2/3, 65, "z"))
print("%*d|%-*d|%.*f" % (5, 1, 5, 2, 2, 3.14159), "%s" % None, "%s" % [1, "a"], "%d" % 3.7, "%d" % True, "%s" % 10**30, "%d" % 10**30)
print("漢%s字" % "é", "" % (), "%%" % (), "%(a(b))s" % {"a(b)": 1})
for f, a in [("%", 1), ("%d", "x"), ("%s %s", 1), ("%s", (1, 2)), ("漢%y", 1), ("%(a)s", 5), ("%(a", {"a": 1}), ("%(z)s", {"a": 1}), ("%5", 1)]:
    try: print(f % a)
    except Exception as e: print(type(e).__name__)
class N: pass
for a in [M(), N(), [1], {}, range(3), b"x"]:
    try: print("abc" % a)
    except TypeError: print("TypeError")
