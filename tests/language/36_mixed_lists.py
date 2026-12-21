p = [3, 1, 2, 0]
ins = p.insert
def flips(p):
    n = 0
    k = p[0]
    while k:
        p[:k + 1] = p[k::-1]
        n += 1
        k = p[0]
        print(n, k, p)
        if n > 9: break
    return n
m = 3
print(p[0] != 0, p[m] != m, p[0] != 0 and p[m] != m, 1 != p[1], p[1] != 1, p[0] == 3, p[0] < 4)
print(flips(p))
ins(0, "a")
