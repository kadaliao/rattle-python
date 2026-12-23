class M(type):
    def __new__(m, n, b, d):
        c = super().__new__(m, n, b, d)
        print(c.g(c()))
        return c
class Bad(metaclass=M):
    def g(self): return super().__init__()
print(list.__init__ != object.__init__, list.__init__ == object.__init__, dict.__init__ == list.__init__, list.__init__ == list.__init__)
