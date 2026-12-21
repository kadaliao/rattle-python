import re

def show(name, pattern, texts, flags=0):
    p = re.compile(pattern, flags)
    print("==", name, p.groups, sorted(p.groupindex.items()))
    for s in texts:
        m = p.match(s)
        print(m and (m.span(), m.groups(), m.lastgroup, m.lastindex))
        print([(m.span(), m.groups(), m.lastindex) for m in p.finditer(s)])
        print(p.split(s))
        print(p.subn(b"<\\g<0>>" if isinstance(s, bytes) else "<\\g<0>>", s))
        m = p.fullmatch(s)
        print(m and m.span(), p.findall(s)[:5])

# tokenize
def group(*choices): return '(' + '|'.join(choices) + ')'
def any(*choices): return group(*choices) + '*'
def maybe(*choices): return group(*choices) + '?'

Whitespace = r'[ \f\t]*'
Comment = r'#[^\r\n]*'
Ignore = Whitespace + any(r'\\\r?\n' + Whitespace) + maybe(Comment)
Name = r'\w+'
Hexnumber = r'0[xX](?:_?[0-9a-fA-F])+'
Binnumber = r'0[bB](?:_?[01])+'
Octnumber = r'0[oO](?:_?[0-7])+'
Decnumber = r'(?:0(?:_?0)*|[1-9](?:_?[0-9])*)'
Intnumber = group(Hexnumber, Binnumber, Octnumber, Decnumber)
Exponent = r'[eE][-+]?[0-9](?:_?[0-9])*'
Pointfloat = group(r'[0-9](?:_?[0-9])*\.(?:[0-9](?:_?[0-9])*)?', r'\.[0-9](?:_?[0-9])*') + maybe(Exponent)
Expfloat = r'[0-9](?:_?[0-9])*' + Exponent
Floatnumber = group(Pointfloat, Expfloat)
Imagnumber = group(r'[0-9](?:_?[0-9])*[jJ]', Floatnumber + r'[jJ]')
Number = group(Imagnumber, Floatnumber, Intnumber)
prefixes = ['b', 'r', 'u', 'f', 'br', 'fr', 'rb', 'rf', 'B', 'R', 'U', 'F', 'Br', 'bR', 'BR', 'Fr', 'fR', 'FR', '']
StringPrefix = group(*prefixes)
Single = r"[^'\\]*(?:\\.[^'\\]*)*'"
Double = r'[^"\\]*(?:\\.[^"\\]*)*"'
Single3 = r"[^'\\]*(?:(?:\\.|'(?!''))[^'\\]*)*'''"
Double3 = r'[^"\\]*(?:(?:\\.|"(?!""))[^"\\]*)*"""'
Triple = group(StringPrefix + "'''", StringPrefix + '"""')
String = group(StringPrefix + r"'[^\n'\\]*(?:\\.[^\n'\\]*)*'", StringPrefix + r'"[^\n"\\]*(?:\\.[^\n"\\]*)*"')
OPS = ['!=', '%', '%=', '&', '&=', '(', ')', '*', '**', '**=', '*=', '+', '+=', ',', '-', '-=', '->', '.', '...', '/', '//',
    '//=', '/=', ':', ':=', ';', '<', '<<', '<<=', '<=', '=', '==', '>', '>=', '>>', '>>=', '@', '@=', '[', ']', '^', '^=',
    '{', '|', '|=', '}', '~']
Special = group(*[re.escape(x) for x in sorted(OPS, reverse=True)])
Funny = group(r'\r?\n', Special)
ContStr = group(StringPrefix + r"'[^\n'\\]*(?:\\.[^\n'\\]*)*" + group("'", r'\\\r?\n'),
    StringPrefix + r'"[^\n"\\]*(?:\\.[^\n"\\]*)*' + group('"', r'\\\r?\n'))
PseudoExtras = group(r'\\\r?\n|\Z', Comment, Triple)
PseudoToken = Whitespace + group(PseudoExtras, Number, Funny, ContStr, Name)

