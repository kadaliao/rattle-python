// Turns Python source into tokens, with INDENT and DEDENT for the layout.

use std::cell::Cell;
use std::fs;

thread_local! {
    // The file with the names of characters, which only a \N{..} needs
    static CHARACTERS: Cell<Option<&'static String>> = const { Cell::new(None) };
}

pub fn set_characters(file: String) {
    CHARACTERS.with(|c| c.set(Some(Box::leak(Box::new(file)))));
}

fn character(name: &str) -> Option<char> {
    let shown = if let Some(code) = name.strip_prefix("CJK UNIFIED IDEOGRAPH-") {
        code.to_string()
    } else {
        let text = fs::read_to_string(CHARACTERS.with(|c| c.get())?.as_str()).ok()?;
        let line = text.lines().find(|l| l.split_once(' ').is_some_and(|(_, n)| n == name))?;
        line.split_once(' ')?.0.to_string()
    };
    char::from_u32(u32::from_str_radix(&shown, 16).ok()?)
}


#[derive(Clone, PartialEq)]
pub enum Tok {
    Name(String),
    Int(i64),
    Big(String, u32),
    Float(f64),
    Imag(f64),
    Str(String),
    Bytes(Vec<u8>),
    FStr(Vec<FTok>),
    Op(&'static str),
    Newline,
    Indent,
    Dedent,
    Eof,
}

// A part of an f-string: text, or the source of an expression with its line, conversion and format.
#[derive(Clone, PartialEq)]
pub enum FTok {
    Lit(String),
    Value(String, usize, char, Vec<FTok>),
}

#[derive(Clone)]
pub struct Token {
    pub tok: Tok,
    pub line: usize,
}

const OPS: [&str; 48] = [
    "**=", "//=", ">>=", "<<=", "...", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "@=",
    ":=", "**", "//", "->", "<<", ">>", "+", "-", "*", "/", "%", "<", ">", "=", "(", ")", "[", "]", "{", "}", ",", ":",
    ".", ";", "@", "&", "|", "^", "~", "!",
];

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn is_str_prefix(s: &str) -> bool {
    s.len() <= 2 && s.chars().all(|c| matches!(c, 'r' | 'R' | 'b' | 'B' | 'f' | 'F' | 'u' | 'U'))
}

type L<T> = Result<T, String>;

struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
}

impl Lexer {
    fn at(&self, i: usize) -> char {
        if self.pos + i < self.chars.len() { self.chars[self.pos + i] } else { '\0' }
    }

    fn done(&self) -> bool {
        self.pos >= self.chars.len()
    }

    fn err<T>(&self, msg: &str) -> L<T> {
        Err(format!("line {}: {}", self.line, msg))
    }

    // Moves past a character, and counts the lines.
    fn next(&mut self) -> char {
        let c = self.at(0);
        self.pos += 1;
        if c == '\n' {
            self.line += 1;
        }
        c
    }

    // Reads an opening quote: the quote, and whether there are three.
    fn quote(&mut self) -> (char, bool) {
        let q = self.next();
        if self.at(0) == q && self.at(1) == q {
            self.pos += 2;
            return (q, true);
        }
        (q, false)
    }

    // Moves past the closing quote if it is here.
    fn closes(&mut self, q: char, triple: bool) -> bool {
        if self.at(0) != q || self.done() {
            return false;
        }
        if !triple {
            self.pos += 1;
            return true;
        }
        if self.at(1) == q && self.at(2) == q {
            self.pos += 3;
            return true;
        }
        false
    }

