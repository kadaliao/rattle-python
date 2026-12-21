def formatter_field_name_split(name, /):
    end = 0
    while end < len(name) and name[end] not in ".[":
        end += 1
    first, rest = name[:end], name[end:]
    if first.isdecimal():
        first = int(first)
    return first, _parts(rest)

def _parts(rest):
    i = 0
    while i < len(rest):
        if rest[i] == ".":
            j = i + 1
            while j < len(rest) and rest[j] not in ".[":
                j += 1
            if j == i + 1:
                raise ValueError("Empty attribute in format string")
            yield True, rest[i + 1:j]
            i = j
        elif rest[i] == "[":
            j = rest.find("]", i)
            if j < 0:
                raise ValueError("Missing ']' in format string")
            key = rest[i + 1:j]
            if not key:
                raise ValueError("Empty attribute in format string")
            yield False, int(key) if key.isdecimal() else key
            i = j + 1
        else:
            raise ValueError("Only '.' or '[' may follow ']' in format field specifier")

def formatter_parser(text, /):
    i, n = 0, len(text)
    literal = ""
    while i < n:
        c = text[i]
        if c == "{" or c == "}":
            if i + 1 < n and text[i + 1] == c:
                yield literal + c, None, None, None
                literal = ""
                i += 2
                continue
            if c == "}":
                raise ValueError("Single '}' encountered in format string")
            depth = 1
            j = i + 1
            inside = 0
            while j < n and depth:
                if text[j] == "[" and depth == 1:
                    inside = 1
                elif text[j] == "]":
                    inside = 0
                elif text[j] == "{":
                    depth += 1
                elif text[j] == "}":
                    depth -= 1
                j += 1
            if depth:
                raise ValueError("expected '}' before end of string" if i + 1 < n else "Single '{' encountered in format string")
            field = text[i + 1:j - 1]
            conversion = None
            spec = ""
            k = 0
            bracket = False
            while k < len(field) and (bracket or field[k] not in "!:"):
                if field[k] == "[":
                    bracket = True
                elif field[k] == "]":
                    bracket = False
                k += 1
            name = field[:k]
            if k < len(field) and field[k] == "!":
                if k + 1 >= len(field):
                    raise ValueError("end of string while looking for conversion specifier")
                conversion = field[k + 1]
                k += 2
                if k < len(field) and field[k] != ":":
                    raise ValueError("expected ':' after conversion specifier")
            if k < len(field):
                spec = field[k + 1:]
            yield literal, name, spec, conversion
            literal = ""
            i = j
        else:
            j = i
            while j < n and text[j] not in "{}":
                j += 1
            literal = text[i:j]
            i = j
    if literal:
        yield literal, None, None, None
