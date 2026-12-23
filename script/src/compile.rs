// Turns the syntax tree into instructions.

use crate::ast::*;
use crate::code::*;
use crate::scope::{Kind, Scope, Scopes};
use rt::{Op, Sig, Str, V};
use std::collections::HashMap;
use std::rc::Rc;

pub type C<T> = Result<T, String>;

#[derive(Clone, Copy)]
enum Ctx<'a> {
    // Where `break` and `continue` go, and the loop's place if it has one
    Loop(u32, u32, Option<u32>),
    Block,
    Finally(&'a [Stmt]),
    Caught,
    Named(Sym),
    With(u32, bool),
}

pub struct Unit<'a> {
    scopes: &'a Scopes,
    scope: Rc<Scope>,
    file: &'static str,
    class: Option<Sym>,
    qualname: String,
    ops: Vec<I>,
    labels: Vec<u32>,
    consts: Vec<V>,
    inner: Vec<(Rc<Code>, Vec<u32>)>,
    names: Vec<Sym>,
    slots: HashMap<Sym, u32>,
    next_slot: u32,
    loops: u32,
    cells: Vec<Sym>,
    ctx: Vec<Ctx<'a>>,
    tidy: bool,
    // The code of a module that isn't a class body, a function or a comprehension prints its values.
    shows: bool,
    is_async: bool,
    // Annotations are kept as text.
    keeps_hints: bool,
}

