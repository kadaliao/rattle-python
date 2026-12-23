import asyncio, types, inspect
def t(src):
    ns = {}
    exec("import types\nasync def f():\n" + "\n".join("    "+l for l in src.split("\n")), ns)
    c = ns['f']()
    try: c.send(None)
    except BaseException as e: print(type(e).__name__, e)
t("async for x in 1: pass")
t("class A:\n  def __aiter__(self): return 1\nasync for x in A(): pass")
t("class A:\n  def __aiter__(self): return self\n  def __anext__(self): return ()\nasync for x in A(): pass")
t("class A:\n  def __aenter__(self): return 1\n  def __aexit__(self,*a): return 1\nasync with A(): pass")
t("class A:\n  async def __aenter__(self): return 1\n  def __aexit__(self,*a): return 1\nasync with A(): pass")
class A:
    def __aenter__(self): return 1
    def __aexit__(self, *a): return 1
class B:
    async def __aenter__(self): return 1
    def __aexit__(self, *a): return 1
class C:
    def __enter__(self): return 1
class D: pass
class E:
    async def __aenter__(self): return self
    async def __aexit__(self, *a): print("exit", a[0]); return True
async def w(x):
    async with x as y: print("in", type(y).__name__); raise KeyError
def run(c):
    try: c.send(None)
    except BaseException as e: print(type(e).__name__, e)
def s(x):
    try:
        with x: print("body")
    except Exception as e: print(type(e).__name__, e)
try:
    with C(): pass
except Exception as e: print(type(e).__name__, e)
async def one(): return 5
async def fa():
    a = 7
    try: print(await a)
    except TypeError as e: print(e)
    c = one(); print(await c)
    try: await c
    except RuntimeError as e: print(e)
@types.coroutine
def nop(): yield
async def co(): await nop()
async def waiter(c): await c
c = co()
c.send(None)
run(waiter(c))
c.close()
c.close()
run(c)
c = co()
try: c.send(1)
except TypeError as e: print(e)
print(inspect.getcoroutinestate(c))
c.send(None)
print(inspect.getcoroutinestate(c), c.cr_running, c.cr_frame is None)
run(c)
print(inspect.getcoroutinestate(c), c.cr_frame)
def g():
    print(me.gi_running, inspect.getgeneratorstate(me))
    try: next(me)
    except ValueError as e: print(e)
    try: me.close()
    except ValueError as e: print(e)
    yield 1
me = g()
print(me.gi_running, inspect.getgeneratorstate(me))
next(me)
print(inspect.getgeneratorstate(me))
me.close()
print(inspect.getgeneratorstate(me), me.gi_yieldfrom)
