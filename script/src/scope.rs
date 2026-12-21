// Where the names of a function, class or module are kept.

use crate::ast::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Module,
    Func,
    Class,
}

pub struct Scope {
    pub kind: Kind,
    // The names in the order in which they first have a value here
    pub bound: Vec<Sym>,
    has: HashSet<Sym>,
    pub globals: HashSet<Sym>,
    outer: HashSet<Sym>,
    used: HashSet<Sym>,
    // The functions and classes within, by their numbers
    children: Vec<(usize, Scope)>,
    // The names that functions within share, and those that come from around
    pub cells: Vec<Sym>,
    pub free: Vec<Sym>,
    pub is_generator: bool,
}

pub type Scopes = HashMap<usize, Rc<Scope>>;

fn new_scope(kind: Kind) -> Scope {
    Scope {
        kind, bound: Vec::new(), has: HashSet::new(), globals: HashSet::new(), outer: HashSet::new(), used: HashSet::new(),
        children: Vec::new(), cells: Vec::new(), free: Vec::new(), is_generator: false,
    }
}

impl Scope {
    fn bind(&mut self, n: Sym) {
        if self.globals.contains(&n) || self.outer.contains(&n) {
            self.used.insert(n);
        } else if self.has.insert(n) {
            self.bound.push(n);
        }
    }

    pub fn binds(&self, n: Sym) -> bool {
        self.has.contains(&n)
    }

    fn body(&mut self, body: &[Stmt]) {
        // `global` and `nonlocal` hold for the whole body.
        self.declared(body);
        for s in body.iter() {
            self.stmt(s);
        }
    }

