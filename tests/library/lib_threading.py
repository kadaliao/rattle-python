import threading, traceback, atexit, io
out = []
def work(n, k=0):
    out.append((n, k, threading.current_thread().name))
ts = [threading.Thread(target=work, args=(i,), kwargs={"k": i * 2}, name=f"w{i}") for i in range(3)]
for t in ts: t.start()
for t in ts: t.join()
print(sorted(out), threading.current_thread().name, threading.active_count(), ts[0].is_alive())
lock = threading.Lock(); n = 0
def add():
    global n
    for _ in range(100):
        with lock: n += 1
ts = [threading.Thread(target=add) for _ in range(4)]; [t.start() for t in ts]; [t.join() for t in ts]; print(n, lock.locked(), lock.acquire(False), lock.acquire(blocking=False))
data = threading.local(); data.x = 1
def other(): print(hasattr(data, "x")); data.x = 2
t = threading.Thread(target=other, daemon=True); t.start(); t.join(); print(data.x, t.daemon)
class T(threading.Thread):
    def run(self): self.result = 42
t = T(); t.start(); t.join(); print(t.result)
ev = threading.Event(); threading.Timer(0.001, ev.set).start(); print(ev.wait(1))
rl = threading.RLock()
with rl:
    with rl: print("nested")
sem = threading.BoundedSemaphore(2)
with sem: pass
try: sem.release()
except ValueError as e: print(e)
try:
    try: 1 / 0
    except ZeroDivisionError as e: raise ValueError("bad") from e
except ValueError as e:
    print(traceback.format_exception_only(e), traceback.format_exc().splitlines()[-1], [l for l in "".join(traceback.format_exception(e)).splitlines() if not l.startswith(" ")])
@atexit.register
def last(): print("last")
atexit.register(print, "first", end="!\n")
