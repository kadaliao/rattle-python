// A recursive descent parser for Python 3.12.

use crate::ast::*;
use crate::lexer::{tokenize, FTok, Tok, Token};
use std::rc::Rc;

pub type P<T> = Result<T, String>;

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
    // The number of the next expression, function or class.
    pub next_id: usize,
    // The type parameters of what is around, each with the name of its variable. One without is hidden by a parameter.
    around: Vec<Vec<(Sym, Option<Sym>)>>,
    // Statements that go before the one of the module that this is in
    before: Vec<Stmt>,
    // How many type parameters there were, or None to leave them out
    types: Option<usize>,
}

const KEYWORDS: [&str; 32] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
    "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal", "not", "or",
    "pass", "raise", "return", "try",
];

fn is_keyword(s: &str) -> bool {
    KEYWORDS.iter().any(|k| *k == s) || s == "while" || s == "with" || s == "yield"
}

pub fn parse(src: &str, first_id: usize) -> P<(Vec<Stmt>, usize)> {
    parse_with(src, first_id, true)
}

// As the program is written, or with what stands for its type parameters
pub fn parse_with(src: &str, first_id: usize, types: bool) -> P<(Vec<Stmt>, usize)> {
    let mut p = Parser {
        toks: tokenize(src, 1, false)?, pos: 0, next_id: first_id, around: Vec::new(), before: Vec::new(), types: if types { Some(0) } else { None },
    };
    let mut out = Vec::new();
    while !matches!(p.peek(), Tok::Eof) {
        if matches!(p.peek(), Tok::Newline) {
            p.advance();
            continue;
        }
        let at = out.len();
        p.statement(&mut out)?;
        if !p.before.is_empty() {
            let rest = out.split_off(at);
            out.append(&mut p.before);
            out.extend(rest);
        }
    }
    Ok((out, p.next_id))
}

fn augmented(op: &str) -> Option<&'static str> {
    let found = match op {
        "+=" => "+",
        "-=" => "-",
        "*=" => "*",
        "/=" => "/",
        "//=" => "//",
        "%=" => "%",
        "**=" => "**",
        "&=" => "&",
        "|=" => "|",
        "^=" => "^",
        "<<=" => "<<",
        ">>=" => ">>",
        "@=" => "@",
        _ => return None,
    };
    Some(found)
}

// Whether a block of `except*` has a statement that would leave it
fn star_exits(body: &Vec<Stmt>, in_loop: bool) -> bool {
    body.iter().any(|s| match &s.k {
        St::Return(_) => true,
        St::Break | St::Continue => !in_loop,
        St::While(_, a, b) | St::For(_, _, a, b, _) => star_exits(a, true) || star_exits(b, in_loop),
        St::If(_, a, b) => star_exits(a, in_loop) || star_exits(b, in_loop),
        St::With(_, a, _) => star_exits(a, in_loop),
        St::Try(a, handlers, b, c) => star_exits(a, in_loop) || star_exits(b, in_loop) || star_exits(c, in_loop)
            || handlers.iter().any(|h| star_exits(&h.body, in_loop)),
        St::Match(_, cases) => cases.iter().any(|c| star_exits(&c.body, in_loop)),
        _ => false,
    })
}

