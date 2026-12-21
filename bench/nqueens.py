def solve(n):
    cols = [False for _ in range(n)]
    d1 = [False for _ in range(2 * n)]
    d2 = [False for _ in range(2 * n)]
    count = 0

    def place(r):
        nonlocal count
        if r == n:
            count += 1
            return
        for c in range(n):
            if not cols[c] and not d1[r + c] and not d2[r - c + n]:
                cols[c] = True
                d1[r + c] = True
                d2[r - c + n] = True
                place(r + 1)
                cols[c] = False
                d1[r + c] = False
                d2[r - c + n] = False

    place(0)
    return count

for n in range(4, 11):
    print(n, solve(n))