fn kept_params(params: Vec<(&'static str, char, bool)>) -> &'static [(&'static str, char, bool)] {
    let kept: &'static Vec<(&'static str, char, bool)> = Box::leak(Box::new(params));
    kept.as_slice()
}

fn leak(text: &str) -> &'static str {
    let kept: &'static String = Box::leak(Box::new(text.to_string()));
    kept.as_str()
}

fn operator(op: &str) -> Op {
    match op {
        "+" => Op::Add,
        "-" => Op::Sub,
        "*" => Op::Mul,
        "@" => Op::MatMul,
        "/" => Op::Div,
        "//" => Op::FloorDiv,
        "%" => Op::Mod,
        "**" => Op::Pow,
        "<<" => Op::Shl,
        ">>" => Op::Shr,
        "&" => Op::And,
        "|" => Op::Or,
        _ => Op::Xor,
    }
}

fn awaits(e: &Expr) -> bool {
    match &e.k {
        Ex::Await(_) => true,
        Ex::Lambda(_) => false,
        Ex::Comp(kind, item, value, fors) => awaits(&fors[0].iter) || *kind != CompKind::Gen && comp_awaits(item, value, fors),
        _ => crate::scope::parts(e).into_iter().any(awaits),
    }
}

fn comp_awaits(item: &Expr, value: &Option<Box<Expr>>, fors: &[For]) -> bool {
    awaits(item) || value.as_ref().is_some_and(|v| awaits(v)) || fors.iter().enumerate().any(|(i, f)| {
        f.is_async || i > 0 && awaits(&f.iter) || f.ifs.iter().any(awaits)
    })
}

fn docstring(body: &[Stmt]) -> V {
    match body.first() {
        Some(Stmt { k: St::Expr(Expr { k: Ex::Str(s), .. }), .. }) => V::Str(Str::new(s)),
        _ => V::None,
    }
}

impl<'a> Unit<'a> {
    fn new(scopes: &'a Scopes, id: usize, file: &'static str, class: Option<Sym>, qualname: String) -> C<Unit<'a>> {
        let scope = match scopes.get(&id) {
            Some(scope) => scope.clone(),
            None => return Err("a part of the program has no names".to_string()),
        };
        let mut cells = scope.cells.clone();
        cells.extend(scope.free.iter().copied());
        Ok(Unit {
            scopes, scope, file, class, qualname, ops: Vec::new(), labels: Vec::new(), consts: Vec::new(), inner: Vec::new(),
            names: Vec::new(), slots: HashMap::new(), next_slot: 0, loops: 0, cells, ctx: Vec::new(), tidy: false, shows: false,
            is_async: false, keeps_hints: false,
        })
    }

    fn put(&mut self, i: I) {
        self.ops.push(i);
    }

    fn label(&mut self) -> u32 {
        self.labels.push(0);
        self.labels.len() as u32 - 1
    }

    fn here(&mut self, label: u32) {
        self.labels[label as usize] = self.ops.len() as u32;
    }

    fn constant(&mut self, v: V) -> u32 {
        self.consts.push(v);
        self.consts.len() as u32 - 1
    }

    // The constant with a name, which may be there already
    fn name_const(&mut self, n: Sym) -> u32 {
        let text = self.private(n);
        for (i, v) in self.consts.iter().enumerate() {
            if let V::Str(s) = v {
                if s.is(&text) {
                    return i as u32;
                }
            }
        }
        self.constant(V::Str(Str::new(&text)))
    }

    // `__name` within a class has the class's name in front.
    fn private(&self, n: Sym) -> String {
        let text = n.text();
        if let Some(class) = self.class {
            if text.starts_with("__") && !text.ends_with("__") && !text.contains('.') {
                let class = class.text();
                let class = class.trim_start_matches('_');
                if !class.is_empty() {
                    return format!("_{}{}", class, text);
                }
            }
        }
        text.as_str().to_string()
    }

    fn attr(&self, n: Sym) -> u32 {
        rt::intern(&self.private(n))
    }

    fn temp(&mut self) -> u32 {
        self.next_slot += 1;
        self.next_slot - 1
    }

    fn slot(&mut self, n: Sym) -> u32 {
        if let Some(i) = self.slots.get(&n) {
            return *i;
        }
        // The slots of variables come first: `setup` makes them all.
        let i = self.temp();
        self.slots.insert(n, i);
        i
    }

    fn setup(&mut self) {
        if self.scope.kind == Kind::Func {
            for n in self.scope.bound.clone() {
                self.names.push(n);
                self.slot(n);
            }
        }
    }

    fn cell(&self, n: Sym) -> Option<u32> {
        self.cells.iter().position(|c| *c == n).map(|i| i as u32)
    }

    // Names

    fn load(&mut self, n: Sym) {
        let is_global = self.scope.globals.contains(&n);
        let cell = if is_global { None } else { self.cell(n) };
        let i = match (self.scope.kind, cell) {
            (Kind::Class, Some(c)) if !n.is("__class__") => if self.scope.binds(n) {
                I::LoadName(self.name_const(n))
            } else {
                I::LoadClassCell(self.name_const(n), c)
            },
            (_, Some(c)) => I::LoadCell(c),
            (Kind::Func, None) if !is_global && self.scope.binds(n) => I::LoadSlot(self.slot(n)),
            (Kind::Func, None) => I::LoadGlobal(self.name_const(n)),
            _ if is_global => I::LoadGlobal(self.name_const(n)),
            _ => I::LoadName(self.name_const(n)),
        };
        self.put(i);
    }

    fn store(&mut self, n: Sym) {
        let i = self.place(n);
        self.put(match i {
            I::LoadSlot(i) => I::StoreSlot(i),
            I::LoadCell(i) => I::StoreCell(i),
            I::LoadGlobal(i) => I::StoreGlobal(i),
            I::LoadName(i) => I::StoreName(i),
            i => i,
        });
    }

    fn delete(&mut self, n: Sym) {
        let i = self.place(n);
        self.put(match i {
            I::LoadSlot(i) => I::DeleteSlot(i),
            I::LoadCell(i) => I::DeleteCell(i),
            I::LoadGlobal(i) => I::DeleteGlobal(i),
            I::LoadName(i) => I::DeleteName(i),
            i => i,
        });
    }

    // Where a name that is set here is, as the instruction that loads it
    fn place(&mut self, n: Sym) -> I {
        if self.scope.globals.contains(&n) {
            return I::LoadGlobal(self.name_const(n));
        }
        if self.scope.kind != Kind::Func && self.scope.binds(n) {
            return I::LoadName(self.name_const(n));
        }
        match self.cell(n) {
            Some(c) => I::LoadCell(c),
            None => if self.scope.kind == Kind::Func && self.scope.binds(n) {
                I::LoadSlot(self.slot(n))
            } else {
                I::LoadGlobal(self.name_const(n))
            },
        }
    }

    // Functions, classes and comprehensions

    fn child(&mut self, id: usize, name: Sym, plain: bool) -> C<Unit<'a>> {
        let mut qualname = self.qualname.clone();
        if !qualname.is_empty() {
            qualname.push_str(if self.scope.kind == Kind::Func && plain { ".<locals>." } else { "." });
        }
        if self.scope.globals.contains(&name) {
            qualname.clear();
        }
        qualname.push_str(&name.text());
        let mut out = Unit::new(self.scopes, id, self.file, self.class, qualname)?;
        out.keeps_hints = self.keeps_hints;
        out.setup();
        Ok(out)
    }

    fn finish(self, name: Sym, params: Vec<(&'static str, char, bool)>, line: usize, doc: V) -> Code {
        let odd = params.iter().any(|(_, kind, _)| matches!(*kind, '*' | 'k' | '2'));
        let is_generator = self.scope.is_generator;
        let flags = 3 + if params.iter().any(|(_, kind, _)| *kind == '*') { 4 } else { 0 }
            + if params.iter().any(|(_, kind, _)| *kind == '2') { 8 } else { 0 }
            + match (is_generator, self.is_async) {
                (true, false) => 32,
                (false, true) => 128,
                (true, true) => 512,
                _ => 0,
            };
        let mut moved = Vec::new();
        for (i, _) in params.iter().enumerate() {
            if let Some(c) = self.names.get(i).and_then(|n| self.scope.cells.iter().position(|c| *c == *n)) {
                moved.push((i as u32, c as u32));
            }
        }
        let sig: &'static Sig = Box::leak(Box::new(Sig {
            name: leak(&name.text()), plain: if odd { -1 } else { params.len() as i64 }, flags, file: self.file, line: line as i64,
            params: kept_params(params),
        }));
        let own = self.scope.cells.len();
        Code {
            sig, qualname: Str::new(&self.qualname), ops: self.ops, labels: self.labels, consts: self.consts, inner: self.inner,
            names: self.names.iter().map(|n| Str::new(&n.text())).collect(), slots: self.next_slot as usize, loops: self.loops as usize,
            cells: self.cells.iter().map(|n| Str::new(&n.text())).collect(), own, moved, doc, is_generator, is_async: self.is_async,
            tidy: self.tidy,
        }
    }

    // Keeps the code of something within, with the cells that it needs.
    fn add_inner(&mut self, code: Code) -> C<u32> {
        let mut given = Vec::new();
        for n in code.cells[code.own..].iter() {
            match self.cell(sym(n.as_str())) {
                Some(c) => given.push(c),
                None => return Err(format!("no binding for nonlocal '{}' found", n.as_str())),
            }
        }
        self.inner.push((Rc::new(code), given));
        Ok(self.inner.len() as u32 - 1)
    }

    fn function(&mut self, def: &'a Def) -> C<()> {
        let mut defaults = 0;
        let mut params = Vec::new();
        for p in def.params.iter() {
            if let Some(d) = &p.default {
                self.expr(d)?;
                defaults += 1;
            }
            let kind = match p.kind {
                ParamKind::PosOnly => '/',
                ParamKind::Normal => ' ',
                ParamKind::VarPos => '*',
                ParamKind::KwOnly => 'k',
                ParamKind::VarKw => '2',
            };
            params.push((leak(&self.private(p.name)), kind, p.default.is_some()));
        }
        let mut hints = 0;
        for (n, typ) in def.params.iter().map(|p| (p.name, p.typ.as_ref())).chain([(sym("return"), def.returns.as_ref())]) {
            if let Some(typ) = typ {
                let n = self.name_const(n);
                self.put(I::Const(n));
                self.hint(typ)?;
                hints += 1;
            }
        }
        if hints > 0 {
            self.put(I::Dict(hints));
        }
        let mut inner = self.child(def.id, def.name, true)?;
        inner.is_async = def.is_async;
        let doc = if def.name.is("<lambda>") { V::None } else { docstring(&def.body) };
        inner.stmts(&def.body)?;
        inner.end();
        let code = inner.finish(def.name, params, def.line, doc);
        let i = self.add_inner(code)?;
        for x in def.types.iter() {
            self.expr(x)?;
        }
        self.put(I::Tuple(def.types.len() as u32));
        self.put(I::Func(i, defaults, hints > 0));
        Ok(())
    }

    fn end(&mut self) {
        let none = self.constant(V::None);
        self.put(I::Const(none));
        self.put(I::Return);
    }

    fn class(&mut self, class: &'a Class) -> C<()> {
        self.put(I::NewArgs);
        self.args(&class.bases)?;
        let mut inner = self.child(class.id, class.name, true)?;
        inner.class = Some(class.name);
        if let V::Str(s) = docstring(&class.body) {
            let doc = inner.constant(V::Str(s));
            inner.put(I::Const(doc));
            let n = inner.name_const(sym("__doc__"));
            inner.put(I::StoreName(n));
        }
        if class.body.iter().any(|s| matches!(s.k, St::Annotated(_, _, _))) {
            inner.put(I::Annotations);
        }
        inner.stmts(&class.body)?;
        inner.end();
        let code = inner.finish(class.name, Vec::new(), class.line, V::None);
        let i = self.add_inner(code)?;
        self.put(I::Class(i));
        Ok(())
    }

    fn comprehension(&mut self, e: &'a Expr, kind: CompKind, item: &'a Expr, value: &'a Option<Box<Expr>>, fors: &'a [For]) -> C<()> {
        self.expr(&fors[0].iter)?;
        self.put(if fors[0].is_async { I::AsyncIter } else { I::Iter });
        let name = sym(match kind {
            CompKind::List => "<listcomp>",
            CompKind::Set => "<setcomp>",
            CompKind::Dict => "<dictcomp>",
            CompKind::Gen => "<genexpr>",
        });
        let mut inner = self.child(e.id, name, true)?;
        inner.is_async = comp_awaits(item, value, fors);
        let is_async = inner.is_async;
        match kind {
            CompKind::List | CompKind::Set => inner.put(I::List(0)),
            CompKind::Dict => inner.put(I::Dict(0)),
            CompKind::Gen => {}
        }
        let first = inner.slot(sym(".0"));
        inner.put(I::LoadSlot(first));
        inner.loop_of(kind, item, value, fors, 0)?;
        match kind {
            CompKind::Gen => inner.end(),
            _ => {
                if kind == CompKind::Set {
                    inner.put(I::ListSet);
                }
                inner.put(I::Return);
            }
        }
        let code = inner.finish(name, vec![(".0", '/', false)], e.line, V::None);
        let i = self.add_inner(code)?;
        self.put(I::Comp(i));
        if is_async && kind != CompKind::Gen {
            self.put(I::Await);
        }
        Ok(())
    }

    // The loops from the one at `at` on, whose iterable is on the stack
    fn loop_of(&mut self, kind: CompKind, item: &'a Expr, value: &'a Option<Box<Expr>>, fors: &'a [For], at: usize) -> C<()> {
        let f = &fors[at];
        let (next, end) = (self.label(), self.label());
        let place = self.start_loop(f.is_async);
        self.here(next);
        self.put(if f.is_async { I::AsyncStep(place, end) } else { I::Step(place, end) });
        self.target(&f.target)?;
        for c in f.ifs.iter() {
            self.jump_if(c, false, next)?;
        }
        if at + 1 < fors.len() {
            self.expr(&fors[at + 1].iter)?;
            if fors[at + 1].is_async {
                self.put(I::AsyncIter);
            }
            self.loop_of(kind, item, value, fors, at + 1)?;
        } else {
            self.expr(item)?;
            match (kind, value) {
                (CompKind::Dict, Some(v)) => {
                    self.expr(v)?;
                    self.put(I::AddItem);
                }
                (CompKind::Gen, _) => {
                    self.put(I::Yield);
                    self.put(I::Pop);
                }
                _ => self.put(I::Append),
            }
        }
        self.put(I::Jump(next));
        self.here(end);
        Ok(())
    }

    // Keeps the iterable on the stack for a loop.
    fn start_loop(&mut self, is_async: bool) -> u32 {
        if is_async {
            let slot = self.temp();
            self.put(I::StoreSlot(slot));
            slot
        } else {
            self.loops += 1;
            let place = self.loops - 1;
            self.put(I::Each(place));
            place
        }
    }

    // Statements

    pub fn stmts(&mut self, body: &'a [Stmt]) -> C<()> {
        for s in body.iter() {
            self.stmt(s)?;
        }
        Ok(())
    }

    // Leaves what is around, down to the first `to`.
    fn leave(&mut self, to: usize) -> C<()> {
        let mut left = Vec::new();
        while self.ctx.len() > to {
            let c = match self.ctx.pop() {
                Some(c) => c,
                None => break,
            };
            match c {
                Ctx::Loop(_, _, Some(place)) => self.put(I::EndEach(place)),
                Ctx::Loop(_, _, None) => {}
                Ctx::Block => self.put(I::EndBlock),
                Ctx::Finally(body) => {
                    self.put(I::EndBlock);
                    self.stmts(body)?;
                }
                Ctx::Caught => self.put(I::EndCaught),
                Ctx::Named(n) => {
                    self.put(I::EndBlock);
                    self.forget(n);
                }
                Ctx::With(slot, is_async) => {
                    self.put(I::EndBlock);
                    self.exit(slot, is_async, false);
                    self.put(I::Pop);
                }
            }
            left.push(c);
        }
        while let Some(c) = left.pop() {
            self.ctx.push(c);
        }
        Ok(())
    }

    fn forget(&mut self, n: Sym) {
        let none = self.constant(V::None);
        self.put(I::Const(none));
        self.store(n);
        self.delete(n);
    }

    fn exit(&mut self, slot: u32, is_async: bool, caught: bool) {
        self.put(I::Exit(slot, is_async, caught));
        if is_async {
            self.put(I::Await);
        }
    }

    fn jump_if(&mut self, e: &'a Expr, when: bool, to: u32) -> C<()> {
        match &e.k {
            Ex::Un("not", x) => self.jump_if(x, !when, to),
            Ex::And(items) if !when => {
                for x in items.iter() {
                    self.jump_if(x, false, to)?;
                }
                Ok(())
            }
            Ex::Or(items) if when => {
                for x in items.iter() {
                    self.jump_if(x, true, to)?;
                }
                Ok(())
            }
            _ => {
                self.expr(e)?;
                self.put(if when { I::IfTrue(to) } else { I::IfFalse(to) });
                Ok(())
            }
        }
    }

    fn hint(&mut self, typ: &'a Expr) -> C<()> {
        if self.keeps_hints {
            let text = self.constant(V::Str(Str::new(&crate::written::written(typ))));
            self.put(I::Const(text));
            return Ok(());
        }
        self.expr(typ)
    }

    fn stmt(&mut self, s: &'a Stmt) -> C<()> {
        match &s.k {
            St::Expr(e) => {
                self.expr(e)?;
                self.put(if self.shows { I::Show } else { I::Pop });
            }
            St::Assign(targets, v) => {
                self.expr(v)?;
                for (i, t) in targets.iter().enumerate() {
                    if i + 1 < targets.len() {
                        self.put(I::Dup);
                    }
                    self.target(t)?;
                }
            }
            St::Annotated(t, typ, v) => {
                if let Some(v) = v {
                    self.expr(v)?;
                    self.target(t)?;
                }
                if self.scope.kind != Kind::Func {
                    if let Ex::Name(n) = &t.k {
                        self.hint(typ)?;
                        let all = self.name_const(sym("__annotations__"));
                        self.put(I::LoadName(all));
                        let n = self.name_const(*n);
                        self.put(I::Const(n));
                        self.put(I::StoreItem);
                    }
                }
            }
            St::Aug(t, op, v) => self.augmented(t, operator(op), v)?,
            St::If(c, a, b) => {
                let (other, end) = (self.label(), self.label());
                self.jump_if(c, false, other)?;
                self.stmts(a)?;
                if !b.is_empty() {
                    self.put(I::Jump(end));
                }
                self.here(other);
                self.stmts(b)?;
                self.here(end);
            }
            St::While(c, a, b) => {
                let (next, other, end) = (self.label(), self.label(), self.label());
                self.here(next);
                self.jump_if(c, false, other)?;
                self.ctx.push(Ctx::Loop(end, next, None));
                self.stmts(a)?;
                self.ctx.pop();
                self.put(I::Jump(next));
                self.here(other);
                self.stmts(b)?;
                self.here(end);
            }
            St::For(t, it, a, b, is_async) => {
                self.expr(it)?;
                if *is_async {
                    self.put(I::AsyncIter);
                }
                let (next, other, end) = (self.label(), self.label(), self.label());
                let place = self.start_loop(*is_async);
                self.here(next);
                self.put(if *is_async { I::AsyncStep(place, other) } else { I::Step(place, other) });
                self.target(t)?;
                self.ctx.push(Ctx::Loop(end, next, if *is_async { None } else { Some(place) }));
                self.stmts(a)?;
                self.ctx.pop();
                self.put(I::Jump(next));
                self.here(other);
                self.stmts(b)?;
                self.here(end);
            }
            St::Def(def) => {
                self.decorators(&def.decorators)?;
                self.function(def)?;
                for _ in def.decorators.iter() {
                    self.put(I::Call(1));
                }
                self.store(def.name);
            }
            St::Class(class) => {
                self.decorators(&class.decorators)?;
                self.class(class)?;
                for _ in class.decorators.iter() {
                    self.put(I::Call(1));
                }
                self.store(class.name);
            }
            St::Return(v) => {
                if self.scope.kind != Kind::Func {
                    return Err(format!("line {}: 'return' outside function", s.line));
                }
                match v {
                    Some(v) => self.expr(v)?,
                    None => {
                        let none = self.constant(V::None);
                        self.put(I::Const(none));
                    }
                }
                if self.ctx.iter().any(|c| !matches!(c, Ctx::Loop(_, _, _))) {
                    let slot = self.temp();
                    self.put(I::StoreSlot(slot));
                    self.leave(0)?;
                    self.put(I::LoadSlot(slot));
                }
                self.put(I::Return);
            }
            St::Break | St::Continue => {
                let is_break = matches!(s.k, St::Break);
                let mut at = self.ctx.len();
                loop {
                    if at == 0 {
                        return Err(format!("line {}: {}", s.line, if is_break { "'break' outside loop" } else { "'continue' not properly in loop" }));
                    }
                    at -= 1;
                    if let Ctx::Loop(end, next, _) = self.ctx[at] {
                        self.leave(if is_break { at } else { at + 1 })?;
                        self.put(I::Jump(if is_break { end } else { next }));
                        break;
                    }
                }
            }
            St::Pass | St::Global(_) => {}
            St::Nonlocal(names) => for n in names.iter() {
                if self.cell(*n).is_none() && !n.is("__class__") {
                    return Err(format!("line {}: no binding for nonlocal '{}' found", s.line, n.text()));
                }
            },
            St::Try(a, handlers, b, c) => self.try_stmt(a, handlers, b, c)?,
            St::Raise(v, cause) => match (v, cause) {
                (Some(v), Some(cause)) => {
                    self.expr(v)?;
                    self.expr(cause)?;
                    self.put(I::RaiseFrom);
                }
                (Some(v), None) => {
                    self.expr(v)?;
                    self.put(I::Raise);
                }
                _ => self.put(I::RaiseLast),
            },
            St::Assert(c, message) => {
                let end = self.label();
                self.jump_if(c, true, end)?;
                if let Some(m) = message {
                    self.expr(m)?;
                }
                self.put(I::Assert(message.is_some()));
                self.here(end);
            }
            St::Del(items) => for t in items.iter() {
                self.delete_target(t)?;
            },
            St::Import(items) => for (path, other) in items.iter() {
                let whole = self.constant(V::Str(Str::new(path)));
                match other {
                    Some(n) => {
                        self.put(I::Import(whole));
                        self.store(*n);
                    }
                    None => {
                        self.put(I::ImportTop(whole));
                        self.store(sym(path.split('.').next().unwrap_or("")));
                    }
                }
            },
            St::From(dots, path, names) => {
                if path.as_str() == "__future__" {
                    return Ok(());
                }
                let whole = self.constant(V::Str(Str::new(path)));
                self.put(I::ImportFrom(whole, *dots as u32));
                if names.is_empty() {
                    if self.scope.kind != Kind::Module {
                        return Err(format!("line {}: import * only allowed at module level", s.line));
                    }
                    self.put(I::ImportAll);
                } else {
                    for (n, other) in names.iter() {
                        self.put(I::Dup);
                        let part = self.constant(V::Str(Str::new(&n.text())));
                        self.put(I::ImportName(part));
                        self.store(match other {
                            Some(o) => *o,
                            None => *n,
                        });
                    }
                    self.put(I::Pop);
                }
            }
            St::With(items, body, is_async) => self.with(items, body, *is_async)?,
            St::Match(e, cases) => self.match_stmt(e, cases)?,
        }
        Ok(())
    }

    fn decorators(&mut self, items: &'a [Expr]) -> C<()> {
        for d in items.iter() {
            self.expr(d)?;
        }
        Ok(())
    }

    fn augmented(&mut self, t: &'a Expr, op: Op, v: &'a Expr) -> C<()> {
        match &t.k {
            Ex::Attr(x, n) => {
                let slot = self.temp();
                let n = self.attr(*n);
                self.expr(x)?;
                self.put(I::Dup);
                self.put(I::StoreSlot(slot));
                self.put(I::Attr(n));
                self.expr(v)?;
                self.put(I::InPlace(op));
                self.put(I::LoadSlot(slot));
                self.put(I::StoreAttr(n));
                self.put(I::DeleteSlot(slot));
            }
            Ex::Index(x, key) => {
                let (slot, at) = (self.temp(), self.temp());
                self.expr(x)?;
                self.put(I::Dup);
                self.put(I::StoreSlot(slot));
                self.expr(key)?;
                self.put(I::Dup);
                self.put(I::StoreSlot(at));
                self.put(I::Item);
                self.expr(v)?;
                self.put(I::InPlace(op));
                self.put(I::LoadSlot(slot));
                self.put(I::LoadSlot(at));
                self.put(I::StoreItem);
                self.put(I::DeleteSlot(slot));
                self.put(I::DeleteSlot(at));
            }
            Ex::Name(n) => {
                let from = self.place(*n);
                self.put(from);
                self.expr(v)?;
                self.put(I::InPlace(op));
                self.store(*n);
            }
            _ => return Err(format!("line {}: illegal expression for augmented assignment", t.line)),
        }
        Ok(())
    }

    // Gives a target the value on the stack.
    fn target(&mut self, t: &'a Expr) -> C<()> {
        match &t.k {
            Ex::Name(n) => self.store(*n),
            Ex::Attr(x, n) => {
                self.expr(x)?;
                let n = self.attr(*n);
                self.put(I::StoreAttr(n));
            }
            Ex::Index(x, key) => {
                self.expr(x)?;
                self.expr(key)?;
                self.put(I::StoreItem);
            }
            Ex::Tuple(items) | Ex::List(items) => {
                let star = items.iter().position(|x| matches!(x.k, Ex::Star(_)));
                self.put(match star {
                    Some(i) => I::UnpackStar(i as u32, (items.len() - i - 1) as u32),
                    None => I::Unpack(items.len() as u32),
                });
                for x in items.iter() {
                    match &x.k {
                        Ex::Star(x) => self.target(x)?,
                        _ => self.target(x)?,
                    }
                }
            }
            _ => return Err(format!("line {}: cannot assign to expression", t.line)),
        }
        Ok(())
    }

    fn delete_target(&mut self, t: &'a Expr) -> C<()> {
        match &t.k {
            Ex::Name(n) => self.delete(*n),
            Ex::Attr(x, n) => {
                self.expr(x)?;
                let n = self.attr(*n);
                self.put(I::DeleteAttr(n));
            }
            Ex::Index(x, key) => {
                self.expr(x)?;
                self.expr(key)?;
                self.put(I::DeleteItem);
            }
            Ex::Tuple(items) | Ex::List(items) => for x in items.iter() {
                self.delete_target(x)?;
            },
            _ => return Err(format!("line {}: cannot delete expression", t.line)),
        }
        Ok(())
    }

    fn try_stmt(&mut self, a: &'a [Stmt], handlers: &'a [Handler], b: &'a [Stmt], c: &'a [Stmt]) -> C<()> {
        self.tidy = true;
        if c.is_empty() {
            return self.try_except(a, handlers, b);
        }
        let (failed, end) = (self.label(), self.label());
        self.put(I::Block(failed));
        self.ctx.push(Ctx::Finally(c));
        if handlers.is_empty() {
            self.stmts(a)?;
        } else {
            self.try_except(a, handlers, b)?;
        }
        self.ctx.pop();
        self.put(I::EndBlock);
        self.stmts(c)?;
        self.put(I::Jump(end));
        self.here(failed);
        self.ctx.push(Ctx::Caught);
        self.stmts(c)?;
        self.ctx.pop();
        self.put(I::RaiseAgain);
        self.here(end);
        Ok(())
    }

    fn try_except(&mut self, a: &'a [Stmt], handlers: &'a [Handler], b: &'a [Stmt]) -> C<()> {
        let (failed, end) = (self.label(), self.label());
        self.put(I::Block(failed));
        self.ctx.push(Ctx::Block);
        self.stmts(a)?;
        self.ctx.pop();
        self.put(I::EndBlock);
        self.stmts(b)?;
        self.put(I::Jump(end));
        self.here(failed);
        self.ctx.push(Ctx::Caught);
        for h in handlers.iter() {
            let next = self.label();
            if let Some(typ) = &h.typ {
                self.expr(typ)?;
                self.put(I::Matches);
                self.put(I::IfFalse(next));
            }
            match h.name {
                Some(n) => {
                    self.put(I::Caught);
                    self.store(n);
                    let again = self.label();
                    self.put(I::Block(again));
                    self.ctx.push(Ctx::Named(n));
                    self.stmts(&h.body)?;
                    self.ctx.pop();
                    self.put(I::EndBlock);
                    self.forget(n);
                    self.put(I::EndCaught);
                    self.put(I::Jump(end));
                    self.here(again);
                    self.forget(n);
                    self.put(I::RaiseAgain);
                }
                None => {
                    self.stmts(&h.body)?;
                    self.put(I::EndCaught);
                    self.put(I::Jump(end));
                }
            }
            self.here(next);
        }
        self.ctx.pop();
        self.put(I::RaiseAgain);
        self.here(end);
        Ok(())
    }

    fn with(&mut self, items: &'a [(Expr, Option<Expr>)], body: &'a [Stmt], is_async: bool) -> C<()> {
        let (manager, target) = match items.first() {
            Some((m, t)) => (m, t),
            None => return self.stmts(body),
        };
        self.tidy = true;
        let slot = self.temp();
        self.expr(manager)?;
        self.put(I::StoreSlot(slot));
        self.put(I::Enter(slot, is_async));
        if is_async {
            self.put(I::Await);
        }
        let (failed, end) = (self.label(), self.label());
        self.put(I::Block(failed));
        self.ctx.push(Ctx::With(slot, is_async));
        match target {
            Some(t) => self.target(t)?,
            None => self.put(I::Pop),
        }
        self.with(&items[1..], body, is_async)?;
        self.ctx.pop();
        self.put(I::EndBlock);
        self.exit(slot, is_async, false);
        self.put(I::Pop);
        self.put(I::Jump(end));
        self.here(failed);
        self.exit(slot, is_async, true);
        let goes_on = self.label();
        self.put(I::IfTrue(goes_on));
        self.put(I::RaiseAgain);
        self.here(goes_on);
        self.put(I::EndCaught);
        self.here(end);
        Ok(())
    }

    // match

    fn match_stmt(&mut self, e: &'a Expr, cases: &'a [Case]) -> C<()> {
        let slot = self.temp();
        self.expr(e)?;
        self.put(I::StoreSlot(slot));
        let end = self.label();
        for c in cases.iter() {
            let next = self.label();
            self.pattern(&c.pattern, slot, next)?;
            if let Some(g) = &c.guard {
                self.jump_if(g, false, next)?;
            }
            self.stmts(&c.body)?;
            self.put(I::Jump(end));
            self.here(next);
        }
        self.here(end);
        Ok(())
    }

    fn temps(&mut self, count: usize) -> u32 {
        self.next_slot += count as u32;
        self.next_slot - count as u32
    }

    // Goes to `fail` if the value in the slot doesn't have the pattern.
    fn pattern(&mut self, p: &'a Pattern, slot: u32, fail: u32) -> C<()> {
        match p {
            Pattern::Any(None) | Pattern::Rest(None) => {}
            Pattern::Any(Some(n)) | Pattern::Rest(Some(n)) => {
                self.put(I::LoadSlot(slot));
                self.store(*n);
            }
            Pattern::Value(e) => {
                self.put(I::LoadSlot(slot));
                self.expr(e)?;
                self.put(if matches!(e.k, Ex::None | Ex::Bool(_)) { I::Is } else { I::Rich("==") });
                self.put(I::IfFalse(fail));
            }
            Pattern::Seq(items) => {
                let star = items.iter().position(|x| matches!(x, Pattern::Rest(_)));
                let first = self.temps(items.len());
                self.put(I::LoadSlot(slot));
                let (before, after) = match star {
                    Some(i) => (i, items.len() - i - 1),
                    None => (items.len(), 0),
                };
                let shape = (before as u32) << 16 | after as u32;
                self.put(I::MatchItems(first, shape, star.is_some(), fail));
                for (i, x) in items.iter().enumerate() {
                    self.pattern(x, first + i as u32, fail)?;
                }
            }
            Pattern::Map(items, rest) => {
                let first = self.temps(items.len());
                for (k, _) in items.iter() {
                    self.expr(k)?;
                }
                self.put(I::Tuple(items.len() as u32));
                let keys = self.temp();
                self.put(I::StoreSlot(keys));
                self.put(I::LoadSlot(slot));
                self.put(I::LoadSlot(keys));
                self.put(I::MatchMap(first, fail));
                for (i, (_, x)) in items.iter().enumerate() {
                    self.pattern(x, first + i as u32, fail)?;
                }
                if let Some(n) = rest {
                    self.put(I::LoadSlot(slot));
                    self.put(I::MatchRest(keys));
                    self.store(*n);
                }
            }
            Pattern::Class(class, items, named) => {
                let first = self.temps(items.len());
                self.put(I::LoadSlot(slot));
                self.expr(class)?;
                self.put(I::MatchClass(first, items.len() as u32, fail));
                for (i, x) in items.iter().enumerate() {
                    self.pattern(x, first + i as u32, fail)?;
                }
                for (n, x) in named.iter() {
                    let at = self.temp();
                    let n = self.attr(*n);
                    self.put(I::LoadSlot(slot));
                    self.put(I::MatchAttr(n, fail));
                    self.put(I::StoreSlot(at));
                    self.pattern(x, at, fail)?;
                }
            }
            Pattern::Or(items) => {
                let end = self.label();
                for (i, x) in items.iter().enumerate() {
                    if i + 1 < items.len() {
                        let next = self.label();
                        self.pattern(x, slot, next)?;
                        self.put(I::Jump(end));
                        self.here(next);
                    } else {
                        self.pattern(x, slot, fail)?;
                    }
                }
                self.here(end);
            }
            Pattern::As(x, n) => {
                self.pattern(x, slot, fail)?;
                self.put(I::LoadSlot(slot));
                self.store(*n);
            }
        }
        Ok(())
    }

    // Expressions

    fn display(&mut self, items: &'a [Expr]) -> C<()> {
        let plain = items.iter().take_while(|x| !matches!(x.k, Ex::Star(_))).count();
        for x in items[..plain].iter() {
            self.expr(x)?;
        }
        self.put(I::List(plain as u32));
        for x in items[plain..].iter() {
            match &x.k {
                Ex::Star(x) => {
                    self.expr(x)?;
                    self.put(I::Extend);
                }
                _ => {
                    self.expr(x)?;
                    self.put(I::Append);
                }
            }
        }
        Ok(())
    }

    // Adds arguments to those that `NewArgs` started.
    fn args(&mut self, args: &'a [Arg]) -> C<()> {
        for a in args.iter() {
            self.expr(&a.value)?;
            let i = match a.kind {
                ArgKind::Pos => I::AddArg,
                ArgKind::Star => I::AddArgs,
                ArgKind::Kw(n) => I::AddKeyword(self.constant(V::Str(Str::new(&n.text())))),
                ArgKind::DStar => I::AddKeywords,
            };
            self.put(i);
        }
        Ok(())
    }

    fn call(&mut self, f: &'a Expr, args: &'a [Arg]) -> C<()> {
        let count = args.len() as u32;
        let is_plain = args.iter().all(|a| a.kind == ArgKind::Pos);
        if let Ex::Attr(x, n) = &f.k {
            if is_plain {
                self.expr(x)?;
                for a in args.iter() {
                    self.expr(&a.value)?;
                }
                let n = self.attr(*n);
                self.put(I::CallMethod(n, count));
                return Ok(());
            }
        }
        self.expr(f)?;
        if let Ex::Name(n) = &f.k {
            if n.is("super") && args.is_empty() {
                if let (Some(c), Some(first)) = (self.cell(sym("__class__")), self.names.first().copied()) {
                    self.put(I::LoadCell(c));
                    self.load(first);
                    self.put(I::Super);
                    return Ok(());
                }
            }
            let here = match n.text().as_str() {
                "globals" => Some(Here::Globals),
                "locals" => Some(Here::Locals),
                "vars" => Some(Here::Vars),
                "dir" => Some(Here::Dir),
                "exec" => Some(Here::Exec),
                "eval" => Some(Here::Eval),
                _ => None,
            };
            if let (Some(here), true) = (here, is_plain) {
                for a in args.iter() {
                    self.expr(&a.value)?;
                }
                self.put(I::CallHere(here, count));
                return Ok(());
            }
        }
        if args.iter().any(|a| matches!(a.kind, ArgKind::Star | ArgKind::DStar)) || args.windows(2).any(|w| w[0].kind != ArgKind::Pos && w[1].kind == ArgKind::Pos) {
            self.put(I::NewArgs);
            self.args(args)?;
            self.put(I::CallArgs);
            return Ok(());
        }
        let mut names = Vec::new();
        for a in args.iter() {
            self.expr(&a.value)?;
            if let ArgKind::Kw(n) = a.kind {
                names.push(V::Str(Str::new(&n.text())));
            }
        }
        if names.is_empty() {
            self.put(I::Call(count));
        } else {
            let names = self.constant(rt::tuple(names));
            self.put(I::CallNames(count, names));
        }
        Ok(())
    }

    fn format(&mut self, items: &'a [FPart]) -> C<()> {
        for p in items.iter() {
            match p {
                FPart::Lit(s) => {
                    let c = self.constant(V::Str(Str::new(s)));
                    self.put(I::Const(c));
                }
                FPart::Value(e, how, spec) => {
                    self.expr(e)?;
                    if !spec.is_empty() {
                        self.format(spec)?;
                    }
                    self.put(I::Format(*how, !spec.is_empty()));
                }
            }
        }
        self.put(I::Join(items.len() as u32));
        Ok(())
    }

    pub fn expr(&mut self, e: &'a Expr) -> C<()> {
        let v = match &e.k {
            Ex::Int(i) => V::Int(*i),
            Ex::Big(digits, base) => match rt::parse_int(&Str::new(digits), *base as i64) {
                Ok(v) => v,
                Err(_) => return Err(format!("line {}: invalid number", e.line)),
            },
            Ex::Float(x) => V::Float(*x),
            Ex::Imag(x) => rt::complex(0.0, *x),
            Ex::Str(s) => V::Str(Str::new(s)),
            Ex::Bytes(b) => V::Bytes(b.clone()),
            Ex::Bool(b) => V::Bool(*b),
            Ex::None => V::None,
            Ex::Ellipsis => V::Ellipsis,
            _ => return self.compound(e),
        };
        let c = self.constant(v);
        self.put(I::Const(c));
        Ok(())
    }

    fn compound(&mut self, e: &'a Expr) -> C<()> {
        match &e.k {
            Ex::Name(n) => self.load(*n),
            Ex::FStr(items) => self.format(items)?,
            Ex::List(items) => self.display(items)?,
            Ex::Tuple(items) | Ex::Set(items) => {
                let is_tuple = matches!(e.k, Ex::Tuple(_));
                if items.iter().any(|x| matches!(x.k, Ex::Star(_))) {
                    self.display(items)?;
                    self.put(if is_tuple { I::ListTuple } else { I::ListSet });
                } else {
                    for x in items.iter() {
                        self.expr(x)?;
                    }
                    self.put(if is_tuple { I::Tuple(items.len() as u32) } else { I::Set(items.len() as u32) });
                }
            }
            Ex::Dict(items) => {
                let plain = items.iter().take_while(|(k, _)| k.is_some()).count();
                for (i, (k, v)) in items.iter().enumerate() {
                    if i == plain {
                        self.put(I::Dict(plain as u32));
                    }
                    if let Some(k) = k {
                        self.expr(k)?;
                    }
                    self.expr(v)?;
                    if i >= plain {
                        self.put(if k.is_some() { I::AddItem } else { I::Merge });
                    }
                }
                if plain == items.len() {
                    self.put(I::Dict(plain as u32));
                }
            }
            Ex::Bin(a, op, b) => {
                self.expr(a)?;
                self.expr(b)?;
                self.put(I::Bin(operator(op)));
            }
            Ex::Un(op, a) => {
                self.expr(a)?;
                self.put(match *op {
                    "-" => I::Neg,
                    "+" => I::Pos,
                    "~" => I::Invert,
                    _ => I::Not,
                });
            }
            Ex::And(items) | Ex::Or(items) => {
                let end = self.label();
                for (i, x) in items.iter().enumerate() {
                    self.expr(x)?;
                    if i + 1 < items.len() {
                        self.put(if matches!(e.k, Ex::And(_)) { I::FalseOr(end) } else { I::TrueOr(end) });
                    }
                }
                self.here(end);
            }
            Ex::Cmp(a, more) => {
                let end = self.label();
                self.expr(a)?;
                for (i, (op, b)) in more.iter().enumerate() {
                    self.expr(b)?;
                    let kept = if i + 1 < more.len() {
                        let slot = self.temp();
                        self.put(I::Dup);
                        self.put(I::StoreSlot(slot));
                        Some(slot)
                    } else {
                        None
                    };
                    self.put(match *op {
                        "in" => I::In,
                        "not in" => I::NotIn,
                        "is" => I::Is,
                        "is not" => I::IsNot,
                        op => I::Rich(op),
                    });
                    if let Some(slot) = kept {
                        self.put(I::FalseOr(end));
                        self.put(I::LoadSlot(slot));
                    }
                }
                self.here(end);
            }
            Ex::Call(f, args) => self.call(f, args)?,
            Ex::Star(_) => return Err(format!("line {}: can't use starred expression here", e.line)),
            Ex::Attr(x, n) => {
                self.expr(x)?;
                let n = self.attr(*n);
                self.put(I::Attr(n));
            }
            Ex::Index(x, key) => {
                self.expr(x)?;
                self.expr(key)?;
                self.put(I::Item);
            }
            Ex::Slice(a, b, c) => {
                for x in [a, b, c] {
                    match x {
                        Some(x) => self.expr(x)?,
                        None => {
                            let none = self.constant(V::None);
                            self.put(I::Const(none));
                        }
                    }
                }
                self.put(I::Slice);
            }
            Ex::Lambda(def) => self.function(def)?,
            Ex::IfExp(c, a, b) => {
                let (other, end) = (self.label(), self.label());
                self.jump_if(c, false, other)?;
                self.expr(a)?;
                self.put(I::Jump(end));
                self.here(other);
                self.expr(b)?;
                self.here(end);
            }
            Ex::Comp(kind, item, value, fors) => self.comprehension(e, *kind, item, value, fors)?,
            Ex::Yield(v) => {
                if self.scope.kind != Kind::Func {
                    return Err(format!("line {}: 'yield' outside function", e.line));
                }
                match v {
                    Some(v) => self.expr(v)?,
                    None => {
                        let none = self.constant(V::None);
                        self.put(I::Const(none));
                    }
                }
                self.put(I::Yield);
            }
            Ex::YieldFrom(v) => {
                self.expr(v)?;
                self.put(I::YieldFrom);
            }
            Ex::Await(v) => {
                if !self.is_async {
                    return Err(format!("line {}: 'await' outside async function", e.line));
                }
                self.expr(v)?;
                self.put(I::Await);
            }
            Ex::Walrus(n, v) => {
                self.expr(v)?;
                self.put(I::Dup);
                self.store(*n);
            }
            _ => return Err(format!("line {}: invalid syntax", e.line)),
        }
        Ok(())
    }
}

// The code of a whole text. In the mode "eval" it returns the value of its only expression, and in the mode "single" it
// shows the values of all expressions.
pub fn compile_module(body: &[Stmt], file: &str, mode: &str) -> C<Code> {
    let scopes = crate::scope::scopes(body);
    let mut unit = Unit::new(&scopes, 0, leak(file), None, String::new())?;
    unit.shows = mode == "single";
    unit.keeps_hints = crate::written::keeps_hints(body);
    match (mode, body) {
        ("eval", [Stmt { k: St::Expr(e), .. }]) => {
            unit.expr(e)?;
            unit.put(I::Return);
        }
        ("eval", _) => return Err("line 1: invalid syntax".to_string()),
        _ => {
            if let V::Str(s) = docstring(body) {
                let doc = unit.constant(V::Str(s));
                unit.put(I::Const(doc));
                let n = unit.name_const(sym("__doc__"));
                unit.put(I::StoreName(n));
            }
            if body.iter().any(|s| matches!(s.k, St::Annotated(_, _, _))) {
                unit.put(I::Annotations);
            }
            unit.stmts(body)?;
            unit.end();
        }
    }
    Ok(unit.finish(sym("<module>"), Vec::new(), 1, V::None))
}