def tokenize(source):
    pseudo = re.compile(PseudoToken)
    out = []
    for line in source.splitlines(keepends=True):
        pos = 0
        while pos < len(line):
            m = pseudo.match(line, pos)
            if not m:
                out.append(("?", line[pos]))
                pos += 1
                continue
            start, end = m.span(1)
            pos = end
            if start == end:
                break
            out.append(line[start:end])
    return out

print(len(PseudoToken))
print(tokenize('''def f(a, *b, c=1_000.5e-3j) -> int:  # comment
    x = a @ b ** 2 // 3 >= 0xFF_FF and "str\\"ing" != rb'bytes\\'' or .5
    y: list[int] = [1, 0b10, 0o17, 00, 10j, 1e10]; z := 3 ... \\
    if x <<= 2: """triple""" $ ` привет = 'мир'
    print(f"{x!r:>{width}}", 'unclosed)
'''))
show("number", Number, ["0x1F", "1_0", "1.5e3j", ".5", "1e5", "07", "abc 12 3.4"])
show("triple", Double3, ['abc"d""e"""', 'x\\"""y"""', '""'])

# json
show("json number", r'(-?(?:0|[1-9][0-9]*))(\.[0-9]+)?([eE][-+]?[0-9]+)?', ["-12.5e+3,", "0123", "1.", "-", "1e5 2E-7"],
    re.VERBOSE | re.MULTILINE | re.DOTALL)
show("json chunk", r'(.*?)(["\\\x00-\x1f])', ['abc"def', 'a\\nb"', 'none', '"', 'ünïcödé\n"'], re.VERBOSE | re.MULTILINE | re.DOTALL)
show("json escape", r'([\\"]|[^\ -~])', ['abc "q" \\ é \x7f', ""])
show("json space", r'[ \t\n\r]*', ["  \n x", "x"], re.VERBOSE | re.MULTILINE | re.DOTALL)

# string.Template
delim, name = re.escape("$"), r'(?a:[_a-z][_a-z0-9]*)'
Template = fr"""
    {delim}(?:
      (?P<escaped>{delim})  |   # Escape sequence of two delimiters
      (?P<named>{name})       |   # delimiter and a Python identifier
      {{(?P<braced>{name})}} |   # delimiter and a braced identifier
      (?P<invalid>)             # Other ill-formed delimiter exprs
    )
    """
show("Template", Template, ["$who likes ${what} for $$5 $", "Name $NAME_1 ${bad} ${1} $é", "none"], re.IGNORECASE | re.VERBOSE)
values = {"who": "tim", "what": "kung pao"}
def convert(m):
    named = m.group('named') or m.group('braced')
    if named is not None:
        return str(values.get(named, m.group()))
    if m.group('escaped') is not None:
        return "$"
    if m.group('invalid') is not None:
        return "!" + str(m.start('invalid'))
    raise ValueError("Unrecognized named group in pattern", m.re.pattern)
print(re.compile(Template, re.I | re.X).sub(convert, "$who likes ${what} for $$5 and $other, $ 1"))

# textwrap
word_punct = r'[\w!"\'&.,?]'
letter = r'[^\d\W]'
whitespace = r'[%s]' % re.escape('\t\n\x0b\x0c\r ')
nowhitespace = '[^' + whitespace[1:]
wordsep = r'''
        ( # any whitespace
          %(ws)s+
        | # em-dash between words
          (?<=%(wp)s) -{2,} (?=\w)
        | # word, possibly hyphenated
          %(nws)s+? (?:
            # hyphenated word
              -(?: (?<=%(lt)s{2}-) | (?<=%(lt)s-%(lt)s-))
              (?= %(lt)s -? %(lt)s)
            | # end of word
              (?=%(ws)s|\Z)
            | # em-dash
              (?<=%(wp)s) (?=-{2,}\w)
            )
        )''' % {'wp': word_punct, 'lt': letter, 'ws': whitespace, 'nws': nowhitespace}
