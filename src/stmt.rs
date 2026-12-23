// Statements

use crate::ast::*;
use crate::compiler::*;
use crate::scope::{any_expr, pattern_names};
use crate::types::*;
use std::rc::Rc;

fn has_star(items: &Vec<Expr>) -> Option<usize> {
    items.iter().position(|x| matches!(x.k, Ex::Star(_)))
}

// Whether nothing of the program runs for an expression, as far as its form tells
fn is_still(e: &Expr) -> bool {
    !any_expr(e, &|x| matches!(x.k, Ex::Call(_, _) | Ex::Walrus(_, _) | Ex::Yield(_) | Ex::YieldFrom(_) | Ex::Await(_)))
}

// `x` of `x[0].a`
fn root_name(e: &Expr) -> Option<Sym> {
    match &e.k {
        Ex::Name(n) => Some(*n),
        Ex::Attr(obj, _) | Ex::Index(obj, _) => root_name(obj),
        _ => None,
    }
}

impl Gen {
    // Whether the code is that of a module of the library, which leaves out what nothing uses
    pub fn is_lazy(&self) -> bool {
        let unit = &self.units[self.fun.unit];
        unit.kind == UnitKind::Module && self.modules[unit.module].library && self.fun.body.is_empty()
    }

    // Whether anything reads a global of the module
    pub fn is_wanted(&self, n: Sym) -> bool {
        match self.lookup(n) {
            Some(v) => self.vars[v].wanted,
            None => true,
        }
    }

    // Whether anything reads a class of the module that this one comes from, and that asks this one what belongs to it
    fn is_part_wanted(&self, n: Sym) -> bool {
        let body = &self.units[self.fun.unit].def.body;
        let class = body.iter().find_map(|s| match &s.k {
            St::Class(c) if c.name == n => Some(c.clone()),
            _ => None,
        });
        class.is_some_and(|c| c.bases.iter().any(|b| match &b.value.k {
            Ex::Name(b) => {
                let answers = body.iter().any(|s| matches!(&s.k, St::Class(c) if c.name == *b
                    && c.body.iter().any(|s| matches!(&s.k, St::Def(d) if d.name.is("__subclasshook__")))));
                !answers && (self.is_wanted(*b) && !b.is("ABC") && !b.is("object")) || self.is_part_wanted(*b)
            }
            _ => false,
        }))
    }

    // Whether one of the decorators is a function of the module that puts what it gets into a list or dict that something reads
    fn is_noted(&self, decorators: &Vec<Expr>) -> bool {
        let body = &self.units[self.fun.unit].def.body;
        let kept = |e: &Expr| match &e.k {
            Ex::Attr(x, _) | Ex::Index(x, _) => match &x.k {
                Ex::Name(n) => self.is_wanted(*n) && body.iter().any(|s| match &s.k {
                    St::Assign(targets, _) => targets.iter().any(|t| matches!(&t.k, Ex::Name(own) if own == n)),
                    St::Annotated(t, _, _) => matches!(&t.k, Ex::Name(own) if own == n),
                    _ => false,
                }),
                _ => false,
            },
            _ => false,
        };
        decorators.iter().any(|d| {
            let name = match &d.k {
                Ex::Name(n) => *n,
                Ex::Call(f, _) => match &f.k {
                    Ex::Name(n) => *n,
                    _ => return false,
                },
                _ => return false,
            };
            body.iter().any(|s| match &s.k {
                St::Def(f) if f.name == name => f.body.iter().any(|s| match &s.k {
                    St::Expr(e) => matches!(&e.k, Ex::Call(f, _) if kept(f)),
                    St::Assign(targets, _) => targets.iter().any(|t| kept(t)),
                    _ => false,
                }),
                _ => false,
            })
        })
    }

    // Whether a statement of a module only makes things that nothing uses
    fn is_idle(&self, s: &Stmt) -> bool {
        let idle = |e: &Expr| {
            let mut at = e;
            loop {
                match &at.k {
                    Ex::Name(n) => return !self.is_wanted(*n),
                    Ex::Attr(x, _) | Ex::Index(x, _) => at = &**x,
                    _ => return false,
                }
            }
        };
        match &s.k {
            St::Def(d) => !self.is_wanted(d.name) && !self.is_noted(&d.decorators),
            St::Class(c) => !self.is_wanted(c.name) && !self.is_noted(&c.decorators),
            St::Assign(targets, _) => targets.iter().all(|t| match &t.k {
                Ex::Tuple(items) | Ex::List(items) => items.iter().all(|x| idle(x)),
                _ => idle(t),
            }),
            St::Annotated(t, _, _) | St::Aug(t, _, _) => idle(t),
            // `Mapping.register(dict)`
            St::Expr(e) => match &e.k {
                Ex::Str(_) => true,
                Ex::Call(f, _) => match &f.k {
                    Ex::Attr(x, _) => idle(f) && !matches!(&x.k, Ex::Name(n) if self.is_part_wanted(*n)),
                    _ => false,
                },
                _ => false,
            },
            St::Del(items) => items.iter().all(|x| idle(x)),
            St::Import(items) => items.iter().all(|(path, other)| match other {
                Some(o) => !o.is("%star") && !self.is_wanted(*o),
                None => !self.is_wanted(sym(crate::scope::first_part(path))),
            }),
            St::From(_, _, names) => !names.is_empty() && names.iter().all(|(n, other)| !self.is_wanted(match other {
                Some(o) => *o,
                None => *n,
            })),
            _ => false,
        }
    }

    pub fn block(&mut self, body: &Vec<Stmt>) -> C<()> {
        let lazy = self.is_lazy();
        let mut over = false;
        for s in body.iter() {
            self.line = s.line;
            if lazy && self.is_idle(s) {
                continue;
            }
            self.fun.over = false;
            self.stmt(s)?;
            // The branch of an `if` whose test is known may end this block too.
            if ends_block(s) || self.fun.over && matches!(s.k, St::If(_, _, _)) {
                over = true;
                break;
            }
        }
        self.fun.over = over;
        Ok(())
    }

    // The dict that an annotation here goes to, if the program looks at it
    fn hints_here(&mut self) -> C<Option<String>> {
        let unit = self.fun.unit;
        let name = sym("__annotations__");
        if let Some((_, key)) = self.fun.body.last().cloned() {
            if self.modules[self.units[unit].module].hints {
                return Ok(Some(self.q(&format!("getitem(&ns{}, &V::Str(Str::new(\"__annotations__\")))", key))));
            }
        } else if self.units[unit].kind == UnitKind::Module {
            if let Some(v) = self.units[unit].names.get(&name).copied() {
                let v = self.read_var(v);
                return Ok(Some(format!("({})", self.dynamic(&v)?)));
            }
        }
        Ok(None)
    }

