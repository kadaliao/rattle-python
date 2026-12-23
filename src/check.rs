// What Python takes as an error of syntax although the text has the form of a program: a name that is a parameter and global,
// `yield` in a comprehension, a pattern that hides the ones after it. The messages are those of CPython.

use crate::ast::*;
use std::collections::HashMap;

type C<T> = Result<T, String>;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Module,
    Func,
    Class,
    Comp,
    // An annotation that is kept as text
    Note,
}

const USED: u8 = 1;
const SET: u8 = 2;
const NOTED: u8 = 4;
const PARAM: u8 = 8;
const GLOBAL: u8 = 16;
const NONLOCAL: u8 = 32;
// A variable of a loop in a comprehension
const LOOP: u8 = 64;

struct Scope {
    kind: Kind,
    is_async: bool,
    names: HashMap<Sym, u8>,
    // The lines of the first `global` or `nonlocal` with the name
    said: HashMap<Sym, usize>,
    // Names that a function in here, or this one, takes from outside
    outer: Vec<(usize, Sym)>,
    yields: bool,
    // The line of a `return` with a value
    returns: Option<usize>,
    loops: usize,
}

pub struct Check {
    scopes: Vec<Scope>,
    // How deep the walk is in what a comprehension goes over
    sources: usize,
    // `await` may stand outside of functions.
    pub top_await: bool,
    // The statements at the start that import from __future__, less those that are checked
    futures: usize,
    // Whether annotations are kept as text
    keeps_hints: bool,
}

const FEATURES: [&str; 10] = [
    "nested_scopes", "generators", "division", "absolute_import", "with_statement", "print_function", "unicode_literals", "barry_as_FLUFL",
    "generator_stop", "annotations",
];

fn fail<T>(line: usize, text: String) -> C<T> {
    Err(format!("line {}: {}", line, text))
}

pub fn check(body: &[Stmt], top_await: bool) -> C<()> {
    let rest = match body {
        [Stmt { k: St::Expr(Expr { k: Ex::Str(_), .. }), .. }, rest @ ..] => rest,
        _ => body,
    };
    let futures = rest.iter().take_while(|s| matches!(&s.k, St::From(0, path, _) if path.as_str() == "__future__")).count();
    let mut c = Check { scopes: Vec::new(), sources: 0, top_await, futures, keeps_hints: crate::written::keeps_hints(body) };
    c.open(Kind::Module, false);
    c.body(body)?;
    c.close()
}

impl Check {
    fn open(&mut self, kind: Kind, is_async: bool) {
        self.scopes.push(Scope { kind, is_async, names: HashMap::new(), said: HashMap::new(), outer: Vec::new(), yields: false, returns: None, loops: 0 });
    }

    fn close(&mut self) -> C<()> {
        let s = match self.scopes.pop() {
            Some(s) => s,
            None => return Ok(()),
        };
        if s.is_async && s.yields {
            if let Some(line) = s.returns {
                return fail(line, "'return' with value in async generator".to_string());
            }
        }
        for (line, name) in s.outer {
            let own = s.names.get(&name).copied().unwrap_or(0);
            let found = match s.kind {
                Kind::Func => own & (SET | PARAM) != 0 && own & (GLOBAL | NONLOCAL) == 0,
                Kind::Class => name.is("__class__"),
                _ => false,
            };
            if found {
                continue;
            }
            match self.scopes.last_mut() {
                Some(above) if s.kind != Kind::Module => above.outer.push((line, name)),
                _ => return fail(line, format!("no binding for nonlocal '{}' found", name.text())),
            }
        }
        Ok(())
    }

    fn here(&mut self) -> &mut Scope {
        let n = self.scopes.len() - 1;
        &mut self.scopes[n]
    }

    fn mark(&mut self, name: Sym, flag: u8) {
        *self.here().names.entry(name).or_insert(0) |= flag;
    }

    fn body(&mut self, body: &[Stmt]) -> C<()> {
        for s in body.iter() {
            self.stmt(s)?;
        }
        Ok(())
    }

    fn all(&mut self, items: &[Expr]) -> C<()> {
        for x in items.iter() {
            self.expr(x)?;
        }
        Ok(())
    }

    fn some(&mut self, e: &Option<Expr>) -> C<()> {
        match e {
            Some(e) => self.expr(e),
            None => Ok(()),
        }
    }

