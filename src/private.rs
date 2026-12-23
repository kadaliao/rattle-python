// The private names of classes: in the body of `class C`, `__x` stands for `_C__x`.

use crate::ast::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

thread_local! {
    // The names as the program writes them
    static WRITTEN: RefCell<Option<HashMap<Sym, Sym>>> = const { RefCell::new(None) };
}

// The name that a function or a class shows
pub fn shown(n: Sym) -> Rc<String> {
    WRITTEN.with(|all| match &*all.borrow() {
        Some(all) => all.get(&n).copied().unwrap_or(n),
        None => n,
    }).text()
}

pub fn parse(src: &str, first_id: usize) -> Result<(Vec<Stmt>, usize), String> {
    let (mut body, next) = crate::parser::parse(src, first_id)?;
    Private { class: None }.body(&mut body);
    Ok((body, next))
}

struct Private {
    // The name of the class around, without the underscores that it begins with
    class: Option<String>,
}

impl Private {
    fn name(&self, n: &mut Sym) {
        if let Some(class) = &self.class {
            let text = n.text();
            if text.starts_with("__") && !text.ends_with("__") && !text.contains('.') {
                let own = *n;
                *n = sym(&format!("_{}{}", class, text));
                WRITTEN.with(|all| all.borrow_mut().get_or_insert_with(HashMap::new).insert(*n, own));
            }
        }
    }

    fn names(&self, all: &mut Vec<Sym>) {
        for n in all.iter_mut() {
            self.name(n);
        }
    }

    // What an import binds: a private name needs one of its own.
    fn bound(&self, own: Sym, other: &mut Option<Sym>) {
        let mut n = match other {
            Some(n) => *n,
            None => own,
        };
        self.name(&mut n);
        if other.is_some() || n != own {
            *other = Some(n);
        }
    }

    fn body(&self, all: &mut Vec<Stmt>) {
        for s in all.iter_mut() {
            self.stmt(s);
        }
    }

    fn stmt(&self, s: &mut Stmt) {
        match &mut s.k {
            St::Expr(e) => self.expr(e),
            St::Assign(targets, e) => {
                self.exprs(targets);
                self.expr(e);
            }
            St::Annotated(target, typ, e) => {
                self.expr(target);
                self.expr(typ);
                self.maybe(e);
            }
            St::Aug(target, _, e) => {
                self.expr(target);
                self.expr(e);
            }
            St::If(e, a, b) | St::While(e, a, b) => {
                self.expr(e);
                self.body(a);
                self.body(b);
            }
            St::For(target, e, a, b, _) => {
                self.expr(target);
                self.expr(e);
                self.body(a);
                self.body(b);
            }
            St::Def(d) => if let Some(d) = Rc::get_mut(d) {
                self.def(d);
            },
            St::Class(c) => if let Some(c) = Rc::get_mut(c) {
                self.exprs(&mut c.decorators);
                self.args(&mut c.bases);
                let text = c.name.text();
                let own = text.trim_start_matches('_');
                Private { class: if own.is_empty() { None } else { Some(own.to_string()) } }.body(&mut c.body);
                self.name(&mut c.name);
            },
            St::Return(e) => self.maybe(e),
            St::Break | St::Continue | St::Pass => {}
            St::Global(names) | St::Nonlocal(names) => self.names(names),
            St::Try(a, handlers, b, c) => {
                self.body(a);
                for h in handlers.iter_mut() {
                    self.maybe(&mut h.typ);
                    if let Some(n) = &mut h.name {
                        self.name(n);
                    }
                    self.body(&mut h.body);
                }
                self.body(b);
                self.body(c);
            }
            St::Raise(e, cause) => {
                self.maybe(e);
                self.maybe(cause);
            }
            St::Assert(e, message) => {
                self.expr(e);
                self.maybe(message);
            }
            St::Del(targets) => self.exprs(targets),
            St::Import(all) => for (path, other) in all.iter_mut() {
                if !path.contains('.') || other.is_some() {
                    self.bound(sym(path), other);
                }
            },
            St::From(_, _, all) => for (n, other) in all.iter_mut() {
                self.bound(*n, other);
            },
            St::With(items, body, _) => {
                for (e, target) in items.iter_mut() {
                    self.expr(e);
                    self.maybe(target);
                }
                self.body(body);
            }
            St::Match(e, cases) => {
                self.expr(e);
                for c in cases.iter_mut() {
                    self.pattern(&mut c.pattern);
                    self.maybe(&mut c.guard);
                    self.body(&mut c.body);
                }
            }
        }
    }

