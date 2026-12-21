// Second versions of functions for arguments of the types that their annotations name.
//
// Annotations promise nothing, so a function whose arguments come from where the compiler can't see is compiled
// for dynamic values. Where it says `text: str` or `n: int` and runs a loop, it is compiled for these types as
// well, and a call finds out what the arguments are to choose one of the two.

use crate::ast::*;
use crate::calls::Args;
use crate::classes::RESTART;
use crate::compiler::*;
use crate::scope::{any_in, any_stmt, stmt_blocks};
use crate::types::*;
use std::rc::Rc;

// The module, line and name of a function
pub type DefKey = (String, usize, Sym);

const ROUNDS: usize = 3;

// All functions in the statements but those in other functions
fn defs_in(body: &Vec<Stmt>, out: &mut Vec<Rc<Def>>) {
    for s in body.iter() {
        match &s.k {
            St::Def(d) => out.push(d.clone()),
            St::Class(c) => defs_in(&c.body, out),
            _ => for b in stmt_blocks(s) {
                defs_in(b, out);
            },
        }
    }
}

fn has_loop(body: &Vec<Stmt>) -> bool {
    any_stmt(body, &|s| matches!(s.k, St::For(_, _, _, _, _) | St::While(_, _, _))) || any_in(body, &|e| matches!(e.k, Ex::Comp(_, _, _, _)))
}

// Whether ints in it may soon have more than 64 bits
fn grows(body: &Vec<Stmt>) -> bool {
    let wide = |op: &str| matches!(op, "*" | "**" | "<<");
    any_stmt(body, &|s| matches!(&s.k, St::Aug(_, op, _) if wide(op.trim_end_matches('='))))
        || any_in(body, &|e| matches!(&e.k, Ex::Bin(_, op, _) if wide(op)))
}

impl Gen {
    // Reads the module once more for the functions that are to have a second version, whose code needs places
    // for types of its own.
    pub fn copy_defs(&mut self, name: &str, src: &str, body: &Vec<Stmt>) -> C<()> {
        if !self.typed_names.iter().any(|k| k.0.as_str() == name) {
            return Ok(());
        }
        let (again, next) = crate::parser::parse(src, self.next_id)?;
        self.next_id = next;
        let (mut from, mut to) = (Vec::new(), Vec::new());
        defs_in(body, &mut from);
        defs_in(&again, &mut to);
        if from.len() != to.len() {
            return Ok(());
        }
        for (d, copy) in from.iter().zip(to.iter()) {
            if self.typed_names.iter().any(|k| k.0.as_str() == name && k.1 == d.line && k.2 == d.name) {
                self.copies.insert(d.id, copy.clone());
            }
        }
        Ok(())
    }

    // The type that an annotation names, if it is one that a value is tested for quickly
    fn scalar(&self, m: usize, e: &Expr, depth: usize) -> Option<Ty> {
        if depth > 5 {
            return None;
        }
        match &e.k {
            Ex::Name(n) => match self.set_in(m, *n) {
                Some((m, Some(e))) => self.scalar(m, &e, depth + 1),
                Some((_, None)) => None,
                None => match n.text().as_str() {
                    "str" => Some(Ty::Str),
                    "int" => Some(Ty::Int),
                    "float" => Some(Ty::Float),
                    _ => None,
                },
            },
            Ex::Str(s) => match s.as_str() {
                "str" => Some(Ty::Str),
                "int" => Some(Ty::Int),
                "float" => Some(Ty::Float),
                _ => None,
            },
            Ex::Bin(a, "|", b) => match (&a.k, &b.k) {
                (Ex::None, _) => self.scalar(m, b, depth + 1).map(|t| opt(t)),
                (_, Ex::None) => self.scalar(m, a, depth + 1).map(|t| opt(t)),
                _ => None,
            },
            Ex::Index(a, b) if matches!(&a.k, Ex::Name(n) if n.is("Optional")) => self.scalar(m, b, depth + 1).map(|t| opt(t)),
            _ => None,
        }
    }

