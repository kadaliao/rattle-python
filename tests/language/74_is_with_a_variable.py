# `is` between a value of any type and a variable that is known to be a bool
def same(x, flag: bool):
    return x is flag, flag is x, x is not flag, x is True, x is None

for value in (True, False, 1, None, "t"):
    print(same(value, True), same(value, False))

class Lamp:
    def __init__(self):
        self.on = False

lamp = Lamp()
things = [False, 0, lamp]
print([thing is lamp.on for thing in things])
