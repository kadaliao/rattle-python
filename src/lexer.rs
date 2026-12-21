// Turns Python source into tokens, with INDENT and DEDENT for the layout.

#[derive(Clone, PartialEq)]
pub enum Tok {
    Name(String),
    Int(i64),
    Float(f64),
    Str(String),
    FStr(String),
    Op(String),
    Newline,
    Indent,
    Dedent,
    Eof,
}

#[derive(Clone)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn hex_digit(c: char) -> Option<u32> {
    let v = c as u32;
    if c >= '0' && c <= '9' {
        Some(v - '0' as u32)
    } else if c >= 'a' && c <= 'f' {
        Some(v - 'a' as u32 + 10)
    } else if c >= 'A' && c <= 'F' {
        Some(v - 'A' as u32 + 10)
    } else {
        None
    }
}

fn is_str_prefix(s: &str) -> bool {
    if s.len() > 2 {
        return false;
    }
    for c in s.chars() {
        if !(c == 'r' || c == 'R' || c == 'b' || c == 'B' || c == 'f' || c == 'F' || c == 'u' || c == 'U') {
            return false;
        }
    }
    true
}

// Reads a string literal that starts at `start`. Returns its text, the position after it and
// the number of newlines inside it.
fn read_string(chars: &Vec<char>, start: usize, raw: bool, line: usize) -> Result<(String, usize, usize), String> {
    let n = chars.len();
    let q = chars[start];
    let mut pos = start + 1;
    let mut triple = false;
    if pos + 1 < n && chars[pos] == q && chars[pos + 1] == q {
        triple = true;
        pos += 2;
    }
    let mut s = String::new();
    let mut newlines = 0usize;
    loop {
        if pos >= n {
            return Err(format!("line {}: unterminated string literal", line));
        }
        let c = chars[pos];
        if c == q {
            if !triple {
                pos += 1;
                break;
            }
            if pos + 2 < n && chars[pos + 1] == q && chars[pos + 2] == q {
                pos += 3;
                break;
            }
            s.push(c);
            pos += 1;
            continue;
        }
        if c == '\n' {
            if !triple {
                return Err(format!("line {}: unterminated string literal", line));
            }
            newlines += 1;
            s.push(c);
            pos += 1;
            continue;
        }
        if c == '\\' && pos + 1 < n {
            let d = chars[pos + 1];
            if raw {
                s.push('\\');
                s.push(d);
                if d == '\n' {
                    newlines += 1;
                }
                pos += 2;
                continue;
            }
            pos += 2;
            match d {
                'n' => s.push('\n'),
                't' => s.push('\t'),
                'r' => s.push('\r'),
                '0' => s.push('\0'),
                '\\' => s.push('\\'),
                '\'' => s.push('\''),
                '"' => s.push('"'),
                'a' => s.push('\u{7}'),
                'b' => s.push('\u{8}'),
                '\n' => {
                    newlines += 1;
                }
                'x' | 'u' => {
                    let count = if d == 'x' { 2 } else { 4 };
                    let mut v: u32 = 0;
                    let mut k = 0;
                    while k < count && pos < n {
                        match hex_digit(chars[pos]) {
                            Some(dv) => {
                                v = v * 16 + dv;
                                pos += 1;
                            }
                            None => break,
                        }
                        k += 1;
                    }
                    match char::from_u32(v) {
                        Some(ch) => s.push(ch),
                        None => {}
                    }
                }
                _ => {
                    s.push('\\');
                    s.push(d);
                }
            }
            continue;
        }
        s.push(c);
        pos += 1;
    }
    Ok((s, pos, newlines))
}

fn is_op3(a: char, b: char, c: char) -> bool {
    (a == '*' && b == '*' && c == '=')
        || (a == '/' && b == '/' && c == '=')
        || (a == '>' && b == '>' && c == '=')
        || (a == '<' && b == '<' && c == '=')
        || (a == '.' && b == '.' && c == '.')
}

