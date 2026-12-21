def tell(f):
    try:
        f()
        print("fine")
    except Exception as e:
        print(type(e).__name__, e)
def a(): 2.5 / 0
def b(): 1 / 0
def c(): 1 // 0
def d(): 1 % 0
def e(): 1.0 // 0.0
def f(): 0 ** -1
def g(): 0.0 ** -1
def h(): 1 << -1
def i(): "a" * -1
def j(): x = 2.5 / 0
def k(): (2.5 / 0, 1)
def l(): 5.0 % 0
def m(): [][0]
def n(): "abc"[5]
def o(): {}["a"]
def p(): -"a"
def q(): return 2.5 / 0
def r(): print(2.5 / 0)
def s(z=3.0): z / 0
def t(z=0): 1 / z
def u(z=0): 1 / z; 1 % z
for x in (a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p, q, r, s, t, u): tell(x)
