# `text % values`

class A:
    def __repr__(self): return "A()"
class B(A):
    def __str__(self): return "b!"
def f(i): return [1, 2.5, "x", None, (1, 2), [1], A(), True, 10**20][i]
print("%s|%r|%d|%5d|%-5d|%05d|%+d|% d|%x|%X|%o" % (1, "a", 3, 4, 5, 6, 7, 8, 255, 255, 8))
print("%f|%.2f|%8.3f|%-8.1f|%08.2f|%e|%g|%.3e|%G" % (1.5, 2.345, 3.14159, 2.5, -3.14159, 12345.678, 0.0001, 5.5, 1e20))
print("%f %d %s %.1f" % (3, 4.9, 2.0, 7), "%d%%" % 50, "%s" % "x", "%r" % "x", "%s" % None, "%s" % [1, 2], "100%%" % ())
print("%10s|%-10s|%.2s|%10.2s|%5r" % ("abc", "abc", "abc", "abc", "a"))
print("%c%c" % (65, "z"), "%s %s" % (A(), B()), "%r %r" % (A(), B()), "%s" % B(), "%d" % True, "%s" % True, "%5.1f%%" % 12.34)
for i in range(9):
    for t in ["%s", "%r"]:
        try: print(t % f(i), end=" ")
        except TypeError as e: print("no", end=" ")
    try: print("<%s>" % f(i), "%d" % f(i), "%5.1f" % (f(i),))
    except TypeError as e: print("no")
t = (1, "z")
print("%d-%s" % t, "%s" % (t,))
