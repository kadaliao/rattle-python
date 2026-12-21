class AppError(Exception):
    pass

class NotFound(AppError):
    pass

def safe_div(a, b):
    try:
        return a / b
    except ZeroDivisionError:
        return None

print(safe_div(1, 2), safe_div(1, 0))
try:
    d = {"a": 1}
    print(d["b"])
except KeyError:
    print("KeyError caught")
try:
    xs = [1, 2]
    print(xs[5])
except IndexError:
    print("IndexError caught")
try:
    print(10 // 0)
except ZeroDivisionError:
    print("int div by zero caught")

def check(n):
    if n < 0:
        raise ValueError("negative: " + str(n))
    return n * 2

for v in [3, -1]:
    try:
        r = check(v)
    except ValueError as e:
        print("error:", e, str(e))
    else:
        print("ok:", r)
    finally:
        print("done", v)

def find(items, key):
    if key not in items:
        raise NotFound("missing " + key)
    return items[key]

for key in ["x", "y"]:
    try:
        print(find({"x": 1}, key))
    except NotFound as e:
        print("NotFound:", e, type(e).__name__)
try:
    find({}, "q")
except AppError as e:
    print("caught as base:", e, isinstance(e, NotFound), isinstance(e, Exception))
try:
    raise AppError("app")
except ValueError:
    print("wrong handler")
except Exception as e:
    print("generic:", e)

def with_finally():
    try:
        return "from try"
    finally:
        print("cleanup runs")

print(with_finally())

def outer():
    try:
        check(-5)
    finally:
        print("outer finally")

try:
    outer()
except ValueError as e:
    print("propagated:", e)
assert 1 + 1 == 2
assert len("abc") == 3, "length mismatch"
log = []
for i in range(4):
    try:
        if i == 2:
            raise AppError("skip")
        log.append(i)
    except AppError:
        continue
print(log)
