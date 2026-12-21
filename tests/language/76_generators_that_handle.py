import sys
def g():
    try: raise KeyError("in g")
    except KeyError:
        print("g", repr(sys.exception()))
        yield 1
        print("g", repr(sys.exception()))
        yield 2
        raise TypeError("t")
def show(e): print(type(e).__name__, repr(e.__context__))
it = g()
print(next(it), sys.exception())
try: raise ValueError("outside")
except ValueError as e:
    print(next(it), repr(sys.exception())); show(e)
    try: next(it)
    except TypeError as t: show(t); show(t.__context__)
def h():
    try: raise KeyError("h")
    finally: yield 5
for x in g():
    try: raise OSError("loop")
    except OSError as e: show(e); break
try:
    for x in h(): print(x, sys.exception())
except KeyError as e: show(e)
async def co():
    try: raise KeyError("co")
    except KeyError: await asyncio.sleep(0); return repr(sys.exception())
async def main():
    try: raise ValueError("main")
    except ValueError: print(await asyncio.gather(co(), co()), repr(sys.exception()))
import asyncio
asyncio.run(main())
