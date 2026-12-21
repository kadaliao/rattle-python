// A recursive descent parser for the Python subset.

use crate::ast::*;
use crate::lexer::{tokenize, Tok, Token};
use std::rc::Rc;

pub type P<T> = Result<T, String>;

pub struct Parser {
    toks: Vec<Token>,
    pos: usize,
}

fn is_keyword(s: &str) -> bool {
    s == "if" || s == "elif" || s == "else" || s == "while" || s == "for" || s == "in" || s == "def"
        || s == "class" || s == "return" || s == "break" || s == "continue" || s == "pass" || s == "and"
        || s == "or" || s == "not" || s == "is" || s == "lambda" || s == "try" || s == "except"
        || s == "finally" || s == "raise" || s == "global" || s == "nonlocal" || s == "assert" || s == "del"
        || s == "import" || s == "from" || s == "as" || s == "with" || s == "yield"
}

impl Parser {
    pub fn new(toks: Vec<Token>) -> Parser {
        Parser { toks, pos: 0 }
    }

    fn peek(&self) -> &Tok {
        &self.toks[self.pos].tok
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
        Err(format!("line {}: {}", self.line(), msg))
    }

    fn is_op(&self, s: &str) -> bool {
        match self.peek() {
            Tok::Op(o) => o.as_str() == s,
            _ => false,
        }
    }

    fn is_kw(&self, s: &str) -> bool {
        match self.peek() {
            Tok::Name(o) => o.as_str() == s,
            _ => false,
        }
    }

    fn is_newline(&self) -> bool {
        matches!(self.peek(), Tok::Newline)
    }

    fn is_eof(&self) -> bool {
        matches!(self.peek(), Tok::Eof)
    }

    fn accept_op(&mut self, s: &str) -> bool {
        if self.is_op(s) {
            self.advance();
            return true;
        }
        false
    }

    fn accept_kw(&mut self, s: &str) -> bool {
        if self.is_kw(s) {
            self.advance();
            return true;
        }
        false
    }

    fn expect_op(&mut self, s: &str) -> P<()> {
        if self.accept_op(s) {
            return Ok(());
        }
        self.err(&format!("invalid syntax: expected '{}'", s))
    }

    fn expect_name(&mut self) -> P<String> {
        let t = self.peek().clone();
        match t {
            Tok::Name(n) => {
                self.advance();
                Ok(n)
            }
            _ => self.err("invalid syntax: expected a name"),
        }
    }

    pub fn parse_program(&mut self) -> P<Vec<Stmt>> {
        let mut out = Vec::new();
        loop {
            if self.is_eof() {
                break;
            }
            if self.is_newline() {
                self.advance();
                continue;
            }
            self.parse_stmt(&mut out)?;
        }
        Ok(out)
    }

    fn parse_block(&mut self) -> P<Vec<Stmt>> {
        self.expect_op(":")?;
        let mut out = Vec::new();
        if self.is_newline() {
            self.advance();
            if !matches!(self.peek(), Tok::Indent) {
                return self.err("expected an indented block");
            }
            self.advance();
            loop {
                if matches!(self.peek(), Tok::Dedent) {
                    self.advance();
                    break;
                }
                if self.is_eof() {
                    break;
                }
                if self.is_newline() {
                    self.advance();
                    continue;
                }
                self.parse_stmt(&mut out)?;
            }
        } else {
            self.parse_simple_line(&mut out)?;
        }
        Ok(out)
    }

