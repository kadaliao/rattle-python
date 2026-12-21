# Multiplying matrices: lists of lists.
def matrix(n, seed):
    return [[float((i * seed + j) % 10) for j in range(n)] for i in range(n)]

def multiply(a, b):
    n = len(a)
    out = [[0.0] * n for _ in range(n)]
    for i in range(n):
        for j in range(n):
            total = 0.0
            for k in range(n):
                total += a[i][k] * b[k][j]
            out[i][j] = total
    return out

c = multiply(matrix(240, 3), matrix(240, 7))
print(c[0][0], c[17][100], c[239][239], sum(map(sum, c)))
