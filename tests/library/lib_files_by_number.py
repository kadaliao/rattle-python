# Files that os.open() made, the names of files, and what os says and changes about them
import io, os, tempfile

b = io.BytesIO(b"abc")
b.close = lambda: "not closed"
print(b.close())
print(b.read(), b.closed)

with tempfile.TemporaryDirectory() as d:
    p = os.path.join(d, "x")
    with open(p, "wb") as f:
        f.write(b"1234567")
    f = open(p, "rb+")
    print(f.name == p, f.read(2))
    f.seek(0)
    os.close(os.open(p, os.O_WRONLY | os.O_TRUNC))
    f.write(b"z")
    f.close()
    with open(p, "rb") as f:
        print(f.read())
    with open(os.fsencode(p)) as f:
        print(type(f.name), f.name == os.fsencode(p))
    fd = os.open(p, os.O_RDWR)
    print(os.pwrite(fd, b"hello", 1), os.pread(fd, 3, 2), os.pwritev(fd, [b"a", b"bc"], 6), os.lseek(fd, 0, os.SEEK_CUR))
    parts = [bytearray(2), bytearray(4)]
    print(os.preadv(fd, parts, 0), parts)
    with os.fdopen(fd, "rb+") as g:
        print(g.name == fd, os.pread(fd, 1, 0), g.fileno() == fd, g.read())
    try:
        os.pread(fd, 1, 0)
    except OSError as e:
        print(e)
    os.utime(p, (5, 7.5))
    s = os.stat(p)
    print(s.st_atime, s.st_mtime, s.st_blksize > 0, s.st_blocks >= 0, s.st_rdev)
    os.chown(p, -1, -1)
    os.lchown(p, -1, -1)
    os.utime(d, ns=(1000, 2000))
    print(os.stat(d).st_mtime_ns)
    try:
        os.utime(p, (1, 2), ns=(1, 2))
    except ValueError as e:
        print(e)
    try:
        os.chown(os.path.join(d, "none"), 1, 1)
    except OSError as e:
        print(type(e).__name__, e.filename == os.path.join(d, "none"))
    device = os.makedev(8, 1)
    print(os.major(device), os.minor(device))