    fn parse_stmt(&mut self, out: &mut Vec<Stmt>) -> P<()> {
        let line = self.line();
        if self.accept_kw("if") {
            let s = self.parse_if(line)?;
            out.push(s);
            return Ok(());
        }
        if self.accept_kw("while") {
            let cond = self.parse_test()?;
            let body = self.parse_block()?;
            let orelse = if self.accept_kw("else") { self.parse_block()? } else { Vec::new() };
            out.push(Stmt { line, kind: Kind::While(cond, body, orelse) });
            return Ok(());
        }
        if self.accept_kw("for") {
            let target = self.parse_target_list()?;
            if !self.accept_kw("in") {
                return self.err("invalid syntax: expected 'in'");
            }
            let iter = self.parse_testlist()?;
            let body = self.parse_block()?;
            let orelse = if self.accept_kw("else") { self.parse_block()? } else { Vec::new() };
            out.push(Stmt { line, kind: Kind::For(target, iter, body, orelse) });
            return Ok(());
        }
        if self.accept_kw("def") {
            let name = self.expect_name()?;
            self.expect_op("(")?;
            let (params, vararg, kwarg) = self.parse_params(")")?;
            self.expect_op(")")?;
            let returns = if self.accept_op("->") { Some(self.parse_test()?) } else { None };
            let body = self.parse_block()?;
            out.push(Stmt { line, kind: Kind::Def(Rc::new(FuncDef { name, params, vararg, kwarg, returns, body })) });
            return Ok(());
        }
        if self.accept_kw("class") {
            let name = self.expect_name()?;
            let mut bases = Vec::new();
            if self.accept_op("(") {
                while !self.is_op(")") {
                    let b = self.parse_test()?;
                    if self.accept_op("=") {
                        self.parse_test()?;
                    } else {
                        bases.push(b);
                    }
                    if !self.accept_op(",") {
                        break;
                    }
                }
                self.expect_op(")")?;
            }
            let body = self.parse_block()?;
            out.push(Stmt { line, kind: Kind::Class(name, bases, body) });
            return Ok(());
        }
        if self.accept_kw("try") {
            let body = self.parse_block()?;
            let mut handlers = Vec::new();
            while self.accept_kw("except") {
                let mut typ = None;
                let mut name = None;
                if !self.is_op(":") {
                    typ = Some(self.parse_test()?);
                    if self.accept_kw("as") {
                        name = Some(self.expect_name()?);
                    }
                }
                let hbody = self.parse_block()?;
                handlers.push(Handler { typ, name, body: hbody });
            }
            let orelse = if self.accept_kw("else") { self.parse_block()? } else { Vec::new() };
            let finally = if self.accept_kw("finally") { self.parse_block()? } else { Vec::new() };
            out.push(Stmt { line, kind: Kind::Try(body, handlers, orelse, finally) });
            return Ok(());
        }
        if self.is_op("@") {
            return self.err("decorators are not supported");
        }
        if self.is_kw("with") || self.is_kw("yield") || self.is_kw("async") {
            return self.err("this statement is not supported");
        }
        self.parse_simple_line(out)
    }

    // The `if` or `elif` is already consumed.
    fn parse_if(&mut self, line: usize) -> P<Stmt> {
        let cond = self.parse_test()?;
        let body = self.parse_block()?;
        let mut orelse = Vec::new();
        let next = self.line();
        if self.accept_kw("elif") {
            let nested = self.parse_if(next)?;
            orelse.push(nested);
        } else if self.accept_kw("else") {
            orelse = self.parse_block()?;
        }
        Ok(Stmt { line, kind: Kind::If(cond, body, orelse) })
    }

    fn parse_params(&mut self, end: &str) -> P<(Vec<Param>, Option<String>, Option<String>)> {
        let mut params = Vec::new();
        let mut vararg = None;
        let mut kwarg = None;
        loop {
            if self.is_op(end) {
                break;
            }
            if self.accept_op("*") {
                if !self.is_op(",") {
                    vararg = Some(self.expect_name()?);
                }
            } else if self.accept_op("**") {
                kwarg = Some(self.expect_name()?);
            } else if self.accept_op("/") {
            } else {
                let name = self.expect_name()?;
                let typ = if end == ")" && self.accept_op(":") { Some(self.parse_test()?) } else { None };
                let default = if self.accept_op("=") { Some(self.parse_test()?) } else { None };
                params.push(Param { name, typ, default });
            }
            if !self.accept_op(",") {
                break;
            }
        }
        Ok((params, vararg, kwarg))
    }

    fn at_stmt_end(&self) -> bool {
        self.is_newline() || self.is_eof() || self.is_op(";")
    }

