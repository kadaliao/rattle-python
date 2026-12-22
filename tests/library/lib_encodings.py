import encodings.idna, encodings
print(encodings.normalize_encoding("UTF-8 sig"), encodings.idna.ToASCII("bücher"), encodings.idna.ToUnicode(b"xn--bcher-kva"), "bücher.de".encode("idna"))
