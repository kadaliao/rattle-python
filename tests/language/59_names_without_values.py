try:
    len(e)
except Exception as error:
    print("no e")
try:
    print(e)
except Exception as error:
    print("no e")
try:
    x = e
except Exception as error:
    print("no e")
def f():
    try:
        e
    except NameError as error:
        print("no e")
    try:
        e + 1
    except NameError as error:
        print("no e")
    try:
        len(e)
    except NameError as error:
        print("no e")
f()
try:
    e, = list(enumerate(True))
except Exception as error:
    print("not made")
def g(c):
    print("one")
    try:
        r = isinstance(() * c, str)
        print(r)
    except TypeError as e:
        print(e)
    try:
        r = isinstance(c + 1, str)
        print(r)
    except TypeError as e:
        print(e)
    try:
        r = isinstance(d[c], str) or isinstance(xs[c], str)
        print(r)
    except (TypeError, KeyError) as e:
        print("error")
d = {1: 2}
xs = [1]
g(0.5); g("a"); g(7)