    fn parse_simple_line(&mut self, out: &mut Vec<Stmt>) -> P<()> {
        loop {
            let line = self.line();
            let kind = self.parse_simple()?;
            out.push(Stmt { line, kind });
            if self.accept_op(";") {
                if self.is_newline() || self.is_eof() {
                    break;
                }
                continue;
            }
            break;
        }
        if self.is_newline() {
            self.advance();
            return Ok(());
        }
        if self.is_eof() {
            return Ok(());
        }
        self.err("invalid syntax")
    }

    fn parse_simple(&mut self) -> P<Kind> {
        if self.accept_kw("pass") {
            return Ok(Kind::Pass);
        }
        if self.accept_kw("break") {
            return Ok(Kind::Break);
        }
        if self.accept_kw("continue") {
            return Ok(Kind::Continue);
        }
        if self.accept_kw("return") {
            if self.at_stmt_end() {
                return Ok(Kind::Return(None));
            }
            let e = self.parse_testlist()?;
            return Ok(Kind::Return(Some(e)));
        }
        if self.is_kw("global") || self.is_kw("nonlocal") {
            let is_global = self.is_kw("global");
            self.advance();
            let mut names = Vec::new();
            names.push(self.expect_name()?);
            while self.accept_op(",") {
                names.push(self.expect_name()?);
            }
            return Ok(if is_global { Kind::Global(names) } else { Kind::Nonlocal(names) });
        }
        if self.accept_kw("raise") {
            if self.at_stmt_end() {
                return Ok(Kind::Raise(None));
            }
            let e = self.parse_test()?;
            if self.accept_kw("from") {
                self.parse_test()?;
            }
            return Ok(Kind::Raise(Some(e)));
        }
        if self.accept_kw("assert") {
            let cond = self.parse_test()?;
            let msg = if self.accept_op(",") { Some(self.parse_test()?) } else { None };
            return Ok(Kind::Assert(cond, msg));
        }
        if self.accept_kw("del") {
            let t = self.parse_target_list()?;
            let targets = match t {
                Expr::Tuple(items) => items,
                other => {
                    let mut v = Vec::new();
                    v.push(other);
                    v
                }
            };
            return Ok(Kind::Del(targets));
        }
        if self.is_kw("import") || self.is_kw("from") {
            let mut text = String::new();
            while !self.at_stmt_end() {
                let t = self.peek().clone();
                match t {
                    Tok::Name(n) => {
                        text.push_str(&n);
                        text.push(' ');
                    }
                    Tok::Op(o) => text.push_str(&o),
                    _ => {}
                }
                self.advance();
            }
            return Ok(Kind::Import(text));
        }
        let first = self.parse_testlist()?;
        if self.is_op("=") {
            let mut exprs = Vec::new();
            exprs.push(first);
            while self.accept_op("=") {
                let e = self.parse_testlist()?;
                exprs.push(e);
            }
            let value = match exprs.pop() {
                Some(v) => v,
                None => return self.err("invalid syntax"),
            };
            return Ok(Kind::Assign(exprs, value));
        }
        let t = self.peek().clone();
        if let Tok::Op(o) = t {
            let s = o.as_str();
            if s == "+=" || s == "-=" || s == "*=" || s == "/=" || s == "//=" || s == "%=" || s == "**="
                || s == "&=" || s == "|=" || s == "^=" || s == "<<=" || s == ">>="
            {
                self.advance();
                let value = self.parse_testlist()?;
                let op = s[..s.len() - 1].to_string();
                return Ok(Kind::AugAssign(first, op, value));
            }
            if s == ":" && matches!(first, Expr::Name(_)) {
                self.advance();
                let typ = self.parse_test()?;
                let value = if self.accept_op("=") { Some(self.parse_testlist()?) } else { None };
                return Ok(Kind::Annotated(first, typ, value));
            }
        }
        Ok(Kind::Expr(first))
    }

