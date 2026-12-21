# stops: attempt to multiply with overflow
def fact(n):
    return 1 if n < 2 else n * fact(n - 1)
print(fact(20))
print(fact(21))
