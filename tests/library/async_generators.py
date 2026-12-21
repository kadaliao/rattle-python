import asyncio, types, collections.abc as abc
class A:
    def __await__(self): x = yield "wait"; return x
async def ag(n):
    try:
        for i in range(n):
            r = await A(); s = yield (i, r)
            if s is not None: print("sent", s)
    finally: print("closed")
class It:
    def __init__(self): self.i = 0
    def __aiter__(self): return self
    async def __anext__(self):
        self.i += 1
        if self.i > 3: raise StopAsyncIteration
        return self.i
async def c():
    async for x in ag(2): print("item", x)
    else: print("over")
    print([x async for x in ag(2)], {k: v async for k, v in ag(1)})
    g = (x[0] * 2 async for x in ag(3) if x[0] != 1)
    print(type(g).__name__, [y async for y in g])
    h = ag(5); print(await anext(h), await h.asend("hi"))
    try: await h.athrow(KeyError("k"))
    except KeyError as e: print("key", e)
    print(await anext(h, "dflt"))
    h = ag(5); await h.__anext__(); await h.aclose()
    try: await h.__anext__()
    except StopAsyncIteration: print("stop")
    async for x in It():
        if x == 2: break
    return "r"
co = c(); n = 0
try:
    while True:
        co.send(n or None); n += 1
except StopIteration as e: print("end", e.value, n)
class Ctx:
    async def __aenter__(self): print("in"); return self
    async def __aexit__(self, *a): print("out", a[0]); return True
async def m():
    print([i async for i in It()], [await asyncio.sleep(0, i) for i in range(3)])
    async with Ctx() as c, Ctx(): raise ValueError("v")
    return isinstance(m2 := m(), types.CoroutineType), isinstance(m2, abc.Awaitable), m2.close()
print(asyncio.run(m()))
def gen(): yield 1
print(type(gen()).__name__, type(ag(1)).__name__, isinstance(gen(), abc.Generator), isinstance(ag(1), abc.AsyncIterator), isinstance(gen(), abc.Coroutine), asyncio.iscoroutine(gen()))
try:
    for x in ag(1): pass
except TypeError as e: print(e)
