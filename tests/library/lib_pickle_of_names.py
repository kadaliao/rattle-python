import pickle
class M:
    @classmethod
    def wine(cls): return cls.__name__
    @staticmethod
    def cheese(): return "c"
    class N:
        @classmethod
        def maple(cls): return cls
        def pie(self): return 1
ms = (M.wine, M().wine, M.cheese, M.N.maple, M.N().pie, M.N.pie, M().cheese)
print([type(m).__name__ for m in ms])
def show(f):
    try: print(f())
    except Exception as e: print(type(e).__name__, e)
for p in range(6):
    for m in ms: show(lambda: pickle.loads(pickle.dumps(m, p)).__qualname__)
show(lambda: pickle.loads(pickle.dumps(ExceptionGroup("a", [ValueError(1)]))))
show(lambda: pickle.loads(pickle.dumps(ExceptionGroup)))
import builtins
show(lambda: pickle.loads(b"c__builtin__\nlong\n."))
show(lambda: pickle.loads(b"cbuiltins\nlen\n)\x81."))