    fn stmt(&mut self, s: &Stmt) -> C<()> {
        if self.trace {
            let module = self.units[self.fun.unit].module;
            let place = format!("File \"{}\", line {}", self.modules[module].file, s.line);
            self.line(&format!("at_line({});", quote(&place)));
        }
        match &s.k {
            St::Expr(e) => {
                if matches!(e.k, Ex::Str(_) | Ex::Int(_) | Ex::Ellipsis | Ex::None | Ex::Bool(_) | Ex::Float(_)) {
                    return Ok(());
                }
                let v = self.expr(e)?;
                let single = is_single(&v.ty) && v.quiet;
                if !single && v.code != "()" {
                    let code = if v.how == How::Held { self.owned(&v) } else { v.code };
                    self.line(&format!("let _ = {};", code));
                }
            }
            // `X = X` at the top of a module takes over a builtin name.
            St::Assign(targets, v) if matches!((&targets[0].k, &v.k), (Ex::Name(a), Ex::Name(b)) if *a == *b
                && self.units[self.fun.unit].kind == UnitKind::Module && self.fun.body.is_empty()
                && (crate::calls::is_builtin(&a.text()) || builtin_class_id(&a.text()).is_some())) => {
                if let Ex::Name(n) = &v.k {
                    let v = self.builtin_name(&n.text())?;
                    self.assign(&targets[0], v, false)?;
                }
            }
            St::Assign(targets, v) => self.assign_stmt(targets, v)?,
            St::Annotated(t, typ, v) => {
                if let Some(v) = v {
                    let v = self.expr(v)?;
                    self.assign(t, v, false)?;
                }
                if let (Ex::Name(n), Some(dict)) = (&t.k, self.hints_here()?) {
                    let hint = self.hint(typ)?;
                    let code = self.q(&format!("setitem(&{}, &V::Str(Str::new({})), &{})", dict, quote(&n.text()), hint));
                    self.line(&format!("{};", code));
                }
            }
            St::Aug(t, op, v) => self.aug(t, op, v)?,
            St::If(c, a, b) => {
                match self.known_test(c)? {
                    Some(true) => return self.block(a),
                    Some(false) => return self.block(b),
                    None => {}
                }
                let test = self.cond(c)?;
                self.line(&format!("if {} {{", test));
                self.block(a)?;
                if !b.is_empty() {
                    self.line("} else {");
                    self.block(b)?;
                }
                self.line("}");
                self.fun.over = false;
            }
            St::While(c, a, b) => {
                let label = self.temp("l");
                self.scan.unit = self.fun.unit;
                let known = self.static_test(c);
                if known == Some(false) {
                    return self.block(b);
                }
                let out = if b.is_empty() { label.clone() } else { self.temp("e") };
                if !b.is_empty() {
                    self.line(&format!("'{}: {{", out));
                }
                if known == Some(true) {
                    self.line(&format!("'{}: loop {{", label));
                } else {
                    let test = self.cond(c)?;
                    self.line(&format!("'{}: while {} {{", label, test));
                }
                self.fun.loops.push(Loop { label, out, finals: self.fun.finals.len() });
                self.block(a)?;
                self.fun.loops.pop();
                self.line("}");
                if !b.is_empty() {
                    self.block(b)?;
                    self.line("}");
                }
            }
            St::For(t, i, a, b, is_async) => {
                if *is_async {
                    return self.async_for(t, i, a, b);
                }
                let label = self.temp("l");
                let out = if b.is_empty() { label.clone() } else { self.temp("e") };
                if !b.is_empty() {
                    self.line(&format!("'{}: {{", out));
                }
                let finals = self.fun.finals.len();
                let inner = label.clone();
                self.each(i, &label, &mut |g: &mut Gen, item: Val| {
                    g.assign(t, item, false)?;
                    g.fun.loops.push(Loop { label: inner.clone(), out: out.clone(), finals });
                    g.block(a)?;
                    g.fun.loops.pop();
                    Ok(())
                })?;
                if !b.is_empty() {
                    self.block(b)?;
                    self.line("}");
                }
            }
            St::Def(def) => self.def_stmt(def)?,
            St::Class(c) => self.class_stmt(c)?,
            St::Return(v) => self.return_stmt(v)?,
            St::Break => self.leave(2)?,
            St::Continue => self.leave(3)?,
            St::Pass | St::Global(_) | St::Nonlocal(_) => {}
            St::Try(body, handlers, orelse, last) => {
                if last.is_empty() {
                    self.try_except(body, handlers, orelse)?;
                } else {
                    self.guard(
                        &mut |g: &mut Gen| {
                            if handlers.is_empty() {
                                g.block(body)
                            } else {
                                g.try_except(body, handlers, orelse)
                            }
                        },
                        &mut |g: &mut Gen, _| g.block(last))?;
                }
            }
            St::Raise(e, cause) => {
                let code = self.raise_code(e, cause)?;
                let code = self.fail(&code);
                self.line(&format!("{};", code));
            }
            St::Assert(c, message) => {
                if self.known_test(c)? == Some(true) {
                    return Ok(());
                }
                let test = self.cond(c)?;
                self.line(&format!("if !{} {{", test));
                let message = match message {
                    Some(m) => {
                        let m = self.expr(m)?;
                        format!("Some({})", self.dynamic(&m)?)
                    }
                    None => "None".to_string(),
                };
                let code = self.fail(&format!("assertion({})", message));
                self.line(&format!("{};", code));
                self.line("}");
            }
            St::Del(items) => {
                for t in items.iter() {
                    self.delete(t)?;
                }
            }
            St::Import(items) => self.import_stmt(items)?,
            St::From(dots, path, names) => self.from_stmt(*dots, path, names)?,
            St::With(items, body, is_async) => self.with(items, 0, body, *is_async)?,
            St::Match(e, cases) => self.match_stmt(e, cases)?,
        }
        Ok(())
    }

    // Notes that a method such as __eq__ or __lt__ may give something else than a bool, as those of libraries
    // that build queries or formulas do.
    fn note_rich(&mut self, e: &Expr, ty: &Ty) {
        let unit = &self.units[self.fun.unit];
        if self.rich_compare || self.modules[unit.module].library
            || !matches!(unit.name.text().as_str(), "__eq__" | "__ne__" | "__lt__" | "__le__" | "__gt__" | "__ge__") {
            return;
        }
        let is_odd = match ty {
            Ty::Bool | Ty::Bot => false,
            Ty::Dyn => may_be_odd(e),
            _ => true,
        };
        if is_odd {
            self.rich_compare = true;
            self.change("comparisons that give objects");
        }
    }