show("wordsep", wordsep, ["Hello there -- you goof-ball, use the -b option!", "a--b well-known e-mail x-y-z  --  end-", "два-три слова"], re.VERBOSE)
show("wordsep simple", r'(%s+)' % whitespace, ["a b  c\n", ""])
show("sentence end", r'[%s][\.\!\?][\"\']?\Z' % "a-z", ["end.", 'end."', "End", "x!'"])
show("dedent", r'(^[ \t]*)(?:[^ \t\n])', ["  a\n    b\n\n\tc", "x"], re.MULTILINE)
show("blank", r'^[ \t]+$', ["  \n a \n\t\t\nb", ""], re.MULTILINE)

# logging
show("percent", r'%\(\w+\)[#0+ -]*(\*|\d+)?(\.(\*|\d+))?[diouxefgcrsa%]', ["%(asctime)s %(levelname)-8s %(x)05.2f %(bad)", "%s"], re.I)
show("fmt spec", r'^(.?[<=>^])?[+ -]?#?0?(\d+|{\w+})?[,_]?(\.(\d+|{\w+}))?[bcdefgnosx%]?$', ["<10", "*^20.5f", "{w}.{p}s", "10,", "bad!"], re.I)
show("field spec", r'^(\d+|\w+)(\.\w+|\[[^]]+\])*$', ["name", "0.a[1].b", "a[", "x[k]y"])

# argparse
show("negative", r'^-(?:\d+(?:_\d+)*(?:\.\d+(?:_\d+)*)?|\.\d+(?:_\d+)*)$', ["-1", "-1.5", "-.5", "-x", "--1", "-1_000.2\n"])
show("usage", r'\(.*?\)+(?=\s|$)|\[.*?\]+(?=\s|$)|\S+', ["prog [-h] [--foo FOO] (a | b) file [file ...]", "[[x]] (y)z"])
show("groups", r'(?<!\w)[^\w\s]*', ["--a b", "x-y"])

# email
show("ecre", r'''
  =\?                   # literal =?
  (?P<charset>[^?]*?)   # non-greedy up to the next ? is the charset
  \?                    # literal ?
  (?P<encoding>[qQbB])  # either a "q" or a "b", case insensitive
  \?                    # literal ?
  (?P<encoded>.*?)      # non-greedy up to the next ?= is the encoded string
  \?=                   # literal ?=
  ''', ["=?utf-8?q?caf=C3=A9?= and =?iso-8859-1?B?Zm9v?=", "=?x?y?z?="], re.VERBOSE | re.MULTILINE)
show("fcre", r'[\041-\176]+:$', ["Subject:", "Sub ject:"])
show("nlcre", r'\r\n|\r|\n', ["a\r\nb\rc\n", ""])
show("header", r'^(From |[\041-\071\073-\176]*:|[\t ])', ["From x", "Key: v", " cont", "bad"])
show("quopri", r'=[a-fA-F0-9]{2}', ["=C3=A9 = =x", "a"], re.ASCII)
show("rfc2047", r'''(?ix)
   =\?            # literal =?
   [^?]*          # charset
   \?             # literal ?
   [qQbB]         # literal 'q' or 'b', case insensitive
   \?             # literal ?
  .*?             # encoded word
  \?=             # literal ?=
''', ["x =?a?q?b?= y =?A?B?C?=", "=?"])

# fractions, decimal, datetime
show("fraction", r"""
    \A\s*                                  # optional whitespace at the start,
    (?P<sign>[-+]?)                        # an optional sign, then
    (?=\d|\.\d)                            # lookahead for digit or .digit
    (?P<num>\d*|\d+(_\d+)*)                # numerator (possibly empty)
    (?:                                    # followed by
       (?:\s*/\s*(?P<denom>\d+(_\d+)*))?   # an optional denominator
    |                                      # or
       (?:\.(?P<decimal>\d*|\d+(_\d+)*))?  # an optional fractional part
       (?:E(?P<exp>[-+]?\d+(_\d+)*))?      # and optional exponent
    )
    \s*\Z                                  # and optional whitespace to finish
""", [" -3/4 ", "1_000.5e-2", ".5", "3 / 7", "/3", "1/"], re.VERBOSE | re.IGNORECASE)
show("decimal", r"""        # A numeric string consists of:
    (?P<sign>[-+])?              # an optional sign, followed by either...
    (
        (?=\d|\.\d)              # ...a number (with at least one digit)
        (?P<int>\d*)             # having a (possibly empty) integer part
        (\.(?P<frac>\d*))?       # followed by an optional fractional part
        (E(?P<exp>[-+]?\d+))?    # followed by an optional exponent, or...
    |
        Inf(inity)?              # ...an infinity, or...
    |
        (?P<signal>s)?           # ...an (optionally signaling)
        NaN                      # NaN
        (?P<diag>\d*)            # with (possibly empty) diagnostic info.
    )
    \Z
""", ["-1.5E+3", "Infinity", "sNaN12", ".5", ".", "nan"], re.VERBOSE | re.IGNORECASE)