    fn declared(&mut self, body: &[Stmt]) {
        for s in body.iter() {
            match &s.k {
                St::Global(names) => for n in names.iter() {
                    self.globals.insert(*n);
                },
                St::Nonlocal(names) => for n in names.iter() {
                    self.outer.insert(*n);
                },
                St::If(_, a, b) | St::While(_, a, b) | St::For(_, _, a, b, _) => {
                    self.declared(a);
                    self.declared(b);
                }
                St::Try(a, handlers, b, c) => {
                    self.declared(a);
                    for h in handlers.iter() {
                        self.declared(&h.body);
                    }
                    self.declared(b);
                    self.declared(c);
                }
                St::With(_, a, _) => self.declared(a),
                St::Match(_, cases) => for c in cases.iter() {
                    self.declared(&c.body);
                },
                _ => {}
            }
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match &s.k {
            St::Expr(e) => self.expr(e),
            St::Assign(targets, v) => {
                self.expr(v);
                for t in targets.iter() {
                    self.target(t);
                }
            }
            St::Annotated(t, typ, v) => {
                if let Some(v) = v {
                    self.expr(v);
                }
                if self.kind != Kind::Func {
                    self.expr(typ);
                }
                self.target(t);
            }
            St::Aug(t, _, v) => {
                self.expr(t);
                self.expr(v);
                self.target(t);
            }
            St::If(c, a, b) | St::While(c, a, b) => {
                self.expr(c);
                self.stmts(a);
                self.stmts(b);
            }
            St::For(t, it, a, b, _) => {
                self.expr(it);
                self.target(t);
                self.stmts(a);
                self.stmts(b);
            }
            St::Def(def) => {
                for d in def.decorators.iter() {
                    self.expr(d);
                }
                self.function(def);
                self.bind(def.name);
            }
            St::Class(class) => {
                for d in class.decorators.iter() {
                    self.expr(d);
                }
                for a in class.bases.iter() {
                    self.expr(&a.value);
                }
                let mut inner = new_scope(Kind::Class);
                inner.body(&class.body);
                self.children.push((class.id, inner));
                self.bind(class.name);
            }
            St::Return(Some(e)) => self.expr(e),
            St::Try(a, handlers, b, c) => {
                self.stmts(a);
                for h in handlers.iter() {
                    if let Some(t) = &h.typ {
                        self.expr(t);
                    }
                    if let Some(n) = h.name {
                        self.bind(n);
                    }
                    self.stmts(&h.body);
                }
                self.stmts(b);
                self.stmts(c);
            }
            St::Raise(a, b) => for e in [a, b] {
                if let Some(e) = e {
                    self.expr(e);
                }
            },
            St::Assert(a, b) => {
                self.expr(a);
                if let Some(b) = b {
                    self.expr(b);
                }
            }
            St::Del(items) => for t in items.iter() {
                self.target(t);
            },
            St::Import(items) => for (path, other) in items.iter() {
                self.bind(match other {
                    Some(n) => *n,
                    None => sym(path.split('.').next().unwrap_or("")),
                });
            },
            St::From(_, _, names) => for (n, other) in names.iter() {
                self.bind(match other {
                    Some(o) => *o,
                    None => *n,
                });
            },
            St::With(items, body, _) => {
                for (e, t) in items.iter() {
                    self.expr(e);
                    if let Some(t) = t {
                        self.target(t);
                    }
                }
                self.stmts(body);
            }
            St::Match(e, cases) => {
                self.expr(e);
                for c in cases.iter() {
                    self.pattern(&c.pattern);
                    if let Some(g) = &c.guard {
                        self.expr(g);
                    }
                    self.stmts(&c.body);
                }
            }
            _ => {}
        }
    }

    fn stmts(&mut self, body: &[Stmt]) {
        for s in body.iter() {
            self.stmt(s);
        }
    }

    fn pattern(&mut self, p: &Pattern) {
        match p {
            Pattern::Any(n) | Pattern::Rest(n) => if let Some(n) = n {
                self.bind(*n);
            },
            Pattern::Value(e) => self.expr(e),
            Pattern::Seq(items) | Pattern::Or(items) => for x in items.iter() {
                self.pattern(x);
            },
            Pattern::Map(items, rest) => {
                for (k, x) in items.iter() {
                    self.expr(k);
                    self.pattern(x);
                }
                if let Some(n) = rest {
                    self.bind(*n);
                }
            }
            Pattern::Class(class, items, named) => {
                self.expr(class);
                for x in items.iter() {
                    self.pattern(x);
                }
                for (_, x) in named.iter() {
                    self.pattern(x);
                }
            }
            Pattern::As(x, n) => {
                self.pattern(x);
                self.bind(*n);
            }
        }
    }

    fn target(&mut self, t: &Expr) {
        match &t.k {
            Ex::Name(n) => self.bind(*n),
            Ex::Tuple(items) | Ex::List(items) => for x in items.iter() {
                self.target(x);
            },
            Ex::Star(x) => self.target(x),
            _ => self.expr(t),
        }
    }

    fn function(&mut self, def: &Def) {
        let mut inner = new_scope(Kind::Func);
        for p in def.params.iter() {
            if let Some(d) = &p.default {
                self.expr(d);
            }
            if let Some(t) = &p.typ {
                self.expr(t);
            }
            inner.bind(p.name);
        }
        if let Some(t) = &def.returns {
            self.expr(t);
        }
        inner.body(&def.body);
        self.children.push((def.id, inner));
    }

    // Adds what a comprehension within sets with `:=`.
    fn comprehension(&mut self, id: usize, kind: CompKind, item: &Expr, value: &Option<Box<Expr>>, fors: &[For]) {
        self.expr(&fors[0].iter);
        let mut inner = new_scope(Kind::Func);
        inner.bind(sym(".0"));
        let mut set = Vec::new();
        for f in fors.iter() {
            for e in f.ifs.iter() {
                walrus_names(e, &mut set);
            }
        }
        walrus_names(item, &mut set);
        for n in set {
            self.bind(n);
            inner.outer.insert(n);
        }
        for (i, f) in fors.iter().enumerate() {
            if i > 0 {
                inner.expr(&f.iter);
            }
            inner.target(&f.target);
            for e in f.ifs.iter() {
                inner.expr(e);
            }
        }
        inner.expr(item);
        if let Some(v) = value {
            inner.expr(v);
        }
        inner.is_generator = kind == CompKind::Gen;
        self.children.push((id, inner));
    }

    fn expr(&mut self, e: &Expr) {
        match &e.k {
            Ex::Name(n) => {
                self.used.insert(*n);
                if n.is("super") {
                    self.used.insert(sym("__class__"));
                }
            }
            Ex::Lambda(def) => self.function(def),
            Ex::Comp(kind, item, value, fors) => self.comprehension(e.id, *kind, item, value, fors),
            Ex::Walrus(n, v) => {
                self.expr(v);
                self.bind(*n);
            }
            Ex::Yield(v) => {
                self.is_generator = true;
                if let Some(v) = v {
                    self.expr(v);
                }
            }
            Ex::YieldFrom(v) => {
                self.is_generator = true;
                self.expr(v);
            }
            _ => for x in parts(e) {
                self.expr(x);
            },
        }
    }

    // Tells which names the functions within share, now that those of the functions around are known.
    fn resolve(&mut self, around: &HashSet<Sym>) {
        let mut inner = around.clone();
        match self.kind {
            Kind::Func => {
                inner.extend(self.has.iter().copied());
                for n in self.globals.iter() {
                    inner.remove(n);
                }
            }
            Kind::Class => {
                inner.insert(sym("__class__"));
            }
            Kind::Module => {}
        }
        let mut wanted: HashSet<Sym> = HashSet::new();
        for (_, child) in self.children.iter_mut() {
            child.resolve(&inner);
            wanted.extend(child.free.iter().copied());
        }
        let own = sym("__class__");
        match self.kind {
            Kind::Func => self.cells = self.bound.iter().copied().filter(|n| wanted.contains(n)).collect(),
            Kind::Class => if wanted.contains(&own) {
                self.cells = vec![own];
            },
            Kind::Module => {}
        }
        if self.kind == Kind::Class {
            wanted.remove(&own);
        }
        wanted.extend(self.used.iter().copied());
        let mut free: Vec<Sym> = wanted.into_iter().filter(|n| {
            around.contains(n) && !self.globals.contains(n) && (self.kind == Kind::Class || !self.has.contains(n))
        }).collect();
        free.sort_by_key(|n| n.0);
        self.free = free;
    }

    fn collect(self, id: usize, out: &mut Scopes) {
        let mut scope = self;
        let children = std::mem::take(&mut scope.children);
        out.insert(id, Rc::new(scope));
        for (id, child) in children {
            child.collect(id, out);
        }
    }
}

fn walrus_names(e: &Expr, out: &mut Vec<Sym>) {
    match &e.k {
        Ex::Walrus(n, v) => {
            out.push(*n);
            walrus_names(v, out);
        }
        Ex::Lambda(_) => {}
        Ex::Comp(_, item, value, fors) => {
            walrus_names(item, out);
            if let Some(v) = value {
                walrus_names(v, out);
            }
            for f in fors.iter() {
                for x in f.ifs.iter() {
                    walrus_names(x, out);
                }
            }
        }
        _ => for x in parts(e) {
            walrus_names(x, out);
        },
    }
}

fn format_parts<'a>(items: &'a [FPart], out: &mut Vec<&'a Expr>) {
    for p in items.iter() {
        if let FPart::Value(e, _, spec) = p {
            out.push(e);
            format_parts(spec, out);
        }
    }
}

