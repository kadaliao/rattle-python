# Deep calls have to end in a RecursionError, and never in a stack overflow.
def depth(n):
    return 0 if n == 0 else 1 + depth(n - 1)

print(depth(900))


def forever(n):
    return forever(n + 1)

try:
    forever(0)
except RecursionError:
    print("caught RecursionError")


# The same through a method, a try, a loop, a comprehension and a lambda.
class Node:
    def __init__(self, child):
        self.child = child

    def height(self):
        best = 0
        try:
            for child in [self.child]:
                if child is not None:
                    best = max([(lambda c: c.height())(x) for x in [child]])
        finally:
            best += 1
        return best

chain = None
for i in range(150):
    chain = Node(chain)
print(chain.height())


class Endless:
    def call(self):
        for x in [1]:
            try:
                return [(lambda y: self.call())(z) for z in [x]]
            finally:
                x = 2

try:
    Endless().call()
except RecursionError:
    print("caught it again")
print("still running")