    fn hint(&mut self, typ: &Expr) -> C<()> {
        if !self.keeps_hints {
            return self.expr(typ);
        }
        self.open(Kind::Note, false);
        self.expr(typ)?;
        self.scopes.pop();
        Ok(())
    }

    // What an annotation that is kept as text can't have
    fn not_in_hint(&mut self, line: usize, what: &str) -> C<()> {
        if self.here().kind == Kind::Note {
            return fail(line, format!("{} expression cannot be used within an annotation", what));
        }
        Ok(())
    }

    fn bind(&mut self, line: usize, name: Sym) -> C<()> {
        if name.is("__debug__") {
            return fail(line, "cannot assign to __debug__".to_string());
        }
        self.mark(name, SET);
        Ok(())
    }

    fn target(&mut self, e: &Expr) -> C<()> {
        match &e.k {
            Ex::Name(n) => self.bind(e.line, *n),
            Ex::Star(x) => self.target(x),
            Ex::Tuple(items) | Ex::List(items) => {
                if items.iter().filter(|x| matches!(x.k, Ex::Star(_))).count() > 1 {
                    return fail(e.line, "multiple starred expressions in assignment".to_string());
                }
                for x in items.iter() {
                    self.target(x)?;
                }
                Ok(())
            }
            Ex::Attr(x, n) => {
                if n.is("__debug__") {
                    return fail(e.line, "cannot assign to __debug__".to_string());
                }
                self.expr(x)
            }
            _ => self.expr(e),
        }
    }

    fn declare(&mut self, line: usize, names: &[Sym], flag: u8) -> C<()> {
        let word = if flag == GLOBAL { "global" } else { "nonlocal" };
        if flag == NONLOCAL && self.here().kind == Kind::Module {
            return fail(line, "nonlocal declaration not allowed at module level".to_string());
        }
        for n in names.iter() {
            let had = self.here().names.get(n).copied().unwrap_or(0);
            let name = n.text();
            if had & PARAM != 0 {
                return fail(line, format!("name '{}' is parameter and {}", name, word));
            }
            if had & USED != 0 {
                return fail(line, format!("name '{}' is used prior to {} declaration", name, word));
            }
            if had & NOTED != 0 {
                return fail(line, format!("annotated name '{}' can't be {}", name, word));
            }
            if had & SET != 0 {
                return fail(line, format!("name '{}' is assigned to before {} declaration", name, word));
            }
            if had & (GLOBAL | NONLOCAL) & !flag != 0 {
                let line = self.here().said.get(n).copied().unwrap_or(line);
                return fail(line, format!("name '{}' is nonlocal and global", name));
            }
            self.mark(*n, flag);
            self.here().said.entry(*n).or_insert(line);
            if flag == NONLOCAL {
                let at = self.scopes.len();
                // The class of the methods around is there by this name.
                if n.is("__class__") && self.scopes.iter().any(|s| s.kind == Kind::Class) {
                    continue;
                }
                if at > 1 {
                    self.scopes[at - 2].outer.push((line, *n));
                }
            }
        }
        Ok(())
    }

    fn def(&mut self, d: &Def) -> C<()> {
        for p in d.params.iter() {
            self.some(&p.default)?;
        }
        for p in d.params.iter() {
            if let Some(typ) = &p.typ {
                self.hint(typ)?;
            }
        }
        if let Some(typ) = &d.returns {
            self.hint(typ)?;
        }
        self.open(Kind::Func, d.is_async);
        for p in d.params.iter() {
            if p.name.is("__debug__") {
                return fail(d.line, "cannot assign to __debug__".to_string());
            }
            if self.here().names.contains_key(&p.name) {
                return fail(d.line, format!("duplicate argument '{}' in function definition", p.name.text()));
            }
            self.mark(p.name, PARAM);
        }
        let sources = self.sources;
        if !d.name.is("<lambda>") {
            self.sources = 0;
        }
        self.body(&d.body)?;
        self.sources = sources;
        self.close()
    }