// The expressions directly within one that isn't a function or a comprehension
pub fn parts(e: &Expr) -> Vec<&Expr> {
    let mut out: Vec<&Expr> = Vec::new();
    match &e.k {
        Ex::FStr(items) => format_parts(items, &mut out),
        Ex::List(items) | Ex::Tuple(items) | Ex::Set(items) | Ex::And(items) | Ex::Or(items) => out.extend(items.iter()),
        Ex::Dict(items) => for (k, v) in items.iter() {
            if let Some(k) = k {
                out.push(k);
            }
            out.push(v);
        },
        Ex::Bin(a, _, b) | Ex::Index(a, b) => {
            out.push(a);
            out.push(b);
        }
        Ex::Un(_, a) | Ex::Star(a) | Ex::Attr(a, _) | Ex::YieldFrom(a) | Ex::Await(a) | Ex::Walrus(_, a) => out.push(a),
        Ex::Cmp(a, more) => {
            out.push(a);
            out.extend(more.iter().map(|(_, x)| x));
        }
        Ex::Call(f, args) => {
            out.push(f);
            out.extend(args.iter().map(|a| &a.value));
        }
        Ex::Slice(a, b, c) => for x in [a, b, c] {
            if let Some(x) = x {
                out.push(x);
            }
        },
        Ex::IfExp(a, b, c) => {
            out.push(a);
            out.push(b);
            out.push(c);
        }
        Ex::Yield(Some(v)) => out.push(v),
        _ => {}
    }
    out
}

// The scopes of a module and of all functions and classes in it. The module's own has the number 0.
pub fn scopes(body: &[Stmt]) -> Scopes {
    let mut top = new_scope(Kind::Module);
    top.body(body);
    top.resolve(&HashSet::new());
    let mut out = HashMap::new();
    top.collect(0, &mut out);
    out
}
