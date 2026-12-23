import io, os
n = "/tmp/rattle_python_modes"
with open(n, "w") as f: f.write("abc\ndef\n")
for m in ("rw","","b","t","rbt","z","rU","r++","w+r","rr","br+","+","xw","rtb","rb++"):
    for f in (open, io.FileIO):
        try: x = f(n, m); print(repr(m), x.mode); x.close()
        except Exception as e: print(repr(m), type(e).__name__, e)
def go(f):
    print(repr(f).replace("zz_f2", "")); print([a for a in ("peek", "read1", "readall", "readinto", "closefd", "raw", "buffer", "write_through", "mode", "detach", "getvalue") if hasattr(f, a)])
    for op in ("fileno", "read", "readline", "write"):
        try: r = getattr(f, op)(*(("x" if hasattr(f, "encoding") else b"x",) if op == "write" else ())); print(op, "ok" if op == "fileno" else r)
        except Exception as e: print(op, type(e).__name__, e)
    f.close(); print(repr(f)[:12], f.closed)
    for op in ("read", "tell", "readline", "fileno", "flush", "seekable", "readable", "isatty", "__enter__", "__iter__"):
        try: getattr(f, op)(); print(op, "ok")
        except Exception as e: print(op, type(e).__name__, e)
    try: f.write("x" if hasattr(f, "encoding") else b"x")
    except Exception as e: print("write", type(e).__name__, e)
    try: f.seek(0)
    except Exception as e: print("seek", type(e).__name__, e)
with open(n, "wb") as f: f.write(b"abc\ndef\n")
with open(n, "rb") as f:
    print(f.peek(1), f.tell(), f.read(2), f.peek(), f.read1(1)); p = f.peek; print(p()); f.seek(-2, 2); print(f.read())
os.remove(n)
