import asyncio
async def fib(n):
    if n <= 1: return n
    return await fib(n - 1) + await fib(n - 2)
class A:
    def __init__(self, k): self.k = k
    async def get(self, x):
        await asyncio.sleep(0)
        return self.k + x
    @staticmethod
    async def st(x): return [x]
    @classmethod
    async def cm(cls, x=3, *, y=4): return cls.__name__, x, y
    async def both(self): return await self.get(1), await self.st(2), await self.cm(y=5)
class B(A):
    async def get(self, x): return await super().get(x) * 2
async def stop(): raise StopIteration(1)
async def fails():
    try: await stop()
    except RuntimeError as e: print("rt", e, type(e.__cause__).__name__)
    try: await boom()
    except ValueError as e: print("ve", e)
    finally: print("fin")
async def boom():
    await asyncio.sleep(0)
    raise ValueError("x")
async def cancelled():
    try: await asyncio.sleep(10)
    finally: print("cleanup")
async def outer(): await cancelled()
async def none(): pass
async def star(*a, **k): return a, k
async def main():
    print(fib(5).__class__.__name__) if False else None
    print(await fib(12))
    for o in [A(1), B(2)]: print(await o.both())
    await fails()
    t = asyncio.create_task(outer()); await asyncio.sleep(0); t.cancel()
    try: await t
    except asyncio.CancelledError: print("cancelled")
    print(await none(), await star(1, *[2], c=3))
    print(await asyncio.gather(fib(3), A(5).get(1), none()))
    f = fib; print(await f(7))
    c = A(9).get(1); print(await c)
    print([await A(i).get(i) for i in range(3)])
    x = await (none() if False else fib(4)); print(x)
asyncio.run(main())
def walk(t):
    if isinstance(t, list):
        for x in t: yield from walk(x)
        return len(t)
    yield t
def top(t):
    n = yield from walk(t)
    print("n", n)
    try: r = yield from ender()
    except RuntimeError as e: print(e)
    r = yield from echo(); print("r", r)
def ender():
    yield 0
    raise StopIteration
def echo():
    got = []
    try:
        while True:
            x = yield len(got)
            if x is None: return got
            got.append(x)
    finally: print("echo done", got)
g = top([1, [2, 3], [[4]]]); print([next(g) for _ in range(6)])
print(g.send("a"), g.send("b"))
try: g.send(None)
except StopIteration: print("end")
g = top([]); 
print(next(g), next(g)); g.close(); print("closed")
g = top([]); next(g); next(g); del g; print("dropped")
g = top([]); next(g); next(g)
try: g.throw(KeyError("k"))
except KeyError as e: print("k", e)
class Tree:
    def __init__(self, l, v, r): self.l, self.v, self.r = l, v, r
    def __iter__(self):
        if self.l: yield from self.l
        yield self.v
        if self.r: yield from self.r
def mk(a, b):
    if a >= b: return None
    m = (a + b) // 2
    return Tree(mk(a, m), m, mk(m + 1, b))
print(list(mk(0, 10)), sum(mk(0, 100)))
def deep(n):
    if n: yield from deep(n - 1)
    yield n
try: print(sum(deep(500)))
except RecursionError as e: print(e)
def inf(): yield from inf()
try: next(inf())
except RecursionError as e: print("rec")
