import unicodedata as u

for c in "aÅ가\u0301\u00bd٣漢\u200f, ":
    print(ascii(c), u.category(c), u.bidirectional(c), u.combining(c), u.east_asian_width(c), u.mirrored(c), c == "가" or u.decomposition(c),
          u.decimal(c, None), u.digit(c, None), u.numeric(c, None))
for text in ["Ångström", "e\u0301\u0323", "각가", "ﬁ①Ⅷ", "\u1e9b\u0323", "plain"]:
    print([ascii(u.normalize(form, text)) for form in ("NFC", "NFD", "NFKC", "NFKD")], u.is_normalized("NFC", text))
for bad in [lambda: u.decimal("a"), lambda: u.normalize("NFX", "é"), lambda: u.category("ab"), lambda: u.numeric("x")]:
    try:
        bad()
    except (ValueError, TypeError) as e:
        print(type(e).__name__, len(str(e)) > 5)
for text in ["bücher", "ドメイン", "", "abc", "Pročprostěnemluvíčesky", "他们为什么不说中文"]:
    coded = text.encode("punycode")
    print(coded, coded.decode("punycode") == text)