    // Reads an escape, after its backslash.
    fn escape(&mut self, out: &mut String, bytes: bool) -> L<()> {
        let d = self.next();
        match d {
            '\n' => {}
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            '\\' => out.push('\\'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            'a' => out.push('\u{7}'),
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'v' => out.push('\u{b}'),
            '0'..='7' => {
                let mut v = d as u32 - '0' as u32;
                let mut k = 0;
                while k < 2 && self.at(0) >= '0' && self.at(0) <= '7' {
                    v = v * 8 + (self.next() as u32 - '0' as u32);
                    k += 1;
                }
                if let Some(c) = char::from_u32(v) {
                    out.push(c);
                }
            }
            'x' | 'u' | 'U' if d == 'x' || !bytes => {
                let count = if d == 'x' { 2 } else if d == 'u' { 4 } else { 8 };
                let mut v: u32 = 0;
                let mut k = 0;
                while k < count {
                    match self.at(0).to_digit(16) {
                        Some(x) => v = v * 16 + x,
                        None => return self.err("this escape needs more hex digits"),
                    }
                    self.pos += 1;
                    k += 1;
                }
                match char::from_u32(v) {
                    Some(c) => out.push(c),
                    // Half of a surrogate pair, which the runtime holds as one of the last 2048 characters
                    None => match char::from_u32(v.wrapping_sub(0xd800).wrapping_add(0x10f800)) {
                        Some(c) => out.push(c),
                        None => return self.err("this escape is not a character"),
                    },
                }
            }
            'N' if !bytes => {
                if self.at(0) != '{' {
                    return self.err("malformed \\N character escape");
                }
                self.pos += 1;
                let mut name = String::new();
                while !self.done() && self.at(0) != '}' && self.at(0) != '\n' {
                    name.push(self.next());
                }
                self.pos += 1;
                match character(&name.to_uppercase()) {
                    Some(c) => out.push(c),
                    None => return self.err(&format!("the compiler doesn't know the character \\N{{{}}}", name)),
                }
            }
            _ => {
                out.push('\\');
                out.push(d);
            }
        }
        Ok(())
    }

    fn string(&mut self, raw: bool, bytes: bool) -> L<String> {
        let (q, triple) = self.quote();
        let mut out = String::new();
        loop {
            if self.closes(q, triple) {
                return Ok(out);
            }
            if self.done() || (self.at(0) == '\n' && !triple) {
                return self.err("unterminated string literal");
            }
            let c = self.next();
            if c == '\\' && raw {
                out.push('\\');
                out.push(self.next());
            } else if c == '\\' {
                self.escape(&mut out, bytes)?;
            } else if c != '\r' {
                out.push(c);
            }
        }
    }

    fn fstring(&mut self, raw: bool) -> L<Vec<FTok>> {
        let (q, triple) = self.quote();
        let out = self.fparts(raw, q, triple, false)?;
        Ok(out)
    }

    // Reads the parts of an f-string up to its closing quote, or those of a format up to its brace.
    fn fparts(&mut self, raw: bool, q: char, triple: bool, format: bool) -> L<Vec<FTok>> {
        let mut out = Vec::new();
        let mut text = String::new();
        loop {
            if format && self.at(0) == '}' {
                break;
            }
            if !format && self.closes(q, triple) {
                break;
            }
            if self.done() || (self.at(0) == '\n' && !triple) {
                return self.err("unterminated f-string literal");
            }
            let c = self.next();
            if c == '{' && self.at(0) == '{' && !format {
                self.pos += 1;
                text.push('{');
            } else if c == '}' && self.at(0) == '}' {
                self.pos += 1;
                text.push('}');
            } else if c == '}' {
                return self.err("f-string: single '}' is not allowed");
            } else if c == '{' {
                let line = self.line;
                let from = self.pos;
                let end = self.fexpr()?;
                let mut source: String = self.chars[from..end].iter().collect();
                // `{x = }` stands for its own text and the value.
                let trimmed = source.trim_end().to_string();
                let mut debug = false;
                if trimmed.ends_with("=") && !["==", "!=", "<=", ">="].iter().any(|op| trimmed.ends_with(op)) {
                    debug = true;
                    text.push_str(&source);
                    source = trimmed[..trimmed.len() - 1].to_string();
                }
                let mut conversion = ' ';
                if self.at(0) == '!' {
                    conversion = self.at(1);
                    self.pos += 2;
                    while self.at(0) == ' ' {
                        self.pos += 1;
                    }
                }
                let mut spec = Vec::new();
                if self.at(0) == ':' {
                    self.pos += 1;
                    spec = self.fparts(raw, q, triple, true)?;
                } else if debug && conversion == ' ' {
                    conversion = 'r';
                }
                if self.at(0) != '}' {
                    return self.err("f-string: expecting '}'");
                }
                self.pos += 1;
                if !text.is_empty() {
                    out.push(FTok::Lit(text));
                    text = String::new();
                }
                out.push(FTok::Value(source, line, conversion, spec));
            } else if c == '\\' && raw {
                text.push('\\');
                if self.at(0) != '{' && self.at(0) != '}' {
                    text.push(self.next());
                }
            } else if c == '\\' {
                if self.at(0) == '{' || self.at(0) == '}' {
                    text.push('\\');
                } else {
                    self.escape(&mut text, false)?;
                }
            } else if c != '\r' {
                text.push(c);
            }
        }
        if !text.is_empty() {
            out.push(FTok::Lit(text));
        }
        Ok(out)
    }

    // Moves past the expression in an f-string's braces, and returns where it ends.
    fn fexpr(&mut self) -> L<usize> {
        let mut depth = 0;
        loop {
            if self.done() {
                return self.err("f-string: expecting '}'");
            }
            let c = self.at(0);
            if depth == 0 && (c == '}' || c == ':' || (c == '!' && self.at(1) != '=')) {
                return Ok(self.pos);
            }
            if c == '(' || c == '[' || c == '{' {
                depth += 1;
            } else if (c == ')' || c == ']' || c == '}') && depth > 0 {
                depth -= 1;
            }
            if c == '"' || c == '\'' {
                self.string(false, true)?;
                continue;
            }
            if is_ident_start(c) {
                let mut word = String::new();
                while is_ident_char(self.at(0)) {
                    word.push(self.next());
                }
                if (self.at(0) == '"' || self.at(0) == '\'') && is_str_prefix(&word) {
                    let lower = word.to_lowercase();
                    if lower.contains("f") {
                        self.fstring(lower.contains("r"))?;
                    } else {
                        self.string(true, true)?;
                    }
                }
                continue;
            }
            self.next();
        }
    }

    fn digits(&mut self, out: &mut String) {
        while self.at(0).is_ascii_digit() || (self.at(0) == '_' && self.at(1).is_ascii_digit()) {
            let c = self.next();
            if c != '_' {
                out.push(c);
            }
        }
    }

    fn number(&mut self) -> L<Tok> {
        let radix = match (self.at(0), self.at(1)) {
            ('0', 'x' | 'X') => 16,
            ('0', 'b' | 'B') => 2,
            ('0', 'o' | 'O') => 8,
            _ => 10,
        };
        let mut s = String::new();
        if radix != 10 {
            self.pos += 2;
            while self.at(0).is_digit(radix) || self.at(0) == '_' {
                let c = self.next();
                if c != '_' {
                    s.push(c);
                }
            }
            return match i64::from_str_radix(&s, radix) {
                Ok(v) => Ok(Tok::Int(v)),
                Err(_) => if s.is_empty() { self.err("invalid number") } else { Ok(Tok::Big(s, radix)) },
            };
        }
        let mut is_float = false;
        self.digits(&mut s);
        if self.at(0) == '.' {
            is_float = true;
            self.pos += 1;
            if s.is_empty() {
                s.push('0');
            }
            s.push('.');
            self.digits(&mut s);
            if s.ends_with(".") {
                s.push('0');
            }
        }
        if self.at(0) == 'e' || self.at(0) == 'E' {
            let signed = self.at(1) == '+' || self.at(1) == '-';
            if self.at(if signed { 2 } else { 1 }).is_ascii_digit() {
                is_float = true;
                self.pos += 1;
                s.push('e');
                if signed {
                    s.push(self.next());
                }
                self.digits(&mut s);
            }
        }
        if self.at(0) == 'j' || self.at(0) == 'J' {
            self.pos += 1;
            return match s.parse::<f64>() {
                Ok(v) => Ok(Tok::Imag(v)),
                Err(_) => self.err("invalid number"),
            };
        }
        if is_float {
            return match s.parse::<f64>() {
                Ok(v) => Ok(Tok::Float(v)),
                Err(_) => self.err("invalid number"),
            };
        }
        match s.parse::<i64>() {
            Ok(v) => Ok(Tok::Int(v)),
            Err(_) => Ok(Tok::Big(s, 10)),
        }
    }
}

// The code of an f-string's expression, which stands in brackets, may go on over many lines.
pub fn tokenize(src: &str, from_line: usize, in_brackets: bool) -> L<Vec<Token>> {
    let mut lx = Lexer { chars: src.chars().collect(), pos: 0, line: from_line };
    if lx.at(0) == '\u{feff}' {
        lx.pos = 1;
    }
    let mut out: Vec<Token> = Vec::new();
    let mut indents: Vec<usize> = vec![0];
    let mut depth = if in_brackets { 1 } else { 0 };
    let mut at_start = true;
    while !lx.done() {
        if at_start && depth == 0 {
            let mut col = 0;
            while lx.at(0) == ' ' || lx.at(0) == '\t' || lx.at(0) == '\u{c}' {
                if lx.at(0) == '\t' {
                    col = col + 8 - col % 8;
                } else if lx.at(0) == '\u{c}' {
                    col = 0;
                } else {
                    col += 1;
                }
                lx.pos += 1;
            }
            if lx.done() {
                break;
            }
            let c = lx.at(0);
            if c == '\r' || c == '\n' {
                lx.next();
                continue;
            }
            if c == '\\' && lx.at(1) == '\n' {
                lx.next();
                lx.next();
                continue;
            }
            if c == '#' {
                while !lx.done() && lx.at(0) != '\n' {
                    lx.pos += 1;
                }
                continue;
            }
            let line = lx.line;
            if col > indents[indents.len() - 1] {
                indents.push(col);
                out.push(Token { tok: Tok::Indent, line });
            } else {
                while indents[indents.len() - 1] > col {
                    indents.pop();
                    out.push(Token { tok: Tok::Dedent, line });
                }
                if indents[indents.len() - 1] != col {
                    return lx.err("unindent does not match any outer indentation level");
                }
            }
            at_start = false;
        }
        let c = lx.at(0);
        let line = lx.line;
        if c == ' ' || c == '\t' || c == '\r' || c == '\u{c}' {
            lx.pos += 1;
        } else if c == '\n' {
            lx.next();
            if depth == 0 {
                out.push(Token { tok: Tok::Newline, line });
                at_start = true;
            }
        } else if c == '#' {
            while !lx.done() && lx.at(0) != '\n' {
                lx.pos += 1;
            }
        } else if c == '\\' && (lx.at(1) == '\n' || (lx.at(1) == '\r' && lx.at(2) == '\n')) {
            while lx.next() != '\n' {}
        } else if c.is_ascii_digit() || (c == '.' && lx.at(1).is_ascii_digit()) {
            let tok = lx.number()?;
            out.push(Token { tok, line });
        } else if is_ident_start(c) {
            let mut s = String::new();
            while is_ident_char(lx.at(0)) {
                s.push(lx.next());
            }
            let mut tok = Tok::Name(String::new());
            if (lx.at(0) == '"' || lx.at(0) == '\'') && is_str_prefix(&s) {
                let lower = s.to_lowercase();
                let raw = lower.contains("r");
                if lower.contains("f") {
                    tok = Tok::FStr(lx.fstring(raw)?);
                } else if lower.contains("b") {
                    let text = lx.string(raw, true)?;
                    if text.chars().any(|c| c as u32 > 255) {
                        return lx.err("bytes can only contain ASCII literal characters");
                    }
                    tok = Tok::Bytes(text.chars().map(|c| c as u32 as u8).collect());
                } else {
                    tok = Tok::Str(lx.string(raw, false)?);
                }
            } else {
                tok = Tok::Name(s);
            }
            out.push(Token { tok, line });
        } else if c == '"' || c == '\'' {
            let text = lx.string(false, false)?;
            out.push(Token { tok: Tok::Str(text), line });
        } else {
            let mut found = "";
            for op in OPS.iter() {
                if op.chars().enumerate().all(|(i, x)| lx.at(i) == x) {
                    found = *op;
                    break;
                }
            }
            if found.is_empty() {
                return lx.err(&format!("invalid character '{}'", c));
            }
            if found == "(" || found == "[" || found == "{" {
                depth += 1;
            } else if (found == ")" || found == "]" || found == "}") && depth > 0 {
                depth -= 1;
            }
            lx.pos += found.len();
            out.push(Token { tok: Tok::Op(found), line });
        }
    }
    let line = lx.line;
    if !at_start && !in_brackets {
        out.push(Token { tok: Tok::Newline, line });
    }
    while indents.len() > 1 {
        indents.pop();
        out.push(Token { tok: Tok::Dedent, line });
    }
    out.push(Token { tok: Tok::Eof, line });
    Ok(out)
}
