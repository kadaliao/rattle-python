import io, zipfile
buf = io.BytesIO()
with zipfile.ZipFile(buf, "w") as z:
    z.writestr("a.txt", "hello")
    z.writestr("d/b.txt", b"\x00\x01")
buf.seek(0)
with zipfile.ZipFile(buf) as z:
    print(z.namelist(), z.read("a.txt"), [i.file_size for i in z.infolist()], z.testzip())
    print(zipfile.Path(z, "d/").iterdir().__next__().name)
print(zipfile.is_zipfile(buf))
