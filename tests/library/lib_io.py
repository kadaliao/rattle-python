import sys
sys.stdout.buffer.write(b"abc\n")
with open("/tmp/rattle-python-test.txt", "w", encoding="latin-1", newline="") as f:
    f.write("é\r\n")
with open("/tmp/rattle-python-test.txt", "rb") as f:
    print(f.read())
    print(type(f).__name__)
with open("/tmp/rattle-python-test.txt", encoding="latin-1") as f:
    print(f.read())
    print(type(f).__name__, f.closed)
print(f.closed)
