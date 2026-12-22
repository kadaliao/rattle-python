import io, tokenize, token
src = '''import os  # comment
def f(a, b=1, *c, **d):
    """doc
    string"""
    if a >= b and (c or
                   d):
        return a ** 2 + 0x1F - 1.5e3j
    x = [1, 2,
         3]
    s = 'it\\'s' + r"raw" + b'\\x00'
    return x[...] @ y
class K: pass
'''
for t in tokenize.generate_tokens(io.StringIO(src).readline):
    print(token.tok_name[t.type], repr(t.string), t.start, t.end, token.tok_name[t.exact_type])
for t in tokenize.tokenize(io.BytesIO(b"x = 1\nif x:\n    y = 2\n").readline):
    print(token.tok_name[t.type], repr(t.string), t.start, t.end)
print(tokenize.untokenize(tokenize.generate_tokens(io.StringIO("a = (1,\n  2)\n").readline)))
try:
    list(tokenize.generate_tokens(io.StringIO("s = '''abc\n").readline))
except tokenize.TokenError as e:
    print("TokenError", e.args[0])
