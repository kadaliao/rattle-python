from dataclasses import dataclass, field
def f():
    @dataclass
    class C:
        x: int
    class D:
        def g(self):
            class E: pass
            return E
    class S:
        x = 1
    return C(3), D, D().g(), S
class K:
    def m(self):
        @dataclass
        class C:
            x: int = 1
        return C()
    class In:
        def z(self): return lambda: 1
a, d, e, s = f()
print(a, d, e, s.__qualname__, d.g.__qualname__, K().m(), K.In.z.__qualname__, K.In().z().__qualname__)
