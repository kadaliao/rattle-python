words = []
for i in range(200000):
    words.append(f"w{i % 37}")
text = " ".join(words)
parts = text.split(" ")
print(len(parts), parts[100])
s = ""
for i in range(300000):
    s += str(i % 10)
print(len(s), s.count("7"))
up = text.upper().replace("W", "x")
print(up[:30], f"{3.14159:.2f}", f"{42:>6}|")