fn is_op2(a: char, b: char) -> bool {
    if b == '=' {
        return a == '=' || a == '!' || a == '<' || a == '>' || a == '+' || a == '-' || a == '*' || a == '/'
            || a == '%' || a == '&' || a == '|' || a == '^' || a == ':';
    }
    (a == '*' && b == '*') || (a == '/' && b == '/') || (a == '-' && b == '>') || (a == '<' && b == '<')
        || (a == '>' && b == '>')
}

fn is_op1(c: char) -> bool {
    c == '+' || c == '-' || c == '*' || c == '/' || c == '%' || c == '<' || c == '>' || c == '=' || c == '('
        || c == ')' || c == '[' || c == ']' || c == '{' || c == '}' || c == ',' || c == ':' || c == '.'
        || c == ';' || c == '@' || c == '&' || c == '|' || c == '^' || c == '~'
}

pub fn tokenize(src: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = src.chars().collect();
    let n = chars.len();
    let mut out: Vec<Token> = Vec::new();
    let mut pos = 0usize;
    let mut line = 1usize;
    let mut indents: Vec<usize> = Vec::new();
    indents.push(0);
    let mut depth = 0usize;
    let mut at_start = true;
    while pos < n {
        if at_start && depth == 0 {
            let mut col = 0usize;
            while pos < n && (chars[pos] == ' ' || chars[pos] == '\t') {
                if chars[pos] == '\t' {
                    col = col + 8 - col % 8;
                } else {
                    col += 1;
                }
                pos += 1;
            }
            if pos >= n {
                break;
            }
            let c = chars[pos];
            if c == '\r' {
                pos += 1;
                continue;
            }
            if c == '\n' {
                pos += 1;
                line += 1;
                continue;
            }
            if c == '#' {
                while pos < n && chars[pos] != '\n' {
                    pos += 1;
                }
                continue;
            }
            let top = indents[indents.len() - 1];
            if col > top {
                indents.push(col);
                out.push(Token { tok: Tok::Indent, line });
            } else if col < top {
                while indents[indents.len() - 1] > col {
                    indents.pop();
                    out.push(Token { tok: Tok::Dedent, line });
                }
                if indents[indents.len() - 1] != col {
                    return Err(format!("line {}: unindent does not match any outer indentation level", line));
                }
            }
            at_start = false;
        }
        let c = chars[pos];
        if c == ' ' || c == '\t' || c == '\r' {
            pos += 1;
            continue;
        }
        if c == '\n' {
            pos += 1;
            if depth == 0 {
                out.push(Token { tok: Tok::Newline, line });
                at_start = true;
            }
            line += 1;
            continue;
        }
        if c == '#' {
            while pos < n && chars[pos] != '\n' {
                pos += 1;
            }
            continue;
        }
        if c == '\\' && pos + 1 < n && chars[pos + 1] == '\n' {
            pos += 2;
            line += 1;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && pos + 1 < n && chars[pos + 1].is_ascii_digit()) {
            if c == '0' && pos + 1 < n {
                let p = chars[pos + 1];
                let radix: u32 = if p == 'x' || p == 'X' {
                    16
                } else if p == 'b' || p == 'B' {
                    2
                } else if p == 'o' || p == 'O' {
                    8
                } else {
                    0
                };
                if radix != 0 {
                    pos += 2;
                    let mut s = String::new();
                    while pos < n && (chars[pos].is_ascii_alphanumeric() || chars[pos] == '_') {
                        if chars[pos] != '_' {
                            s.push(chars[pos]);
                        }
                        pos += 1;
                    }
                    match i64::from_str_radix(&s, radix) {
                        Ok(v) => out.push(Token { tok: Tok::Int(v), line }),
                        Err(_) => return Err(format!("line {}: invalid number", line)),
                    }
                    continue;
                }
            }
            let mut s = String::new();
            let mut is_float = false;
            while pos < n && (chars[pos].is_ascii_digit() || chars[pos] == '_') {
                if chars[pos] != '_' {
                    s.push(chars[pos]);
                }
                pos += 1;
            }
            if pos < n && chars[pos] == '.' {
                is_float = true;
                s.push('.');
                pos += 1;
                while pos < n && (chars[pos].is_ascii_digit() || chars[pos] == '_') {
                    if chars[pos] != '_' {
                        s.push(chars[pos]);
                    }
                    pos += 1;
                }
            }
            if pos < n && (chars[pos] == 'e' || chars[pos] == 'E') {
                let mut p = pos + 1;
                if p < n && (chars[p] == '+' || chars[p] == '-') {
                    p += 1;
                }
                if p < n && chars[p].is_ascii_digit() {
                    is_float = true;
                    s.push('e');
                    pos += 1;
                    if chars[pos] == '+' || chars[pos] == '-' {
                        s.push(chars[pos]);
                        pos += 1;
                    }
                    while pos < n && chars[pos].is_ascii_digit() {
                        s.push(chars[pos]);
                        pos += 1;
                    }
                }
            }
            if is_float {
                if s.ends_with(".") {
                    s.push('0');
                }
                if s.starts_with(".") {
                    s = format!("0{}", s);
                }
                match s.parse::<f64>() {
                    Ok(v) => out.push(Token { tok: Tok::Float(v), line }),
                    Err(_) => return Err(format!("line {}: invalid number", line)),
                }
            } else {
                match s.parse::<i64>() {
                    Ok(v) => out.push(Token { tok: Tok::Int(v), line }),
                    Err(_) => return Err(format!("line {}: integer literal is too large for 64 bits", line)),
                }
            }
            continue;
        }
        if is_ident_start(c) {
            let mut s = String::new();
            let mut p = pos;
            while p < n && is_ident_char(chars[p]) {
                s.push(chars[p]);
                p += 1;
            }
            if p < n && (chars[p] == '"' || chars[p] == '\'') && is_str_prefix(&s) {
                let lower = s.to_lowercase();
                let raw = lower.contains("r");
                let is_f = lower.contains("f");
                if lower.contains("b") {
                    return Err(format!("line {}: bytes are not supported", line));
                }
                let (text, np, nl) = read_string(&chars, p, raw, line)?;
                pos = np;
                let tok = if is_f { Tok::FStr(text) } else { Tok::Str(text) };
                out.push(Token { tok, line });
                line += nl;
                continue;
            }
            pos = p;
            out.push(Token { tok: Tok::Name(s), line });
            continue;
        }
        if c == '"' || c == '\'' {
            let (text, np, nl) = read_string(&chars, pos, false, line)?;
            pos = np;
            out.push(Token { tok: Tok::Str(text), line });
            line += nl;
            continue;
        }
        let mut op = String::new();
        if pos + 2 < n && is_op3(c, chars[pos + 1], chars[pos + 2]) {
            op.push(c);
            op.push(chars[pos + 1]);
            op.push(chars[pos + 2]);
            pos += 3;
        } else if pos + 1 < n && is_op2(c, chars[pos + 1]) {
            op.push(c);
            op.push(chars[pos + 1]);
            pos += 2;
        } else if is_op1(c) {
            if c == '(' || c == '[' || c == '{' {
                depth += 1;
            } else if (c == ')' || c == ']' || c == '}') && depth > 0 {
                depth -= 1;
            }
            op.push(c);
            pos += 1;
        } else {
            return Err(format!("line {}: unexpected character '{}'", line, c));
        }
        out.push(Token { tok: Tok::Op(op), line });
    }
    if !at_start {
        out.push(Token { tok: Tok::Newline, line });
    }
    while indents.len() > 1 {
        indents.pop();
        out.push(Token { tok: Tok::Dedent, line });
    }
    out.push(Token { tok: Tok::Eof, line });
    Ok(out)
}
