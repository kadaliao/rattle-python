from collections import namedtuple
P = namedtuple("P", "a b")
print(P.__module__, P(1, 2))
