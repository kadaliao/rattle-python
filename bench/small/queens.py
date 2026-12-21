# Recursion over lists of bools.
def place(n, row, cols, d1, d2):
    if row == n:
        return 1
    found = 0
    for c in range(n):
        if not cols[c] and not d1[row + c] and not d2[row - c + n]:
            cols[c] = d1[row + c] = d2[row - c + n] = True
            found += place(n, row + 1, cols, d1, d2)
            cols[c] = d1[row + c] = d2[row - c + n] = False
    return found

for n in range(4, 12):
    print(n, place(n, 0, [False] * n, [False] * (2 * n), [False] * (2 * n + 1)))