# html.parser and others
show("tagfind", r'([a-zA-Z][^\t\n\r\f />]*)(?:[\t\n\r\f ]|/(?!>))*', ["a href='x'", "br/>", "img / src"])
show("attrfind", r'''((?<=[\'"\t\n\r\f />])[^\t\n\r\f />][^\t\n\r\f /=>]*)(= *(\'[^\']*\'|"[^"]*"|(?![\'"])[^>\t\n\r\f ]*))?(?:[\t\n\r\f ]|/(?!>))*''',
    [" href='a b' id=x checked class=\"q\">", "'a=b"])
show("charref", r'&(#[0-9]+;?|#[xX][0-9a-fA-F]+;?|[^\t\n\f <&#;]{1,32};?)', ["&amp; &#65; &#x41 &bogus&", "x"])
show("percent locale", r'%(?:\((?P<key>.*?)\))?(?P<modifiers>[-#0-9 +*.hlL]*?)[eEfFgGdiouxXcrs%]', ["%d %(a)s %5.2f %%", "%"])
show("shlex", r'[^\w@%+=:,./-]', ["safe/path.txt", "has space$", "é"], re.ASCII)
show("glob", r'([*?[])', ["a*b?[c]", "plain"])
show("cookie", r"""
    \s*                            # Optional whitespace at start of cookie
    (?P<key>                       # Start of group 'key'
    [\w\d!#%&'~_`><@,:/\$\*\+\-\.\^\|\)\(\?\}\{\=]+?   # Any word of at least one letter
    )                              # End of group 'key'
    (                              # Optional group: there may not be a value.
    \s*=\s*                          # Equal Sign
    (?P<val>                         # Start of group 'val'
    "(?:[^\\"]|\\.)*"                  # Any double-quoted string
    |                                  # or
    \w{3},\s[\w\d\s-]{9,11}\s[\d:]{8}\sGMT  # Special case for "expires" attr
    |                                  # or
    [\w\d!#%&'~_`><@,:/\$\*\+\-\.\^\|\)\(\?\}\{\=\[\]]*      # Any word or empty string
    )                                # End of group 'val'
    )?                             # End of optional value group
    \s*                            # Any number of spaces.
    (\s+|;|$)                      # Ending either at space, semicolon, or EOS.
    """, ['a=b; c="d;e"; expires=Wed, 21-Oct-2015 07:28:00 GMT', "novalue; x=1"], re.ASCII | re.VERBOSE)
show("section", r"\[(?P<header>.+)\]", ["[a]b]", "[]"])
show("option", r"(?P<option>.*?)\s*(?:(?P<vi>=|:)\s*(?P<value>.*))$", ["key = value", "k: v=1", "bare"])
show("url scheme", r'^(([^:/?#]+):)?(//([^/?#]*))?([^?#]*)(\?([^#]*))?(#(.*))?', ["http://a.b/c?d=e#f", "x", ""])
show("uuid", r'[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}', ["12345678-1234-5678-1234-567812345678", "1234"], re.I)
show("version", r'^(\d+) \. (\d+) (\. (\d+))? ([ab](\d+))?$', ["1.5.2b2", "2.0", "x"], re.VERBOSE | re.ASCII)
show("bytes", rb'(?P<head>[A-Z]+) (\S+) HTTP/(\d)\.(\d)\r\n', [b"GET /x HTTP/1.1\r\nHost: a\r\n", b"\xff\xfe"])