    fn at_expr_end(&self) -> bool {
        if self.is_newline() || self.is_eof() {
            return true;
        }
        self.is_op(")") || self.is_op("]") || self.is_op("}") || self.is_op("=") || self.is_op(";") || self.is_op(":")
    }

    pub fn parse_testlist(&mut self) -> P<Expr> {
        let first = self.parse_test()?;
        if !self.is_op(",") {
            return Ok(first);
        }
        let mut items = Vec::new();
        items.push(first);
        while self.accept_op(",") {
            if self.at_expr_end() {
                break;
            }
            let e = self.parse_test()?;
            items.push(e);
        }
        Ok(Expr::Tuple(items))
    }

    fn parse_target_list(&mut self) -> P<Expr> {
        let first = self.parse_bin(0)?;
        if !self.is_op(",") {
            return Ok(first);
        }
        let mut items = Vec::new();
        items.push(first);
        while self.accept_op(",") {
            if self.is_kw("in") || self.at_expr_end() {
                break;
            }
            let e = self.parse_bin(0)?;
            items.push(e);
        }
        Ok(Expr::Tuple(items))
    }

    fn parse_test(&mut self) -> P<Expr> {
        if self.accept_kw("lambda") {
            let (params, vararg, kwarg) = self.parse_params(":")?;
            self.expect_op(":")?;
            let body_expr = self.parse_test()?;
            let mut body = Vec::new();
            body.push(Stmt { line: self.line(), kind: Kind::Return(Some(body_expr)) });
            let def = FuncDef { name: "<lambda>".to_string(), params, vararg, kwarg, returns: None, body };
            return Ok(Expr::Lambda(Rc::new(def)));
        }
        let e = self.parse_or()?;
        if self.accept_kw("if") {
            let c = self.parse_or()?;
            if !self.accept_kw("else") {
                return self.err("invalid syntax: expected 'else'");
            }
            let other = self.parse_test()?;
            return Ok(Expr::IfExp(Box::new(c), Box::new(e), Box::new(other)));
        }
        Ok(e)
    }

