def t(f, *a):
    try: return f(*a)
    except UnicodeError as e: return (e.encoding, e.start, e.end, e.reason)
for n in ("euc_jp", "shift_jis", "cp932", "big5", "cp950", "gb18030"):
    for a in range(128, 256):
        print(n, a, [ascii(t(bytes([a, b]).decode, n)) for b in range(0, 256)])
