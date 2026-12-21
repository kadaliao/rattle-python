import binascii
import random
def go(s):
    for m in (False, True):
        try:
            r = binascii.a2b_base64(s, strict_mode=m)
        except Exception as e:
            r = e
        print(s, m, r)
for s in ["ab=", "ab=c", "ab=c=", "ab=cd", "abcd=", "abcd==", "abcd=ef=", "ab==cd", "ab===", "abc==", "ab==ab==", "a=bc", "a===", "a=b=c=d", "ab=c=d", "abc=d", "abc=defg", "=ab=", "a==", "a=", "ab==c", "ab==cdef", "ab=\n=", "ab=\n=\n", "abc=!", "ab=!=", "abcd====", "abcd=!", "ab==\n"]:
    go(s)
r = random.Random(1)
for i in range(20000):
    go("".join([r.choice("abC1/+==!") for _ in range(r.randrange(12))]))