    // Where the module gives a name its only value, if that is simple: the module, and the value
    fn set_in(&self, m: usize, name: Sym) -> Option<(usize, Option<Rc<Expr>>)> {
        let body = self.modules[m].body.clone();
        for s in body.body.iter() {
            match &s.k {
                St::Assign(targets, v) if targets.iter().any(|t| matches!(&t.k, Ex::Name(n) if *n == name)) => {
                    let e = match &v.k {
                        Ex::Name(n) => Some(Rc::new(Expr { line: v.line, id: v.id, k: Ex::Name(*n) })),
                        _ => None,
                    };
                    return Some((m, e));
                }
                St::From(dots, path, names) => for (from, to) in names.iter() {
                    if to.unwrap_or(*from) == name {
                        return match self.module_named(&self.full_path(m, *dots, path)) {
                            Some(at) if at != m => Some((at, Some(Rc::new(Expr { line: 0, id: 0, k: Ex::Name(*from) })))),
                            _ => Some((m, None)),
                        };
                    }
                },
                St::Def(d) if d.name == name => return Some((m, None)),
                St::Class(c) if c.name == name => return Some((m, None)),
                _ => {}
            }
        }
        None
    }

    fn scalars(&self, u: usize) -> Vec<Option<Ty>> {
        let (def, m) = (&self.units[u].def, self.units[u].module);
        let grows = grows(&def.body);
        def.params.iter().map(|p| match &p.typ {
            Some(t) => match self.scalar(m, t, 0) {
                Some(Ty::Int) if grows => None,
                Some(Ty::Opt(t)) if grows && *t == Ty::Int => None,
                t => t,
            },
            None => None,
        }).collect()
    }

    // Finds functions that a second version would help, and starts again with them.
    pub fn wish_typed(&mut self) -> C<()> {
        if self.typed_rounds >= ROUNDS {
            return Ok(());
        }
        let mut found = Vec::new();
        for u in 0..self.units.len() {
            let unit = &self.units[u];
            let is_free = match unit.parent {
                Some(p) => self.units[p].kind == UnitKind::Module,
                None => false,
            };
            if !unit.reached || unit.kind != UnitKind::Def || unit.is_gen || unit.def.is_async || !is_free || self.typed_of.contains_key(&u) {
                continue;
            }
            if unit.def.params.iter().any(|p| matches!(p.kind, ParamKind::VarPos | ParamKind::VarKw))
                || any_stmt(&unit.def.body, &|s| matches!(s.k, St::Class(_)))
            {
                continue;
            }
            let helps = self.scalars(u).iter().zip(unit.params.iter()).any(|(want, v)| match (want, &self.vars[*v].ty) {
                (Some(_), Ty::Dyn) => true,
                (Some(_), Ty::Opt(t)) => **t == Ty::Dyn,
                _ => false,
            });
            if helps {
                found.push(u);
            }
        }
        let mut good: Vec<usize> = found.iter().filter(|u| has_loop(&self.units[**u].def.body)).map(|u| *u).collect();
        loop {
            let more: Vec<usize> = found.iter()
                .filter(|u| !good.contains(*u) && self.units[**u].calls.iter().any(|v| good.contains(v))).map(|u| *u).collect();
            if more.is_empty() {
                break;
            }
            good.extend(more);
        }
        let before = self.typed_names.len();
        for u in good {
            let key = (self.modules[self.units[u].module].name.clone(), self.units[u].def.line, self.units[u].def.name);
            if !self.typed_names.contains(&key) {
                self.typed_names.push(key);
            }
        }
        if self.typed_names.len() > before {
            self.typed_rounds += 1;
            self.again = true;
            return Err(RESTART.to_string());
        }
        Ok(())
    }

