"""The doc."""
def f():
    global __doc__
    __doc__ = __doc__ + " More."
print(__doc__)
f()
print(__doc__)