    fn stmt(&mut self, s: &Stmt) -> C<()> {
        match &s.k {
            St::Expr(e) => self.expr(e),
            St::Assign(targets, v) => {
                for t in targets.iter() {
                    if matches!(t.k, Ex::Star(_)) {
                        return fail(s.line, "starred assignment target must be in a list or tuple".to_string());
                    }
                    self.target(t)?;
                }
                if matches!(v.k, Ex::Star(_)) {
                    return fail(s.line, "can't use starred expression here".to_string());
                }
                self.expr(v)
            }
            St::Annotated(t, typ, v) => {
                if let Ex::Name(n) = &t.k {
                    let had = self.here().names.get(n).copied().unwrap_or(0);
                    if had & (GLOBAL | NONLOCAL) != 0 && self.here().kind != Kind::Module {
                        let word = if had & GLOBAL != 0 { "global" } else { "nonlocal" };
                        return fail(s.line, format!("annotated name '{}' can't be {}", n.text(), word));
                    }
                    self.mark(*n, NOTED | SET);
                } else {
                    self.target(t)?;
                }
                self.hint(typ)?;
                self.some(v)
            }
            St::Aug(t, _, v) => {
                self.target(t)?;
                self.expr(v)
            }
            St::If(c, a, b) => {
                self.expr(c)?;
                self.body(a)?;
                self.body(b)
            }
            St::While(c, a, b) => {
                self.expr(c)?;
                self.here().loops += 1;
                self.body(a)?;
                self.here().loops -= 1;
                self.body(b)
            }
            St::For(t, v, a, b, is_async) => {
                if *is_async {
                    self.needs_async(s.line, "'async for'")?;
                }
                self.target(t)?;
                self.expr(v)?;
                self.here().loops += 1;
                self.body(a)?;
                self.here().loops -= 1;
                self.body(b)
            }
            St::Def(d) => {
                self.bind(s.line, d.name)?;
                self.all(&d.decorators)?;
                self.def(d)
            }
            St::Class(c) => {
                self.bind(s.line, c.name)?;
                self.all(&c.decorators)?;
                self.args(s.line, &c.bases)?;
                self.open(Kind::Class, false);
                self.body(&c.body)?;
                self.close()
            }
            St::Return(v) => {
                if self.here().kind != Kind::Func {
                    return fail(s.line, "'return' outside function".to_string());
                }
                if let Some(v) = v {
                    self.here().returns = Some(s.line);
                    self.expr(v)?;
                }
                Ok(())
            }
            St::Break if self.here().loops == 0 => fail(s.line, "'break' outside loop".to_string()),
            St::Continue if self.here().loops == 0 => fail(s.line, "'continue' not properly in loop".to_string()),
            St::Break | St::Continue | St::Pass => Ok(()),
            St::Global(names) => self.declare(s.line, names, GLOBAL),
            St::Nonlocal(names) => self.declare(s.line, names, NONLOCAL),
            St::Try(body, handlers, orelse, last) => {
                self.body(body)?;
                for (i, h) in handlers.iter().enumerate() {
                    if h.typ.is_none() && i + 1 < handlers.len() {
                        return fail(h.line, "default 'except:' must be last".to_string());
                    }
                    self.some(&h.typ)?;
                    if let Some(n) = h.name {
                        self.bind(h.line, n)?;
                    }
                    self.body(&h.body)?;
                }
                self.body(orelse)?;
                self.body(last)
            }
            St::Raise(a, b) => {
                self.some(a)?;
                self.some(b)
            }
            St::Assert(a, b) => {
                self.expr(a)?;
                self.some(b)
            }
            St::Del(items) => {
                for t in items.iter() {
                    if matches!(t.k, Ex::Star(_)) {
                        return fail(s.line, "cannot delete starred".to_string());
                    }
                    if matches!(&t.k, Ex::Name(n) if n.is("__debug__")) {
                        return fail(s.line, "cannot delete __debug__".to_string());
                    }
                    self.target(t)?;
                }
                Ok(())
            }
            St::Import(items) => {
                for (path, other) in items.iter() {
                    match other {
                        Some(n) => self.bind(s.line, *n)?,
                        None => self.bind(s.line, sym(path.split('.').next().unwrap_or("")))?,
                    }
                }
                Ok(())
            }
            St::From(dots, path, names) => {
                if *dots == 0 && path.as_str() == "__future__" {
                    if self.futures == 0 {
                        return fail(s.line, "from __future__ imports must occur at the beginning of the file".to_string());
                    }
                    self.futures -= 1;
                    if names.is_empty() {
                        return fail(s.line, "future feature * is not defined".to_string());
                    }
                    for (n, _) in names.iter() {
                        let name = n.text();
                        if name.as_str() == "braces" {
                            return fail(s.line, "not a chance".to_string());
                        }
                        if !FEATURES.contains(&name.as_str()) {
                            return fail(s.line, format!("future feature {} is not defined", name));
                        }
                    }
                }
                if names.is_empty() && self.here().kind != Kind::Module {
                    return fail(s.line, "import * only allowed at module level".to_string());
                }
                for (n, other) in names.iter() {
                    self.bind(s.line, other.unwrap_or(*n))?;
                }
                Ok(())
            }
            St::With(items, body, is_async) => {
                if *is_async {
                    self.needs_async(s.line, "'async with'")?;
                }
                for (e, t) in items.iter() {
                    self.expr(e)?;
                    if let Some(t) = t {
                        self.target(t)?;
                    }
                }
                self.body(body)
            }
            St::Match(v, cases) => {
                self.expr(v)?;
                for (i, c) in cases.iter().enumerate() {
                    if c.guard.is_none() && i + 1 < cases.len() {
                        self.no_more(c.line, &c.pattern)?;
                    }
                    let mut names = Vec::new();
                    self.pattern(c.line, &c.pattern, &mut names)?;
                    for n in names {
                        self.bind(c.line, n)?;
                    }
                    self.some(&c.guard)?;
                    self.body(&c.body)?;
                }
                Ok(())
            }
        }
    }