    fn parse_or(&mut self) -> P<Expr> {
        let mut left = self.parse_and()?;
        while self.accept_kw("or") {
            let right = self.parse_and()?;
            left = Expr::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> P<Expr> {
        let mut left = self.parse_not()?;
        while self.accept_kw("and") {
            let right = self.parse_not()?;
            left = Expr::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> P<Expr> {
        if self.accept_kw("not") {
            let e = self.parse_not()?;
            return Ok(Expr::Not(Box::new(e)));
        }
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> P<Expr> {
        let first = self.parse_bin(0)?;
        let mut rest: Vec<(String, Expr)> = Vec::new();
        loop {
            let op: String;
            if self.is_op("==") || self.is_op("!=") || self.is_op("<") || self.is_op(">") || self.is_op("<=")
                || self.is_op(">=")
            {
                let t = self.peek().clone();
                op = match t {
                    Tok::Op(o) => o,
                    _ => String::new(),
                };
                self.advance();
            } else if self.is_kw("in") {
                self.advance();
                op = "in".to_string();
            } else if self.is_kw("not") {
                let next_is_in = match &self.toks[self.pos + 1].tok {
                    Tok::Name(n) => n.as_str() == "in",
                    _ => false,
                };
                if !next_is_in {
                    break;
                }
                self.advance();
                self.advance();
                op = "not in".to_string();
            } else if self.is_kw("is") {
                self.advance();
                op = if self.accept_kw("not") { "is not".to_string() } else { "is".to_string() };
            } else {
                break;
            }
            let rhs = self.parse_bin(0)?;
            rest.push((op, rhs));
        }
        if rest.is_empty() {
            Ok(first)
        } else {
            Ok(Expr::Compare(Box::new(first), rest))
        }
    }

    fn bin_op_at(&self, level: usize) -> Option<String> {
        let o = match self.peek() {
            Tok::Op(o) => o.as_str(),
            _ => return None,
        };
        let ok = match level {
            0 => o == "|",
            1 => o == "^",
            2 => o == "&",
            3 => o == "<<" || o == ">>",
            4 => o == "+" || o == "-",
            _ => o == "*" || o == "/" || o == "//" || o == "%",
        };
        if ok {
            Some(o.to_string())
        } else {
            None
        }
    }

    // Binary operators, from `|` at level 0 down to `*` at level 5.
    fn parse_bin(&mut self, level: usize) -> P<Expr> {
        if level >= 6 {
            return self.parse_factor();
        }
        let mut left = self.parse_bin(level + 1)?;
        loop {
            match self.bin_op_at(level) {
                Some(op) => {
                    self.advance();
                    let right = self.parse_bin(level + 1)?;
                    left = Expr::BinOp(Box::new(left), op, Box::new(right));
                }
                None => break,
            }
        }
        Ok(left)
    }

    fn parse_factor(&mut self) -> P<Expr> {
        if self.accept_op("-") {
            let e = self.parse_factor()?;
            return Ok(Expr::Unary("-".to_string(), Box::new(e)));
        }
        if self.accept_op("+") {
            let e = self.parse_factor()?;
            return Ok(Expr::Unary("+".to_string(), Box::new(e)));
        }
        if self.accept_op("~") {
            let e = self.parse_factor()?;
            return Ok(Expr::Unary("~".to_string(), Box::new(e)));
        }
        let base = self.parse_postfix()?;
        if self.accept_op("**") {
            let exp = self.parse_factor()?;
            return Ok(Expr::BinOp(Box::new(base), "**".to_string(), Box::new(exp)));
        }
        Ok(base)
    }

    fn parse_postfix(&mut self) -> P<Expr> {
        let mut e = self.parse_atom()?;
        loop {
            if self.accept_op("(") {
                let (args, kwargs) = self.parse_call_args()?;
                e = Expr::Call(Box::new(e), args, kwargs);
            } else if self.accept_op("[") {
                e = self.parse_subscript(e)?;
            } else if self.accept_op(".") {
                let name = self.expect_name()?;
                e = Expr::Attr(Box::new(e), name);
            } else {
                break;
            }
        }
        Ok(e)
    }

    fn parse_call_args(&mut self) -> P<(Vec<Expr>, Vec<(String, Expr)>)> {
        let mut args = Vec::new();
        let mut kwargs = Vec::new();
        loop {
            if self.accept_op(")") {
                break;
            }
            if self.accept_op("*") {
                let e = self.parse_test()?;
                args.push(Expr::Star(Box::new(e)));
            } else if self.accept_op("**") {
                let e = self.parse_test()?;
                kwargs.push(("**".to_string(), e));
            } else {
                let is_keyword_arg = match self.peek() {
                    Tok::Name(_) => match &self.toks[self.pos + 1].tok {
                        Tok::Op(o) => o.as_str() == "=",
                        _ => false,
                    },
                    _ => false,
                };
                if is_keyword_arg {
                    let name = self.expect_name()?;
                    self.advance();
                    let e = self.parse_test()?;
                    kwargs.push((name, e));
                } else {
                    let e = self.parse_test()?;
                    if self.is_kw("for") {
                        let comps = self.parse_comp_clauses()?;
                        args.push(Expr::ListComp(Box::new(e), comps));
                    } else {
                        args.push(e);
                    }
                }
            }
            if !self.accept_op(",") {
                self.expect_op(")")?;
                break;
            }
        }
        Ok((args, kwargs))
    }

    // The `[` is already consumed.
    fn parse_subscript(&mut self, obj: Expr) -> P<Expr> {
        let mut lo = None;
        let mut hi = None;
        let mut step = None;
        if !self.is_op(":") {
            let e = self.parse_testlist()?;
            if !self.is_op(":") {
                self.expect_op("]")?;
                return Ok(Expr::Index(Box::new(obj), Box::new(e)));
            }
            lo = Some(Box::new(e));
        }
        self.expect_op(":")?;
        if !self.is_op(":") && !self.is_op("]") {
            hi = Some(Box::new(self.parse_test()?));
        }
        if self.accept_op(":") {
            if !self.is_op("]") {
                step = Some(Box::new(self.parse_test()?));
            }
        }
        self.expect_op("]")?;
        Ok(Expr::Slice(Box::new(obj), lo, hi, step))
    }

    fn parse_comp_clauses(&mut self) -> P<Vec<Comp>> {
        let mut comps = Vec::new();
        while self.accept_kw("for") {
            let target = self.parse_target_list()?;
            if !self.accept_kw("in") {
                return self.err("invalid syntax: expected 'in'");
            }
            let iter = self.parse_or()?;
            let mut ifs = Vec::new();
            while self.accept_kw("if") {
                let c = self.parse_or()?;
                ifs.push(c);
            }
            comps.push(Comp { target, iter, ifs });
        }
        Ok(comps)
    }

    fn parse_atom(&mut self) -> P<Expr> {
        let t = self.peek().clone();
        match t {
            Tok::Int(v) => {
                self.advance();
                Ok(Expr::Int(v))
            }
            Tok::Float(v) => {
                self.advance();
                Ok(Expr::Float(v))
            }
            Tok::Str(_) | Tok::FStr(_) => self.parse_strings(),
            Tok::Name(n) => {
                if n.as_str() == "True" {
                    self.advance();
                    return Ok(Expr::Bool(true));
                }
                if n.as_str() == "False" {
                    self.advance();
                    return Ok(Expr::Bool(false));
                }
                if n.as_str() == "None" {
                    self.advance();
                    return Ok(Expr::None);
                }
                if is_keyword(&n) {
                    return self.err(&format!("invalid syntax near '{}'", n));
                }
                self.advance();
                Ok(Expr::Name(n))
            }
            Tok::Op(o) => {
                if o.as_str() == "(" {
                    self.advance();
                    if self.accept_op(")") {
                        return Ok(Expr::Tuple(Vec::new()));
                    }
                    let e = self.parse_testlist()?;
                    if self.is_kw("for") {
                        let comps = self.parse_comp_clauses()?;
                        self.expect_op(")")?;
                        return Ok(Expr::ListComp(Box::new(e), comps));
                    }
                    self.expect_op(")")?;
                    return Ok(e);
                }
                if o.as_str() == "[" {
                    self.advance();
                    if self.accept_op("]") {
                        return Ok(Expr::List(Vec::new()));
                    }
                    let first = self.parse_test()?;
                    if self.is_kw("for") {
                        let comps = self.parse_comp_clauses()?;
                        self.expect_op("]")?;
                        return Ok(Expr::ListComp(Box::new(first), comps));
                    }
                    let mut items = Vec::new();
                    items.push(first);
                    while self.accept_op(",") {
                        if self.is_op("]") {
                            break;
                        }
                        let e = self.parse_test()?;
                        items.push(e);
                    }
                    self.expect_op("]")?;
                    return Ok(Expr::List(items));
                }
                if o.as_str() == "{" {
                    self.advance();
                    if self.accept_op("}") {
                        return Ok(Expr::Dict(Vec::new()));
                    }
                    let k = self.parse_test()?;
                    if !self.accept_op(":") {
                        return self.err("set literals are not supported");
                    }
                    let v = self.parse_test()?;
                    if self.is_kw("for") {
                        let comps = self.parse_comp_clauses()?;
                        self.expect_op("}")?;
                        return Ok(Expr::DictComp(Box::new(k), Box::new(v), comps));
                    }
                    let mut pairs = Vec::new();
                    pairs.push((k, v));
                    while self.accept_op(",") {
                        if self.is_op("}") {
                            break;
                        }
                        let k2 = self.parse_test()?;
                        self.expect_op(":")?;
                        let v2 = self.parse_test()?;
                        pairs.push((k2, v2));
                    }
                    self.expect_op("}")?;
                    return Ok(Expr::Dict(pairs));
                }
                if o.as_str() == "..." {
                    self.advance();
                    return Ok(Expr::None);
                }
                self.err(&format!("invalid syntax near '{}'", o))
            }
            _ => self.err("invalid syntax"),
        }
    }

    // Adjacent string literals are joined, as in Python.
    fn parse_strings(&mut self) -> P<Expr> {
        let mut parts: Vec<FPart> = Vec::new();
        let mut any_f = false;
        loop {
            let t = self.peek().clone();
            match t {
                Tok::Str(s) => {
                    self.advance();
                    parts.push(FPart::Lit(s));
                }
                Tok::FStr(s) => {
                    self.advance();
                    any_f = true;
                    self.parse_fstring(&s, &mut parts)?;
                }
                _ => break,
            }
        }
        if !any_f {
            let mut s = String::new();
            for p in parts.iter() {
                if let FPart::Lit(t) = p {
                    s.push_str(t);
                }
            }
            return Ok(Expr::Str(Rc::new(s)));
        }
        Ok(Expr::FStr(parts))
    }

    fn parse_fstring(&self, raw: &str, parts: &mut Vec<FPart>) -> P<()> {
        let chars: Vec<char> = raw.chars().collect();
        let n = chars.len();
        let mut i = 0;
        let mut lit = String::new();
        while i < n {
            let c = chars[i];
            if c == '{' {
                if i + 1 < n && chars[i + 1] == '{' {
                    lit.push('{');
                    i += 2;
                    continue;
                }
                let mut depth = 0i32;
                let mut j = i + 1;
                let mut expr = String::new();
                let mut spec = String::new();
                let mut conv = ' ';
                let mut in_spec = false;
                let mut quote = ' ';
                while j < n {
                    let d = chars[j];
                    if quote != ' ' {
                        if d == quote {
                            quote = ' ';
                        }
                        expr.push(d);
                        j += 1;
                        continue;
                    }
                    if in_spec {
                        if d == '}' {
                            break;
                        }
                        spec.push(d);
                        j += 1;
                        continue;
                    }
                    if d == '\'' || d == '"' {
                        quote = d;
                        expr.push(d);
                    } else if d == '(' || d == '[' || d == '{' {
                        depth += 1;
                        expr.push(d);
                    } else if d == ')' || d == ']' {
                        depth -= 1;
                        expr.push(d);
                    } else if d == '}' {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                        expr.push(d);
                    } else if d == '!' && depth == 0 && j + 1 < n && chars[j + 1] != '=' {
                        conv = chars[j + 1];
                        j += 1;
                    } else if d == ':' && depth == 0 {
                        in_spec = true;
                    } else {
                        expr.push(d);
                    }
                    j += 1;
                }
                if j >= n {
                    return Err(format!("line {}: f-string: expecting '}}'", self.line()));
                }
                if !lit.is_empty() {
                    parts.push(FPart::Lit(lit));
                    lit = String::new();
                }
                // `{x=}` stands for `x=` and the value.
                let shown = expr.trim_end();
                let last = shown.trim_end_matches('=');
                if shown.len() == last.len() + 1 && !last.ends_with('!') && !last.ends_with('<') && !last.ends_with('>') {
                    parts.push(FPart::Lit(expr.clone()));
                    expr = last.to_string();
                    if conv == ' ' && spec.is_empty() {
                        conv = 'r';
                    }
                }
                let toks = match tokenize(expr.trim()) {
                    Ok(toks) => toks,
                    Err(_) => return Err(format!("line {}: f-string: invalid expression '{}'", self.line(), expr)),
                };
                let mut sub = Parser::new(toks);
                let e = match sub.parse_testlist() {
                    Ok(e) if sub.is_newline() || sub.is_eof() => e,
                    _ => return Err(format!("line {}: f-string: invalid expression '{}'", self.line(), expr)),
                };
                parts.push(FPart::Expr(e, conv, spec));
                i = j + 1;
            } else if c == '}' {
                if i + 1 < n && chars[i + 1] == '}' {
                    i += 2;
                } else {
                    i += 1;
                }
                lit.push('}');
            } else {
                lit.push(c);
                i += 1;
            }
        }
        if !lit.is_empty() {
            parts.push(FPart::Lit(lit));
        }
        Ok(())
    }
}