    fn return_stmt(&mut self, v: &Option<Expr>) -> C<()> {
        let val = match v {
            Some(e) => self.expr(e)?,
            None => none(),
        };
        let u = self.fun.unit;
        if let Some(e) = v {
            self.note_rich(e, &val.ty);
        }
        let is_gen = self.units[u].is_gen;
        let is_gen = is_gen && (!self.units[u].def.is_async || self.units[u].is_agen);
        let ty = if is_gen { Ty::Dyn } else {
            self.flow_ret(u, &val.ty);
            self.units[u].ret.clone()
        };
        if val.ty == Ty::Bot && self.settled && !val.quiet {
            self.line(&format!("let _ = {};", val.code));
            let code = self.fail("no_value()");
            self.line(&format!("{};", code));
            return Ok(());
        }
        let code = if is_gen { self.dynamic(&val)? } else { self.convert(&val, &ty)? };
        if self.fun.finals.is_empty() {
            let code = if self.units[u].is_gen { code } else { self.last_reads(code) };
            self.line(&format!("return Ok({});", code));
            return Ok(());
        }
        self.fun.keeps_ret = true;
        self.line(&format!("ret = Some({});", code));
        self.leave(1)
    }

    // Leaves the function (1), or leaves (2) or goes on with (3) the loop around, by way of the
    // `finally` blocks in between.
    fn leave(&mut self, kind: usize) -> C<()> {
        let outside = if kind == 1 { 0 } else {
            match self.fun.loops.last() {
                Some(l) => l.finals,
                None => return self.err("'break' or 'continue' outside a loop"),
            }
        };
        let count = self.fun.finals.len();
        if count > outside {
            let id = {
                let last = &mut self.fun.finals[count - 1];
                last.used[kind - 1] = true;
                last.id
            };
            self.line(&format!("exit{} = {};", id, kind));
            self.line(&format!("break 'f{};", id));
            return Ok(());
        }
        let code = match (kind, self.fun.loops.last()) {
            (2, Some(l)) => format!("break '{};", l.out),
            (3, Some(l)) => format!("continue '{};", l.label),
            _ => "match ret.take() { Some(v) => return Ok(v), None => return Err(no_value()) }".to_string(),
        };
        self.line(&code);
        Ok(())
    }

    // Runs `body`, and then `last`, however the body was left. `last` gets the variable that holds an exception,
    // and may empty it.
    fn guard(&mut self, body: &mut dyn FnMut(&mut Gen) -> C<()>, last: &mut dyn FnMut(&mut Gen, &str) -> C<()>) -> C<()> {
        self.next_temp += 1;
        let id = self.next_temp;
        self.line(&format!("let mut exit{}: u32 = 0;", id));
        self.line(&format!("let mut held{}: Option<Exc> = None;", id));
        self.line(&format!("'f{}: {{", id));
        self.line(&format!("let e: Exc = 't{}: {{", id));
        self.fun.errs.push(format!("t{}", id));
        self.fun.finals.push(Final { id, used: [false, false, false] });
        let done = body(self);
        let used = match self.fun.finals.pop() {
            Some(f) => f.used,
            None => [false, false, false],
        };
        self.fun.errs.pop();
        done?;
        self.line(&format!("break 'f{};", id));
        self.line("};");
        self.line(&format!("held{} = Some(e);", id));
        self.line("}");
        if self.asks_handled {
            self.line(&format!("let handling{} = held{}.as_ref().map(|e| handling(e));", id, id));
        }
        last(self, &format!("held{}", id))?;
        if self.asks_handled {
            self.line(&format!("drop(handling{});", id));
        }
        let code = self.fail("e");
        self.line(&format!("if let Some(e) = held{} {{ {}; }}", id, code));
        for kind in 1..4 {
            if used[kind - 1] {
                self.line(&format!("if exit{} == {} {{", id, kind));
                self.leave(kind)?;
                self.line("}");
            }
        }
        Ok(())
    }

    fn try_except(&mut self, body: &Vec<Stmt>, handlers: &Vec<Handler>, orelse: &Vec<Stmt>) -> C<()> {
        self.next_temp += 1;
        let id = self.next_temp;
        let exc = format!("x{}", id);
        self.line(&format!("'d{}: {{", id));
        self.line(&format!("let {}: Exc = 't{}: {{", exc, id));
        self.fun.errs.push(format!("t{}", id));
        let done = self.block(body);
        self.fun.errs.pop();
        done?;
        if !body.iter().any(|s| ends_block(s)) {
            self.block(orelse)?;
            self.line(&format!("break 'd{};", id));
        }
        self.line("};");
        self.fun.handled.push(exc.clone());
        for h in handlers.iter() {
            self.line = h.line;
            let test = match &h.typ {
                None => "true".to_string(),
                Some(t) => self.exc_test(&exc, t)?,
            };
            self.line(&format!("if {} {{", test));
            if let Some(n) = h.name {
                self.set_name(n, own(format!("{}.value()", exc), Ty::Dyn), false)?;
            }
            if self.asks_handled && !h.body.iter().all(|s| is_silent(s)) {
                self.line(&format!("let _handling = handling(&{});", exc));
            }
            self.block(&h.body)?;
            if !h.body.iter().any(|s| ends_block(s)) {
                self.line(&format!("break 'd{};", id));
            }
            self.line("}");
        }
        self.fun.handled.pop();
        let code = self.fail(&exc);
        self.line(&format!("{};", code));
        self.line("}");
        Ok(())
    }

    // Whether an exception is one that the handler wants
    fn exc_test(&mut self, exc: &str, t: &Expr) -> C<String> {
        if let Ex::Tuple(items) = &t.k {
            let mut parts = Vec::new();
            for x in items.iter() {
                parts.push(self.exc_test(exc, x)?);
            }
            return Ok(if parts.is_empty() { "false".to_string() } else { format!("({})", parts.join(" || ")) });
        }
        if let Ex::Name(n) = &t.k {
            if self.is_free(*n) {
                if let Some(k) = builtin_class_id(&n.text()) {
                    return Ok(format!("{}.is({})", exc, k));
                }
            }
        }
        let v = self.expr(t)?;
        let v = self.dynamic_ref(&v)?;
        Ok(self.q(&format!("{}.matches({})", exc, v)))
    }

    fn raise_code(&mut self, e: &Option<Expr>, cause: &Option<Expr>) -> C<String> {
        let e = match e {
            Some(e) => e,
            None => {
                return Ok(match self.fun.handled.last() {
                    Some(x) => format!("{}.clone()", x),
                    None => {
                        if !self.asks_handled {
                            self.asks_handled = true;
                            self.change("a function that raises the exception at hand");
                        }
                        "no_exception()".to_string()
                    }
                });
            }
        };
        if let (Ex::Call(f, args), None) = (&e.k, cause) {
            if let Ex::Name(n) = &f.k {
                if self.is_free(*n) && args.len() == 1 && args[0].kind == ArgKind::Pos {
                    if let Some(k) = builtin_class_id(&n.text()) {
                        let v = self.expr(&args[0].value)?;
                        let v = self.dynamic(&v)?;
                        return Ok(format!("raise_with({}, {})", k, v));
                    }
                }
            }
        }
        let v = self.expr(e)?;
        let v = self.dynamic_ref(&v)?;
        match cause {
            Some(c) => {
                let c = self.expr(c)?;
                let c = self.dynamic_ref(&c)?;
                Ok(format!("raise_from({}, {})", v, c))
            }
            None => Ok(format!("raise_value({})", v)),
        }
    }

