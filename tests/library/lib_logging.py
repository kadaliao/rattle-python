import logging, sys, io
logging.basicConfig(level=logging.INFO, format="%(levelname)s:%(name)s:%(message)s", stream=sys.stdout)
log = logging.getLogger("a.b")
log.info("hello %s %d", "x", 3)
log.debug("no")
log.warning("warn %(k)s", {"k": 5})
try:
    1 / 0
except ZeroDivisionError:
    log.error("bad", exc_info=False)
log.setLevel(logging.DEBUG)
log.debug("yes")
print(log.isEnabledFor(logging.DEBUG), log.getEffectiveLevel(), logging.getLevelName(30), logging.getLevelName("ERROR"))
h = logging.StreamHandler(io.StringIO())
h.setFormatter(logging.Formatter("{levelname:>8}|{message}", style="{"))
other = logging.getLogger("other"); other.propagate = False; other.addHandler(h); other.setLevel(10)
other.critical("boom"); other.log(15, "fifteen")
print(repr(h.stream.getvalue()))
print(log.parent, logging.getLogger("a"), log.handlers, logging.root.name, logging.getLogger("a.b") is log)
class F(logging.Filter):
    def filter(self, record): return "skip" not in record.getMessage()
other.addFilter(F()); other.info("skip me"); other.info("keep me")
print(h.stream.getvalue().splitlines())
r = logging.LogRecord("n", 20, "/x/y.py", 12, "m %s", ("a",), None)
print(r.getMessage(), r.filename, r.module, r.lineno, r)
f = logging.Formatter("%(asctime)s %(message)s", "%Y"); r.created = 86400.0 * 365; print(f.format(r))
ad = logging.LoggerAdapter(log, {"u": 1}); ad.info("adapted")
from logging import NullHandler, getLogger
getLogger("lib").addHandler(NullHandler()); logging.info("root info")
try: raise ValueError("v")
except ValueError as e: other.exception("exc"); print(h.stream.getvalue().splitlines()[-1])
