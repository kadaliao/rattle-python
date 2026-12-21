# Building, splitting and scanning text.
def build(n):
    words = []
    for i in range(n):
        words.append(f"w{i % 37}")
    return " ".join(words)

def vowels(text):
    count = 0
    for c in text:
        if c in "aeiou":
            count += 1
    return count

def digits(n):
    out = ""
    for i in range(n):
        out += str(i % 10)
    return out

text = build(300000)
parts = text.split(" ")
s = digits(1000000)
print(len(parts), parts[100], len(s), s.count("7"), vowels(text + s))
print(text.upper().replace("W", "x")[:30])
