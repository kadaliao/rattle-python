# Only the plain "C" locale

LC_CTYPE, LC_NUMERIC, LC_TIME, LC_COLLATE, LC_MONETARY, LC_MESSAGES, LC_ALL = 0, 1, 2, 3, 4, 5, 6
CHAR_MAX = 127

class Error(ValueError):
    __module__ = "locale"

def setlocale(category, locale=None, /):
    if not 0 <= category < 13:
        raise Error("unsupported locale setting" if locale else "invalid locale category")
    if locale in (None, "", "C", "POSIX", "C.UTF-8", "C.utf8"):
        return "C"
    if not isinstance(locale, str):
        raise TypeError(f"setlocale() argument 2 must be str or None, not {type(locale).__name__}")
    raise Error("unsupported locale setting")

def getencoding():
    return "utf-8"

def localeconv():
    return {
        "int_curr_symbol": "", "currency_symbol": "", "mon_decimal_point": "", "mon_thousands_sep": "",
        "mon_grouping": [], "positive_sign": "", "negative_sign": "", "int_frac_digits": 127, "frac_digits": 127,
        "p_cs_precedes": 127, "p_sep_by_space": 127, "n_cs_precedes": 127, "n_sep_by_space": 127, "p_sign_posn": 127,
        "n_sign_posn": 127, "decimal_point": ".", "thousands_sep": "", "grouping": []}

def strcoll(os1, os2, /):
    if "\0" in os1 or "\0" in os2:
        raise ValueError("embedded null character")
    return (os1 > os2) - (os1 < os2)

def strxfrm(string, /):
    if "\0" in string:
        raise ValueError("embedded null character")
    return string