    // Assignment

    fn assign_stmt(&mut self, targets: &Vec<Expr>, v: &Expr) -> C<()> {
        if targets.len() == 1 {
            // `a, b = b, a` needs no tuple.
            if let (Ex::Tuple(names) | Ex::List(names), Ex::Tuple(values)) = (&targets[0].k, &v.k) {
                if names.len() == values.len() && has_star(names).is_none() && has_star(values).is_none() {
                    self.line("{");
                    let mut parts = Vec::new();
                    for x in values.iter() {
                        let val = self.expr(x)?;
                        if is_single(&val.ty) || is_plain_code(&val.code) {
                            parts.push(val);
                            continue;
                        }
                        let t = self.temp("a");
                        let line = format!("let {}: {} = {};", t, self.rty(&val.ty), self.owned(&val));
                        self.line(&line);
                        parts.push(quiet(t, val.ty));
                    }
                    for (t, val) in names.iter().zip(parts) {
                        self.assign(t, val, false)?;
                    }
                    self.line("}");
                    return Ok(());
                }
            }
            let val = self.expr(v)?;
            return self.assign(&targets[0], val, false);
        }
        let val = self.expr(v)?;
        if is_single(&val.ty) || is_plain_code(&val.code) {
            for t in targets.iter() {
                self.assign(t, val.clone(), false)?;
            }
            return Ok(());
        }
        let t = self.temp("a");
        self.line("{");
        let line = format!("let {}: {} = {};", t, self.rty(&val.ty), self.owned(&val));
        self.line(&line);
        for x in targets.iter() {
            self.assign(x, place(t.clone(), val.ty.clone()), false)?;
        }
        self.line("}");
        Ok(())
    }

    pub fn set_name(&mut self, n: Sym, val: Val, comp: bool) -> C<()> {
        if let Some((v, key)) = self.body_var(n) {
            let val = self.dynamic(&val)?;
            self.line("{");
            self.line(&format!("let v = {};", val));
            let code = self.q(&format!("set_in_body(&ns{}, {}, v)", key, quote(&n.text())));
            let line = format!("{} = Some({});", self.var_code(v), code);
            self.line(&line);
            self.line("}");
            return Ok(());
        }
        match self.lookup(n) {
            Some(v) if comp => self.set_comp_var(v, &val),
            Some(v) => self.set_var(v, &val),
            None => self.err(&format!("no variable for {}", n.text())),
        }
    }

    // Gives a target a value. In a comprehension, `comp`, the names are variables of its own.
    pub fn assign(&mut self, target: &Expr, val: Val, comp: bool) -> C<()> {
        match &target.k {
            Ex::Name(n) => {
                self.fun.later.retain(|other| other != n);
                self.set_name(*n, val, comp)
            }
            Ex::Tuple(items) | Ex::List(items) => {
                if comp {
                    crate::scope::target_names(target, &mut self.fun.later);
                }
                self.assign_items(items, val, comp)
            }
            Ex::Attr(obj, _) | Ex::Index(obj, _) if comp && root_name(obj).is_some_and(|n| self.fun.later.contains(&n)) => {
                // `for [x[0], x] in ...`: the variable has no value yet.
                let name = root_name(obj).map(|n| n.text()).unwrap_or_default();
                let code = self.fail(&format!("unbound({})", quote(&name)));
                self.line(&format!("if true {{ {}; }}", code));
                Ok(())
            }
            Ex::Attr(obj, name) => {
                let mut lets = String::new();
                let val = if val.quiet && (is_sure(&val.code) || is_simple(obj)) && is_still(obj) { val } else { self.settle(val, &mut lets) };
                let on = obj;
                let obj = self.expr(obj)?;
                if obj.ty == Ty::Dyn {
                    self.note_class_set(on, *name);
                }
                self.line("{");
                if !lets.is_empty() {
                    self.line(&lets);
                }
                self.set_attr(obj, *name, val)?;
                self.line("}");
                Ok(())
            }
            Ex::Index(obj, i) => {
                let mut lets = String::new();
                let val = if val.quiet && (is_sure(&val.code) || is_simple(obj) && is_simple(i)) && is_still(obj) && is_still(i) { val } else { self.settle(val, &mut lets) };
                self.line("{");
                if !lets.is_empty() {
                    self.line(&lets);
                }
                self.set_item(obj, i, val)?;
                self.line("}");
                Ok(())
            }
            Ex::Star(x) => self.assign(x, val, comp),
            _ => self.err("can't assign to this"),
        }
    }