    // A pattern that always fits must be the last one.
    fn no_more(&self, line: usize, p: &Pattern) -> C<()> {
        match p {
            Pattern::Any(None) => fail(line, "wildcard makes remaining patterns unreachable".to_string()),
            Pattern::Any(Some(n)) => fail(line, format!("name capture '{}' makes remaining patterns unreachable", n.text())),
            Pattern::As(p, _) => self.no_more(line, p),
            Pattern::Or(items) => match items.last() {
                Some(p) => self.no_more(line, p),
                None => Ok(()),
            },
            _ => Ok(()),
        }
    }

    fn pattern(&mut self, line: usize, p: &Pattern, names: &mut Vec<Sym>) -> C<()> {
        let add = |names: &mut Vec<Sym>, n: Sym| {
            if names.contains(&n) {
                return fail(line, format!("multiple assignments to name '{}' in pattern", n.text()));
            }
            names.push(n);
            Ok(())
        };
        match p {
            Pattern::Any(None) | Pattern::Rest(None) => Ok(()),
            Pattern::Any(Some(n)) | Pattern::Rest(Some(n)) => add(names, *n),
            Pattern::Value(e) => self.expr(e),
            Pattern::Seq(items) => {
                if items.iter().filter(|x| matches!(x, Pattern::Rest(_))).count() > 1 {
                    return fail(line, "multiple starred names in sequence pattern".to_string());
                }
                for x in items.iter() {
                    self.pattern(line, x, names)?;
                }
                Ok(())
            }
            Pattern::Map(items, rest) => {
                let mut keys: Vec<String> = Vec::new();
                for (key, x) in items.iter() {
                    if let Some((text, shown)) = constant(key) {
                        if keys.contains(&text) {
                            return fail(line, format!("mapping pattern checks duplicate key ({})", shown));
                        }
                        keys.push(text);
                    }
                    self.expr(key)?;
                    self.pattern(line, x, names)?;
                }
                match rest {
                    Some(n) => add(names, *n),
                    None => Ok(()),
                }
            }
            Pattern::Class(e, items, named) => {
                self.expr(e)?;
                for x in items.iter() {
                    self.pattern(line, x, names)?;
                }
                for (i, (n, x)) in named.iter().enumerate() {
                    if named[..i].iter().any(|(m, _)| m == n) {
                        return fail(line, format!("attribute name repeated in class pattern: {}", n.text()));
                    }
                    self.pattern(line, x, names)?;
                }
                Ok(())
            }
            Pattern::Or(items) => {
                let mut first: Option<Vec<Sym>> = None;
                for (i, x) in items.iter().enumerate() {
                    if i + 1 < items.len() {
                        self.no_more(line, x)?;
                    }
                    let mut own = Vec::new();
                    self.pattern(line, x, &mut own)?;
                    match &first {
                        None => first = Some(own),
                        Some(known) => if own.len() != known.len() || own.iter().any(|n| !known.contains(n)) {
                            return fail(line, "alternative patterns bind different names".to_string());
                        },
                    }
                }
                for n in first.unwrap_or_default() {
                    add(names, n)?;
                }
                Ok(())
            }
            Pattern::As(p, n) => {
                self.pattern(line, p, names)?;
                add(names, *n)
            }
        }
    }

