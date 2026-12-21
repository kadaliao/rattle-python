def later(f, *args):
    return None

def first(*rest, **more):
    return None
try:
    later(pairs)
except NameError as error:
    print("no name")
later(first)
print("fine")