    fn assign_items(&mut self, items: &Vec<Expr>, val: Val, comp: bool) -> C<()> {
        let star = has_star(items);
        let val = self.unwrap(val, "unpacking");
        if let (Ty::Tuple(parts), None) = (&val.ty, star) {
            if parts.len() != items.len() {
                let mut lets = String::new();
                self.settle(val.clone(), &mut lets);
                let code = self.fail(&format!("wrong_count({}, {})", items.len(), parts.len()));
                self.line(&lets);
                self.line(&format!("if true {{ {}; }}", code));
                return Ok(());
            }
            let names: Vec<String> = items.iter().map(|_| self.temp("a")).collect();
            let shown: Vec<String> = names.iter().map(|n| format!("{},", n)).collect();
            let code = self.owned(&val);
            self.line(&format!("let ({}) = {};", shown.join(" "), code));
            for ((t, n), ty) in items.iter().zip(names).zip(parts.iter()) {
                let v = if is_single(ty) { quiet("()".to_string(), ty.clone()) } else { quiet(n, ty.clone()) };
                self.assign(t, v, comp)?;
            }
            return Ok(());
        }
        let list = self.temp("a");
        if let Some(at) = star {
            let after = items.len() - at - 1;
            let (values, ty) = match &val.ty {
                Ty::List(s) | Ty::Row(s) => (format!("{}.items()", self.recv(&val)), self.slot(*s)),
                _ => {
                    let ty = if self.is_open(&val) { Ty::Bot } else { Ty::Dyn };
                    let v = self.dynamic_ref(&val)?;
                    (self.q(&format!("collect({})", v)), ty)
                }
            };
            let code = self.q(&format!("unpack_star({}, {}, {})", values, at, after));
            self.line(&format!("let ({}a, {}b, {}c) = {};", list, list, list, code));
            let s = self.site(items[at].id, 0);
            self.flow_slot(s, &ty);
            // The variable may take items of other kinds elsewhere.
            let slot = self.slot(s);
            let middle = match slot != ty && !matches!(ty, Ty::Bot) {
                true => {
                    self.fun.errs.push(String::new());
                    let code = self.cast("x".to_string(), &ty, &slot);
                    self.fun.errs.pop();
                    self.q(&format!("list_by({}b, |x| Ok({}))", list, code?))
                }
                false => format!("{}b", list),
            };
            for (i, t) in items.iter().enumerate() {
                if i == at {
                    self.assign(t, quiet(middle.clone(), Ty::List(s)), comp)?;
                } else if i < at {
                    self.assign(t, quiet(format!("{}a[{}].clone()", list, i), ty.clone()), comp)?;
                } else {
                    self.assign(t, quiet(format!("{}c[{}].clone()", list, i - at - 1), ty.clone()), comp)?;
                }
            }
            // What the variables let go of is not to stay in these.
            self.line(&format!("drop(({}a, {}c));", list, list));
            return Ok(());
        }
        if let Ty::List(s) | Ty::Row(s) = &val.ty {
            let ty = self.slot(*s);
            let code = self.owned(&val);
            self.line(&format!("let {} = {};", list, code));
            let check = self.q(&format!("{}.unpack({})", list, items.len()));
            self.line(&format!("{};", check));
            for (i, t) in items.iter().enumerate() {
                let code = self.q(&format!("{}.get({})", list, i));
                self.assign(t, own(code, ty.clone()), comp)?;
            }
            self.line(&format!("drop({});", list));
            return Ok(());
        }
        let ty = if self.is_open(&val) { Ty::Bot } else { Ty::Dyn };
        if !items.is_empty() && items.len() <= 8 {
            let whole = match items.len() {
                2 => "into_two",
                3 => "into_three",
                _ => "",
            };
            let code = if val.how == How::Own && val.ty == Ty::Dyn && !whole.is_empty() {
                self.q(&format!("{}({})", whole, val.code))
            } else {
                let v = self.dynamic_ref(&val)?;
                self.q(&format!("unpacked::<{}>({})", items.len(), v))
            };
            let names: Vec<String> = (0..items.len()).map(|i| format!("{}i{}", list, i)).collect();
            self.line(&format!("let [{}] = {};", names.join(", "), code));
            for (t, n) in items.iter().zip(names) {
                let start = self.out.len();
                self.assign(t, quiet(n.clone(), ty.clone()), comp)?;
                if !self.out[start..].contains(n.as_str()) {
                    self.line(&format!("drop({});", n));
                }
            }
            return Ok(());
        }
        let v = self.dynamic_ref(&val)?;
        let code = self.q(&format!("unpack({}, {})", v, items.len()));
        self.line(&format!("let {} = {};", list, code));
        for (i, t) in items.iter().enumerate() {
            self.assign(t, quiet(format!("{}[{}].clone()", list, i), ty.clone()), comp)?;
        }
        self.line(&format!("drop({});", list));
        Ok(())
    }

    // The value of `cur op= rhs`, which containers work out in place
    fn in_place(&mut self, cur: Val, op: &'static str, rhs: Val) -> C<Val> {
        let ty = cur.ty.clone();
        let code = match (&ty, op) {
            (Ty::Dyn, _) => {
                let r = self.dynamic_ref(&rhs)?;
                let t = self.temp("a");
                let run = self.q(&format!("in_place({}, &mut {}, {})", op_name(op), t, r));
                format!("({{ let mut {}: V = {}; {}; {} }})", t, self.owned(&cur), run, t)
            }
            (Ty::List(s), "+") => {
                let t = self.temp("a");
                let more = match &rhs.ty {
                    Ty::List(o) => {
                        self.unify(*s, *o);
                        format!("{}.extend(&{})", t, self.recv(&rhs))
                    }
                    _ => {
                        let v = self.dynamic_ref(&rhs)?;
                        self.escape(&ty);
                        format!("{}.extend(&List::of({}))", t, self.q(&format!("collect({})", v)))
                    }
                };
                format!("({{ let {} = {}; {}; {} }})", t, self.owned(&cur), more, t)
            }
            (Ty::Set(s), "|" | "&" | "-" | "^") if matches!(rhs.ty, Ty::Set(_)) => {
                if let Ty::Set(o) = &rhs.ty {
                    self.unify(*s, *o);
                }
                let t = self.temp("a");
                let r = self.by_ref(&rhs);
                let run = match op {
                    "|" => self.q(&format!("{}.update({})", t, r)),
                    "^" => self.q(&format!("{}.symmetric_update({})", t, r)),
                    "&" => format!("{}.take_over(&{})", t, self.q(&format!("{}.intersection({})", t, r))),
                    _ => format!("{}.take_over(&{})", t, self.q(&format!("{}.difference({})", t, r))),
                };
                format!("({{ let {} = {}; {}; {} }})", t, self.owned(&cur), run, t)
            }
            (Ty::Dict(a, b), "|") if matches!(rhs.ty, Ty::Dict(_, _)) => {
                if let Ty::Dict(c, d) = &rhs.ty {
                    self.unify(*a, *c);
                    self.unify(*b, *d);
                }
                let t = self.temp("a");
                let run = self.q(&format!("{}.update({})", t, self.by_ref(&rhs)));
                format!("({{ let {} = {}; {}; {} }})", t, self.owned(&cur), run, t)
            }
            (Ty::Inst(c), _) => {
                let special = in_place_method(op);
                let name = sym(special);
                if self.find_member(*c, name).is_some() {
                    return self.method_of(cur, name, vec![rhs]);
                }
                return self.binary(op, cur, rhs);
            }
            _ => return self.binary(op, cur, rhs),
        };
        Ok(own(code, ty))
    }

    fn aug(&mut self, t: &Expr, op: &'static str, v: &Expr) -> C<()> {
        match &t.k {
            Ex::Name(n) => {
                let cur = self.expr(t)?;
                let rhs = self.expr(v)?;
                if cur.how == How::Place && op == "+" && cur.ty == Ty::Str && rhs.ty == Ty::Str && self.body_var(*n).is_none() {
                    let more = self.peek(&rhs);
                    self.line("{");
                    let line = if rhs.how == How::Own {
                        format!("let more = {}; {}.push(more.as_str());", more, cur.code)
                    } else {
                        format!("let more = {}.clone(); {}.push(more.as_str());", more, cur.code)
                    };
                    self.line(&line);
                    self.line("}");
                    return Ok(());
                }
                if cur.how == How::Place && cur.ty == Ty::Dyn && self.body_var(*n).is_none() && !self.is_open(&rhs) {
                    let small = match (&v.k, op) {
                        (Ex::Int(i), "+") => Some(*i),
                        (Ex::Int(i), "-") if *i > 0 => Some(-*i),
                        _ => None,
                    };
                    if let Some(i) = small {
                        let run = self.q(&format!("in_place_by(&mut {}, {}i64)", cur.code, i));
                        self.line(&format!("{};", run));
                        return Ok(());
                    }
                    let more = self.dynamic(&rhs)?;
                    self.line("{");
                    self.line(&format!("let more = {};", more));
                    let run = self.q(&format!("in_place({}, &mut {}, &more)", op_name(op), cur.code));
                    self.line(&format!("{};", run));
                    self.line("}");
                    return Ok(());
                }
                let new = self.in_place(cur, op, rhs)?;
                self.set_name(*n, new, false)
            }
            Ex::Attr(obj, name) => {
                self.line("{");
                let mut lets = String::new();
                let obj = self.expr(obj)?;
                let obj = self.settle(obj, &mut lets);
                if !lets.is_empty() {
                    self.line(&lets);
                }
                let cur = self.get_attr(obj.clone(), *name)?;
                let rhs = self.expr(v)?;
                let new = self.in_place(cur, op, rhs)?;
                self.set_attr(obj, *name, new)?;
                self.line("}");
                Ok(())
            }
            Ex::Index(obj, i) => {
                self.line("{");
                let mut lets = String::new();
                let obj = self.expr(obj)?;
                let obj = self.settle(obj, &mut lets);
                let key = self.expr(i)?;
                let key = if obj.ty == Ty::Dyn && !crate::expr::is_int(&key.ty) && key.ty != Ty::Dyn && !self.is_open(&key) { own(self.dynamic(&key)?, Ty::Dyn) } else { key };
                let key = self.settle(key, &mut lets);
                if !lets.is_empty() {
                    self.line(&lets);
                }
                let cur = self.get_item(obj.clone(), key.clone())?;
                let rhs = self.expr(v)?;
                let new = self.in_place(cur, op, rhs)?;
                self.put_item(obj, key, new)?;
                self.line("}");
                Ok(())
            }
            _ => self.err("can't assign to this"),
        }
    }

