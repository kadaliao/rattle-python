def f(x):
    if x < 0:
        raise ValueError(f"bad value {x}")
    return x
print(f(1))
print(f(-1))
