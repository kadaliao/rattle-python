s = "Hello, World"
print(len(s), s.upper(), s.lower())
print(s[0], s[-1], s[0:5], s[7:], s[:5], s[::2], s[::-1])
print("  pad  ".strip() + "|", "  pad  ".lstrip() + "|", "  pad  ".rstrip() + "|")
print("a,b,c".split(","), "one two  three".split())
print("-".join(["x", "y", "z"]), "".join(["a", "b"]))
print(s.replace("l", "L"), s.startswith("Hello"), s.endswith("x"))
print(s.find("World"), s.find("zzz"), s.count("l"))
print("123".isdigit(), "12a".isdigit(), "abc".isalpha(), "ab1".isalpha())
print("ab" * 3, "a" + "b", "ell" in s, "xyz" not in s)
print(ord("A"), chr(97), chr(ord("a") + 1))
for ch in "abc":
    print(ch, end=" ")
print()
name = "Ada"
n = 3
pi = 3.14159
print(f"{name} has {n} items, pi={pi:.2f}, sum={n + 1}")
print(f"{name.upper()}{n * 2}", f"plain", f"{s[0:5]}!")
print(repr("hi"), str(42), str(2.5), str(True), str(None))
print("a" < "b", "abc" == "abc", "abc" != "abd", "apple" < "banana")
print("x", "y", "z", sep="-")
print("no newline", end="")
print("!")
print(1, 2, 3, sep=", ", end=".\n")
words = "the quick brown fox".split(" ")
caps = []
for w in words:
    caps.append(w[0].upper() + w[1:])
print(" ".join(caps))
print("line1\nline2\ttab")
print('single "quoted" text', "it's")
print(len(""), "abc"[1:2], "abcdef"[1:5:2], "abcdef"[-3:], "abcdef"[:-2])
total = ""
for i in range(5):
    total += str(i)
print(total, len(total), int(total) + 1)

def is_palindrome(text):
    cleaned = ""
    for c in text.lower():
        if c.isalpha():
            cleaned += c
    return cleaned == cleaned[::-1]

print(is_palindrome("A man, a plan, a canal: Panama"), is_palindrome("hello"))

def caesar(text, shift):
    out = ""
    for c in text:
        if c.isalpha():
            base = ord("a")
            out += chr((ord(c) - base + shift) % 26 + base)
        else:
            out += c
    return out

enc = caesar("hello world", 3)
print(enc, caesar(enc, -3))
