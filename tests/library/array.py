from array import array
n = array("d", [float("nan")])
print(n == n)
m = array("d", [float("nan")])
print(n == m, n != n)
