from _rt import decimal_part, decimal_getcontext, decimal_setcontext

__version__ = "1.70"
__libmpdec_version__ = "4.0.0"
SPEC_VERSION = "1.70"

ROUND_UP = "ROUND_UP"
ROUND_DOWN = "ROUND_DOWN"
ROUND_CEILING = "ROUND_CEILING"
ROUND_FLOOR = "ROUND_FLOOR"
ROUND_HALF_UP = "ROUND_HALF_UP"
ROUND_HALF_DOWN = "ROUND_HALF_DOWN"
ROUND_HALF_EVEN = "ROUND_HALF_EVEN"
ROUND_05UP = "ROUND_05UP"

MAX_PREC = 999999999999999999
MAX_EMAX = 999999999999999999
MIN_EMIN = -999999999999999999
MIN_ETINY = -1999999999999999997
HAVE_THREADS = True
HAVE_CONTEXTVAR = True

Decimal = decimal_part("Decimal")
Context = decimal_part("Context")
DecimalTuple = decimal_part("DecimalTuple")

DecimalException = decimal_part("DecimalException")
Clamped = decimal_part("Clamped")
InvalidOperation = decimal_part("InvalidOperation")
ConversionSyntax = decimal_part("ConversionSyntax")
DivisionByZero = decimal_part("DivisionByZero")
DivisionImpossible = decimal_part("DivisionImpossible")
DivisionUndefined = decimal_part("DivisionUndefined")
Inexact = decimal_part("Inexact")
InvalidContext = decimal_part("InvalidContext")
Rounded = decimal_part("Rounded")
Subnormal = decimal_part("Subnormal")
Overflow = decimal_part("Overflow")
Underflow = decimal_part("Underflow")
FloatOperation = decimal_part("FloatOperation")

DefaultContext = decimal_part("DefaultContext")
BasicContext = decimal_part("BasicContext")
ExtendedContext = decimal_part("ExtendedContext")

def getcontext():
    return decimal_getcontext()

def setcontext(context):
    decimal_setcontext(context)

class _ContextManager:
    def __init__(self, new_context):
        self.new_context = new_context
        self.saved_context = None

    def __enter__(self):
        self.saved_context = decimal_getcontext()
        decimal_setcontext(self.new_context)
        return self.new_context

    def __exit__(self, t, v, tb):
        decimal_setcontext(self.saved_context)

def localcontext(ctx=None, **kwargs):
    if ctx is None:
        ctx = decimal_getcontext()
    elif not isinstance(ctx, Context):
        raise TypeError("optional argument must be a context")
    ctx = ctx.copy()
    for name, value in kwargs.items():
        if name not in ("prec", "rounding", "Emin", "Emax", "capitals", "clamp", "flags", "traps"):
            raise TypeError(f"localcontext() got an unexpected keyword argument '{name}'")
        setattr(ctx, name, value)
    return _ContextManager(ctx)