    // The scope of the function, class or module that a comprehension stands in
    fn around(&self) -> &Scope {
        let mut i = self.scopes.len() - 1;
        while self.scopes[i].kind == Kind::Comp {
            i -= 1;
        }
        &self.scopes[i]
    }

    fn needs_async(&self, line: usize, what: &str) -> C<()> {
        // A generator expression with an `await` in it is an asynchronous one, which may stand anywhere.
        if self.scopes.iter().rev().take_while(|s| s.kind == Kind::Comp).any(|s| s.is_async) {
            return Ok(());
        }
        let s = self.around();
        if s.kind == Kind::Func && s.is_async || s.kind == Kind::Module && self.top_await {
            return Ok(());
        }
        if what == "'await'" && s.kind != Kind::Func && self.here_kind() != Kind::Comp {
            return fail(line, "'await' outside function".to_string());
        }
        if what.is_empty() {
            return fail(line, "asynchronous comprehension outside of an asynchronous function".to_string());
        }
        fail(line, format!("{} outside async function", what))
    }

    fn here_kind(&self) -> Kind {
        self.scopes[self.scopes.len() - 1].kind
    }

    fn args(&mut self, line: usize, args: &[Arg]) -> C<()> {
        let mut named: Vec<Sym> = Vec::new();
        for a in args.iter() {
            if let ArgKind::Kw(n) = &a.kind {
                if n.is("__debug__") {
                    return fail(line, "cannot assign to __debug__".to_string());
                }
                if named.contains(n) {
                    return fail(line, format!("keyword argument repeated: {}", n.text()));
                }
                named.push(*n);
            }
            self.expr(&a.value)?;
        }
        Ok(())
    }

    fn walrus(&mut self, line: usize, name: Sym) -> C<()> {
        if self.sources > 0 {
            return fail(line, "assignment expression cannot be used in a comprehension iterable expression".to_string());
        }
        if name.is("__debug__") {
            return fail(line, "cannot assign to __debug__".to_string());
        }
        let mut i = self.scopes.len() - 1;
        while self.scopes[i].kind == Kind::Comp {
            if self.scopes[i].names.get(&name).copied().unwrap_or(0) & LOOP != 0 {
                return fail(line, format!("assignment expression cannot rebind comprehension iteration variable '{}'", name.text()));
            }
            *self.scopes[i].names.entry(name).or_insert(0) |= SET;
            i -= 1;
            if self.scopes[i].kind == Kind::Class {
                return fail(line, "assignment expression within a comprehension cannot be used in a class body".to_string());
            }
        }
        *self.scopes[i].names.entry(name).or_insert(0) |= SET;
        Ok(())
    }

    // The variables of a loop in a comprehension
    fn loop_target(&mut self, e: &Expr) -> C<()> {
        match &e.k {
            Ex::Name(n) => {
                if self.here().names.get(n).copied().unwrap_or(0) & SET != 0 {
                    return fail(e.line, format!("comprehension inner loop cannot rebind assignment expression target '{}'", n.text()));
                }
                self.mark(*n, LOOP);
                Ok(())
            }
            Ex::Star(x) => self.loop_target(x),
            Ex::Tuple(items) | Ex::List(items) => {
                for x in items.iter() {
                    self.loop_target(x)?;
                }
                Ok(())
            }
            _ => self.expr(e),
        }
    }

