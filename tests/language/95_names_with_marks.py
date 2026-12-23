# Names may have accents and vowel signs that combine with the letter before them.
नमस्ते = "hello"
變量 = 3


def 加(甲, 乙=2):
    return 甲 + 乙


class T:
    ä = 1
    蟒 = 3
    x󠄀 = 4
    __slots__ = ("क्षेत्र",)

    def __init__(self):
        self.क्षेत्र = 5


print(नमस्ते, 加(變量), 加(乙=1, 甲=1), T.ä, T.x󠄀, T().क्षेत्र)
print(getattr(T, "\xe4"), getattr(T, "\u87d2"), getattr(T, "x\U000e0100"))
print([s.isidentifier() for s in ("नमस्ते", "a\u0301", "\u0301a", "x\u200d", "é", "2a", "a·b", "")])
print(f"{नमस्ते!r} {變量:>3}", sorted(n for n in globals() if not n.isascii()))
exec("a\u0301b = 7\nprint(a\u0301b)")
