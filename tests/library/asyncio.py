import asyncio
async def work(n, d):
    await asyncio.sleep(d); print("done", n); return n * 2
async def main():
    print(await asyncio.gather(work(1, 0.02), work(2, 0.01), work(3, 0)))
    t = asyncio.create_task(work(4, 0.01), name="four"); print(t.get_name(), t.done()); print(await t, t.done(), t.result())
    try: await asyncio.wait_for(asyncio.sleep(1), 0.01)
    except asyncio.TimeoutError: print("timeout")
    async def bad(): await asyncio.sleep(0); raise ValueError("bad")
    print(await asyncio.gather(bad(), work(5, 0), return_exceptions=True))
    try: await asyncio.gather(bad(), work(6, 0))
    except ValueError as e: print("caught", e)
    q = asyncio.Queue(maxsize=2)
    async def prod():
        for i in range(5): await q.put(i)
        await q.put(None)
    async def cons():
        out = []
        while (x := await q.get()) is not None: out.append(x)
        return out
    _, got = await asyncio.gather(prod(), cons()); print(got)
    lock = asyncio.Lock(); order = []
    async def crit(n):
        async with lock: order.append(n); await asyncio.sleep(0); order.append(-n)
    await asyncio.gather(*(crit(i) for i in range(1, 4))); print(order)
    ev = asyncio.Event()
    async def waiter(): await ev.wait(); return "woke"
    w = asyncio.create_task(waiter()); await asyncio.sleep(0); ev.set(); print(await w)
    t = asyncio.create_task(asyncio.sleep(10)); await asyncio.sleep(0); t.cancel()
    try: await t
    except asyncio.CancelledError: print("cancelled", t.cancelled())
    async with asyncio.TaskGroup() as tg:
        a = tg.create_task(work(7, 0)); b = tg.create_task(work(8, 0.001))
    print(a.result(), b.result())
    try:
        async with asyncio.TaskGroup() as tg: tg.create_task(bad()); tg.create_task(work(9, 5))
    except* ValueError as eg: print("group", eg.exceptions)
    done, pending = await asyncio.wait([asyncio.create_task(work(10, 0)), asyncio.create_task(asyncio.sleep(3))], return_when=asyncio.FIRST_COMPLETED)
    print(len(done), len(pending)); [p.cancel() for p in pending]
    sem = asyncio.Semaphore(2); active = peak = 0
    async def lim():
        nonlocal active, peak
        async with sem: active += 1; peak = max(peak, active); await asyncio.sleep(0); active -= 1
    await asyncio.gather(*[lim() for _ in range(6)]); print(peak)
    for c in asyncio.as_completed([work(11, 0.01), work(12, 0)]): print(await c)
    loop = asyncio.get_running_loop(); f = loop.create_future(); loop.call_later(0.001, f.set_result, "fut"); print(await f)
    async def agen():
        for i in range(3): await asyncio.sleep(0); yield i
    print([x async for x in agen()], sum([x async for x in agen() if x]))
    try:
        async with asyncio.timeout(0.001): await asyncio.sleep(1)
    except TimeoutError: print("timed out")
    return "end"
print(asyncio.run(main()))