    fn delete(&mut self, t: &Expr) -> C<()> {
        match &t.k {
            Ex::Name(n) => {
                if self.is_unset_part(self.fun.unit, *n) {
                    return Ok(());
                }
                if let Some((v, key)) = self.body_var(*n) {
                    let line = format!("{} = None;", self.var_code(v));
                    self.line(&line);
                    let code = self.q(&format!("delitem(&ns{}, &V::Str(Str::new({})))", key, quote(&n.text())));
                    self.line(&format!("{};", code));
                    return Ok(());
                }
                if let Some(v) = self.lookup(*n) {
                    if is_single(&self.vars[v].ty) {
                        return Ok(());
                    }
                    let read = self.read_var(v);
                    self.line(&format!("let _ = {};", if read.how == How::Held { self.owned(&read) } else { read.code }));
                    let code = self.var_code(v);
                    if self.vars[v].global {
                        let code = self.global_code(v);
                        let line = if is_copy(&self.vars[v].ty) { format!("g.{}.set(None);", code) } else { format!("clear(&g.{});", code) };
                        self.line(&line);
                    } else if self.in_cell(v) {
                        self.line(&format!("{}.clear();", code));
                    } else {
                        self.line(&format!("{} = None;", code));
                    }
                }
                Ok(())
            }
            Ex::Tuple(items) | Ex::List(items) => {
                for x in items.iter() {
                    self.delete(x)?;
                }
                Ok(())
            }
            Ex::Attr(obj, name) => {
                let obj = self.expr(obj)?;
                self.note_deletion(&obj, Some(*name))?;
                let v = self.dynamic_ref(&obj)?;
                self.note_get(*name);
                let id = self.name_id(*name);
                let code = self.q(&format!("delattr({}, {})", v, id));
                self.line(&format!("{};", code));
                Ok(())
            }
            Ex::Index(obj, i) => self.delete_item(obj, i),
            _ => self.err("can't delete this"),
        }
    }

    // with

    fn with(&mut self, items: &Vec<(Expr, Option<Expr>)>, at: usize, body: &Vec<Stmt>, is_async: bool) -> C<()> {
        if at == items.len() {
            return self.block(body);
        }
        self.line("{");
        let manager = self.expr(&items[at].0)?;
        let m = self.temp("m");
        let line = if is_single(&manager.ty) { String::new() } else { format!("let {}: {} = {};", m, self.rty(&manager.ty), self.owned(&manager)) };
        self.line(&line);
        let manager = place(m.clone(), if manager.ty == Ty::Bot { Ty::Dyn } else { manager.ty });
        let (enter, exit) = if is_async { (sym("__aenter__"), sym("__aexit__")) } else { (sym("__enter__"), sym("__exit__")) };
        let checked = match &manager.ty {
            Ty::Dyn | Ty::Int | Ty::Float | Ty::Str | Ty::Bool | Ty::None | Ty::List(_) | Ty::Dict(_, _) | Ty::Set(_) | Ty::Tuple(_) => true,
            Ty::Inst(c) => !self.has_member(*c, enter) || !self.has_member(*c, exit),
            _ => false,
        };
        let entered = if checked {
            let v = self.dynamic_ref(&manager)?;
            own(self.q(&format!("enter_with({}, {})", v, is_async)), Ty::Dyn)
        } else {
            self.method_of(manager.clone(), enter, Vec::new())?
        };
        let entered = if is_async { self.await_val(entered)? } else { entered };
        match &items[at].1 {
            Some(t) => self.assign(t, entered, false)?,
            None => {
                let code = if entered.how == How::Held { self.owned(&entered) } else { entered.code };
                self.line(&format!("let _ = {};", code));
            }
        }
        self.guard(
            &mut |g: &mut Gen| g.with(items, at + 1, body, is_async),
            &mut |g: &mut Gen, held| {
                let t = g.temp("x");
                g.line(&format!("let ({}a, {}b, {}c) = exc_parts(&{});", t, t, t, held));
                let args = vec![
                    place(format!("{}a", t), Ty::Dyn), place(format!("{}b", t), Ty::Dyn), place(format!("{}c", t), Ty::Dyn),
                ];
                let out = g.method_of(manager.clone(), exit, args)?;
                let out = if is_async && out.ty == Ty::Dyn { own(g.q(&format!("awaitable({}, \"__aexit__\")", out.code)), Ty::Dyn) } else { out };
                let out = if is_async { g.await_val(out)? } else { out };
                let test = g.truthy(&out)?;
                g.line(&format!("if {} {{ {} = None; }}", test, held));
                Ok(())
            })?;
        self.line("}");
        Ok(())
    }

    fn async_for(&mut self, t: &Expr, i: &Expr, a: &Vec<Stmt>, b: &Vec<Stmt>) -> C<()> {
        let it = self.expr(i)?;
        let (label, out) = (self.temp("l"), self.temp("e"));
        self.line(&format!("'{}: {{", out));
        let (inner, end) = (label.clone(), out.clone());
        self.each_async(it, &label, &mut |g: &mut Gen, item: Val| {
            g.assign(t, item, false)?;
            g.fun.loops.push(Loop { label: inner.clone(), out: end.clone(), finals: g.fun.finals.len() });
            let done = g.block(a);
            g.fun.loops.pop();
            done
        })?;
        self.block(b)?;
        self.line("}");
        Ok(())
    }

    // match

