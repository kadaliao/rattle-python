class U(OSError, ValueError):
    pass
try:
    raise U("not readable")
except ValueError as e:
    print(type(e).__name__, e)
try:
    raise U("not readable")
except OSError as e:
    print(type(e).__name__, e)
class A(KeyError, AttributeError):
    pass
print(A("x"))
raise U("q")
