# error: line 5: g() returns None here, but int elsewhere
def g(x):
    if x:
        return 1
    return None
g(1)
