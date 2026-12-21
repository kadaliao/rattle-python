import sys
sys.stdout.buffer.write(b"abc\n")
with open("/tmp/claude-501/x_t.txt", "w", encoding="latin-1", newline="") as f:
    f.write("é\r\n")
with open("/tmp/claude-501/x_t.txt", "rb") as f:
    print(f.read())
    print(type(f).__name__)
with open("/tmp/claude-501/x_t.txt", encoding="latin-1") as f:
    print(f.read())
    print(type(f).__name__, f.closed)
print(f.closed)
