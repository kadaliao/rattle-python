s = "Hello, World"
print(s, len(s), s[0], s[-1], s[1:5], s[::-1], s[7:], s[:5])
print(s.upper(), s.lower(), s.replace("l", "L"), s.find("World"), s.find("x"), s.count("l"), s.count(""))
print("a,b,,c".split(","), "  a  b c ".split(), "-".join(["x", "y", "z"]), "".join([]) == "", "ab" * 3, 2 * "-")
print("  hi  ".strip() + "|", "  hi  ".lstrip() + "|", "  hi  ".rstrip() + "|", "xxhixx".strip("x"))
print(s.startswith("Hell"), s.endswith("d"), "World" in s, "world" in s, "z" not in s)
print("abc" < "abd", "abc" < "ab", "a" == "a", "a" != "b", "Z" < "a", "" < "a")
print("123".isdigit(), "12a".isdigit(), "abc".isalpha(), "ab1".isalnum(), " \t".isspace(), "AB".isupper(), "ab".islower())
print("5".zfill(3), "-5".zfill(4), "ab".ljust(4) + "|", "ab".rjust(4) + "|", "ab".center(5) + "|", "abc".center(6, "*"))
print(ord("a"), chr(98), ord("é"), chr(8364), str(12) + str(1.5) + str(True), repr("it's"), repr('a"b'), repr("a\nb"))
u = "héllo wörld"
print(u, len(u), u[1], u[-3], u[1:4], u.upper(), u.find("w"), u[::-1], list("né"))
count = 0
for c in s:
    if c in "aeiou":
        count += 1
    elif c == "l":
        count += 10
print(count)
out = ""
for i in range(5):
    out += str(i)
    out += ","
print(out)
copy = out
out += "end"
out += out
print(copy, out)
name = "Bob"
age = 42
pi = 3.14159
print(f"{name} is {age}, {age * 2:5d}|{pi:.2f}|{pi:8.3f}|{name:>5}|{name:<5}|{name:^7}|{age:05d}|{1234567:,}|{0.256:.1%}")
print(f"{age:x} {age:X} {age:b} {age:o} {age:+d} {pi:+.1f} {-pi:08.2f} {name!r} {{}} {name:.2} {1234567.891:,.2f} {age:*^8}")
print(f"{'nested'} {age > 40} {[1, 2]} {(1, 'a')} {age:.1f} {name + '!':>6}")
print("%d items, %s, %.3f, %5d|%-5d|%05d, 100%%" % (3, name, pi, 42, 42, 42))
print("%s" % name, "%5s|%-5s|" % (name, name), "%x" % 255, "%r" % name, "%8.3f" % pi)
print("{} and {}, {:.1f}".format(name, age, pi), "{0}{1}{0}".format("a", "b"), "{{}}".format())
print("tab\there", 'quote"s', "back\\slash", "null" + "\x41", "a" "b")
print("Ünïcode ✓ 你好", len("你好"))
words = "the quick brown fox".split()
print(" ".join([w[0].upper() + w[1:] for w in words]), " ".join(reversed(words)), sorted(words))
print("".join(sorted("hello")), max("hello"), min(words, key=len))
def shout(text, times):
    text += "!"
    return text * times
print(shout(name, 2), name)
n = 3
print(f"{n=} {n = } {n!r:>4} {n + 1=:05d} {n == 3} {n != 3} {n >= 3}", repr("é\x00\x7f\u200b\ufeff\u3000"))
