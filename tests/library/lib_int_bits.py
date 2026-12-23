def f(n):
    return n.bit_length(), n.bit_count()
for i in (0, 1, -1, 255, -256, 2**62, -2**63 + 1): print(f(i), i.bit_length(), (i).bit_count())
print((-5).bit_length(), (5).bit_length())
