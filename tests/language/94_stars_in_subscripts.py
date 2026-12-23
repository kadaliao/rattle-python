from typing import Generic, TypeVarTuple, Unpack
print(tuple[*tuple[int, ...]])
print(list[*(1, 2)])
Ts = TypeVarTuple("Ts")
class A(Generic[*Ts]): pass
def f(*args: *tuple[int, str]): pass
print(f.__annotations__)
class D:
    def __getitem__(self, i): return i
    def __setitem__(self, i, v): print(i, v)
    def __delitem__(self, i): print("del", i)
d = D()
a = (1, 2)
print(d[*a], d[*a, 3], d[0, *a], d[*a, *a])
d[*a] = 5
del d[*a, 1:2]
class T[*Us = *tuple[int, str]]: pass
print(T.__type_params__)
