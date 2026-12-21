for f in (lambda: b"a\xff".decode(), lambda: "aé".encode("ascii"), lambda: b"\xe9".decode("ascii"), lambda: "a€".encode("latin-1"), lambda: b"a\xc3".decode("utf-8")):
    try: f()
    except UnicodeError as e: print(e, e.args, e.encoding, e.object, e.start, e.end, e.reason)
e = UnicodeDecodeError("utf-8", b"\xff", 0, 1, "bad"); print(e, e.start, repr(e))
e = UnicodeEncodeError("ascii", "éé", 0, 2, "bad"); print(e)
s = "aé€😀\\u"
for enc in ("utf-32", "utf-32-le", "utf-32-be", "utf-16", "utf-8-sig", "unicode_escape"):
    b = s.encode(enc); print(enc, b, b.decode(enc) == s)
print("€é“”".encode("cp1252"), b"\x80\x93\xe9".decode("cp1252"), b"\\n\\x41\\u20ac\\101".decode("unicode_escape"), b"\\u20ac\\n".decode("raw_unicode_escape"))
print("é€".encode("ascii", "xmlcharrefreplace"), "é€😀".encode("ascii", "backslashreplace"), "é".encode("ascii", "replace"), "aé".encode("ascii", "ignore"), b"a\xff".decode("ascii", "backslashreplace"), b"\xffa".decode("utf-8", "ignore"))
print("abc".encode("idna"), b"\xd0\xcf".decode("koi8-r"), "Привет".encode("cp1251"), "é".encode("cp437"), b"\xa4".decode("iso8859-15"))