// What an expression is called where it can't be assigned to
fn describe(e: &Expr) -> &'static str {
    match &e.k {
        Ex::Int(_) | Ex::Big(_, _) | Ex::Float(_) | Ex::Imag(_) | Ex::Str(_) | Ex::Bytes(_) => "literal",
        Ex::FStr(_) => "f-string expression",
        Ex::Bool(true) => "True",
        Ex::Bool(false) => "False",
        Ex::None => "None",
        Ex::Ellipsis => "ellipsis",
        Ex::Name(_) => "name",
        Ex::List(_) => "list",
        Ex::Tuple(_) => "tuple",
        Ex::Set(_) => "set display",
        Ex::Dict(_) => "dict literal",
        Ex::Bin(_, _, _) | Ex::Un(_, _) | Ex::And(_) | Ex::Or(_) => "expression",
        Ex::Cmp(_, _) => "comparison",
        Ex::Call(_, _) => "function call",
        Ex::Star(_) => "starred",
        Ex::Attr(_, _) => "attribute",
        Ex::Index(_, _) | Ex::Slice(_, _, _) => "subscript",
        Ex::Lambda(_) => "lambda",
        Ex::IfExp(_, _, _) => "conditional expression",
        Ex::Comp(CompKind::List, _, _, _) => "list comprehension",
        Ex::Comp(CompKind::Set, _, _, _) => "set comprehension",
        Ex::Comp(CompKind::Dict, _, _, _) => "dict comprehension",
        Ex::Comp(CompKind::Gen, _, _, _) => "generator expression",
        Ex::Yield(_) | Ex::YieldFrom(_) => "yield expression",
        Ex::Await(_) => "await expression",
        Ex::Walrus(_, _) => "named expression",
    }
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
    }

    fn peek_at(&self, i: usize) -> &Tok {
        let at = if self.pos + i < self.toks.len() { self.pos + i } else { self.toks.len() - 1 };
        &self.toks[at].tok
    }

    fn line(&self) -> usize {
        self.toks[self.pos].line
    }

    fn advance(&mut self) {
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
    }

    fn err<T>(&self, msg: &str) -> P<T> {
        crate::lexer::set_place(Some(self.toks[self.pos].at));
        Err(format!("line {}: {}", self.line(), msg))
    }

    fn is_op(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Op(o) if *o == s)
    }

    fn is_kw(&self, s: &str) -> bool {
        matches!(self.peek(), Tok::Name(o) if o.as_str() == s)
    }

    fn op(&mut self, s: &str) -> bool {
        let found = self.is_op(s);
        if found {
            self.advance();
        }
        found
    }

    fn kw(&mut self, s: &str) -> bool {
        let found = self.is_kw(s);
        if found {
            self.advance();
        }
        found
    }

    fn need(&mut self, s: &str) -> P<()> {
        if self.op(s) {
            return Ok(());
        }
        if s == ":" || s == "(" {
            return self.err(&format!("expected '{}'", s));
        }
        if matches!(s, ")" | "]" | "}") && self.starts_expr() && !self.is_op("*") {
            let start = self.pos;
            let id = self.next_id;
            let fits = self.expr().is_ok();
            self.pos = start;
            self.next_id = id;
            if fits {
                return self.err("invalid syntax. Perhaps you forgot a comma?");
            }
        }
        self.err("invalid syntax")
    }

    fn need_kw(&mut self, s: &str) -> P<()> {
        if self.kw(s) { Ok(()) } else { self.err("invalid syntax") }
    }

    fn name(&mut self) -> P<Sym> {
        if let Tok::Name(n) = self.peek() {
            if !is_keyword(n) {
                let s = sym(n);
                self.advance();
                return Ok(s);
            }
        }
        self.err("invalid syntax")
    }

    fn id(&mut self) -> usize {
        self.next_id += 1;
        self.next_id - 1
    }

    fn make(&mut self, line: usize, k: Ex) -> Expr {
        Expr { line, id: self.id(), k }
    }

    // Statements

    // `what` is the statement that it belongs to, for an error, and `line` that of its start.
    fn block_of(&mut self, what: &str, line: usize) -> P<Vec<Stmt>> {
        // After some words only a colon can come.
        let made = self.block(matches!(what, "function definition" | "'try' statement" | "'else' statement" | "'finally' statement"));
        match made {
            Err(e) if e.ends_with(": expected an indented block") => Err(format!("{} after {} on line {}", e, what, line)),
            other => other,
        }
    }

    // `else:` or `finally:` and its block
    fn word_block(&mut self) -> P<Vec<Stmt>> {
        let line = self.line();
        let word = match self.peek() {
            Tok::Name(n) => n.clone(),
            _ => String::new(),
        };
        self.advance();
        self.block_of(&format!("'{}' statement", word), line)
    }

    fn block(&mut self, forced: bool) -> P<Vec<Stmt>> {
        if !self.is_op(":") && !matches!(self.peek(), Tok::Newline | Tok::Eof) && !forced {
            return self.err("invalid syntax");
        }
        self.need(":")?;
        let mut out = Vec::new();
        if !matches!(self.peek(), Tok::Newline) {
            self.simple_line(&mut out)?;
            return Ok(out);
        }
        self.advance();
        if !matches!(self.peek(), Tok::Indent) {
            return self.err("expected an indented block");
        }
        self.advance();
        while !matches!(self.peek(), Tok::Dedent | Tok::Eof) {
            self.statement(&mut out)?;
        }
        if matches!(self.peek(), Tok::Dedent) {
            self.advance();
        }
        Ok(out)
    }

    fn statement(&mut self, out: &mut Vec<Stmt>) -> P<()> {
        let mut line = self.line();
        let word = match self.peek() {
            Tok::Name(n) => n.clone(),
            Tok::Op("@") => "@".to_string(),
            Tok::Indent => return self.err("unexpected indent"),
            _ => return self.simple_line(out),
        };
        let k = match word.as_str() {
            "if" => {
                self.advance();
                self.if_rest("if")?
            }
            "while" => {
                self.advance();
                let c = self.named()?;
                let body = self.block_of("'while' statement", line)?;
                St::While(c, body, self.orelse()?)
            }
            "for" => {
                self.advance();
                self.for_rest(false)?
            }
            "try" => {
                self.advance();
                self.try_rest()?
            }
            "with" => {
                self.advance();
                self.with_rest(false)?
            }
            "def" => {
                self.advance();
                St::Def(self.def_rest(line, Vec::new(), false)?)
            }
            "class" => {
                self.advance();
                St::Class(self.class_rest(line, Vec::new())?)
            }
            "async" => {
                self.advance();
                if self.kw("def") {
                    St::Def(self.def_rest(line, Vec::new(), true)?)
                } else if self.kw("for") {
                    self.for_rest(true)?
                } else {
                    self.need_kw("with")?;
                    self.with_rest(true)?
                }
            }
            "@" => {
                let mut decorators = Vec::new();
                while self.op("@") {
                    decorators.push(self.named()?);
                    while matches!(self.peek(), Tok::Newline) {
                        self.advance();
                    }
                }
                line = self.line();
                if self.kw("class") {
                    St::Class(self.class_rest(line, decorators)?)
                } else {
                    let is_async = self.kw("async");
                    self.need_kw("def")?;
                    St::Def(self.def_rest(line, decorators, is_async)?)
                }
            }
            "match" if self.is_match() => {
                self.advance();
                self.match_rest()?
            }
            _ => return self.simple_line(out),
        };
        out.push(Stmt { line, k });
        Ok(())
    }

    fn simple_line(&mut self, out: &mut Vec<Stmt>) -> P<()> {
        loop {
            let line = self.line();
            let k = self.simple()?;
            out.push(Stmt { line, k });
            if self.op(";") {
                if matches!(self.peek(), Tok::Newline) {
                    break;
                }
                continue;
            }
            break;
        }
        match self.peek() {
            Tok::Newline => {
                self.advance();
                Ok(())
            }
            Tok::Eof => Ok(()),
            _ => {
                if let Some(St::Expr(Expr { k: Ex::Name(n), .. })) = out.last().map(|s| &s.k) {
                    if (n.is("print") || n.is("exec")) && self.starts_expr() {
                        return self.err(&format!("Missing parentheses in call to '{0}'. Did you mean {0}(...)?", n.text()));
                    }
                }
                self.err("invalid syntax")
            }
        }
    }

    fn if_rest(&mut self, word: &str) -> P<St> {
        let line = self.line();
        let c = self.named()?;
        let then = self.block_of(&format!("'{}' statement", word), line)?;
        let line = self.line();
        if self.kw("elif") {
            let k = self.if_rest("elif")?;
            return Ok(St::If(c, then, vec![Stmt { line, k }]));
        }
        Ok(St::If(c, then, self.orelse()?))
    }

    fn orelse(&mut self) -> P<Vec<Stmt>> {
        if self.is_kw("else") { self.word_block() } else { Ok(Vec::new()) }
    }

    fn for_rest(&mut self, is_async: bool) -> P<St> {
        let target = self.target_list()?;
        self.need_kw("in")?;
        let line = self.line();
        let iter = self.star_list()?;
        let body = self.block_of("'for' statement", line)?;
        Ok(St::For(target, iter, body, self.orelse()?, is_async))
    }

    fn try_rest(&mut self) -> P<St> {
        let line = self.line();
        let body = self.block_of("'try' statement", line)?;
        let mut handlers = Vec::new();
        let mut star = false;
        while self.is_kw("except") {
            let line = self.line();
            self.advance();
            let was = star;
            star = self.op("*");
            if star != was && !handlers.is_empty() {
                return self.err("cannot have both 'except' and 'except*' on the same 'try'");
            }
            if star && self.is_op(":") {
                return self.err("expected one or more exception types");
            }
            let mut typ = None;
            let mut name = None;
            if !self.is_op(":") {
                let first = self.expr()?;
                if self.is_op(",") {
                    let mut items = vec![first];
                    while self.op(",") {
                        items.push(self.expr()?);
                    }
                    typ = Some(self.make(line, Ex::Tuple(items)));
                } else {
                    typ = Some(first);
                }
                if self.kw("as") {
                    name = Some(self.name()?);
                }
            }
            let body = self.block_of(if star { "'except*' statement" } else { "'except' statement" }, line)?;
            handlers.push(Handler { line, typ, name, body });
        }
        let orelse = self.orelse()?;
        let last = if self.is_kw("finally") { self.word_block()? } else { Vec::new() };
        if handlers.is_empty() && last.is_empty() {
            return self.err("expected 'except' or 'finally' block");
        }
        if star {
            handlers = vec![self.star_handler(handlers)?];
        }
        Ok(St::Try(body, handlers, orelse, last))
    }

    // Parses statements that stand for something in the program.
    fn snippet(&mut self, line: usize, text: &str) -> P<Vec<Stmt>> {
        let (mut out, next) = parse(text, self.next_id)?;
        self.next_id = next;
        for s in out.iter_mut() {
            s.line = line;
        }
        Ok(out)
    }

    // One handler that does what all the `except*` do: each gets the part of the group that has its class.
    fn star_handler(&mut self, handlers: Vec<Handler>) -> P<Handler> {
        self.next_id += 1;
        let n = self.next_id;
        let line = handlers[0].line;
        let mut out = self.snippet(line, &format!(
            "from _groups import split as _eg{0}s, finish as _eg{0}f\n_eg{0}g = _eg{0}x\n_eg{0}r = []\n", n))?;
        for h in handlers {
            let typ = match h.typ {
                Some(typ) => typ,
                None => return self.err("expected one or more exception types"),
            };
            let name = match h.name {
                Some(name) => name.text().to_string(),
                None => format!("_eg{}e", n),
            };
            let mut part = self.snippet(h.line, &format!(
                "_eg{0}m, _eg{0}g = _eg{0}s(_eg{0}g, None)\nif _eg{0}m is not None:\n    _eg{0}a = False\n    _eg{0}c = _eg{0}m.__context__\n    try:\n        try:\n            raise _eg{0}m\n        except BaseException as {1}:\n            _eg{0}m.__context__ = _eg{0}c\n    except BaseException as _eg{0}y:\n        _eg{0}r.append((_eg{0}m, _eg{0}y, _eg{0}a))\n",
                n, name))?;
            if let St::Assign(_, e) = &mut part[0].k {
                if let Ex::Call(_, args) = &mut e.k {
                    args[1].value = typ;
                }
            }
            if star_exits(&h.body, false) {
                return Err(format!("line {}: 'break', 'continue' and 'return' cannot appear in an except* block", h.line));
            }
            let mut body = h.body;
            self.mark_raises(&mut body, n)?;
            if let St::If(_, then, _) = &mut part[1].k {
                if let St::Try(outer, _, _, _) = &mut then[2].k {
                    if let St::Try(_, handlers, _, _) = &mut outer[0].k {
                        handlers[0].body.extend(body);
                    }
                }
            }
            out.extend(part);
        }
        out.extend(self.snippet(line, &format!("_eg{0}f(_eg{0}x, _eg{0}g, _eg{0}r)\n", n))?);
        let typ = self.make(line, Ex::Name(sym("BaseException")));
        Ok(Handler { line, typ: Some(typ), name: Some(sym(&format!("_eg{}x", n))), body: out })
    }

    // A `raise` alone gives the part of the group again, which `raise e` doesn't: it notes that.
    fn mark_raises(&mut self, body: &mut Vec<Stmt>, n: usize) -> P<()> {
        let mut i = 0;
        while i < body.len() {
            let line = body[i].line;
            match &mut body[i].k {
                St::Raise(None, _) => {
                    let mark = self.snippet(line, &format!("_eg{}a = True\n", n))?;
                    for s in mark {
                        body.insert(i, s);
                        i += 1;
                    }
                }
                St::If(_, a, b) | St::While(_, a, b) | St::For(_, _, a, b, _) => {
                    self.mark_raises(a, n)?;
                    self.mark_raises(b, n)?;
                }
                St::With(_, a, _) => self.mark_raises(a, n)?,
                St::Try(a, _, b, _) => {
                    self.mark_raises(a, n)?;
                    self.mark_raises(b, n)?;
                }
                _ => {}
            }
            i += 1;
        }
        Ok(())
    }

    fn with_rest(&mut self, is_async: bool) -> P<St> {
        // The items may stand in parentheses, which could also belong to the first one.
        if self.is_op("(") {
            let start = self.pos;
            let start_id = self.next_id;
            self.advance();
            if let Ok(items) = self.with_items(true) {
                if self.op(")") && self.is_op(":") {
                    let line = self.line();
                    return Ok(St::With(items, self.block_of("'with' statement", line)?, is_async));
                }
            }
            self.pos = start;
            self.next_id = start_id;
        }
        let line = self.line();
        let items = self.with_items(false)?;
        Ok(St::With(items, self.block_of("'with' statement", line)?, is_async))
    }

    fn with_items(&mut self, inside: bool) -> P<Vec<(Expr, Option<Expr>)>> {
        let mut out = Vec::new();
        loop {
            let e = self.expr()?;
            let target = if self.kw("as") { Some(self.target()?) } else { None };
            out.push((e, target));
            if !self.op(",") || (inside && self.is_op(")")) {
                return Ok(out);
            }
        }
    }

    // The type parameters after a name, as in `[T: int = bool, *Ts, **P]`. Each becomes a variable of the module with a
    // name that the program can't write, and stands for that until the caller takes the last of `around` away.
    fn type_params(&mut self) -> P<Vec<Expr>> {
        self.around.push(Vec::new());
        if !self.is_op("[") {
            return Ok(Vec::new());
        }
        let start = self.pos;
        let mut depth = 0;
        let mut names: Vec<(Sym, Option<Sym>)> = Vec::new();
        loop {
            // A name after `[` or `,`, perhaps with stars: not the one in `*Ts = *tuple[int]`
            let mut before = self.pos;
            if before > start && matches!(self.toks[before - 1].tok, Tok::Op("*" | "**")) {
                before -= 1;
            }
            let first = depth == 1 && before > start && matches!(self.toks[before - 1].tok, Tok::Op("[" | ","));
            let name = match self.peek() {
                Tok::Name(n) if first && !is_keyword(n) => Some(sym(n)),
                _ => None,
            };
            if let (Some(name), Some(count)) = (name, self.types) {
                if names.iter().any(|(n, _)| *n == name) {
                    return self.err(&format!("duplicate type parameter '{}'", name.text()));
                }
                names.push((name, Some(sym(&format!("type%{}%{}", name.text(), count)))));
                self.types = Some(count + 1);
            }
            if self.is_op("[") || self.is_op("(") || self.is_op("{") {
                depth += 1;
            } else if self.is_op("]") || self.is_op(")") || self.is_op("}") {
                depth -= 1;
            }
            if matches!(self.peek(), Tok::Eof) {
                return self.err("invalid syntax");
            }
            self.advance();
            if depth == 0 {
                break;
            }
        }
        if self.types.is_none() {
            return Ok(Vec::new());
        }
        if self.pos == start + 2 {
            return self.err("Type parameter list cannot be empty");
        }
        self.pos = start + 1;
        if let Some(last) = self.around.last_mut() {
            *last = names.clone();
        }
        let line = self.line();
        let maker = self.typing(line, "_type_param");
        let mut out = Vec::new();
        let mut has_default = false;
        for (name, hidden) in names {
            let mut kind = if self.op("*") { 2 } else if self.op("**") { 3 } else { 0 };
            self.name()?;
            let mut bound = self.make(line, Ex::None);
            if self.is_op(":") {
                if kind > 0 {
                    return self.err(&format!("cannot use bound with {}", if kind == 2 { "TypeVarTuple" } else { "ParamSpec" }));
                }
                self.advance();
                let e = self.expr()?;
                if matches!(e.k, Ex::Tuple(_)) {
                    kind = 1;
                }
                bound = self.later(line, e);
            }
            let mut default = self.make(line, Ex::None);
            if self.op("=") {
                let e = if kind == 2 { self.star_expr()? } else { self.expr()? };
                let e = match e.k {
                    Ex::Star(x) => {
                        // `*Ts = *tuple[int]` has the one item of `(*tuple[int],)`.
                        let item = self.make(line, Ex::Star(x));
                        let all = self.make(line, Ex::Tuple(vec![item]));
                        let first = self.make(line, Ex::Int(0));
                        self.make(line, Ex::Index(Box::new(all), Box::new(first)))
                    }
                    k => Expr { k, ..e },
                };
                default = self.later(line, e);
                has_default = true;
            } else if has_default {
                return self.err(&format!("non-default type parameter '{}' follows default type parameter", name.text()));
            }
            if !self.op(",") && !self.is_op("]") {
                return self.err("invalid syntax");
            }
            if let Some(hidden) = hidden {
                let shown = self.make(line, Ex::Str(Rc::new(name.text().to_string())));
                let kind = self.make(line, Ex::Int(kind));
                let func = self.make(line, Ex::Name(maker));
                let args = vec![shown, kind, bound, default].into_iter().map(|value| Arg { kind: ArgKind::Pos, value }).collect();
                let value = self.make(line, Ex::Call(Box::new(func), args));
                let target = self.make(line, Ex::Name(hidden));
                self.before.push(Stmt { line, k: St::Assign(vec![target], value) });
                out.push(self.make(line, Ex::Name(hidden)));
            }
        }
        self.need("]")?;
        Ok(out)
    }

    // A function of the library's `typing`, under a name that the program can't write
    fn typing(&mut self, line: usize, name: &str) -> Sym {
        let other = sym(&format!("type%{}%", name));
        self.before.push(Stmt { line, k: St::From(0, "typing".to_string(), vec![(sym(name), Some(other))]) });
        other
    }

    // `lambda: e`
    fn later(&mut self, line: usize, e: Expr) -> Expr {
        let def = Def {
            name: sym("<lambda>"), line, id: self.id(), params: Vec::new(), returns: None, decorators: Vec::new(),
            body: vec![Stmt { line, k: St::Return(Some(e)) }], is_async: false, types: Vec::new(),
        };
        self.make(line, Ex::Lambda(Rc::new(def)))
    }

    // What a name stands for where type parameters may be around
    fn known(&self, name: Sym) -> Sym {
        for names in self.around.iter().rev() {
            if let Some((_, hidden)) = names.iter().find(|(n, _)| *n == name) {
                return hidden.unwrap_or(name);
            }
        }
        name
    }

    fn copies(&mut self, types: &Vec<Expr>) -> Vec<Expr> {
        let mut out = Vec::new();
        for x in types.iter() {
            if let Ex::Name(n) = &x.k {
                let n = *n;
                out.push(self.make(x.line, Ex::Name(n)));
            }
        }
        out
    }

    fn def_rest(&mut self, line: usize, decorators: Vec<Expr>, is_async: bool) -> P<Rc<Def>> {
        let name = self.name()?;
        let types = self.type_params()?;
        self.need("(")?;
        let params = self.params(")", true)?;
        self.need(")")?;
        let returns = if self.op("->") { Some(self.star_list()?) } else { None };
        // A parameter may have the name of a type parameter.
        self.around.push(params.iter().map(|p| (p.name, None)).collect());
        let body = self.block_of("function definition", line)?;
        self.around.pop();
        self.around.pop();
        Ok(Rc::new(Def { name, line, id: self.id(), params, returns, decorators, body, is_async, types }))
    }

    fn params(&mut self, end: &str, typed: bool) -> P<Vec<Param>> {
        let mut out: Vec<Param> = Vec::new();
        let mut kind = ParamKind::Normal;
        while !self.is_op(end) {
            if matches!(out.last(), Some(p) if p.kind == ParamKind::VarKw) {
                return self.err("arguments cannot follow var-keyword argument");
            }
            if self.op("/") {
                if out.iter().any(|p| p.kind == ParamKind::PosOnly) {
                    return self.err("/ may appear only once");
                }
                if kind == ParamKind::KwOnly {
                    return self.err("/ must be ahead of *");
                }
                if out.is_empty() {
                    return self.err(if matches!(self.peek(), Tok::Op(",")) { "at least one argument must precede /" } else { "invalid syntax" });
                }
                for p in out.iter_mut() {
                    p.kind = ParamKind::PosOnly;
                }
            } else if self.op("*") {
                if kind == ParamKind::KwOnly {
                    return self.err("* argument may appear only once");
                }
                kind = ParamKind::KwOnly;
                if self.is_op(end) || self.is_op(",") && matches!(self.peek_at(1), Tok::Op(o) if *o == end || *o == "**") {
                    return self.err("named arguments must follow bare *");
                }
                if !self.is_op(",") {
                    let name = self.name()?;
                    let typ = if typed && self.op(":") { Some(self.star_expr()?) } else { None };
                    if self.is_op("=") {
                        return self.err("var-positional argument cannot have default value");
                    }
                    out.push(Param { name, kind: ParamKind::VarPos, default: None, typ });
                }
            } else if self.op("**") {
                let name = self.name()?;
                let typ = if typed && self.op(":") { Some(self.expr()?) } else { None };
                if self.is_op("=") {
                    return self.err("var-keyword argument cannot have default value");
                }
                out.push(Param { name, kind: ParamKind::VarKw, default: None, typ });
            } else {
                let name = self.name()?;
                let typ = if typed && self.op(":") { Some(self.expr()?) } else { None };
                let default = if self.op("=") { Some(self.expr()?) } else { None };
                if default.is_none() && kind == ParamKind::Normal && out.iter().any(|p| p.default.is_some()) {
                    return self.err("parameter without a default follows parameter with a default");
                }
                out.push(Param { name, kind, default, typ });
            }
            if !self.op(",") {
                break;
            }
        }
        Ok(out)
    }

    fn class_rest(&mut self, line: usize, decorators: Vec<Expr>) -> P<Rc<Class>> {
        let name = self.name()?;
        let types = self.type_params()?;
        let mut bases = Vec::new();
        if self.op("(") {
            bases = self.args()?;
        }
        let mut body = self.block_of("class definition", line)?;
        if !types.is_empty() {
            // It comes from Generic[T] as well.
            let generic = self.typing(line, "Generic");
            let mut items = self.copies(&types);
            for (i, s) in self.before.iter().rev().skip(1).take(types.len()).enumerate() {
                // `Generic[*Ts]`
                if let St::Assign(_, Expr { k: Ex::Call(_, args), .. }) = &s.k {
                    if matches!(&args[1].value.k, Ex::Int(2)) {
                        let at = types.len() - 1 - i;
                        let x = items.remove(at);
                        items.insert(at, Expr { line, id: x.id, k: Ex::Star(Box::new(x)) });
                    }
                }
            }
            let on = self.make(line, Ex::Name(generic));
            let given = self.make(line, Ex::Tuple(items));
            let base = self.make(line, Ex::Index(Box::new(on), Box::new(given)));
            let at = bases.iter().take_while(|b| matches!(b.kind, ArgKind::Pos | ArgKind::Star)).count();
            bases.insert(at, Arg { kind: ArgKind::Pos, value: base });
            let target = self.make(line, Ex::Name(sym("__type_params__")));
            let value = self.make(line, Ex::Tuple(types));
            let at = if matches!(body.first(), Some(Stmt { k: St::Expr(Expr { k: Ex::Str(_), .. }), .. })) { 1 } else { 0 };
            body.insert(at, Stmt { line, k: St::Assign(vec![target], value) });
        }
        self.around.pop();
        Ok(Rc::new(Class { name, line, id: self.id(), bases, decorators, body }))
    }

    // Whether a `match` here is a statement: then its line ends in a colon, and a block of cases follows.
    fn is_match(&self) -> bool {
        match self.peek_at(1) {
            Tok::Op(o) => {
                if !matches!(*o, "(" | "[" | "{" | "-" | "~" | "*" | "...") {
                    return false;
                }
            }
            Tok::Name(n) => {
                if matches!(n.as_str(), "and" | "or" | "in" | "is" | "if" | "else" | "as" | "for") {
                    return false;
                }
            }
            Tok::Newline | Tok::Eof => return false,
            _ => {}
        }
        let mut depth = 0;
        let mut i = 1;
        loop {
            match self.peek_at(i) {
                Tok::Op("(" | "[" | "{") => depth += 1,
                Tok::Op(")" | "]" | "}") => depth -= 1,
                Tok::Op(":") if depth == 0 => {
                    return matches!(self.peek_at(i + 1), Tok::Newline)
                        && matches!(self.peek_at(i + 2), Tok::Indent)
                        && matches!(self.peek_at(i + 3), Tok::Name(n) if n.as_str() == "case");
                }
                Tok::Newline | Tok::Eof => return false,
                _ => {}
            }
            i += 1;
        }
    }

    fn match_rest(&mut self) -> P<St> {
        let subject = self.star_list()?;
        self.need(":")?;
        self.advance();
        self.advance();
        let mut cases = Vec::new();
        while self.kw("case") {
            let line = self.line();
            let first = self.pattern()?;
            let pattern = if self.is_op(",") {
                let mut items = vec![first];
                while self.op(",") {
                    if self.is_op(":") || self.is_kw("if") {
                        break;
                    }
                    items.push(self.pattern()?);
                }
                Pattern::Seq(items)
            } else if matches!(first, Pattern::Rest(_)) {
                Pattern::Seq(vec![first])
            } else {
                first
            };
            let guard = if self.kw("if") { Some(self.named()?) } else { None };
            let body = self.block_of("'case' statement", line)?;
            cases.push(Case { line, pattern, guard, body });
        }
        if matches!(self.peek(), Tok::Dedent) {
            self.advance();
        }
        Ok(St::Match(subject, cases))
    }

    fn pattern(&mut self) -> P<Pattern> {
        if self.op("*") {
            let n = self.name()?;
            return Ok(Pattern::Rest(if n.is("_") { None } else { Some(n) }));
        }
        let first = self.closed_pattern()?;
        let mut out = first;
        if self.is_op("|") {
            let mut items = vec![out];
            while self.op("|") {
                items.push(self.closed_pattern()?);
            }
            out = Pattern::Or(items);
        }
        if self.kw("as") {
            if matches!(self.peek(), Tok::Name(n) if n.as_str() == "_") {
                return self.err("cannot use '_' as a target");
            }
            if !matches!(self.peek(), Tok::Name(n) if !is_keyword(n)) || matches!(self.peek_at(1), Tok::Op("." | "(" | "[")) {
                return self.err("invalid syntax");
            }
            let n = self.name()?;
            out = Pattern::As(Box::new(out), n);
        }
        Ok(out)
    }

    fn patterns(&mut self, end: &str) -> P<Vec<Pattern>> {
        let mut out = Vec::new();
        while !self.is_op(end) {
            out.push(self.pattern()?);
            if !self.op(",") {
                break;
            }
        }
        self.need(end)?;
        Ok(out)
    }

    fn closed_pattern(&mut self) -> P<Pattern> {
        let line = self.line();
        if self.op("[") {
            return Ok(Pattern::Seq(self.patterns("]")?));
        }
        if self.op("(") {
            if self.op(")") {
                return Ok(Pattern::Seq(Vec::new()));
            }
            let first = self.pattern()?;
            if self.is_op(")") && !matches!(first, Pattern::Rest(_)) {
                self.advance();
                return Ok(first);
            }
            self.need(",")?;
            let mut items = vec![first];
            items.extend(self.patterns(")")?);
            return Ok(Pattern::Seq(items));
        }
        if self.op("{") {
            let mut items = Vec::new();
            let mut rest = None;
            while !self.is_op("}") {
                if rest.is_some() {
                    return self.err("invalid syntax");
                }
                if self.op("**") {
                    let n = self.name()?;
                    if n.is("_") {
                        return self.err("invalid syntax");
                    }
                    rest = Some(n);
                } else {
                    let key = self.pattern_value("mapping pattern keys")?;
                    self.need(":")?;
                    items.push((key, self.pattern()?));
                }
                if !self.op(",") {
                    break;
                }
            }
            self.need("}")?;
            return Ok(Pattern::Map(items, rest));
        }
        if let Tok::Name(n) = self.peek() {
            if !is_keyword(n) {
                let n = self.name()?;
                if !self.is_op(".") && !self.is_op("(") {
                    return Ok(Pattern::Any(if n.is("_") { None } else { Some(n) }));
                }
                let mut e = self.make(line, Ex::Name(n));
                while self.op(".") {
                    let n = self.name()?;
                    e = self.make(line, Ex::Attr(Box::new(e), n));
                }
                if !self.op("(") {
                    return Ok(Pattern::Value(e));
                }
                let mut items = Vec::new();
                let mut named = Vec::new();
                while !self.is_op(")") {
                    let is_named = matches!(self.peek(), Tok::Name(_)) && matches!(self.peek_at(1), Tok::Op("="));
                    if is_named {
                        let n = self.name()?;
                        self.advance();
                        named.push((n, self.pattern()?));
                    } else {
                        if !named.is_empty() {
                            return self.err("positional patterns follow keyword patterns");
                        }
                        items.push(self.pattern()?);
                    }
                    if !self.op(",") {
                        break;
                    }
                }
                self.need(")")?;
                return Ok(Pattern::Class(e, items, named));
            }
        }
        Ok(Pattern::Value(self.pattern_value("patterns")?))
    }

    // A literal, which may be a sum such as `1 + 2j`, or a dotted name.
    fn pattern_value(&mut self, what: &str) -> P<Expr> {
        let line = self.line();
        let a = self.unary()?;
        let number = if let Ex::Un("-", x) = &a.k { x } else { &a };
        let is_real = matches!(number.k, Ex::Int(_) | Ex::Big(_, _) | Ex::Float(_));
        let is_named = |mut e: &Expr| {
            while let Ex::Attr(x, _) = &e.k {
                e = x;
            }
            matches!(e.k, Ex::Name(_))
        };
        if !is_real && !matches!(number.k, Ex::Imag(_)) && !(matches!(a.k, Ex::Attr(_, _)) && is_named(&a))
            && !matches!(a.k, Ex::Str(_) | Ex::Bytes(_) | Ex::None | Ex::Bool(_)) {
            return self.err(&if let Ex::FStr(_) = a.k { format!("{} may only match literals and attribute lookups", what) } else { "invalid syntax".to_string() });
        }
        if (self.is_op("+") || self.is_op("-")) && !is_real {
            return self.err("real number required in complex literal");
        }
        if self.is_op("+") || self.is_op("-") {
            let op = if self.op("+") { "+" } else { self.advance(); "-" };
            let b = self.unary()?;
            if !matches!(b.k, Ex::Imag(_)) {
                return self.err(if let Ex::Un(_, _) = b.k { "invalid syntax" } else { "imaginary number required in complex literal" });
            }
            return Ok(self.make(line, Ex::Bin(Box::new(a), op, Box::new(b))));
        }
        Ok(a)
    }

    fn dotted(&mut self) -> P<String> {
        let mut out = self.name()?.text().to_string();
        while self.op(".") {
            out.push('.');
            out.push_str(&self.name()?.text());
        }
        Ok(out)
    }

    fn names(&mut self) -> P<Vec<Sym>> {
        let mut out = vec![self.name()?];
        while self.op(",") {
            out.push(self.name()?);
        }
        Ok(out)
    }

    fn ends_simple(&self) -> bool {
        matches!(self.peek(), Tok::Newline | Tok::Eof | Tok::Op(";"))
    }

    fn simple(&mut self) -> P<St> {
        // `lazy import` only changes when a module is loaded.
        if self.is_kw("lazy") && matches!(self.peek_at(1), Tok::Name(n) if n.as_str() == "import" || n.as_str() == "from") {
            self.advance();
        }
        let word = match self.peek() {
            Tok::Name(n) => n.clone(),
            _ => String::new(),
        };
        match word.as_str() {
            "pass" => {
                self.advance();
                return Ok(St::Pass);
            }
            "break" => {
                self.advance();
                return Ok(St::Break);
            }
            "continue" => {
                self.advance();
                return Ok(St::Continue);
            }
            "return" => {
                self.advance();
                if self.ends_simple() {
                    return Ok(St::Return(None));
                }
                return Ok(St::Return(Some(self.star_list()?)));
            }
            "global" => {
                self.advance();
                return Ok(St::Global(self.names()?));
            }
            "nonlocal" => {
                self.advance();
                return Ok(St::Nonlocal(self.names()?));
            }
            "raise" => {
                self.advance();
                if self.ends_simple() {
                    return Ok(St::Raise(None, None));
                }
                let e = self.expr()?;
                let from = if self.kw("from") { Some(self.expr()?) } else { None };
                return Ok(St::Raise(Some(e), from));
            }
            "assert" => {
                self.advance();
                let c = self.expr()?;
                let m = if self.op(",") { Some(self.expr()?) } else { None };
                return Ok(St::Assert(c, m));
            }
            "del" => {
                self.advance();
                let mut out = vec![self.removed()?];
                while self.op(",") {
                    if self.ends_simple() {
                        break;
                    }
                    out.push(self.removed()?);
                }
                return Ok(St::Del(out));
            }
            "import" => {
                self.advance();
                let mut out = Vec::new();
                loop {
                    let path = self.dotted()?;
                    let other = if self.kw("as") { Some(self.name()?) } else { None };
                    out.push((path, other));
                    if !self.op(",") {
                        return Ok(St::Import(out));
                    }
                }
            }
            "from" => {
                self.advance();
                return self.from_rest();
            }
            "type" => {
                // `type Name = ..`
                if matches!(self.peek_at(1), Tok::Name(n) if !is_keyword(n)) && matches!(self.peek_at(2), Tok::Op("=" | "[")) {
                    let line = self.line();
                    self.advance();
                    let n = self.name()?;
                    let types = self.type_params()?;
                    self.need("=")?;
                    let value = self.expr()?;
                    self.around.pop();
                    let target = self.make(line, Ex::Name(self.known(n)));
                    if self.types.is_none() {
                        let value = self.make(line, Ex::None);
                        return Ok(St::Assign(vec![target], value));
                    }
                    let maker = self.typing(line, "_type_alias");
                    let func = self.make(line, Ex::Name(maker));
                    let shown = self.make(line, Ex::Str(Rc::new(n.text().to_string())));
                    let value = self.later(line, value);
                    let types = self.make(line, Ex::Tuple(types));
                    let args = vec![shown, value, types].into_iter().map(|value| Arg { kind: ArgKind::Pos, value }).collect();
                    let value = self.make(line, Ex::Call(Box::new(func), args));
                    return Ok(St::Assign(vec![target], value));
                }
            }
            _ => {}
        }
        if matches!(self.peek_at(1), Tok::Op(":=")) {
            return self.err("invalid syntax");
        }
        let first = self.star_list()?;
        if self.is_op(":") {
            match &first.k {
                Ex::Name(_) | Ex::Attr(_, _) | Ex::Index(_, _) => {}
                Ex::Tuple(_) | Ex::List(_) => return self.err(&format!("only single target (not {}) can be annotated", describe(&first))),
                _ => return self.err("illegal target for annotation"),
            }
        }
        if self.op(":") {
            let typ = self.expr()?;
            let v = if self.op("=") { Some(self.value_list()?) } else { None };
            return Ok(St::Annotated(first, typ, v));
        }
        if let Tok::Op(op) = self.peek() {
            if let Some(op) = augmented(op) {
                if !matches!(first.k, Ex::Name(_) | Ex::Attr(_, _) | Ex::Index(_, _)) {
                    return self.err(&format!("'{}' is an illegal expression for augmented assignment", describe(&first)));
                }
                self.advance();
                return Ok(St::Aug(first, op, self.value_list()?));
            }
        }
        if !self.is_op("=") {
            return Ok(St::Expr(first));
        }
        let mut items = vec![first];
        while self.op("=") {
            if matches!(self.peek_at(1), Tok::Op(":=")) {
                return self.err("invalid syntax");
            }
            items.push(self.value_list()?);
        }
        let v = match items.pop() {
            Some(v) => v,
            None => return self.err("invalid syntax"),
        };
        for t in items.iter() {
            if matches!(t.k, Ex::Yield(_) | Ex::YieldFrom(_)) {
                return Err(format!("line {}: assignment to yield expression not possible", t.line));
            }
            self.check_target(t, "assign to", match &t.k {
                Ex::Comp(CompKind::Gen, _, _, _) => "",
                Ex::Int(_) | Ex::Big(_, _) | Ex::Float(_) | Ex::Imag(_) | Ex::Str(_) | Ex::Bytes(_) | Ex::FStr(_) | Ex::Ellipsis | Ex::Bin(_, _, _)
                | Ex::Call(_, _) | Ex::Dict(_) | Ex::Set(_) | Ex::Comp(_, _, _, _) | Ex::Await(_) => " here. Maybe you meant '==' instead of '='?",
                Ex::Un(op, _) if *op != "not" => " here. Maybe you meant '==' instead of '='?",
                _ => "",
            })?;
        }
        Ok(St::Assign(items, v))
    }

    fn removed(&mut self) -> P<Expr> {
        let e = self.postfix()?;
        self.check_target(&e, "delete", "")?;
        Ok(e)
    }

    fn check_target(&self, t: &Expr, what: &str, more: &str) -> P<()> {
        match &t.k {
            Ex::Name(_) | Ex::Attr(_, _) | Ex::Index(_, _) => Ok(()),
            Ex::Star(x) if what != "delete" => self.check_target(x, what, ""),
            Ex::Tuple(items) | Ex::List(items) => {
                for x in items.iter() {
                    self.check_target(x, what, "")?;
                }
                Ok(())
            }
            _ => Err(format!("line {}: cannot {} {}{}", t.line, what, describe(t), more)),
        }
    }

    fn from_rest(&mut self) -> P<St> {
        let mut dots = 0;
        loop {
            if self.op(".") {
                dots += 1;
            } else if self.op("...") {
                dots += 3;
            } else {
                break;
            }
        }
        let path = if self.is_kw("import") { String::new() } else { self.dotted()? };
        self.need_kw("import")?;
        if self.op("*") {
            return Ok(St::From(dots, path, Vec::new()));
        }
        let inside = self.op("(");
        let mut names = Vec::new();
        loop {
            let n = self.name()?;
            let other = if self.kw("as") { Some(self.name()?) } else { None };
            names.push((n, other));
            if !self.op(",") || (inside && self.is_op(")")) {
                break;
            }
        }
        if inside {
            self.need(")")?;
        }
        Ok(St::From(dots, path, names))
    }

    // Expressions

    // The right side of an assignment, which may be a `yield`
    fn value_list(&mut self) -> P<Expr> {
        self.star_list()
    }

    // One or more expressions between commas, which make a tuple
    fn star_list(&mut self) -> P<Expr> {
        let line = self.line();
        if self.is_kw("yield") {
            return self.yield_expr();
        }
        let first = self.star_expr()?;
        if !self.is_op(",") {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.op(",") {
            if !self.starts_expr() {
                break;
            }
            items.push(self.star_expr()?);
        }
        Ok(self.make(line, Ex::Tuple(items)))
    }

    fn starts_expr(&self) -> bool {
        match self.peek() {
            Tok::Name(n) => !is_keyword(n) || matches!(n.as_str(), "None" | "True" | "False" | "not" | "lambda" | "await" | "yield"),
            Tok::Op(o) => matches!(*o, "(" | "[" | "{" | "-" | "+" | "~" | "*" | "..."),
            Tok::Newline | Tok::Indent | Tok::Dedent | Tok::Eof => false,
            _ => true,
        }
    }

    fn star_expr(&mut self) -> P<Expr> {
        let line = self.line();
        if self.op("*") {
            let e = self.binary(0)?;
            return Ok(self.make(line, Ex::Star(Box::new(e))));
        }
        self.named()
    }

    fn target_list(&mut self) -> P<Expr> {
        let line = self.line();
        let first = self.target()?;
        if !self.is_op(",") {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.op(",") {
            if self.is_kw("in") {
                break;
            }
            items.push(self.target()?);
        }
        Ok(self.make(line, Ex::Tuple(items)))
    }

    // A target of `for`, `with`, `del` or a comprehension, which stops before `in`
    fn target(&mut self) -> P<Expr> {
        let line = self.line();
        let e = if self.op("*") {
            let e = self.postfix()?;
            self.make(line, Ex::Star(Box::new(e)))
        } else {
            self.postfix()?
        };
        self.check_target(&e, "assign to", "")?;
        Ok(e)
    }

    fn yield_expr(&mut self) -> P<Expr> {
        let line = self.line();
        self.need_kw("yield")?;
        if self.kw("from") {
            let e = self.expr()?;
            return Ok(self.make(line, Ex::YieldFrom(Box::new(e))));
        }
        let v = if self.starts_expr() { Some(Box::new(self.star_list()?)) } else { None };
        Ok(self.make(line, Ex::Yield(v)))
    }

    fn named(&mut self) -> P<Expr> {
        let line = self.line();
        if matches!(self.peek_at(1), Tok::Op(":=")) && !matches!(self.peek(), Tok::Name(n) if matches!(n.as_str(), "True" | "False" | "None")) {
            let n = self.name()?;
            self.advance();
            let v = self.expr()?;
            return Ok(self.make(line, Ex::Walrus(n, Box::new(v))));
        }
        let e = self.expr()?;
        if self.is_op(":=") && !matches!(e.k, Ex::Name(_)) {
            return self.err(&format!("cannot use assignment expressions with {}", describe(&e)));
        }
        Ok(e)
    }

    fn expr(&mut self) -> P<Expr> {
        let line = self.line();
        if self.kw("lambda") {
            let params = self.params(":", false)?;
            self.need(":")?;
            let e = self.expr()?;
            let body = vec![Stmt { line, k: St::Return(Some(e)) }];
            let def = Def {
                name: sym("<lambda>"),
                line,
                id: self.id(),
                params,
                returns: None,
                decorators: Vec::new(),
                body,
                is_async: false,
                types: Vec::new(),
            };
            return Ok(self.make(line, Ex::Lambda(Rc::new(def))));
        }
        let a = self.or_expr()?;
        if self.kw("if") {
            let c = self.or_expr()?;
            self.need_kw("else")?;
            let b = self.expr()?;
            return Ok(self.make(line, Ex::IfExp(Box::new(c), Box::new(a), Box::new(b))));
        }
        Ok(a)
    }

    fn or_expr(&mut self) -> P<Expr> {
        let line = self.line();
        let first = self.and_expr()?;
        if !self.is_kw("or") {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.kw("or") {
            items.push(self.and_expr()?);
        }
        Ok(self.make(line, Ex::Or(items)))
    }

    fn and_expr(&mut self) -> P<Expr> {
        let line = self.line();
        let first = self.not_expr()?;
        if !self.is_kw("and") {
            return Ok(first);
        }
        let mut items = vec![first];
        while self.kw("and") {
            items.push(self.not_expr()?);
        }
        Ok(self.make(line, Ex::And(items)))
    }

    fn not_expr(&mut self) -> P<Expr> {
        let line = self.line();
        if self.kw("not") {
            let e = self.not_expr()?;
            return Ok(self.make(line, Ex::Un("not", Box::new(e))));
        }
        self.comparison()
    }

    fn comparison(&mut self) -> P<Expr> {
        let line = self.line();
        let first = self.binary(0)?;
        let mut rest = Vec::new();
        loop {
            let op = match self.peek() {
                Tok::Op(o) if matches!(*o, "==" | "!=" | "<" | ">" | "<=" | ">=") => *o,
                Tok::Name(n) if n.as_str() == "in" => "in",
                Tok::Name(n) if n.as_str() == "is" => "is",
                Tok::Name(n) if n.as_str() == "not" && matches!(self.peek_at(1), Tok::Name(m) if m.as_str() == "in") => "not in",
                _ => break,
            };
            self.advance();
            let mut op = op;
            if op == "not in" {
                self.advance();
            } else if op == "is" && self.kw("not") {
                op = "is not";
            }
            rest.push((op, self.binary(0)?));
        }
        if rest.is_empty() {
            return Ok(first);
        }
        Ok(self.make(line, Ex::Cmp(Box::new(first), rest)))
    }

    // Binary operators, by how tightly they bind
    fn binary(&mut self, level: usize) -> P<Expr> {
        if level == 6 {
            return self.unary();
        }
        let line = self.line();
        let mut a = self.binary(level + 1)?;
        loop {
            let op = match self.peek() {
                Tok::Op(o) => *o,
                _ => return Ok(a),
            };
            let fits = match level {
                0 => op == "|",
                1 => op == "^",
                2 => op == "&",
                3 => op == "<<" || op == ">>",
                4 => op == "+" || op == "-",
                _ => op == "*" || op == "/" || op == "//" || op == "%" || op == "@",
            };
            if !fits {
                return Ok(a);
            }
            self.advance();
            let b = self.binary(level + 1)?;
            a = self.make(line, Ex::Bin(Box::new(a), op, Box::new(b)));
        }
    }

    fn unary(&mut self) -> P<Expr> {
        let line = self.line();
        for op in ["-", "+", "~"] {
            if self.op(op) {
                let e = self.unary()?;
                // A negative number is a literal of its own.
                let k = match (op, &e.k) {
                    ("-", Ex::Int(v)) => Ex::Int(-*v),
                    ("-", Ex::Float(v)) => Ex::Float(-*v),
                    ("-", Ex::Big(s, 10)) if s.as_str() == "9223372036854775808" => Ex::Int(i64::MIN),
                    _ => Ex::Un(op, Box::new(e)),
                };
                return Ok(self.make(line, k));
            }
        }
        self.power()
    }

    fn power(&mut self) -> P<Expr> {
        let line = self.line();
        let a = if self.kw("await") {
            let e = self.postfix()?;
            self.make(line, Ex::Await(Box::new(e)))
        } else {
            self.postfix()?
        };
        if self.op("**") {
            let b = self.unary()?;
            return Ok(self.make(line, Ex::Bin(Box::new(a), "**", Box::new(b))));
        }
        Ok(a)
    }

    fn postfix(&mut self) -> P<Expr> {
        let line = self.line();
        let mut e = self.atom()?;
        loop {
            if self.op(".") {
                let n = self.name()?;
                e = self.make(line, Ex::Attr(Box::new(e), n));
            } else if self.op("(") {
                let args = self.args()?;
                e = self.call(line, e, args);
            } else if self.op("[") {
                let i = self.subscript()?;
                self.need("]")?;
                e = self.make(line, Ex::Index(Box::new(e), Box::new(i)));
            } else {
                return Ok(e);
            }
        }
    }

    // `runner.bench_func(name, f, x)` of pyperf becomes `runner._bench_func(name, lambda: f(x))`, so that
    // the compiler sees what f is called with.
    fn call(&mut self, line: usize, f: Expr, args: Vec<Arg>) -> Expr {
        let to = match &f.k {
            Ex::Attr(_, name) if name.is("bench_func") => "_bench_func",
            Ex::Attr(_, name) if name.is("bench_time_func") => "_bench_time_func",
            Ex::Attr(_, name) if name.is("bench_async_func") => "_bench_async_func",
            _ => return self.make(line, Ex::Call(Box::new(f), args)),
        };
        let fits = args.len() >= 2 && args.iter().enumerate().all(|(i, a)| match a.kind {
            ArgKind::Pos => i == 0 || matches!(a.value.k, Ex::Name(_) | Ex::Attr(_, _) | Ex::Int(_) | Ex::Float(_) | Ex::Str(_)),
            ArgKind::Kw(_) => i >= 2,
            _ => false,
        });
        let runner = match f.k {
            Ex::Attr(runner, _) if fits => runner,
            k => return self.make(line, Ex::Call(Box::new(Expr { k, ..f }), args)),
        };
        let mut out = Vec::new();
        let mut given = Vec::new();
        let mut func = None;
        let mut params = Vec::new();
        if to == "_bench_time_func" {
            let loops = sym("loops");
            params.push(Param { name: loops, kind: ParamKind::Normal, default: None, typ: None });
            let value = self.make(line, Ex::Name(loops));
            given.push(Arg { kind: ArgKind::Pos, value });
        }
        for (i, a) in args.into_iter().enumerate() {
            if i == 1 {
                func = Some(a.value);
            } else if i == 0 || matches!(a.kind, ArgKind::Kw(_)) {
                out.push(a);
            } else {
                given.push(a);
            }
        }
        let func = match func {
            Some(f) => f,
            None => self.make(line, Ex::None),
        };
        let e = self.make(line, Ex::Call(Box::new(func), given));
        let def = Def {
            name: sym("<lambda>"),
            line,
            id: self.id(),
            params,
            returns: None,
            decorators: Vec::new(),
            body: vec![Stmt { line, k: St::Return(Some(e)) }],
            is_async: false,
            types: Vec::new(),
        };
        let value = self.make(line, Ex::Lambda(Rc::new(def)));
        out.insert(1, Arg { kind: ArgKind::Pos, value });
        let f = self.make(line, Ex::Attr(runner, sym(to)));
        self.make(line, Ex::Call(Box::new(f), out))
    }

    // The arguments of a call, up to its closing parenthesis
    fn args(&mut self) -> P<Vec<Arg>> {
        let mut out = Vec::new();
        while !self.is_op(")") {
            if self.op("*") {
                if out.iter().any(|a: &Arg| a.kind == ArgKind::DStar) {
                    return self.err("iterable argument unpacking follows keyword argument unpacking");
                }
                out.push(Arg { kind: ArgKind::Star, value: self.expr()? });
            } else if self.op("**") {
                out.push(Arg { kind: ArgKind::DStar, value: self.expr()? });
            } else if matches!(self.peek(), Tok::Name(_)) && matches!(self.peek_at(1), Tok::Op("=")) {
                if let Tok::Name(n) = self.peek() {
                    if matches!(n.as_str(), "None" | "True" | "False") {
                        return self.err(&format!("cannot assign to {}", n));
                    }
                }
                let n = self.name()?;
                self.advance();
                if self.is_op(")") || self.is_op(",") {
                    return self.err("expected argument value expression");
                }
                out.push(Arg { kind: ArgKind::Kw(n), value: self.expr()? });
            } else {
                let line = self.line();
                let e = self.named()?;
                let is_comp = self.is_kw("for") || self.is_kw("async");
                let value = if is_comp { self.comp(line, CompKind::Gen, e, None)? } else { e };
                if is_comp && (!out.is_empty() || self.is_op(",") && !matches!(self.peek_at(1), Tok::Op(")"))) {
                    return self.err("Generator expression must be parenthesized");
                }
                if self.is_op("=") {
                    return self.err("expression cannot contain assignment, perhaps you meant \"==\"?");
                }
                if out.iter().any(|a: &Arg| a.kind == ArgKind::DStar) {
                    return self.err("positional argument follows keyword argument unpacking");
                }
                if out.iter().any(|a: &Arg| matches!(a.kind, ArgKind::Kw(_))) {
                    return self.err("positional argument follows keyword argument");
                }
                out.push(Arg { kind: ArgKind::Pos, value });
            }
            if !self.op(",") {
                break;
            }
        }
        self.need(")")?;
        Ok(out)
    }

    fn subscript(&mut self) -> P<Expr> {
        let line = self.line();
        let first = self.slice()?;
        if !self.is_op(",") {
            // `x[*items]` takes a tuple.
            return Ok(if let Ex::Star(_) = first.k { self.make(line, Ex::Tuple(vec![first])) } else { first });
        }
        let mut items = vec![first];
        while self.op(",") {
            if self.is_op("]") {
                break;
            }
            items.push(self.slice()?);
        }
        Ok(self.make(line, Ex::Tuple(items)))
    }

    fn slice(&mut self) -> P<Expr> {
        let line = self.line();
        let mut from = None;
        if !self.is_op(":") {
            let e = self.star_expr()?;
            if !self.is_op(":") {
                return Ok(e);
            }
            from = Some(Box::new(e));
        }
        self.need(":")?;
        let mut to = None;
        let mut step = None;
        if self.starts_expr() {
            to = Some(Box::new(self.expr()?));
        }
        if self.op(":") && self.starts_expr() {
            step = Some(Box::new(self.expr()?));
        }
        Ok(self.make(line, Ex::Slice(from, to, step)))
    }

    fn comp(&mut self, line: usize, kind: CompKind, item: Expr, value: Option<Expr>) -> P<Expr> {
        let mut fors = Vec::new();
        loop {
            let is_async = self.kw("async");
            if !self.kw("for") {
                break;
            }
            let target = self.target_list()?;
            self.need_kw("in")?;
            let iter = self.or_expr()?;
            let mut ifs = Vec::new();
            while self.kw("if") {
                let line = self.line();
                let c = if matches!(self.peek_at(1), Tok::Op(":=")) { self.named()? } else { self.or_expr()? };
                let _ = line;
                ifs.push(c);
            }
            fors.push(For { target, iter, ifs, is_async });
        }
        Ok(self.make(line, Ex::Comp(kind, Rc::new(item), value.map(Box::new), Rc::new(fors))))
    }

    fn atom(&mut self) -> P<Expr> {
        let line = self.line();
        let tok = self.peek().clone();
        let k = match tok {
            Tok::Int(v) => {
                self.advance();
                Ex::Int(v)
            }
            Tok::Big(s, radix) => {
                self.advance();
                Ex::Big(s, radix)
            }
            Tok::Float(v) => {
                self.advance();
                Ex::Float(v)
            }
            Tok::Imag(v) => {
                self.advance();
                Ex::Imag(v)
            }
            Tok::Str(_) | Tok::FStr(_) => self.strings()?,
            Tok::Bytes(first) => {
                let mut all = first;
                self.advance();
                while let Tok::Bytes(more) = self.peek() {
                    all.extend_from_slice(more);
                    self.advance();
                }
                Ex::Bytes(Rc::new(all))
            }
            Tok::Name(n) => match n.as_str() {
                "None" => {
                    self.advance();
                    Ex::None
                }
                "True" => {
                    self.advance();
                    Ex::Bool(true)
                }
                "False" => {
                    self.advance();
                    Ex::Bool(false)
                }
                _ => {
                    let name = self.name()?;
                    Ex::Name(self.known(name))
                }
            },
            Tok::Op("...") => {
                self.advance();
                Ex::Ellipsis
            }
            Tok::Op("(") => {
                self.advance();
                if self.op(")") {
                    return Ok(self.make(line, Ex::Tuple(Vec::new())));
                }
                if self.is_kw("yield") {
                    let e = self.yield_expr()?;
                    self.need(")")?;
                    return Ok(e);
                }
                let first = self.star_expr()?;
                if self.is_kw("for") || self.is_kw("async") {
                    let e = self.comp(line, CompKind::Gen, first, None)?;
                    self.need(")")?;
                    return Ok(e);
                }
                if self.op(")") {
                    if matches!(first.k, Ex::Star(_)) {
                        return self.err("cannot use starred expression here");
                    }
                    return Ok(first);
                }
                let mut items = vec![first];
                while self.op(",") {
                    if self.is_op(")") {
                        break;
                    }
                    items.push(self.star_expr()?);
                }
                self.need(")")?;
                Ex::Tuple(items)
            }
            Tok::Op("[") => {
                self.advance();
                if self.op("]") {
                    return Ok(self.make(line, Ex::List(Vec::new())));
                }
                let first = self.star_expr()?;
                if self.is_kw("for") || self.is_kw("async") {
                    let e = self.comp(line, CompKind::List, first, None)?;
                    self.need("]")?;
                    return Ok(e);
                }
                let mut items = vec![first];
                while self.op(",") {
                    if self.is_op("]") {
                        break;
                    }
                    items.push(self.star_expr()?);
                }
                self.need("]")?;
                Ex::List(items)
            }
            Tok::Op("{") => {
                self.advance();
                return self.braces(line);
            }
            _ => return self.err("invalid syntax"),
        };
        Ok(self.make(line, k))
    }

    fn braces(&mut self, line: usize) -> P<Expr> {
        if self.op("}") {
            return Ok(self.make(line, Ex::Dict(Vec::new())));
        }
        if !self.is_op("**") {
            let first = self.star_expr()?;
            if !self.is_op(":") {
                if self.is_kw("for") || self.is_kw("async") {
                    let e = self.comp(line, CompKind::Set, first, None)?;
                    self.need("}")?;
                    return Ok(e);
                }
                let mut items = vec![first];
                while self.op(",") {
                    if self.is_op("}") {
                        break;
                    }
                    items.push(self.star_expr()?);
                }
                self.need("}")?;
                return Ok(self.make(line, Ex::Set(items)));
            }
            self.advance();
            let v = self.expr()?;
            if self.is_kw("for") || self.is_kw("async") {
                let e = self.comp(line, CompKind::Dict, first, Some(v))?;
                self.need("}")?;
                return Ok(e);
            }
            let mut items = vec![(Some(first), v)];
            if self.op(",") {
                self.dict_items(&mut items)?;
            }
            self.need("}")?;
            return Ok(self.make(line, Ex::Dict(items)));
        }
        let mut items = Vec::new();
        self.dict_items(&mut items)?;
        self.need("}")?;
        Ok(self.make(line, Ex::Dict(items)))
    }

    fn dict_items(&mut self, items: &mut Vec<(Option<Expr>, Expr)>) -> P<()> {
        while !self.is_op("}") {
            if self.op("**") {
                items.push((None, self.binary(0)?));
            } else {
                let k = self.expr()?;
                self.need(":")?;
                items.push((Some(k), self.expr()?));
            }
            if !self.op(",") {
                break;
            }
        }
        Ok(())
    }

    // String literals side by side are one string.
    fn strings(&mut self) -> P<Ex> {
        let mut parts: Vec<FPart> = Vec::new();
        let mut formatted = false;
        loop {
            match self.peek().clone() {
                Tok::Str(s) => {
                    self.advance();
                    add_text(&mut parts, &s);
                }
                Tok::FStr(items) => {
                    self.advance();
                    formatted = true;
                    self.fparts(items, &mut parts)?;
                }
                _ => break,
            }
        }
        if formatted {
            return Ok(Ex::FStr(parts));
        }
        match parts.pop() {
            Some(FPart::Lit(s)) => Ok(Ex::Str(Rc::new(s))),
            _ => Ok(Ex::Str(Rc::new(String::new()))),
        }
    }

    fn fparts(&mut self, items: Vec<FTok>, out: &mut Vec<FPart>) -> P<()> {
        for item in items {
            match item {
                FTok::Lit(s) => add_text(out, &s),
                FTok::Value(source, line, conversion, spec) => {
                    let toks = tokenize(&source, line, true)?;
                    let mut inner = Parser {
                        toks, pos: 0, next_id: self.next_id, around: self.around.clone(), before: Vec::new(), types: self.types,
                    };
                    let e = inner.star_list()?;
                    if !matches!(inner.peek(), Tok::Eof) {
                        return inner.err("f-string: invalid syntax");
                    }
                    self.next_id = inner.next_id;
                    let mut format = Vec::new();
                    self.fparts(spec, &mut format)?;
                    out.push(FPart::Value(e, conversion, format));
                }
            }
        }
        Ok(())
    }
}

fn add_text(parts: &mut Vec<FPart>, s: &str) {
    if let Some(FPart::Lit(last)) = parts.last_mut() {
        last.push_str(s);
        return;
    }
    if !s.is_empty() {
        parts.push(FPart::Lit(s.to_string()));
    }
}
