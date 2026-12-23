import locale

for name in ("c", "en", "ja_jp.euc", "sr_RS.UTF-8@latn", "en_US.utf8", "nothing_XX"):
    print(name, locale.normalize(name))
print(locale.setlocale(locale.LC_ALL, "C"), locale.getlocale(locale.LC_TIME), locale.localeconv()["decimal_point"])
print(locale.format_string("%d of %.2f", (1234567, 2.5), grouping=True), locale.atof("1.5"), locale.atoi("12"), locale.str(2.5))
print(sorted(["b", "a", "C"], key=locale.strxfrm), locale.strcoll("a", "b"))
try:
    locale.setlocale(locale.LC_ALL, "no_NO.such")
except locale.Error as e:
    print(e)