    fn expr(&mut self, e: &Expr) -> C<()> {
        match &e.k {
            Ex::Name(n) => {
                self.mark(*n, USED);
                Ok(())
            }
            Ex::Int(_) | Ex::Big(_, _) | Ex::Float(_) | Ex::Imag(_) | Ex::Str(_) | Ex::Bytes(_) | Ex::Bool(_) | Ex::None | Ex::Ellipsis => Ok(()),
            Ex::FStr(parts) => {
                for p in parts.iter() {
                    self.fpart(p)?;
                }
                Ok(())
            }
            Ex::List(items) | Ex::Tuple(items) | Ex::Set(items) | Ex::And(items) | Ex::Or(items) => self.all(items),
            Ex::Dict(items) => {
                for (k, v) in items.iter() {
                    self.some(k)?;
                    self.expr(v)?;
                }
                Ok(())
            }
            Ex::Bin(a, _, b) | Ex::Index(a, b) => {
                self.expr(a)?;
                self.expr(b)
            }
            Ex::Un(_, a) | Ex::Star(a) | Ex::Attr(a, _) => self.expr(a),
            Ex::Cmp(a, rest) => {
                self.expr(a)?;
                for (_, x) in rest.iter() {
                    self.expr(x)?;
                }
                Ok(())
            }
            Ex::Call(f, args) => {
                self.expr(f)?;
                self.args(e.line, args)
            }
            Ex::Slice(a, b, c) => {
                for x in [a, b, c] {
                    if let Some(x) = x {
                        self.expr(x)?;
                    }
                }
                Ok(())
            }
            Ex::Lambda(d) => self.def(d),
            Ex::IfExp(a, b, c) => {
                self.expr(a)?;
                self.expr(b)?;
                self.expr(c)
            }
            Ex::Comp(kind, item, value, loops) => {
                if loops.iter().any(|l| l.is_async) && *kind != CompKind::Gen {
                    self.needs_async(e.line, "")?;
                }
                self.sources += 1;
                if let Some(first) = loops.first() {
                    self.expr(&first.iter)?;
                }
                self.sources -= 1;
                self.open(Kind::Comp, *kind == CompKind::Gen);
                for (i, l) in loops.iter().enumerate() {
                    self.loop_target(&l.target)?;
                    if i > 0 {
                        self.sources += 1;
                        self.expr(&l.iter)?;
                        self.sources -= 1;
                    }
                    self.all(&l.ifs)?;
                }
                if let Some(v) = value {
                    self.expr(v)?;
                }
                self.expr(item)?;
                if self.here().yields {
                    let what = match kind {
                        CompKind::List => "list comprehension",
                        CompKind::Set => "set comprehension",
                        CompKind::Dict => "dict comprehension",
                        CompKind::Gen => "generator expression",
                    };
                    return fail(e.line, format!("'yield' inside {}", what));
                }
                self.close()
            }
            Ex::Yield(_) | Ex::YieldFrom(_) => {
                self.not_in_hint(e.line, "yield")?;
                let s = self.here();
                s.yields = true;
                if s.kind != Kind::Func && s.kind != Kind::Comp {
                    return fail(e.line, "'yield' outside function".to_string());
                }
                match &e.k {
                    Ex::Yield(Some(v)) => self.expr(v),
                    Ex::YieldFrom(v) => {
                        if self.here().is_async && self.here_kind() != Kind::Comp {
                            return fail(e.line, "'yield from' inside async function".to_string());
                        }
                        self.expr(v)
                    }
                    _ => Ok(()),
                }
            }
            Ex::Await(v) => {
                self.not_in_hint(e.line, "await")?;
                self.needs_async(e.line, "'await'")?;
                self.expr(v)
            }
            Ex::Walrus(n, v) => {
                self.not_in_hint(e.line, "named")?;
                self.walrus(e.line, *n)?;
                self.expr(v)
            }
        }
    }

    fn fpart(&mut self, p: &FPart) -> C<()> {
        if let FPart::Value(e, _, spec) = p {
            self.expr(e)?;
            for p in spec.iter() {
                self.fpart(p)?;
            }
        }
        Ok(())
    }
}

// What a key of a pattern is, so that equal ones are the same, and how it looks
fn constant(e: &Expr) -> Option<(String, String)> {
    let number = |v: f64| if v == v.trunc() && v.abs() < 1e16 { format!("{}", v as i64) } else { format!("{}", v) };
    Some(match &e.k {
        Ex::Int(v) => (format!("{}", v), format!("{}", v)),
        Ex::Bool(b) => ((*b as i64).to_string(), if *b { "True".to_string() } else { "False".to_string() }),
        Ex::Float(v) => (number(*v), format!("{:?}", v)),
        Ex::Imag(v) => (if *v == 0.0 { "0".to_string() } else { format!("{}j", number(*v)) }, format!("{}j", number(*v))),
        Ex::None => ("None".to_string(), "None".to_string()),
        Ex::Str(s) => (format!("'{}'", s), format!("'{}'", s)),
        Ex::Bytes(s) => (format!("b{:?}", s), format!("b'{}'", String::from_utf8_lossy(s))),
        Ex::Un("-", a) => {
            let (text, shown) = constant(a)?;
            (if text == "0" { text } else { format!("-{}", text) }, format!("-{}", shown))
        }
        Ex::Bin(a, op, b) => {
            let ((a, x), (b, y)) = (constant(a)?, constant(b)?);
            (if b == "0" { a } else { format!("{}{}{}", a, op, b) }, format!("({}{}{})", x, op, y))
        }
        _ => return None,
    })
}