    fn match_stmt(&mut self, e: &Expr, cases: &Vec<Case>) -> C<()> {
        let val = self.expr(e)?;
        self.line("{");
        let subject = if is_single(&val.ty) { val } else {
            let t = self.temp("s");
            let line = format!("let {}: {} = {};", t, self.rty(&val.ty), self.owned(&val));
            self.line(&line);
            place(t, val.ty)
        };
        let done = self.temp("m");
        self.line(&format!("'{}: {{", done));
        for c in cases.iter() {
            let next = self.temp("c");
            self.line(&format!("'{}: {{", next));
            self.pattern(&c.pattern, subject.clone(), &next)?;
            if let Some(g) = &c.guard {
                let test = self.cond(g)?;
                self.line(&format!("if !{} {{ break '{}; }}", test, next));
            }
            self.block(&c.body)?;
            if !c.body.iter().any(|s| ends_block(s)) {
                self.line(&format!("break '{};", done));
            }
            self.line("}");
        }
        self.line("}");
        self.line("}");
        Ok(())
    }

    // Tests a value against a pattern, and binds its names. Code that leaves the block `no` runs if it doesn't fit.
    fn pattern(&mut self, p: &Pattern, v: Val, no: &str) -> C<()> {
        match p {
            Pattern::Any(None) => {}
            Pattern::Any(Some(n)) => self.set_name(*n, v, false)?,
            Pattern::Rest(_) => return self.err("a starred pattern outside a sequence"),
            Pattern::Value(e) => {
                let test = if matches!(e.k, Ex::None | Ex::Bool(_)) {
                    let w = self.expr(e)?;
                    self.is_same(&v, &w)?
                } else {
                    let w = self.expr(e)?;
                    self.equals(&v, &w)?
                };
                self.line(&format!("if !{} {{ break '{}; }}", test, no));
            }
            Pattern::Seq(items) => {
                let star = items.iter().position(|x| matches!(x, Pattern::Rest(_)));
                if let (Ty::Tuple(parts), None) = (&v.ty, star) {
                    if parts.len() != items.len() {
                        self.line(&format!("if true {{ break '{}; }}", no));
                        return Ok(());
                    }
                    for (i, (x, ty)) in items.iter().zip(parts.iter()).enumerate() {
                        self.pattern(x, place(format!("{}.{}", v.code, i), ty.clone()), no)?;
                    }
                    return Ok(());
                }
                let t = self.temp("s");
                let from = self.dynamic_ref(&v)?;
                let least = if star.is_some() { items.len() - 1 } else { items.len() };
                let code = self.q(&format!("match_items({}, {}, {})", from, least, star.is_some()));
                self.line(&format!("let {}: Vec<V> = match {} {{ Some(items) => items, None => break '{} }};", t, code, no));
                for (i, x) in items.iter().enumerate() {
                    match star {
                        Some(at) if i == at => {
                            if let Pattern::Rest(Some(n)) = x {
                                let s = self.site(self.fun.unit, 1000 + self.line);
                                self.flow_slot(s, &Ty::Dyn);
                                let end = items.len() - at - 1;
                                let code = format!("List::of({}[{}..{}.len() - {}].to_vec())", t, at, t, end);
                                self.set_name(*n, own(code, Ty::List(s)), false)?;
                            }
                        }
                        Some(at) if i > at => {
                            self.pattern(x, place(format!("{}[{}.len() - {}]", t, t, items.len() - i), Ty::Dyn), no)?;
                        }
                        _ => self.pattern(x, place(format!("{}[{}]", t, i), Ty::Dyn), no)?,
                    }
                }
            }
            Pattern::Map(items, rest) => {
                let t = self.temp("s");
                let from = self.dynamic_ref(&v)?;
                self.line(&format!("let {}: Dict<V, V> = match match_dict({}) {{ Some(d) => d, None => break '{} }};", t, from, no));
                let mut keys = Vec::new();
                for (k, x) in items.iter() {
                    let k = self.expr(k)?;
                    let k = self.dynamic(&k)?;
                    let item = self.temp("s");
                    let code = self.q(&format!("{}.find(&{})", t, k));
                    self.line(&format!("let {}: V = match {} {{ Some(v) => v, None => break '{} }};", item, code, no));
                    keys.push(k);
                    self.pattern(x, place(item, Ty::Dyn), no)?;
                }
                if let Some(n) = rest {
                    let code = self.q(&format!("match_rest(&{}, &[{}])", t, keys.join(", ")));
                    self.set_name(*n, own(code, Ty::Dyn), false)?;
                }
            }
            Pattern::Class(c, items, named) => {
                let test = self.is_instance(&v, c)?;
                self.line(&format!("if !{} {{ break '{}; }}", test, no));
                let class = self.expr(c)?;
                let static_class = match (&class.ty, &v.ty) {
                    (Ty::Class(i), Ty::Inst(j)) if self.classes[*i].family == self.classes[*j].family => Some(*i),
                    _ => None,
                };
                let narrowed = match static_class {
                    Some(i) => Val { ty: Ty::Inst(i), ..v.clone() },
                    None => v.clone(),
                };
                if !items.is_empty() {
                    let builtin = matches!(&c.k, Ex::Name(n) if self.is_free(*n) && matches!(n.text().as_str(),
                        "int" | "str" | "float" | "bool" | "bytes" | "bytearray" | "list" | "tuple" | "dict" | "set" | "frozenset"));
                    if builtin && items.len() == 1 {
                        self.pattern(&items[0], v.clone(), no)?;
                    } else {
                        let class = self.dynamic_ref(&class)?;
                        let from = self.dynamic_ref(&v)?;
                        let t = self.temp("s");
                        self.any_attr = true;
                        let code = self.q(&format!("match_args({}, {}, {})", from, class, items.len()));
                        self.line(&format!("let {}: Vec<V> = match {} {{ Some(items) => items, None => break '{} }};", t, code, no));
                        for (i, x) in items.iter().enumerate() {
                            self.pattern(x, place(format!("{}[{}]", t, i), Ty::Dyn), no)?;
                        }
                    }
                }
                for (n, x) in named.iter() {
                    let t = self.temp("s");
                    if static_class.is_some() {
                        let got = self.get_attr(narrowed.clone(), *n)?;
                        let line = format!("let {}: {} = {};", t, self.rty(&got.ty), self.owned(&got));
                        self.line(&line);
                        self.pattern(x, place(t, got.ty), no)?;
                    } else {
                        let from = self.dynamic_ref(&v)?;
                        self.note_get(*n);
                        let id = self.name_id(*n);
                        let code = self.q(&format!("getattr_or({}, {}, None)", from, id));
                        self.line(&format!("let {}: V = match {} {{ Some(v) => v, None => break '{} }};", t, code, no));
                        self.pattern(x, place(t, Ty::Dyn), no)?;
                    }
                }
            }
            Pattern::Or(items) => {
                let done = self.temp("o");
                // Rust wants to see that all names have a value in the end, which only a flag could show.
                let mut names = Vec::new();
                pattern_names(p, &mut names);
                self.line(&format!("'{}: {{", done));
                for x in items.iter() {
                    let next = self.temp("p");
                    self.line(&format!("'{}: {{", next));
                    self.pattern(x, v.clone(), &next)?;
                    self.line(&format!("break '{};", done));
                    self.line("}");
                }
                self.line(&format!("break '{};", no));
                self.line("}");
            }
            Pattern::As(x, n) => {
                self.pattern(x, v.clone(), no)?;
                self.set_name(*n, v, false)?;
            }
        }
        Ok(())
    }

