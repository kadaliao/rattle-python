# Only the plain "C" locale

from builtins import str as _builtin_str

LC_CTYPE, LC_NUMERIC, LC_TIME, LC_COLLATE, LC_MONETARY, LC_MESSAGES, LC_ALL = 0, 1, 2, 3, 4, 5, 6
CHAR_MAX = 127

class Error(ValueError):
    pass

def setlocale(category, locale=None):
    if locale in (None, "", "C", "POSIX", "C.UTF-8"):
        return "C"
    raise Error("unsupported locale setting")

def getlocale(category=LC_CTYPE):
    return (None, None)

def getdefaultlocale(envvars=()):
    return (None, None)

def getpreferredencoding(do_setlocale=True):
    return "utf-8"

def getencoding():
    return "utf-8"

def normalize(localename):
    return localename

def resetlocale(category=LC_ALL):
    pass

def localeconv():
    return {
        "int_curr_symbol": "", "currency_symbol": "", "mon_decimal_point": "", "mon_thousands_sep": "",
        "mon_grouping": [], "positive_sign": "", "negative_sign": "", "int_frac_digits": 127, "frac_digits": 127,
        "p_cs_precedes": 127, "p_sep_by_space": 127, "n_cs_precedes": 127, "n_sep_by_space": 127, "p_sign_posn": 127,
        "n_sign_posn": 127, "decimal_point": ".", "thousands_sep": "", "grouping": []}

def strcoll(a, b):
    return (a > b) - (a < b)

def strxfrm(string):
    return string

def format_string(f, val, grouping=False, monetary=False):
    return f % val

def currency(val, symbol=True, grouping=False, international=False):
    raise ValueError("Currency formatting is not possible using the 'C' locale.")

def str(val):
    return "%.12g" % val

def atof(string, func=float):
    return func(string)

def atoi(string):
    return int(string)

def delocalize(string):
    return string

def localize(string, grouping=False, monetary=False):
    return string