    fn def(&self, d: &mut Def) {
        self.exprs(&mut d.decorators);
        self.name(&mut d.name);
        for p in d.params.iter_mut() {
            self.name(&mut p.name);
            self.maybe(&mut p.default);
            self.maybe(&mut p.typ);
        }
        self.maybe(&mut d.returns);
        self.exprs(&mut d.types);
        self.body(&mut d.body);
    }

    fn args(&self, all: &mut Vec<Arg>) {
        for a in all.iter_mut() {
            // The name of `f(__x=1)` stays.
            self.expr(&mut a.value);
        }
    }

    fn exprs(&self, all: &mut Vec<Expr>) {
        for e in all.iter_mut() {
            self.expr(e);
        }
    }

    fn maybe(&self, e: &mut Option<Expr>) {
        if let Some(e) = e {
            self.expr(e);
        }
    }

    fn part(&self, e: &mut Option<Box<Expr>>) {
        if let Some(e) = e {
            self.expr(e);
        }
    }

    fn pieces(&self, all: &mut Vec<FPart>) {
        for p in all.iter_mut() {
            if let FPart::Value(e, _, format) = p {
                self.expr(e);
                self.pieces(format);
            }
        }
    }

    fn expr(&self, e: &mut Expr) {
        if self.class.is_none() {
            return;
        }
        match &mut e.k {
            Ex::Int(_) | Ex::Big(_, _) | Ex::Float(_) | Ex::Imag(_) | Ex::Str(_) | Ex::Bytes(_) | Ex::Bool(_) | Ex::None | Ex::Ellipsis => {}
            Ex::FStr(parts) => self.pieces(parts),
            Ex::Name(n) => self.name(n),
            Ex::List(all) | Ex::Tuple(all) | Ex::Set(all) | Ex::And(all) | Ex::Or(all) => self.exprs(all),
            Ex::Dict(all) => for (key, x) in all.iter_mut() {
                self.maybe(key);
                self.expr(x);
            },
            Ex::Bin(a, _, b) | Ex::Index(a, b) => {
                self.expr(a);
                self.expr(b);
            }
            Ex::Un(_, x) | Ex::Star(x) | Ex::YieldFrom(x) | Ex::Await(x) => self.expr(x),
            Ex::Cmp(a, rest) => {
                self.expr(a);
                for (_, x) in rest.iter_mut() {
                    self.expr(x);
                }
            }
            Ex::Call(f, args) => {
                self.expr(f);
                self.args(args);
            }
            Ex::Attr(x, n) => {
                self.expr(x);
                self.name(n);
            }
            Ex::Slice(a, b, c) => {
                self.part(a);
                self.part(b);
                self.part(c);
            }
            Ex::Lambda(d) => if let Some(d) = Rc::get_mut(d) {
                self.def(d);
            },
            Ex::IfExp(a, b, c) => {
                self.expr(a);
                self.expr(b);
                self.expr(c);
            }
            Ex::Comp(_, x, value, loops) => {
                if let Some(x) = Rc::get_mut(x) {
                    self.expr(x);
                }
                self.part(value);
                if let Some(loops) = Rc::get_mut(loops) {
                    for l in loops.iter_mut() {
                        self.expr(&mut l.target);
                        self.expr(&mut l.iter);
                        self.exprs(&mut l.ifs);
                    }
                }
            }
            Ex::Yield(x) => self.part(x),
            Ex::Walrus(n, x) => {
                self.name(n);
                self.expr(x);
            }
        }
    }

    fn pattern(&self, p: &mut Pattern) {
        match p {
            Pattern::Any(n) | Pattern::Rest(n) => if let Some(n) = n {
                self.name(n);
            },
            Pattern::Value(e) => self.expr(e),
            Pattern::Seq(all) | Pattern::Or(all) => for p in all.iter_mut() {
                self.pattern(p);
            },
            Pattern::Map(items, rest) => {
                for (key, p) in items.iter_mut() {
                    self.expr(key);
                    self.pattern(p);
                }
                if let Some(n) = rest {
                    self.name(n);
                }
            }
            Pattern::Class(of, items, named) => {
                self.expr(of);
                for p in items.iter_mut() {
                    self.pattern(p);
                }
                for (_, p) in named.iter_mut() {
                    self.pattern(p);
                }
            }
            Pattern::As(p, n) => {
                self.pattern(p);
                self.name(n);
            }
        }
    }
}
