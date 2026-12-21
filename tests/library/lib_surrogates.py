# Halves of surrogate pairs in texts
s = "a\udc80b\ud83d"
print(repr(s), len(s), ord(s[1]), chr(0xdfff) == "\udfff", ascii(s))
for errors in ["strict", "surrogateescape", "surrogatepass", "ignore", "replace", "backslashreplace"]:
    try:
        print(errors, s.encode("utf-8", errors))
    except UnicodeEncodeError as e:
        print(errors, e, e.start, e.end, e.reason)
raw = b"caf\xe9 \xff ok \xf0\x9f\x98\x80"
text = raw.decode("utf-8", "surrogateescape")
print(ascii(text), text.encode("utf-8", "surrogateescape") == raw)
print(ascii(b"\xe9t\xe9".decode("ascii", "surrogateescape")), b"\xe9t\xe9".decode("ascii", "surrogateescape").encode("ascii", "surrogateescape"))
try:
    "\xe9".encode("ascii", "surrogateescape")
except UnicodeEncodeError as e:
    print(e)
print(b"\xed\xa0\xbd".decode("utf-8", "surrogatepass") == "\ud83d")
try:
    b"\xed\xa0\xbd".decode("utf-8")
except UnicodeDecodeError as e:
    print(e)
import json, re
print(json.dumps(s), ascii(json.loads('"x\\ud83d y \\ud83d\\ude00"')))
print(re.findall("[\ud800-\udfff]", s) == ["\udc80", "\ud83d"], bool(re.search("[\udc80-\udcff]", "plain é 😀")))
print("\udc80" in s, s.index("\udc80"), s.replace("\udc80", "-")[:3], s.isprintable(), "😀".isprintable())
import os
print(os.fsencode(text) == raw, os.fsdecode(raw) == text)
import tempfile
with tempfile.TemporaryDirectory() as folder:
    name = os.path.join(folder, "raw.txt")
    with open(name, "wb") as file:
        file.write(b"line \xff one\nline two\n")
    with open(name, errors="surrogateescape") as file:
        lines = file.readlines()
    print(ascii(lines))
    with open(name, "w", errors="surrogateescape") as file:
        file.writelines(reversed(lines))
    with open(name, "rb") as file:
        print(file.read())
    try:
        with open(name, "w", encoding="utf-8") as file:
            file.write(lines[0])
    except UnicodeEncodeError as e:
        print(e)
from email.header import Header, decode_header
from email.mime.text import MIMEText
print(MIMEText("héllo", "plain", "utf-8").as_string())
print(Header("Grüße", "utf-8").encode(), decode_header("=?utf-8?b?R3LDvMOfZQ==?="))

class Bag(dict):
    pass

class Row(list):
    pass

print(Bag[str, int], Row[int], Bag[str, int]({"a": 1}))
