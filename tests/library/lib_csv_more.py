import csv, io, copy, pickle
def t(f, *a, **k):
    try: return f(*a, **k)
    except Exception as e: return type(e).__name__, str(e)
def rd(lines, **k): return t(lambda: list(csv.reader(lines, **k)))
def wr(*rows, **k):
    def go():
        f = io.StringIO(); w = csv.writer(f, **k)
        for r in rows: w.writerow(r)
        return f.getvalue()
    return t(go)
Q = range(6)
for k in ({}, {"escapechar": "\\"}, {"skipinitialspace": True}, {"delimiter": " ", "skipinitialspace": True}, {"doublequote": False, "escapechar": "\\"}, {"strict": True}, {"quoting": csv.QUOTE_NONE, "escapechar": "\\"}, {"quoting": csv.QUOTE_NONNUMERIC}, {"quoting": csv.QUOTE_STRINGS}, {"quoting": csv.QUOTE_NOTNULL}, {"quotechar": None}, {"delimiter": "\t", "quotechar": "'"}):
    for lines in (["a,b,c"], ["a,\"b,c\",d\n"], ["a, \"b\" ,c\r\n"], ["\"a\"\"b\",c"], ["\"a\"x,c"], ["\"a\nb\",c\n"], ["\"a\n", "b\",c\n"], ["\"abc"], ["a\\,b,c\\"], ["a\\\nb,c\n", "d"], [""], ["\n"], ["", "a"], [",", ",,\n"], ["a\nb"], ["a\r\n\r\n"], ["1,2.5,\"3\",,\"\""], [" a  b "], ["  ", "a  "], ["\"a\\\"b\",c"], ["'a\t'\tb"], ["x\"y\",z"]):
        print(rd(lines, **k), end=" ")
    print()
for k in ({}, {"escapechar": "\\"}, {"skipinitialspace": True}, {"delimiter": " ", "skipinitialspace": True}, {"doublequote": False, "escapechar": "\\"}, {"doublequote": False}, {"quoting": csv.QUOTE_NONE, "escapechar": "\\"}, {"quoting": csv.QUOTE_NONE}, {"quoting": csv.QUOTE_NONNUMERIC}, {"quoting": csv.QUOTE_STRINGS}, {"quoting": csv.QUOTE_NOTNULL}, {"quoting": csv.QUOTE_ALL}, {"lineterminator": "!"}):
    for row in (["a", "b,c", 'd"e'], ["a\nb", "\r"], [None], [""], ["", ""], [None, None], [1, 2.5, 3j, True], [" a", "b "], ["\\", "x\\y"], [], ("a", None, 1), "ab", ["!"], [b"x"]):
        print(wr(row, **k), end=" ")
    print()
print(wr(5), t(csv.writer, 5), t(csv.reader, 5), t(csv.reader, [], "nope"), rd([b"a"]), rd([1]), t(csv.field_size_limit, None), t(csv.field_size_limit, "a"), csv.field_size_limit(3), rd(["abcd"]), csv.field_size_limit(131072))
for k in ({"delimiter": ""}, {"delimiter": "ab"}, {"delimiter": 5}, {"delimiter": None}, {"escapechar": "ab"}, {"escapechar": b"a"}, {"quotechar": ""}, {"quotechar": 1}, {"quoting": 9}, {"quoting": "1"}, {"quoting": None}, {"quotechar": None, "quoting": 1}, {"lineterminator": 5}, {"lineterminator": None}, {"delimiter": "\n"}, {"quotechar": " ", "skipinitialspace": True}, {"escapechar": ","}, {"quotechar": ","}, {"escapechar": '"'}, {"lineterminator": "a,"}, {"foo": 1}):
    got = t(csv.reader, [], **k); print(k, got[0] if isinstance(got, tuple) else "ok")
r = csv.reader(["a"]); w = csv.writer(io.StringIO())
for o in (r, w):
    d = o.dialect; print(d.delimiter, d.quotechar, d.escapechar, d.quoting, d.lineterminator, d.strict, d.doublequote, d.skipinitialspace)
    for f in (lambda: setattr(o, "dialect", 1), lambda: delattr(o, "dialect"), lambda: setattr(d, "delimiter", ":"), lambda: delattr(d, "quoting")): print(t(f)[0], end=" ")
    print(t(copy.copy, d), t(pickle.dumps, d))
print(t(setattr, r, "line_num", 4)[0], r.line_num, next(r), r.line_num)
rows = [["\na", "b\nc", "d\n"], ["", "x\r\ny", '"']]
for q in (0, 1, 2, 4, 5):
    f = io.StringIO(newline=""); csv.writer(f, quoting=q).writerows(rows); f.seek(0); print(list(csv.reader(f, quoting=q)) == rows)
f = io.StringIO(); w = csv.DictWriter(f, ["a", "b"], restval="-", extrasaction="ignore"); w.writeheader(); w.writerow({"a": 1, "c": 2}); print(repr(f.getvalue())); f.seek(0); print(list(csv.DictReader(f)))
print(csv.Sniffer().sniff("a;b;c\n1;2;3\n").delimiter, csv.Sniffer().has_header("n,v\na,1\nb,2\n"))