    // A call of a unit that has a second version, or None if only the first one fits
    pub fn typed_call(&mut self, u: usize, t: usize, args: &Args) -> C<Option<Val>> {
        let wanted = self.scalars(u);
        let def = self.units[u].def.clone();
        let mut fits = Vec::new();
        let mut at = 0;
        for (kind, v) in args.items.iter() {
            let i = match kind {
                ArgKind::Pos => {
                    at += 1;
                    at - 1
                }
                ArgKind::Kw(n) => match def.params.iter().position(|p| p.name == *n) {
                    Some(i) => i,
                    None => return Ok(None),
                },
                _ => return Ok(None),
            };
            let want = match wanted.get(i) {
                Some(Some(want)) => want.clone(),
                Some(None) => {
                    fits.push(None);
                    continue;
                }
                None => return Ok(None),
            };
            let is_open = self.is_open(v);
            fits.push(match (&v.ty, &want) {
                _ if is_open => None,
                (a, b) if a == b => None,
                (Ty::None, Ty::Opt(_)) => None,
                (a, Ty::Opt(b)) if *a == **b => None,
                (Ty::Dyn, _) => Some(want.clone()),
                (Ty::Opt(a), b) if **a == *b => Some(want.clone()),
                _ => return Ok(None),
            });
        }
        if fits.iter().all(|f| f.is_none()) {
            return self.call_bound(t, args);
        }
        let mut lets = String::new();
        let (mut plain, mut typed) = (Vec::new(), Vec::new());
        let (mut names, mut tests) = (Vec::new(), Vec::new());
        for ((kind, v), fit) in args.items.iter().zip(fits.iter()) {
            let v = self.settle(v.clone(), &mut lets);
            plain.push((*kind, v.clone()));
            typed.push((*kind, match fit {
                None => v,
                Some(want) => {
                    let x = self.temp("x");
                    names.push(format!("Some({}),", x));
                    let from = self.by_ref(&v);
                    let is_dyn = v.ty == Ty::Dyn;
                    let maybe = match want {
                        Ty::Opt(t) => format!("maybe_in::<{}>", self.rty(t)),
                        _ => String::new(),
                    };
                    let (test, val) = match want {
                        Ty::Str => (if is_dyn { "text_in" } else { "Option::as_ref" }, reference(x, Ty::Str)),
                        Ty::Int => (if is_dyn { "int_in" } else { "Option::clone" }, quiet(x, Ty::Int)),
                        Ty::Float => (if is_dyn { "float_in" } else { "Option::clone" }, quiet(x, Ty::Float)),
                        _ => (maybe.as_str(), place(x, want.clone())),
                    };
                    tests.push(format!("{}({}),", test, from));
                    val
                }
            }));
        }
        let first = match self.call_bound(t, &args_of(typed))? {
            Some(v) => v,
            None => return Ok(None),
        };
        let second = match self.call_bound(u, &args_of(plain))? {
            Some(v) => v,
            None => return Ok(None),
        };
        let ty = self.join(&first.ty, &second.ty);
        let codes = if is_single(&ty) { (first.code, second.code) } else { (self.convert(&first, &ty)?, self.convert(&second, &ty)?) };
        let end = if is_single(&ty) { ";" } else { "" };
        let code = format!("(if let ({}) = ({}) {{ {}{} }} else {{ {}{} }})", names.join(" "), tests.join(" "), codes.0, end, codes.1, end);
        Ok(Some(own(self.wrap(&lets, &code), ty)))
    }

    // The same in the function as a value, whose arguments are in `a`
    pub fn call_any(&mut self, u: usize) -> C<Val> {
        let def = self.units[u].def.clone();
        let mut items = Vec::new();
        for (i, p) in def.params.iter().enumerate() {
            let kind = if p.kind == ParamKind::KwOnly { ArgKind::Kw(p.name) } else { ArgKind::Pos };
            items.push((kind, place(format!("a[{}]", i), Ty::Dyn)));
        }
        self.call_unit(u, None, &args_of(items))
    }

    // A call of the unit itself, if the arguments fit its parameters
    fn call_bound(&mut self, u: usize, args: &Args) -> C<Option<Val>> {
        self.reach(u);
        let given = self.given_args(u)?;
        Ok(match self.bind(u, args)? {
            Some(codes) => {
                let code = self.unit_call(u, given, codes);
                Some(self.finish_call(u, code))
            }
            None => None,
        })
    }
}

fn args_of(items: Vec<(ArgKind, Val)>) -> Args {
    let mut out = crate::calls::plain_args(Vec::new());
    for (kind, v) in items {
        match kind {
            ArgKind::Kw(n) => out.kw.push((n, v.clone())),
            _ => out.pos.push(v.clone()),
        }
        out.items.push((kind, v));
    }
    out
}

