# Domain names as IDNA 2003 has them, for names whose labels are ASCII or need only punycode.

import codecs

ace_prefix = b"xn--"
sace_prefix = "xn--"


def nameprep(label):
    return label.lower()


def ToASCII(label):
    try:
        out = label.encode("ascii")
    except UnicodeError:
        out = ace_prefix + nameprep(label).encode("punycode")
    if not 0 < len(out) < 64:
        raise UnicodeError("label empty or too long")
    return out


def ToUnicode(label):
    if isinstance(label, str):
        label = label.encode("ascii")
    if not label.lower().startswith(ace_prefix):
        return label.decode("ascii")
    return label[len(ace_prefix):].decode("punycode")


class Codec(codecs.Codec):
    def encode(self, input, errors="strict"):
        return codecs.encode(input, "idna", errors), len(input)

    def decode(self, input, errors="strict"):
        return codecs.decode(input, "idna", errors), len(input)


def getregentry():
    return codecs.lookup("idna")