    // Functions

    fn def_stmt(&mut self, def: &Rc<Def>) -> C<()> {
        let val = self.def_value(def)?;
        self.set_name(def.name, val, false)
    }

    // Works out the defaults of a function, makes it a value if the program needs that, and applies its decorators.
    pub fn def_value(&mut self, def: &Rc<Def>) -> C<Val> {
        let u = match self.unit_of.get(&def.id) {
            Some(u) => *u,
            None => return self.err("an unknown function"),
        };
        let mut decorators = Vec::new();
        for d in def.decorators.iter() {
            decorators.push(self.expr(d)?);
        }
        self.set_defaults(u, def)?;
        if !decorators.is_empty() || self.fun.body.len() > 0 {
            self.free(u);
        }
        self.set_function(u)?;
        let mut val = quiet("()".to_string(), Ty::Func(u));
        for d in decorators.into_iter().rev() {
            val = self.call_value(d, vec![val])?;
        }
        Ok(val)
    }

    // Makes a function a value, if the program needs that.
    pub fn set_function(&mut self, u: usize) -> C<()> {
        if self.units[u].as_value {
            if let Some(v) = self.units[u].value {
                let code = self.make_function(u)?;
                self.set_var(v, &own(code, Ty::Dyn))?;
            }
        }
        Ok(())
    }

    pub fn set_defaults(&mut self, u: usize, def: &Rc<Def>) -> C<()> {
        for (i, p) in def.params.iter().enumerate() {
            if let (Some(d), Some(v)) = (&p.default, self.units[u].defaults[i]) {
                let val = self.expr(d)?;
                self.set_var(v, &val)?;
            }
        }
        Ok(())
    }
}

pub fn op_name(op: &str) -> &'static str {
    match op {
        "+" => "Op::Add",
        "-" => "Op::Sub",
        "*" => "Op::Mul",
        "@" => "Op::MatMul",
        "/" => "Op::Div",
        "//" => "Op::FloorDiv",
        "%" => "Op::Mod",
        "**" => "Op::Pow",
        "<<" => "Op::Shl",
        ">>" => "Op::Shr",
        "&" => "Op::And",
        "|" => "Op::Or",
        _ => "Op::Xor",
    }
}

pub fn in_place_method(op: &str) -> &'static str {
    match op {
        "+" => "__iadd__",
        "-" => "__isub__",
        "*" => "__imul__",
        "@" => "__imatmul__",
        "/" => "__itruediv__",
        "//" => "__ifloordiv__",
        "%" => "__imod__",
        "**" => "__ipow__",
        "<<" => "__ilshift__",
        ">>" => "__irshift__",
        "&" => "__iand__",
        "|" => "__ior__",
        _ => "__ixor__",
    }
}

pub const BUILTIN_CLASSES: [&str; 92] = [
    "object", "type", "int", "bool", "float", "complex", "str", "bytes", "bytearray", "list", "tuple", "dict", "set", "frozenset",
    "range", "slice", "function", "method", "generator", "NoneType", "NotImplementedType", "ellipsis", "module", "property",
    "staticmethod", "classmethod", "super", "dict_keys", "dict_values", "dict_items", "BaseException", "Exception",
    "ArithmeticError", "AssertionError", "AttributeError", "BufferError", "EOFError", "FloatingPointError", "GeneratorExit",
    "ImportError", "ModuleNotFoundError", "LookupError", "IndexError", "KeyError", "KeyboardInterrupt", "MemoryError", "NameError",
    "UnboundLocalError", "OSError", "FileNotFoundError", "FileExistsError", "PermissionError", "IsADirectoryError",
    "NotADirectoryError", "TimeoutError", "OverflowError", "ReferenceError", "RuntimeError", "NotImplementedError",
    "RecursionError", "StopIteration", "StopAsyncIteration", "SyntaxError", "SystemError", "SystemExit", "TypeError",
    "ValueError", "UnicodeError", "UnicodeDecodeError", "UnicodeEncodeError", "ZeroDivisionError", "Warning",
    "DeprecationWarning", "UserWarning", "RuntimeWarning", "FutureWarning", "PendingDeprecationWarning", "ImportWarning",
    "ResourceWarning", "SyntaxWarning", "UnicodeWarning", "BytesWarning", "ConnectionError", "BrokenPipeError",
    "ChildProcessError", "InterruptedError", "ProcessLookupError", "BlockingIOError", "IndentationError", "UnicodeTranslateError",
    "BaseExceptionGroup", "ExceptionGroup",
];

// The number of a builtin class that a program can name
pub fn builtin_class_id(name: &str) -> Option<usize> {
    match name {
        "IOError" | "EnvironmentError" => return Some(48),
        "memoryview" => return Some(103),
        "ConnectionRefusedError" => return Some(112),
        "ConnectionResetError" => return Some(113),
        "ConnectionAbortedError" => return Some(114),
        "EncodingWarning" => return Some(115),
        "TabError" => return Some(124),
        "PythonFinalizationError" => return Some(125),
        "_IncompleteInputError" => return Some(127),
        "enumerate" => return Some(116),
        "zip" => return Some(117),
        "map" => return Some(118),
        "filter" => return Some(119),
        "reversed" => return Some(120),
        "function" | "method" | "generator" | "NoneType" | "NotImplementedType" | "ellipsis" | "module" | "dict_keys" | "dict_values"
        | "dict_items" => return None,
        _ => {}
    }
    BUILTIN_CLASSES.iter().position(|n| *n == name)
}

// Whether an expression has nothing to work out
fn is_simple(e: &Expr) -> bool {
    match &e.k {
        Ex::Name(_) | Ex::Int(_) | Ex::Str(_) => true,
        Ex::Attr(x, _) => matches!(x.k, Ex::Name(_)),
        _ => false,
    }
}

// Whether the value of an expression may be something else than a bool or NotImplemented, by its form
fn may_be_odd(e: &Expr) -> bool {
    match &e.k {
        Ex::Bool(_) | Ex::Cmp(_, _) | Ex::Un("not", _) => false,
        Ex::Name(n) => !n.is("NotImplemented"),
        Ex::And(items) | Ex::Or(items) => items.iter().any(may_be_odd),
        Ex::IfExp(_, a, b) => may_be_odd(a) || may_be_odd(b),
        _ => true,
    }
}
