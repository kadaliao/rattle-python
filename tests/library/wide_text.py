# Places in long texts that are not ASCII
import random
rng = random.Random(5)
letters = "ab é漢😀\n"
for size in (10, 23, 64, 65, 128, 1000):
    s = "".join(rng.choice(letters) for _ in range(size))
    chars = list(s)
    assert len(s) == size == len(chars)
    for _ in range(300):
        i = rng.randrange(-size, size)
        j = rng.randrange(-size - 3, size + 3)
        k = rng.randrange(-size - 3, size + 3)
        assert s[i] == chars[i]
        assert s[j:k] == "".join(chars[j:k]), (j, k)
        assert s[j:] == "".join(chars[j:]) and s[:k] == "".join(chars[:k])
        assert s[j:k:2] == "".join(chars[j:k:2])
        c = rng.choice(letters)
        if i >= 0:
            assert s.startswith(c, i) == (chars[i] == c)
            want = next((n for n in range(i, size) if chars[n] == c), -1)
            assert s.find(c, i) == want, (c, i)
            want = next((n for n in range(size - 1, i - 1, -1) if chars[n] == c), -1)
            assert s.rfind(c, i) == want
            assert s.count(c, i) == chars[i:].count(c)
    for bad in (size, -size - 1):
        try:
            s[bad]
            print("no error")
        except IndexError as e:
            print(e)
t = "é" * 50
for i in range(200):
    t += "xé"
    assert len(t) == 52 + 2 * i and t[-1] == "é" and t[-2] == "x" and t[49 + i] in "xé"
print(len(t), t.index("x"), t.rindex("x"), t[448:], repr(t[449:]))
