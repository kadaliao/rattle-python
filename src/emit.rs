// Writes a program out as Rattle code, once its types are known.

use crate::ast::*;
use crate::types::*;
use std::rc::Rc;

// How tightly the outermost operator of some code binds, as in Rust.
const ATOM: usize = 20;
const UNARY: usize = 15;
const MUL: usize = 13;
const ADD: usize = 12;
const SHIFT: usize = 11;
const BITS: usize = 8;
const CMP: usize = 7;
const AND: usize = 6;
const OR: usize = 5;
const LOW: usize = 0;

struct Code {
    s: String,
    p: usize,
}

fn atom(s: String) -> Code {
    Code { s, p: ATOM }
}

fn wrap(c: Code, p: usize) -> String {
    if c.p < p { format!("({})", c.s) } else { c.s }
}

// How a variable of the module that functions use is kept.
#[derive(Clone, Copy, PartialEq)]
enum Share {
    // A constant of the program.
    Const,
    // It is set once, before any function runs: a function reads it when it starts.
    Once,
    // It is looked up each time.
    Slot,
}

struct Emitter {
    t: Types,
    out: String,
    depth: usize,
    temps: usize,
    // Whether the literals of numbers need their type.
    suffix: bool,
    // Whether empty lists and dicts need one, which can then be any type.
    free: bool,
    // Whether the sum of no floats may be 0.0.
    loose: bool,
    // The parameters that are references.
    refs: Vec<String>,
    // The variables that may be used before they are set.
    flagged: Vec<String>,
    shared: Vec<(String, Share)>,
    needs_globals: Vec<bool>,
    // The variable that the next assignment declares.
    declares: Option<String>,
    // For each open loop, the variable that says whether its `else` runs.
    loops: Vec<Option<String>>,
}

pub fn compile(program: Vec<Stmt>, file: &str) -> C<String> {
    let t = Types::new(program)?;
    let mut e = Emitter {
        t,
        out: String::new(),
        depth: 0,
        temps: 0,
        suffix: false,
        free: false,
        loose: false,
        refs: Vec::new(),
        flagged: Vec::new(),
        shared: Vec::new(),
        needs_globals: Vec::new(),
        declares: None,
        loops: Vec::new(),
    };
    e.program(file)?;
    Ok(e.out)
}

fn is_reserved(name: &str) -> bool {
    let words = "as break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub \
        ref return self Self static struct super trait true type unsafe use where while async await abstract become box do \
        final macro override priv typeof unsized virtual yield try gen union Some None Ok Err Option Result Vec String Box \
        drop main program rt globals Globals";
    words.split_whitespace().any(|w| w == name)
}

fn mangle(name: &str) -> String {
    if name == "_" {
        return "_unused".to_string();
    }
    if is_reserved(name.trim_end_matches('_')) { format!("{}_", name) } else { name.to_string() }
}

fn escape(s: &str, braces: bool) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let code = c as u32;
        if c == '\\' {
            out.push_str("\\\\");
        } else if c == '"' {
            out.push_str("\\\"");
        } else if c == '\n' {
            out.push_str("\\n");
        } else if c == '\t' {
            out.push_str("\\t");
        } else if c == '\r' {
            out.push_str("\\r");
        } else if code < 32 || code == 127 {
            out.push_str(&format!("\\u{{{:x}}}", code));
        } else if braces && (c == '{' || c == '}') {
            out.push(c);
            out.push(c);
        } else {
            out.push(c);
        }
    }
    out
}

fn quote(s: &str) -> String {
    format!("\"{}\"", escape(s, false))
}

fn float_literal(x: f64) -> Code {
    if x != x {
        return atom("f64::NAN".to_string());
    }
    if x - x != 0.0 {
        return if x > 0.0 { atom("f64::INFINITY".to_string()) } else { atom("f64::NEG_INFINITY".to_string()) };
    }
    if x.abs() >= 1e16 || (x != 0.0 && x.abs() < 1e-4) {
        return atom(format!("{:e}", x));
    }
    atom(if x == x.floor() { format!("{:.1}", x) } else { format!("{}", x) })
}

// Whether an expression is a number made of literals only, whose type Rust would have to guess.
fn literal_only(e: &Expr) -> bool {
    match e {
        Expr::Int(_) | Expr::Float(_) => true,
        Expr::Unary(op, x) => op.as_str() != "~" && literal_only(x),
        Expr::BinOp(a, op, b) => {
            (op.as_str() == "+" || op.as_str() == "-" || op.as_str() == "*" || op.as_str() == "/") && literal_only(a) && literal_only(b)
        }
        Expr::IfExp(_, a, b) => literal_only(a) && literal_only(b),
        _ => false,
    }
}

// Whether an expression is cheap and safe to write twice.
fn is_simple(e: &Expr) -> bool {
    match e {
        Expr::Name(_) | Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) => true,
        Expr::Unary(_, x) => is_simple(x),
        Expr::BinOp(a, op, b) => {
            (op.as_str() == "+" || op.as_str() == "-" || op.as_str() == "*") && is_simple(a) && is_simple(b)
        }
        Expr::Index(a, i) => is_simple(a) && is_simple(i),
        _ => false,
    }
}

fn is_copy(t: &Ty) -> bool {
    match t {
        Ty::Int | Ty::Float | Ty::Bool => true,
        Ty::Tuple(items) => items.iter().all(|x| is_copy(x)),
        _ => false,
    }
}

fn is_true(e: &Expr) -> bool {
    matches!(e, Expr::Bool(true) | Expr::Int(1))
}

fn name_expr(name: &str) -> Expr {
    Expr::Name(name.to_string())
}

impl Emitter {
    fn line(&mut self, s: &str) {
        let mut i = 0;
        while i < self.depth {
            self.out.push_str("    ");
            i += 1;
        }
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn open(&mut self, s: &str) {
        self.line(s);
        self.depth += 1;
    }

    fn close(&mut self, s: &str) {
        self.depth -= 1;
        self.line(s);
    }

    fn temp(&mut self) -> String {
        self.temps += 1;
        format!("t__{}", self.temps)
    }

    fn rust_ty(&self, t: &Ty) -> C<String> {
        match self.t.resolve(t) {
            Ty::Int => Ok("i64".to_string()),
            Ty::Float => Ok("f64".to_string()),
            Ty::Bool => Ok("bool".to_string()),
            Ty::Str => Ok("rt::Str".to_string()),
            Ty::None => Ok("()".to_string()),
            Ty::List(x) => Ok(format!("rt::List<{}>", self.rust_ty(&x)?)),
            Ty::Dict(k, v) => {
                if !self.is_key(&k) {
                    return self.t.err(&format!("dict keys of type {} are not supported in compiled programs", self.t.show(&k)));
                }
                Ok(format!("rt::Dict<{}, {}>", self.rust_ty(&k)?, self.rust_ty(&v)?))
            }
            Ty::Tuple(items) => {
                let mut out = String::new();
                for x in items.iter() {
                    if !out.is_empty() {
                        out.push_str(", ");
                    }
                    out.push_str(&self.rust_ty(x)?);
                }
                Ok(format!("({})", out))
            }
            Ty::Unknown | Ty::Var(_) => self.t.err("cannot tell the type of this: add an annotation"),
        }
    }

    fn is_key(&self, t: &Ty) -> bool {
        match t {
            Ty::Int | Ty::Bool | Ty::Str => true,
            Ty::Tuple(items) => items.len() < 4 && items.iter().all(|x| self.is_key(x)),
            _ => false,
        }
    }

    // The program.

    fn share_of(&self, name: &str) -> Option<Share> {
        for (n, s) in self.shared.iter() {
            if n.as_str() == name {
                return Some(*s);
            }
        }
        None
    }

    // Finds the variables of the module that functions use, and how to keep each.
    fn find_shared(&mut self) {
        let module = self.t.units[0].def.clone();
        let mut first_call = module.body.len();
        let mut i = module.body.len();
        while i > 0 {
            i -= 1;
            let mut names = Vec::new();
            stmt_names(&module.body[i], &mut names);
            if names.iter().any(|n| self.t.find_function(n).is_some()) {
                first_call = i;
            }
        }
        let mut k = 0;
        while k < self.t.units[0].vars.len() {
            let name = self.t.units[0].vars[k].name.clone();
            k += 1;
            let mut used = false;
            let mut sets = 0;
            let mut clash = false;
            let mut u = 1;
            while u < self.t.units.len() {
                let unit = &self.t.units[u];
                u += 1;
                if !unit.reached {
                    continue;
                }
                if unit.vars.iter().any(|v| v.name == name) || has(&unit.loop_vars, &name) {
                    clash = true;
                    continue;
                }
                let mut names = Vec::new();
                for s in unit.def.body.iter() {
                    stmt_names(s, &mut names);
                }
                used = used || has(&names, &name);
                if has(&unit.globals, &name) {
                    sets += count_sets(&unit.def.body, &name);
                }
            }
            if !used {
                continue;
            }
            sets += count_sets(&module.body, &name);
            let mut share = Share::Slot;
            let mut i = 0;
            while i < first_call && sets == 1 {
                let value = match &module.body[i].kind {
                    Kind::Assign(targets, v) if targets.len() == 1 && is_name(&targets[0], &name) => Some(v),
                    Kind::Annotated(t, _, Some(v)) if is_name(t, &name) => Some(v),
                    _ => None,
                };
                if let Some(v) = value {
                    let literal = match v {
                        Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) => true,
                        Expr::Unary(op, x) => op.as_str() == "-" && matches!(**x, Expr::Int(_) | Expr::Float(_)),
                        _ => false,
                    };
                    let upper = !name.chars().any(|c| c.is_ascii_lowercase());
                    share = if literal && upper && !clash { Share::Const } else { Share::Once };
                }
                i += 1;
            }
            self.shared.push((name, share));
        }
    }

    // Finds the functions that use the shared variables, themselves or through what they call.
    fn find_needs(&mut self) {
        let mut names: Vec<Vec<String>> = Vec::new();
        for u in self.t.units.iter() {
            let mut out = Vec::new();
            for s in u.def.body.iter() {
                stmt_names(s, &mut out);
            }
            names.push(out);
            self.needs_globals.push(false);
        }
        let mut changed = true;
        while changed {
            changed = false;
            let mut i = 1;
            while i < self.t.units.len() {
                let mut needs = false;
                for n in names[i].iter() {
                    if self.t.units[i].vars.iter().any(|v| v.name == *n) || has(&self.t.units[i].loop_vars, n) {
                        continue;
                    }
                    if let Some(f) = self.t.find_function(n) {
                        needs = needs || self.needs_globals[f];
                    }
                    if let Some(s) = self.share_of(n) {
                        needs = needs || s != Share::Const;
                    }
                }
                if needs && !self.needs_globals[i] {
                    self.needs_globals[i] = true;
                    changed = true;
                }
                i += 1;
            }
        }
    }

    fn program(&mut self, file: &str) -> C<()> {
        self.find_shared();
        self.find_needs();
        self.line(&format!("// Written by rattle-python from {}. Don't edit it: edit the Python program.", file));
        self.line("#![allow(arithmetic_overflow, dead_code, non_snake_case, non_upper_case_globals, unreachable_code)]");
        self.line("#![allow(unused_assignments, unused_labels, unused_mut, unused_must_use, unused_parens, unused_variables)]");
        self.line("");
        self.line("mod rt;");
        let module = self.t.units[0].def.clone();
        let mut fields = Vec::new();
        for (name, share) in self.shared.clone() {
            let ty = self.var_ty(&name);
            let rust = self.rust_ty(&ty)?;
            if share == Share::Const {
                for s in module.body.iter() {
                    let value = match &s.kind {
                        Kind::Assign(targets, v) if is_name(&targets[0], &name) => v,
                        Kind::Annotated(t, _, Some(v)) if is_name(t, &name) => v,
                        _ => continue,
                    };
                    let value = self.code(value)?;
                    self.line("");
                    self.line(&format!("const {}: {} = {};", mangle(&name), rust, value.s));
                }
            } else {
                fields.push((name, rust));
            }
        }
        if !fields.is_empty() {
            self.line("");
            self.open("struct Globals {");
            for (name, rust) in fields.iter() {
                self.line(&format!("{}: rt::Global<{}>,", mangle(name), rust));
            }
            self.close("}");
        }
        let mut i = 1;
        while i < self.t.units.len() {
            if self.t.units[i].reached {
                self.function(i)?;
            } else {
                let name = self.t.units[i].def.name.clone();
                self.line("");
                self.line(&format!("// {}() is never called, so it isn't compiled.", name));
            }
            i += 1;
        }
        self.t.cur = 0;
        self.line("");
        self.open("fn program() {");
        if !fields.is_empty() {
            self.open("let globals = &Globals {");
            for (name, _) in fields.iter() {
                self.line(&format!("{}: rt::Global::new({}),", mangle(name), quote(name)));
            }
            self.close("};");
        }
        self.body(&module)?;
        self.close("}");
        self.line("");
        self.open("fn main() {");
        self.line("rt::start(program);");
        self.close("}");
        Ok(())
    }

    fn var_ty(&self, name: &str) -> Ty {
        for v in self.t.units[0].vars.iter() {
            if v.name.as_str() == name {
                return self.t.resolve(&v.ty);
            }
        }
        Ty::Unknown
    }

    fn function(&mut self, i: usize) -> C<()> {
        self.t.cur = i;
        self.t.line = self.t.units[i].line;
        self.temps = 0;
        let def = self.t.units[i].def.clone();
        let mut sets = Vec::new();
        block_sets(&def.body, &mut sets);
        self.refs = Vec::new();
        let mut params = String::new();
        if self.needs_globals[i] {
            params.push_str("globals: &Globals");
        }
        let mut copies = Vec::new();
        let mut k = 0;
        while k < def.params.len() {
            let name = def.params[k].name.clone();
            let ty = self.t.resolve(&self.t.units[i].vars[k].ty);
            let rust = self.rust_ty(&ty)?;
            if !params.is_empty() {
                params.push_str(", ");
            }
            let changes = has(&sets, &name);
            if is_copy(&ty) {
                params.push_str(&format!("{}{}: {}", if changes { "mut " } else { "" }, mangle(&name), rust));
            } else {
                params.push_str(&format!("{}: &{}", mangle(&name), rust));
                if changes {
                    copies.push(mangle(&name));
                } else {
                    self.refs.push(name);
                }
            }
            k += 1;
        }
        let ret = self.t.resolve(&self.t.units[i].ret);
        let arrow = if matches!(ret, Ty::None) { String::new() } else { format!(" -> {}", self.rust_ty(&ret)?) };
        self.line("");
        self.open(&format!("fn {}({}){} {{", mangle(&def.name), params, arrow));
        for name in copies {
            self.line(&format!("let mut {} = {}.clone();", name, name));
        }
        let mut names = Vec::new();
        for s in def.body.iter() {
            stmt_names(s, &mut names);
        }
        for (name, share) in self.shared.clone() {
            let own = self.t.units[i].vars.iter().any(|v| v.name == name) || has(&self.t.units[i].loop_vars, &name);
            if share == Share::Once && has(&names, &name) && !own {
                self.line(&format!("let {} = globals.{}.get();", mangle(&name), mangle(&name)));
            }
        }
        let falls = self.body(&def)?;
        if falls && !matches!(ret, Ty::None) {
            self.line(&format!(
                "rt::fail(\"TypeError\", \"{}() returns None here, which is not supported as a value in compiled programs\")",
                def.name
            ));
        }
        self.close("}");
        self.refs = Vec::new();
        Ok(())
    }

    // The variables that the current unit keeps for itself, without its parameters.
    fn own_vars(&self) -> Vec<(String, Ty)> {
        let unit = &self.t.units[self.t.cur];
        let mut out = Vec::new();
        let mut i = unit.def.params.len();
        while i < unit.vars.len() {
            let name = &unit.vars[i].name;
            let elsewhere = self.t.cur == 0 && matches!(self.share_of(name), Some(Share::Const) | Some(Share::Slot));
            if !elsewhere {
                out.push((name.clone(), self.t.resolve(&unit.vars[i].ty)));
            }
            i += 1;
        }
        out
    }

    // Writes the body of a function, and declares its variables where they are first used. Returns
    // whether the end of the body can be reached.
    fn body(&mut self, def: &Rc<FuncDef>) -> C<bool> {
        let vars = self.own_vars();
        let mut own = Vec::new();
        for (n, _) in vars.iter() {
            own.push(n.clone());
        }
        let mut set = Vec::new();
        let mut flagged = Vec::new();
        let falls = self.flow(&def.body, &own, &mut set, &mut flagged);
        self.flagged = flagged;
        let mut declared: Vec<String> = Vec::new();
        for s in def.body.iter() {
            let mut names = Vec::new();
            stmt_names(s, &mut names);
            self.t.line = s.line;
            for (n, ty) in vars.iter() {
                if !has(&names, n) || has(&declared, n) || matches!(s.kind, Kind::Def(_)) {
                    continue;
                }
                declared.push(n.clone());
                let rust = self.rust_ty(ty)?;
                if has(&self.flagged, n) {
                    self.line(&format!("let mut {}: {} = rt::Value::blank();", mangle(n), rust));
                    self.line(&format!("let mut has__{} = false;", n));
                    continue;
                }
                let value = match &s.kind {
                    Kind::Assign(targets, v) if targets.len() == 1 && is_name(&targets[0], n) => Some(v),
                    Kind::Annotated(t, _, Some(v)) if is_name(t, n) => Some(v),
                    _ => None,
                };
                if let Some(v) = value {
                    let mut reads = Vec::new();
                    expr_names(v, &mut reads);
                    if !has(&reads, n) {
                        self.declares = Some(n.clone());
                        continue;
                    }
                }
                self.line(&format!("let mut {}: {};", mangle(n), rust));
            }
            self.stmt(s)?;
            if ends(s) {
                break;
            }
        }
        self.flagged = Vec::new();
        Ok(falls)
    }

    // Finds the variables that may be used before they are set. Returns whether the end of the
    // block can be reached.
    fn flow(&self, body: &Vec<Stmt>, own: &Vec<String>, set: &mut Vec<String>, flagged: &mut Vec<String>) -> bool {
        for s in body.iter() {
            if matches!(s.kind, Kind::Def(_)) {
                continue;
            }
            let mut reads = Vec::new();
            stmt_reads(s, &mut reads);
            for n in reads.iter() {
                if has(own, n) && !has(set, n) {
                    add_name(flagged, n);
                }
            }
            match &s.kind {
                Kind::If(_, a, b) => {
                    let mut x = set.clone();
                    let mut y = set.clone();
                    let first = self.flow(a, own, &mut x, flagged);
                    let second = self.flow(b, own, &mut y, flagged);
                    if !first && !second {
                        return false;
                    }
                    if first && second {
                        x.retain(|n| has(&y, n));
                        *set = x;
                    } else {
                        *set = if first { x } else { y };
                    }
                }
                Kind::While(c, a, b) => {
                    let mut inner = set.clone();
                    self.flow(a, own, &mut inner, flagged);
                    if is_true(c) {
                        if !has_break(a) {
                            return false;
                        }
                    } else {
                        let mut inner = set.clone();
                        self.flow(b, own, &mut inner, flagged);
                    }
                }
                Kind::For(target, _, a, b) => {
                    let mut inner = set.clone();
                    target_names(target, &mut inner);
                    self.flow(a, own, &mut inner, flagged);
                    let mut inner = set.clone();
                    self.flow(b, own, &mut inner, flagged);
                }
                _ => stmt_sets(s, set),
            }
            if ends(s) {
                return false;
            }
        }
        true
    }

    // Statements.

    fn block(&mut self, body: &Vec<Stmt>) -> C<()> {
        for s in body.iter() {
            self.t.line = s.line;
            self.stmt(s)?;
            if ends(s) {
                break;
            }
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> C<()> {
        match &s.kind {
            Kind::Expr(e) => {
                if matches!(e, Expr::Str(_) | Expr::None) {
                    return Ok(());
                }
                let ty = self.t.infer(e)?;
                let c = self.arg(e)?;
                if matches!(self.t.resolve(&ty), Ty::None) {
                    self.line(&format!("{};", c.s));
                } else {
                    let c = if c.s.contains("rt::") { self.alone(e)? } else { c };
                    self.line(&format!("let _ = {};", c.s));
                }
            }
            Kind::Assign(targets, v) => {
                if targets.len() == 1 {
                    return self.assign(&targets[0], v);
                }
                let ty = self.t.value(v)?;
                let t = self.keep(v)?;
                for target in targets.iter() {
                    let value = if is_copy(&self.t.resolve(&ty)) { t.clone() } else { format!("{}.clone()", t) };
                    self.store(target, &ty, &value)?;
                }
            }
            Kind::Annotated(target, _, Some(v)) => self.assign(target, v)?,
            Kind::Annotated(_, _, None) => {}
            Kind::AugAssign(target, op, v) => self.aug_assign(target, op, v)?,
            Kind::If(_, _, _) => self.if_chain(s, "if")?,
            Kind::While(c, body, orelse) => {
                let flag = self.else_flag(body, orelse);
                if is_true(c) {
                    self.open("loop {");
                } else {
                    let c = self.cond(c)?;
                    self.open(&format!("while {} {{", c.s));
                }
                self.loops.push(flag.clone());
                self.block(body)?;
                self.loops.pop();
                self.close("}");
                if !is_true(c) {
                    self.else_block(&flag, orelse)?;
                }
            }
            Kind::For(target, iter, body, orelse) => {
                let flag = self.else_flag(body, orelse);
                let item = self.t.iter_ty(iter)?;
                let item = self.t.resolve(&item);
                let it = self.iter_code(iter)?;
                let mut sets = Vec::new();
                let mut names = Vec::new();
                for s in body.iter() {
                    stmt_names(s, &mut names);
                }
                block_sets(body, &mut sets);
                let mut after = Vec::new();
                let pattern = self.pattern(target, &item, &sets, &names, false, &mut after)?;
                self.open(&format!("for {} in {} {{", pattern, it.s));
                for (target, ty, value) in after {
                    if let Expr::Name(n) = &target {
                        if has(&self.t.units[self.t.cur].loop_vars, n) {
                            let m = if has(&sets, n) { "mut " } else { "" };
                            self.line(&format!("let {}{} = {};", m, mangle(n), value));
                            continue;
                        }
                    }
                    if value.starts_with("!") {
                        self.line(&value[1..]);
                        continue;
                    }
                    self.store(&target, &ty, &value)?;
                }
                let depth = self.t.scope.len();
                self.t.open_loop(target, &item)?;
                self.loops.push(flag.clone());
                self.block(body)?;
                self.loops.pop();
                self.t.scope.truncate(depth);
                self.close("}");
                self.else_block(&flag, orelse)?;
            }
            Kind::Return(v) => {
                let ty = match v {
                    Some(v) => self.t.infer(v)?,
                    None => Ty::None,
                };
                if matches!(self.t.resolve(&ty), Ty::None) {
                    if let Some(v) = v {
                        if !matches!(v, Expr::None) {
                            let c = self.code(v)?;
                            self.line(&format!("{};", c.s));
                        }
                    }
                    self.line("return;");
                } else if let Some(v) = v {
                    let c = self.code(v)?;
                    self.line(&format!("return {};", c.s));
                }
            }
            Kind::Break => {
                if let Some(Some(flag)) = self.loops.last() {
                    let s = format!("{} = false;", flag);
                    self.line(&s);
                }
                self.line("break;");
            }
            Kind::Continue => self.line("continue;"),
            Kind::Assert(c, m) => {
                let c = self.cond(c)?;
                self.open(&format!("if !{} {{", wrap(c, UNARY)));
                let m = match m {
                    Some(m) => self.message(m, false)?,
                    None => "\"\"".to_string(),
                };
                self.line(&format!("rt::fail(\"AssertionError\", {});", m));
                self.close("}");
            }
            Kind::Raise(Some(e)) => {
                let (name, message) = self.t.exception(e)?;
                if name.as_str() == "SystemExit" {
                    let s = self.exit_code(message)?;
                    self.line(&format!("{};", s));
                    return Ok(());
                }
                let m = match message {
                    Some(m) => self.message(m, name.as_str() == "KeyError")?,
                    None => "\"\"".to_string(),
                };
                self.line(&format!("rt::fail({}, {});", quote(&name), m));
            }
            Kind::Del(items) => {
                for x in items.iter() {
                    if let Expr::Index(a, i) = x {
                        let ty = self.t.value(a)?;
                        let a = self.recv(a)?;
                        let i = if matches!(ty, Ty::Dict(_, _)) { self.by_ref(i)? } else { self.int(i)?.s };
                        self.line(&format!("{}.delete({});", a, i));
                    }
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn message(&mut self, m: &Expr, repr: bool) -> C<String> {
        if repr {
            return Ok(format!("rt::repr({}).as_str()", self.by_ref(m)?));
        }
        if matches!(self.t.value(m)?, Ty::Str) {
            return self.str_ref(m);
        }
        Ok(format!("rt::text({}).as_str()", self.by_ref(m)?))
    }

    fn exit_code(&mut self, code: Option<&Expr>) -> C<String> {
        match code {
            None => Ok("rt::quit(0)".to_string()),
            Some(e) => {
                if matches!(self.t.value(e)?, Ty::Int | Ty::Bool) {
                    return Ok(format!("rt::quit({})", self.int(e)?.s));
                }
                Ok(format!("rt::fail({}, \"\")", self.message(e, false)?))
            }
        }
    }

    fn if_chain(&mut self, s: &Stmt, word: &str) -> C<()> {
        if let Kind::If(c, a, b) = &s.kind {
            self.t.line = s.line;
            let c = self.cond(c)?;
            self.open(&format!("{} {} {{", word, c.s));
            self.block(a)?;
            if b.len() == 1 && matches!(b[0].kind, Kind::If(_, _, _)) {
                self.depth -= 1;
                return self.if_chain(&b[0], "} else if");
            }
            if !b.is_empty() {
                self.close("} else {");
                self.depth += 1;
                self.block(b)?;
            }
            self.close("}");
        }
        Ok(())
    }

    fn else_flag(&mut self, body: &Vec<Stmt>, orelse: &Vec<Stmt>) -> Option<String> {
        if orelse.is_empty() || !has_break(body) {
            return None;
        }
        let flag = self.temp();
        self.line(&format!("let mut {} = true;", flag));
        Some(flag)
    }

    fn else_block(&mut self, flag: &Option<String>, orelse: &Vec<Stmt>) -> C<()> {
        match flag {
            Some(flag) => {
                self.open(&format!("if {} {{", flag));
                self.block(orelse)?;
                self.close("}");
                Ok(())
            }
            None => self.block(orelse),
        }
    }

    // The pattern that a loop binds. `after` gets what has to be set from it: a target, its type and
    // its value.
    fn pattern(
        &mut self,
        target: &Expr,
        item: &Ty,
        sets: &Vec<String>,
        names: &Vec<String>,
        all_local: bool,
        after: &mut Vec<(Expr, Ty, String)>,
    ) -> C<String> {
        match target {
            Expr::Name(n) => {
                if all_local || has(&self.t.units[self.t.cur].loop_vars, n) {
                    if n.as_str() == "_" && !has(names, n) {
                        return Ok("_".to_string());
                    }
                    return Ok(format!("{}{}", if has(sets, n) { "mut " } else { "" }, mangle(n)));
                }
                let t = self.temp();
                after.push((name_expr(n), item.clone(), t.clone()));
                Ok(t)
            }
            Expr::Tuple(items) | Expr::List(items) => {
                if let Ty::List(x) = item {
                    let t = self.temp();
                    after.push((Expr::None, Ty::None, format!("!{}.unpack({});", t, items.len())));
                    let mut i = 0;
                    while i < items.len() {
                        if let Expr::Name(n) = &items[i] {
                            after.push((name_expr(n), (**x).clone(), format!("{}.get({})", t, i)));
                        } else {
                            return self.t.err("this loop variable is not supported in compiled programs");
                        }
                        i += 1;
                    }
                    if all_local {
                        return self.t.err("unpacking a list here is not supported in compiled programs");
                    }
                    return Ok(t);
                }
                let parts = self.t.parts(item, items.len())?;
                let mut out = String::new();
                let mut i = 0;
                while i < items.len() {
                    if i > 0 {
                        out.push_str(", ");
                    }
                    let ty = self.t.resolve(&parts[i]);
                    out.push_str(&self.pattern(&items[i], &ty, sets, names, all_local, after)?);
                    i += 1;
                }
                Ok(format!("({})", out))
            }
            _ => self.t.err("this loop variable is not supported in compiled programs"),
        }
    }

    // Puts a value in a new variable.
    fn keep(&mut self, e: &Expr) -> C<String> {
        let c = self.arg(e)?;
        let t = self.temp();
        self.line(&format!("let {} = {};", t, c.s));
        Ok(t)
    }

    fn assign(&mut self, target: &Expr, v: &Expr) -> C<()> {
        if let Expr::Tuple(names) | Expr::List(names) = target {
            if self.t.is_map(v) {
                let item = self.t.iter_ty(v)?;
                let it = self.iter_code(v)?;
                let t = self.temp();
                self.line(&format!("let {} = rt::List::collect({});", t, it.s));
                return self.unpack(names, &Ty::List(Box::new(item)), &t);
            }
            let ty = self.t.value(v)?;
            if let Expr::Tuple(values) = v {
                if values.len() == names.len() {
                    let mut temps = Vec::new();
                    let mut codes = Vec::new();
                    for x in values.iter() {
                        codes.push(self.arg(x)?.s);
                        temps.push(self.temp());
                    }
                    self.line(&format!("let ({}) = ({});", temps.join(", "), codes.join(", ")));
                    let parts = self.t.parts(&ty, names.len())?;
                    let mut i = 0;
                    while i < names.len() {
                        self.store(&names[i], &parts[i], &temps[i])?;
                        i += 1;
                    }
                    return Ok(());
                }
            }
            let t = self.keep(v)?;
            return self.unpack(names, &ty, &t);
        }
        if let Expr::Name(n) = target {
            if self.t.find_scope(n).is_none() && self.t.cur == 0 && self.share_of(n) == Some(Share::Const) {
                return Ok(());
            }
        }
        let ty = self.t.value(v)?;
        let mut value = self.code(v)?.s;
        if let Expr::Index(a, i) = target {
            // Python works out the value before the place it goes to.
            if self.effects(v) || self.effects(a) || self.effects(i) {
                value = self.keep(v)?;
            }
        }
        self.store(target, &ty, &value)
    }

    fn unpack(&mut self, names: &Vec<Expr>, ty: &Ty, t: &str) -> C<()> {
        let ty = self.t.resolve(ty);
        let parts = self.t.parts(&ty, names.len())?;
        let list = matches!(ty, Ty::List(_));
        if list {
            self.line(&format!("{}.unpack({});", t, names.len()));
        }
        let mut i = 0;
        while i < names.len() {
            let part = self.t.resolve(&parts[i]);
            let value = if list {
                format!("{}.get({})", t, i)
            } else if is_copy(&part) {
                format!("{}.{}", t, i)
            } else {
                format!("{}.{}.clone()", t, i)
            };
            self.store(&names[i], &part, &value)?;
            i += 1;
        }
        Ok(())
    }

    // Puts a value, which is already code, in a target.
    fn store(&mut self, target: &Expr, ty: &Ty, value: &str) -> C<()> {
        match target {
            Expr::Name(n) => {
                let name = mangle(n);
                if self.t.find_scope(n).is_some() {
                    self.line(&format!("{} = {};", name, value));
                    return Ok(());
                }
                let (u, _) = match self.t.find_var(n) {
                    Some(x) => x,
                    None => return self.t.err(&format!("name '{}' is not defined", n)),
                };
                let share = if u == 0 { self.share_of(n) } else { None };
                if share == Some(Share::Slot) {
                    self.line(&format!("globals.{}.set({});", name, value));
                    return Ok(());
                }
                let mut declares = false;
                if let Some(d) = &self.declares {
                    declares = d == n;
                }
                if declares {
                    self.declares = None;
                    let rust = self.rust_ty(&self.t.units[self.t.cur].vars[self.place_of(n)].ty)?;
                    self.line(&format!("let mut {}: {} = {};", name, rust, value));
                } else {
                    self.line(&format!("{} = {};", name, value));
                }
                if has(&self.flagged, n) {
                    self.line(&format!("has__{} = true;", n));
                }
                if share == Some(Share::Once) {
                    self.line(&format!("globals.{}.set({}.clone());", name, name));
                }
                Ok(())
            }
            Expr::Tuple(names) | Expr::List(names) => {
                let t = self.temp();
                self.line(&format!("let {} = {};", t, value));
                self.unpack(names, ty, &t)
            }
            Expr::Index(a, i) => {
                let ty = self.t.value(a)?;
                if matches!(ty, Ty::Dict(_, _)) {
                    let a = self.recv(a)?;
                    let i = self.arg(i)?;
                    self.line(&format!("{}.set({}, {});", a, i.s, value));
                    return Ok(());
                }
                if let Expr::Index(b, j) = &**a {
                    if matches!(self.t.value(b)?, Ty::List(_)) && !self.effects(i) {
                        let b = self.recv(b)?;
                        let j = self.int(j)?;
                        let i = self.int(i)?;
                        self.line(&format!("{}.set2({}, {}, {});", b, j.s, i.s, value));
                        return Ok(());
                    }
                }
                let a = self.recv(a)?;
                let i = self.int(i)?;
                self.line(&format!("{}.set({}, {});", a, i.s, value));
                Ok(())
            }
            _ => self.t.err("this assignment is not supported in compiled programs"),
        }
    }

    fn place_of(&self, name: &str) -> usize {
        match self.t.find_var(name) {
            Some((_, i)) => i,
            None => 0,
        }
    }

    // Whether no function call can make an expression stand for something else.
    fn is_fixed(&self, e: &Expr) -> bool {
        match e {
            Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Str(_) => true,
            Expr::Unary(_, x) => self.is_fixed(x),
            Expr::Name(n) => match self.t.find_var(n) {
                Some((0, _)) => self.t.find_scope(n).is_some() || self.share_of(n) != Some(Share::Slot),
                _ => true,
            },
            _ => false,
        }
    }

    fn aug_assign(&mut self, target: &Expr, op: &str, v: &Expr) -> C<()> {
        let ty = self.t.value(target)?;
        let extends = op == "+" && matches!(ty, Ty::List(_));
        // Python reads the target first and sets it last, whatever the value does in between.
        let moves = self.effects(v) && !self.is_fixed(target);
        if let Expr::Index(a, i) = target {
            let again = !extends && (!is_simple(a) || !is_simple(i));
            if again || (moves && !(self.is_fixed(a) && self.is_fixed(i))) {
                // Each part of the target is worked out once.
                let at = self.t.value(a)?;
                let it = self.t.value(i)?;
                let x = self.keep(a)?;
                let y = self.keep(i)?;
                let depth = self.t.scope.len();
                self.t.scope.push((x.clone(), at));
                self.t.scope.push((y.clone(), it));
                let again = Expr::Index(Box::new(name_expr(&x)), Box::new(name_expr(&y)));
                self.aug_assign(&again, op, v)?;
                self.t.scope.truncate(depth);
                return Ok(());
            }
        }
        if extends {
            let a = if moves { self.keep(target)? } else { self.recv(target)? };
            let vt = if self.is_iterator(v) { Ty::Unknown } else { self.t.value(v)? };
            if matches!(vt, Ty::List(_)) {
                let v = self.by_ref(v)?;
                self.line(&format!("{}.extend({});", a, v));
            } else {
                let it = self.iter_code(v)?;
                self.line(&format!("{}.extend(&rt::List::collect({}));", a, it.s));
            }
            return if moves { self.store(target, &ty, &a) } else { Ok(()) };
        }
        if let Expr::Name(n) = target {
            let plain = match self.t.find_var(n) {
                Some((0, _)) => self.share_of(n) != Some(Share::Slot) && !has(&self.flagged, n),
                _ => !has(&self.flagged, n),
            } || self.t.find_scope(n).is_some();
            if plain && op == "+" && matches!(ty, Ty::Str) {
                let mut reads = Vec::new();
                expr_names(v, &mut reads);
                if has(&reads, n) {
                    let t = self.keep(v)?;
                    self.line(&format!("{}.push({}.as_str());", mangle(n), t));
                } else {
                    let v = self.str_ref(v)?;
                    self.line(&format!("{}.push({});", mangle(n), v));
                }
                return Ok(());
            }
            let vt = self.t.value(v)?;
            let same = matches!((&ty, &vt), (Ty::Int, Ty::Int) | (Ty::Int, Ty::Bool) | (Ty::Float, _));
            if plain && same && (op == "+" || op == "-" || op == "*") {
                if matches!(ty, Ty::Float) {
                    let v = self.number(v, true)?;
                    self.line(&format!("{} {}= {};", mangle(n), op, v.s));
                } else {
                    let c = self.binop(op, target, v)?;
                    self.line(&format!("{} = {};", mangle(n), c.s));
                }
                return Ok(());
            }
        }
        let value = self.binop(op, target, v)?;
        self.store(target, &ty, &value.s)
    }

    // Expressions.

    // Whether working out an expression can change something, or takes input.
    fn effects(&self, e: &Expr) -> bool {
        match e {
            Expr::Call(f, args, kwargs) => {
                if args.iter().any(|x| self.effects(x)) || kwargs.iter().any(|x| self.effects(&x.1)) {
                    return true;
                }
                match &**f {
                    Expr::Name(n) => self.t.find_function(n).is_some() || n.as_str() == "input" || n.as_str() == "print",
                    Expr::Attr(a, m) => {
                        let m = m.as_str();
                        self.effects(a) || m == "pop" || m == "append" || m == "setdefault" || m == "sort"
                    }
                    _ => true,
                }
            }
            Expr::FStr(parts) => parts.iter().any(|p| match p {
                FPart::Expr(e, _, _) => self.effects(e),
                _ => false,
            }),
            Expr::List(items) | Expr::Tuple(items) => items.iter().any(|x| self.effects(x)),
            Expr::Dict(pairs) => pairs.iter().any(|p| self.effects(&p.0) || self.effects(&p.1)),
            Expr::BinOp(a, _, b) | Expr::And(a, b) | Expr::Or(a, b) | Expr::Index(a, b) => self.effects(a) || self.effects(b),
            Expr::Unary(_, a) | Expr::Not(a) | Expr::Star(a) | Expr::Attr(a, _) => self.effects(a),
            Expr::Compare(a, rest) => self.effects(a) || rest.iter().any(|x| self.effects(&x.1)),
            Expr::Slice(a, lo, hi, step) => {
                let part = |x: &Option<Box<Expr>>| match x {
                    Some(x) => self.effects(x),
                    None => false,
                };
                self.effects(a) || part(lo) || part(hi) || part(step)
            }
            Expr::IfExp(c, a, b) => self.effects(c) || self.effects(a) || self.effects(b),
            Expr::ListComp(x, comps) => self.effects(x) || self.comp_effects(comps),
            Expr::DictComp(k, v, comps) => self.effects(k) || self.effects(v) || self.comp_effects(comps),
            _ => false,
        }
    }

    fn comp_effects(&self, comps: &Vec<Comp>) -> bool {
        comps.iter().any(|c| self.effects(&c.iter) || c.ifs.iter().any(|x| self.effects(x)))
    }

    // Whether Python has to work out `a` before `b`, since a call in one can change the other.
    fn in_order(&self, a: &Expr, b: &Expr) -> bool {
        (self.effects(a) && !self.is_fixed(b)) || (self.effects(b) && !self.is_fixed(a))
    }

    // Code for `a op b` that puts the value of `a` in a variable first.
    fn first(&mut self, op: &str, a: &Expr, b: &Expr) -> C<Code> {
        let depth = self.t.scope.len();
        let (before, names) = self.work_out(vec![a])?;
        let c = if op == "*" { self.binop(op, &names[0], b)? } else { self.compare(op, &names[0], b)? };
        self.t.scope.truncate(depth);
        Ok(Code { s: format!("{{ {}{} }}", before, c.s), p: LOW })
    }

    // What a variable is: its code, and whether that is a variable, a reference or a new value.
    fn variable(&self, n: &str) -> C<(String, char)> {
        let name = mangle(n);
        if self.t.find_scope(n).is_some() {
            return Ok((name, 'v'));
        }
        if let Some((u, _)) = self.t.find_var(n) {
            if u == 0 && self.share_of(n) == Some(Share::Slot) {
                return Ok((format!("globals.{}.get()", name), 'n'));
            }
            if has(&self.flagged, n) && (u == self.t.cur) {
                let check = if u == 0 { "defined" } else { "bound" };
                return Ok((format!("rt::{}(&{}, has__{}, {})", check, name, n, quote(n)), 'r'));
            }
            if u != 0 && has(&self.refs, n) {
                return Ok((name, 'r'));
            }
            return Ok((name, 'v'));
        }
        self.t.err(&format!("name '{}' is not defined", n))
    }

    fn is_var(&self, n: &str) -> bool {
        self.t.find_scope(n).is_some() || self.t.find_var(n).is_some()
    }

    // Code for `e` where its type has to be clear from the code itself.
    fn arg(&mut self, e: &Expr) -> C<Code> {
        let old = self.suffix;
        self.suffix = literal_only(e);
        let c = self.code(e);
        self.suffix = old;
        c
    }

    // Code for `e` where nothing else tells its type.
    fn alone(&mut self, e: &Expr) -> C<Code> {
        let old = self.free;
        let ty = self.t.value(e)?;
        self.free = self.t.show(&ty).contains("?");
        let c = self.arg(e);
        self.free = old;
        c
    }

    // Code to call a method on.
    fn recv(&mut self, e: &Expr) -> C<String> {
        if let Expr::Name(n) = e {
            if self.is_var(n) {
                return Ok(self.variable(n)?.0);
            }
        }
        Ok(wrap(self.alone(e)?, ATOM))
    }

    // Code for a reference to a value whose type nothing else tells.
    fn ref_alone(&mut self, e: &Expr) -> C<String> {
        if let Expr::Name(_) = e {
            return self.by_ref(e);
        }
        Ok(format!("&{}", wrap(self.alone(e)?, UNARY)))
    }

    // Code for a reference to the value.
    fn by_ref(&mut self, e: &Expr) -> C<String> {
        if let Expr::Name(n) = e {
            if self.is_var(n) {
                let (code, kind) = self.variable(n)?;
                return Ok(if kind == 'r' { code } else { format!("&{}", code) });
            }
        }
        Ok(format!("&{}", wrap(self.arg(e)?, UNARY)))
    }

    // Code for the text of a string.
    fn str_ref(&mut self, e: &Expr) -> C<String> {
        if let Expr::Str(s) = e {
            return Ok(quote(s));
        }
        Ok(format!("{}.as_str()", self.recv(e)?))
    }

    // Code for a number as an int or as a float.
    fn number(&mut self, e: &Expr, float: bool) -> C<Code> {
        let ty = self.t.value(e)?;
        if !float {
            let c = self.code(e)?;
            return Ok(if matches!(ty, Ty::Bool) { atom(format!("({} as i64)", wrap(c, UNARY))) } else { c });
        }
        if matches!(ty, Ty::Float) {
            let old = self.loose;
            self.loose = true;
            let c = self.code(e);
            self.loose = old;
            return c;
        }
        if let Expr::Int(v) = e {
            if *v < 1 << 53 {
                return Ok(float_literal(*v as f64));
            }
        }
        let c = self.arg(e)?;
        let c = wrap(c, UNARY);
        Ok(atom(if matches!(ty, Ty::Bool) { format!("({} as i64 as f64)", c) } else { format!("({} as f64)", c) }))
    }

    fn int(&mut self, e: &Expr) -> C<Code> {
        self.number(e, false)
    }

    // Code for whether a value counts as true.
    fn cond(&mut self, e: &Expr) -> C<Code> {
        match e {
            Expr::And(a, b) => {
                let a = self.cond(a)?;
                let b = self.cond(b)?;
                Ok(Code { s: format!("{} && {}", wrap(a, AND), wrap(b, AND + 1)), p: AND })
            }
            Expr::Or(a, b) => {
                let a = self.cond(a)?;
                let b = self.cond(b)?;
                Ok(Code { s: format!("{} || {}", wrap(a, OR), wrap(b, OR + 1)), p: OR })
            }
            Expr::Not(a) => {
                let a = self.cond(a)?;
                if a.p == UNARY && a.s.starts_with("!") {
                    return Ok(Code { s: a.s[1..].to_string(), p: UNARY });
                }
                Ok(Code { s: format!("!{}", wrap(a, UNARY)), p: UNARY })
            }
            _ => match self.t.value(e)? {
                Ty::Bool => self.code(e),
                Ty::Int | Ty::Unknown | Ty::Var(_) => Ok(Code { s: format!("{} != 0", wrap(self.arg(e)?, CMP + 1)), p: CMP }),
                Ty::Float => Ok(Code { s: format!("{} != 0.0", wrap(self.number(e, true)?, CMP + 1)), p: CMP }),
                _ => Ok(Code { s: format!("!{}.is_empty()", self.recv(e)?), p: UNARY }),
            },
        }
    }

    fn code(&mut self, e: &Expr) -> C<Code> {
        match e {
            Expr::Int(v) => Ok(atom(if self.suffix { format!("{}i64", v) } else { v.to_string() })),
            Expr::Float(v) => {
                let c = float_literal(*v);
                let digits = !c.s.starts_with("f64");
                Ok(if self.suffix && digits { atom(format!("{}f64", c.s)) } else { c })
            }
            Expr::Bool(v) => Ok(atom(if *v { "true".to_string() } else { "false".to_string() })),
            Expr::Str(s) => Ok(atom(format!("rt::Str::new({})", quote(s)))),
            Expr::FStr(parts) => {
                let pieces = fstring_pieces(parts);
                self.formatted(&pieces)
            }
            Expr::Name(n) => {
                if self.is_var(n) {
                    let (code, kind) = self.variable(n)?;
                    let ty = self.t.value(e)?;
                    let copy = is_copy(&self.t.resolve(&ty));
                    return Ok(if kind == 'n' || (kind == 'v' && copy) {
                        atom(code)
                    } else if copy {
                        Code { s: format!("*{}", code), p: UNARY }
                    } else {
                        atom(format!("{}.clone()", code))
                    });
                }
                if n.as_str() == "__name__" {
                    return Ok(atom("rt::Str::new(\"__main__\")".to_string()));
                }
                self.constant(e)
            }
            Expr::Attr(_, _) => self.constant(e),
            Expr::List(items) => {
                if items.is_empty() {
                    let ty = if self.free { "::<i64>" } else { "" };
                    return Ok(atom(format!("rt::List{}::of(Vec::new())", ty)));
                }
                Ok(atom(format!("rt::List::of(vec![{}])", self.items(items)?)))
            }
            Expr::Tuple(items) => Ok(atom(format!("({})", self.items(items)?))),
            Expr::Dict(pairs) => {
                if pairs.is_empty() {
                    let ty = if self.free { "::<i64, i64>" } else { "" };
                    return Ok(atom(format!("rt::Dict{}::new()", ty)));
                }
                let mut out = Vec::new();
                for (k, v) in pairs.iter() {
                    let k = self.arg(k)?;
                    let v = self.arg(v)?;
                    out.push(format!("({}, {})", k.s, v.s));
                }
                Ok(atom(format!("rt::Dict::of(vec![{}])", out.join(", "))))
            }
            Expr::BinOp(a, op, b) => self.binop(op, a, b),
            Expr::Unary(op, a) => {
                let float = matches!(self.t.value(a)?, Ty::Float);
                let c = self.number(a, float)?;
                if op.as_str() == "+" {
                    return Ok(c);
                }
                if op.as_str() == "-" && !float && !matches!(&**a, Expr::Int(_)) {
                    return Ok(atom(format!("rt::neg({})", c.s)));
                }
                let sign = if op.as_str() == "~" { "!" } else { "-" };
                let c = wrap(c, UNARY);
                Ok(Code { s: if c.starts_with("-") { format!("{}({})", sign, c) } else { format!("{}{}", sign, c) }, p: UNARY })
            }
            Expr::Not(_) => self.cond(e),
            Expr::And(a, b) | Expr::Or(a, b) => {
                let ty = self.t.value(a)?;
                if matches!(ty, Ty::Bool) {
                    return self.cond(e);
                }
                let first = self.arg(a)?;
                let t = self.temp();
                self.t.scope.push((t.clone(), ty));
                let c = self.cond(&name_expr(&t))?;
                self.t.scope.pop();
                let second = self.arg(b)?;
                Ok(Code {
                    s: if matches!(e, Expr::And(_, _)) {
                        format!("{{ let {} = {}; if {} {{ {} }} else {{ {} }} }}", t, first.s, c.s, second.s, t)
                    } else {
                        format!("{{ let {} = {}; if {} {{ {} }} else {{ {} }} }}", t, first.s, c.s, t, second.s)
                    },
                    p: LOW,
                })
            }
            Expr::Compare(first, rest) => self.comparison(first, rest),
            Expr::IfExp(c, a, b) => {
                let c = self.cond(c)?;
                let a = self.code(a)?;
                let b = self.code(b)?;
                Ok(Code { s: format!("if {} {{ {} }} else {{ {} }}", c.s, a.s, b.s), p: LOW })
            }
            Expr::Index(a, i) => {
                let ty = self.t.value(a)?;
                match ty {
                    Ty::Tuple(parts) => {
                        let at = self.t.tuple_place(i, parts.len())?;
                        let a = self.recv(a)?;
                        let copy = is_copy(&self.t.resolve(&parts[at]));
                        Ok(atom(format!("{}.{}{}", a, at, if copy { "" } else { ".clone()" })))
                    }
                    Ty::Dict(_, _) => {
                        let a = self.recv(a)?;
                        Ok(atom(format!("{}.get({})", a, self.by_ref(i)?)))
                    }
                    _ => {
                        if let Expr::Index(b, j) = &**a {
                            if matches!(self.t.value(b)?, Ty::List(_)) && matches!(ty, Ty::List(_)) && !self.effects(i) {
                                let b = self.recv(b)?;
                                let j = self.int(j)?;
                                return Ok(atom(format!("{}.get2({}, {})", b, j.s, self.int(i)?.s)));
                            }
                        }
                        let a = self.recv(a)?;
                        Ok(atom(format!("{}.get({})", a, self.int(i)?.s)))
                    }
                }
            }
            Expr::Slice(a, lo, hi, step) => {
                let a = self.recv(a)?;
                let mut out = Vec::new();
                for part in [lo, hi] {
                    match part {
                        Some(x) => out.push(format!("Some({})", self.int(x)?.s)),
                        None => out.push("None".to_string()),
                    }
                }
                let step = match step {
                    Some(x) => self.int(x)?.s,
                    None => "1".to_string(),
                };
                Ok(atom(format!("{}.slice({}, {}, {})", a, out[0], out[1], step)))
            }
            Expr::ListComp(x, comps) => {
                if comps.len() == 1 && comps[0].ifs.is_empty() && self.t.is_range(&comps[0].iter) {
                    if let Expr::Call(_, args, _) = &comps[0].iter {
                        if args.len() == 1 && matches!(**x, Expr::Int(_) | Expr::Float(_) | Expr::Bool(_)) {
                            let x = self.arg(x)?;
                            return Ok(atom(format!("rt::List::filled({}, {})", x.s, self.int(&args[0])?.s)));
                        }
                    }
                }
                let t = self.temp();
                let depth = self.t.scope.len();
                let mut names = Vec::new();
                expr_names(x, &mut names);
                let (open, close) = self.comp_loops(comps, names, "")?;
                let x = self.arg(x)?;
                self.t.scope.truncate(depth);
                Ok(Code {
                    s: format!("{{ let mut {} = Vec::new(); {}{}.push({});{} rt::List::of({}) }}", t, open, t, x.s, close, t),
                    p: LOW,
                })
            }
            Expr::DictComp(k, v, comps) => {
                let t = self.temp();
                let depth = self.t.scope.len();
                let mut names = Vec::new();
                expr_names(k, &mut names);
                expr_names(v, &mut names);
                let (open, close) = self.comp_loops(comps, names, "")?;
                let k = self.arg(k)?;
                let v = self.arg(v)?;
                self.t.scope.truncate(depth);
                Ok(Code { s: format!("{{ let {} = rt::Dict::new(); {}{}.set({}, {});{} {} }}", t, open, t, k.s, v.s, close, t), p: LOW })
            }
            Expr::Call(f, args, kwargs) => self.call(f, args, kwargs),
            _ => self.t.err("this expression is not supported in compiled programs"),
        }
    }

    fn items(&mut self, items: &Vec<Expr>) -> C<String> {
        let mut out = Vec::new();
        for x in items.iter() {
            out.push(self.arg(x)?.s);
        }
        Ok(out.join(", "))
    }

    fn constant(&mut self, e: &Expr) -> C<Code> {
        let name = match self.t.builtin_name(e) {
            Some(n) => n,
            None => return self.t.err("this name is not supported in compiled programs"),
        };
        match name.as_str() {
            "math.pi" => Ok(float_literal(3.141592653589793)),
            "math.e" => Ok(float_literal(2.718281828459045)),
            "math.tau" => Ok(float_literal(6.283185307179586)),
            "math.inf" => Ok(atom("f64::INFINITY".to_string())),
            "math.nan" => Ok(atom("f64::NAN".to_string())),
            _ => Ok(atom("i64::MAX".to_string())),
        }
    }

    // Opens the loops of a comprehension, brings their variables in scope, and returns the code
    // before and after what the loops do.
    fn comp_loops(&mut self, comps: &Vec<Comp>, names: Vec<String>, label: &str) -> C<(String, String)> {
        let mut names = names;
        for c in comps.iter() {
            expr_names(&c.iter, &mut names);
            for x in c.ifs.iter() {
                expr_names(x, &mut names);
            }
        }
        let mut open = String::new();
        let mut close = String::new();
        for c in comps.iter() {
            let item = self.t.iter_ty(&c.iter)?;
            let item = self.t.resolve(&item);
            let it = self.iter_code(&c.iter)?;
            let pattern = self.pattern(&c.target, &item, &Vec::new(), &names, true, &mut Vec::new())?;
            self.t.open_comp(&c.target, &item)?;
            if open.is_empty() {
                open.push_str(label);
            }
            open.push_str(&format!("for {} in {} {{ ", pattern, it.s));
            close.push_str(" }");
            for x in c.ifs.iter() {
                let x = self.cond(x)?;
                open.push_str(&format!("if {} {{ ", x.s));
                close.push_str(" }");
            }
        }
        Ok((open, close))
    }

    fn comparison(&mut self, first: &Expr, rest: &Vec<(String, Expr)>) -> C<Code> {
        if rest.len() == 1 {
            return self.compare(&rest[0].0, first, &rest[0].1);
        }
        let mut simple = true;
        let mut i = 0;
        while i + 1 < rest.len() {
            simple = simple && matches!(rest[i].1, Expr::Name(_) | Expr::Int(_) | Expr::Float(_));
            i += 1;
        }
        let mut out = String::new();
        if simple {
            let mut a = first;
            for (op, b) in rest.iter() {
                let c = self.compare(op, a, b)?;
                if !out.is_empty() {
                    out.push_str(" && ");
                }
                out.push_str(&wrap(c, AND + 1));
                a = b;
            }
            return Ok(Code { s: out, p: AND });
        }
        let depth = self.t.scope.len();
        let mut close = String::new();
        let mut a = self.temp();
        let ty = self.t.value(first)?;
        let c = self.arg(first)?;
        out.push_str(&format!("{{ let {} = {}; ", a, c.s));
        self.t.scope.push((a.clone(), ty));
        let mut i = 0;
        for (op, x) in rest.iter() {
            let b = self.temp();
            let ty = self.t.value(x)?;
            let c = self.arg(x)?;
            out.push_str(&format!("let {} = {}; ", b, c.s));
            self.t.scope.push((b.clone(), ty));
            let c = self.compare(op, &name_expr(&a), &name_expr(&b))?;
            i += 1;
            if i < rest.len() {
                out.push_str(&format!("{} && {{ ", wrap(c, AND + 1)));
                close.push_str(" }");
            } else {
                out.push_str(&c.s);
            }
            a = b;
        }
        self.t.scope.truncate(depth);
        Ok(atom(format!("({}{} }})", out, close)))
    }

    fn compare(&mut self, op: &str, a: &Expr, b: &Expr) -> C<Code> {
        if op == "in" || op == "not in" {
            let c = self.contains(a, b)?;
            if op == "in" {
                return Ok(c);
            }
            return Ok(Code { s: format!("!{}", wrap(c, UNARY)), p: UNARY });
        }
        let x = self.t.value(a)?;
        let y = self.t.value(b)?;
        let whole = |t: &Ty| matches!(t, Ty::Int | Ty::Bool);
        let float = |t: &Ty| matches!(t, Ty::Float);
        let small = |e: &Expr| matches!(e, Expr::Int(v) if *v < 1 << 53);
        if whole(&x) && whole(&y) {
            if matches!(x, Ty::Bool) && matches!(y, Ty::Bool) {
                let x = self.code(a)?;
                let y = self.code(b)?;
                return Ok(Code { s: format!("{} {} {}", wrap(x, CMP + 1), op, wrap(y, CMP + 1)), p: CMP });
            }
            let x = if literal_only(a) && literal_only(b) { self.arg(a)? } else { self.int(a)? };
            let y = self.int(b)?;
            return Ok(Code { s: format!("{} {} {}", wrap(x, CMP + 1), op, wrap(y, CMP + 1)), p: CMP });
        }
        if (float(&x) || small(a)) && (float(&y) || small(b)) {
            let x = self.number(a, true)?;
            let y = self.number(b, true)?;
            return Ok(Code { s: format!("{} {} {}", wrap(x, CMP + 1), op, wrap(y, CMP + 1)), p: CMP });
        }
        if whole(&x) && float(&y) {
            let x = self.int(a)?;
            let y = self.number(b, true)?;
            return Ok(Code { s: format!("rt::order({}, {}) {} 0.0", x.s, y.s, op), p: CMP });
        }
        if float(&x) && whole(&y) {
            if self.in_order(a, b) {
                return self.first(op, a, b);
            }
            let x = self.number(a, true)?;
            let y = self.int(b)?;
            return Ok(Code { s: format!("0.0 {} rt::order({}, {})", op, y.s, x.s), p: CMP });
        }
        if op == "==" || op == "!=" {
            let same = if let Expr::Str(s) = b {
                format!("{}.is({})", self.recv(a)?, quote(s))
            } else {
                let x = if self.t.show(&y).contains("?") { self.ref_alone(a)? } else { self.by_ref(a)? };
                format!("rt::eq({}, {})", x, self.by_ref(b)?)
            };
            return Ok(if op == "==" { atom(same) } else { Code { s: format!("!{}", same), p: UNARY } });
        }
        let name = match op {
            "<" => "lt",
            "<=" => "le",
            ">" => "gt",
            _ => "ge",
        };
        let x = self.by_ref(a)?;
        Ok(atom(format!("rt::{}({}, {})", name, x, self.by_ref(b)?)))
    }

    fn contains(&mut self, a: &Expr, b: &Expr) -> C<Code> {
        if self.in_order(a, b) {
            return self.first("in", a, b);
        }
        if let Expr::Tuple(items) | Expr::List(items) = b {
            if !items.is_empty() {
                if is_simple(a) && !self.effects(b) {
                    let mut out = String::new();
                    for x in items.iter() {
                        let c = self.compare("==", a, x)?;
                        if !out.is_empty() {
                            out.push_str(" || ");
                        }
                        out.push_str(&wrap(c, OR + 1));
                    }
                    return Ok(Code { s: out, p: if items.len() > 1 { OR } else { CMP } });
                }
                let list = format!("rt::List::of(vec![{}])", self.items(items)?);
                return Ok(atom(format!("{}.contains({})", list, self.by_ref(a)?)));
            }
        }
        if let Expr::Str(s) = b {
            return Ok(atom(format!("{}.contains({})", quote(s), self.str_ref(a)?)));
        }
        let list = self.recv(b)?;
        Ok(atom(format!("{}.contains({})", list, self.by_ref(a)?)))
    }

    fn binop(&mut self, op: &str, a: &Expr, b: &Expr) -> C<Code> {
        if op == "%" {
            if let Expr::Str(f) = a {
                let pieces = self.t.percent_pieces(f, b)?;
                return self.formatted_at_once(&pieces);
            }
        }
        let x = self.t.value(a)?;
        let y = self.t.value(b)?;
        let number = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Bool);
        if number(&x) && number(&y) {
            let float = matches!(x, Ty::Float) || matches!(y, Ty::Float);
            let p = match op {
                "*" | "/" => MUL,
                "+" | "-" => ADD,
                "<<" | ">>" => SHIFT,
                _ => BITS,
            };
            if op == "&" || op == "|" || op == "^" {
                let c = if matches!(x, Ty::Bool) && matches!(y, Ty::Bool) {
                    let a = self.code(a)?;
                    (a, self.code(b)?)
                } else {
                    let a = self.int(a)?;
                    (a, self.int(b)?)
                };
                // Rust's levels differ from Python's here, so what is inside always gets parentheses.
                return Ok(Code { s: format!("{} {} {}", wrap(c.0, UNARY), op, wrap(c.1, UNARY)), p });
            }
            if !float && op != "/" {
                let power = matches!(b, Expr::Unary(_, _)) && op == "**" && literal_only(b);
                if !power {
                    let x = self.int(a)?;
                    let y = self.int(b)?;
                    let small = |e: &Expr| matches!(e, Expr::Int(v) if *v < 64);
                    return Ok(match op {
                        "+" => atom(format!("rt::add({}, {})", x.s, y.s)),
                        "-" => atom(format!("rt::sub({}, {})", x.s, y.s)),
                        "*" => atom(format!("rt::mul({}, {})", x.s, y.s)),
                        "//" => atom(format!("rt::floordiv({}, {})", x.s, y.s)),
                        "%" => atom(format!("rt::modulo({}, {})", x.s, y.s)),
                        "**" => atom(format!("rt::power({}, {})", x.s, y.s)),
                        "<<" => atom(format!("rt::shl({}, {})", x.s, y.s)),
                        _ => if small(b) && !literal_only(a) {
                            Code { s: format!("{} >> {}", wrap(x, UNARY), y.s), p }
                        } else {
                            atom(format!("rt::shr({}, {})", x.s, y.s))
                        },
                    });
                }
            }
            if !float && op == "/" {
                let x = self.int(a)?;
                let y = self.int(b)?;
                return Ok(atom(format!("rt::truediv({}, {})", x.s, y.s)));
            }
            if op == "**" && matches!(b, Expr::Int(2)) {
                if let Expr::Name(_) = a {
                    let x = self.number(a, true)?;
                    return Ok(atom(format!("rt::square({})", x.s)));
                }
                let x = self.number(a, true)?;
                return Ok(atom(format!("rt::square({})", x.s)));
            }
            let nonzero = match b {
                Expr::Int(v) => *v != 0,
                Expr::Float(v) => *v != 0.0,
                _ => false,
            };
            let x = self.number(a, true)?;
            let y = self.number(b, true)?;
            return Ok(match op {
                "+" | "-" | "*" => Code { s: format!("{} {} {}", wrap(x, p), op, wrap(y, p + 1)), p },
                "/" if nonzero => Code { s: format!("{} / {}", wrap(x, p), wrap(y, p + 1)), p },
                "/" => atom(format!("rt::float_div({}, {})", x.s, y.s)),
                "//" => atom(format!("rt::float_floordiv({}, {})", x.s, y.s)),
                "%" => atom(format!("rt::float_modulo({}, {})", x.s, y.s)),
                _ => atom(format!("rt::float_power({}, {})", x.s, y.s)),
            });
        }
        if op == "+" {
            let x = self.recv(a)?;
            if matches!(y, Ty::Str) {
                return Ok(atom(format!("{}.add({})", x, self.str_ref(b)?)));
            }
            return Ok(atom(format!("{}.add({})", x, self.by_ref(b)?)));
        }
        // A string or a list, times an int.
        let (items, n) = if matches!(y, Ty::Int) { (a, b) } else { (b, a) };
        if number(&x) && self.in_order(a, b) {
            return self.first(op, a, b);
        }
        if let Expr::List(parts) = items {
            if parts.len() == 1 {
                let x = self.arg(&parts[0])?;
                return Ok(atom(format!("rt::List::filled({}, {})", x.s, self.int(n)?.s)));
            }
        }
        let x = self.recv(items)?;
        Ok(atom(format!("{}.repeat({})", x, self.int(n)?.s)))
    }

    // Formatting.

    // Puts values in variables first, since Python works out all of them before it formats any.
    // Returns the code that does so and the variables, which are in scope until the caller ends it.
    fn work_out(&mut self, values: Vec<&Expr>) -> C<(String, Vec<Expr>)> {
        let mut out = String::new();
        let mut names = Vec::new();
        for x in values {
            let ty = self.t.value(x)?;
            let c = self.alone(x)?;
            let t = self.temp();
            out.push_str(&format!("let {} = {}; ", t, c.s));
            self.t.scope.push((t.clone(), ty));
            names.push(name_expr(&t));
        }
        Ok((out, names))
    }

    fn pieces_have_effects(&self, pieces: &Vec<Piece<'_>>) -> bool {
        pieces.iter().any(|p| match p {
            Piece::Value(e, _, _) => self.effects(e),
            _ => false,
        })
    }

    // The text of `"..." % args` or `"...".format(args)`.
    fn formatted_at_once(&mut self, pieces: &Vec<Piece<'_>>) -> C<Code> {
        if !self.pieces_have_effects(pieces) {
            return self.formatted(pieces);
        }
        let mut values = Vec::new();
        for p in pieces.iter() {
            if let Piece::Value(e, _, _) = p {
                values.push(*e);
            }
        }
        let depth = self.t.scope.len();
        let (before, names) = self.work_out(values)?;
        let mut again = Vec::new();
        let mut i = 0;
        for p in pieces.iter() {
            match p {
                Piece::Lit(s) => again.push(Piece::Lit(s.clone())),
                Piece::Value(_, conv, spec) => {
                    again.push(Piece::Value(&names[i], *conv, spec.clone()));
                    i += 1;
                }
            }
        }
        let c = self.formatted(&again)?;
        self.t.scope.truncate(depth);
        Ok(Code { s: format!("{{ {}{} }}", before, c.s), p: LOW })
    }

    fn formatted(&mut self, pieces: &Vec<Piece<'_>>) -> C<Code> {
        let mut text = String::new();
        let mut args = Vec::new();
        self.format_pieces(pieces, &mut text, &mut args)?;
        if args.is_empty() {
            return Ok(atom(format!("rt::Str::new(format!(\"{}\").as_str())", text)));
        }
        Ok(atom(format!("rt::Str::from(format!(\"{}\", {}))", text, args.join(", "))))
    }

    // Adds pieces to the text and the arguments of a format!().
    fn format_pieces(&mut self, pieces: &Vec<Piece<'_>>, text: &mut String, args: &mut Vec<String>) -> C<()> {
        for p in pieces.iter() {
            match p {
                Piece::Lit(s) => text.push_str(&escape(s, true)),
                Piece::Value(e, conv, spec) => self.format_value(e, *conv, spec, text, args)?,
            }
        }
        Ok(())
    }

    fn format_value(&mut self, e: &Expr, conv: char, spec: &str, text: &mut String, args: &mut Vec<String>) -> C<()> {
        let ty = self.t.value(e)?;
        if spec.is_empty() && conv != 'r' {
            match e {
                Expr::Str(s) => {
                    text.push_str(&escape(s, true));
                    return Ok(());
                }
                Expr::FStr(parts) => {
                    let pieces = fstring_pieces(parts);
                    return self.format_pieces(&pieces, text, args);
                }
                Expr::BinOp(a, op, b) if op.as_str() == "%" => {
                    if let Expr::Str(f) = &**a {
                        let pieces = self.t.percent_pieces(f, b)?;
                        if !self.pieces_have_effects(&pieces) {
                            return self.format_pieces(&pieces, text, args);
                        }
                    }
                }
                _ => {}
            }
        }
        text.push_str("{}");
        let spec = quote(spec);
        let plain = spec.len() == 2;
        let value = if conv == 'r' {
            let v = format!("rt::repr({})", self.ref_alone(e)?);
            if plain { v } else { format!("rt::format_str(&{}, {})", v, spec) }
        } else if conv == 's' && !plain && !matches!(ty, Ty::Str) {
            format!("rt::format_str(&rt::text({}), {})", self.ref_alone(e)?, spec)
        } else {
            match ty {
                Ty::Int => {
                    let float = spec.ends_with("f\"") || spec.ends_with("F\"") || spec.ends_with("%\"");
                    if plain {
                        self.arg(e)?.s
                    } else if float {
                        format!("rt::format_float({}, {})", self.number(e, true)?.s, spec)
                    } else {
                        format!("rt::format_int({}, {})", self.int(e)?.s, spec)
                    }
                }
                Ty::Float => {
                    let v = self.code(e)?.s;
                    if plain { format!("rt::float_text({})", v) } else { format!("rt::format_float({}, {})", v, spec) }
                }
                Ty::Str => if plain { self.recv(e)? } else { format!("rt::format_str({}, {})", self.by_ref(e)?, spec) },
                _ => format!("rt::text({})", self.ref_alone(e)?),
            }
        };
        args.push(value);
        Ok(())
    }

    fn print(&mut self, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>) -> C<Code> {
        if args.len() > 1 && args.iter().any(|x| self.effects(x)) && !args.iter().any(|x| matches!(x, Expr::Star(_))) {
            let depth = self.t.scope.len();
            let mut values = Vec::new();
            for x in args.iter() {
                values.push(x);
            }
            let (before, names) = self.work_out(values)?;
            let c = self.print(&names, kwargs)?;
            self.t.scope.truncate(depth);
            return Ok(Code { s: format!("{{ {}{} }}", before, c.s), p: LOW });
        }
        let mut sep = " ".to_string();
        let mut end = "\n".to_string();
        for (k, v) in kwargs.iter() {
            if let Expr::Str(s) = v {
                if k.as_str() == "sep" {
                    sep = (**s).clone();
                } else {
                    end = (**s).clone();
                }
            }
        }
        let mut text = String::new();
        let mut values = Vec::new();
        let mut first = true;
        for x in args.iter() {
            if !first {
                text.push_str(&escape(&sep, true));
            }
            first = false;
            if let Expr::Star(x) = x {
                if args.len() > 1 {
                    return self.t.err("print() of a '*' and other values is not supported in compiled programs");
                }
                let it = self.iter_code(x)?;
                text.push_str("{}");
                values.push(format!("rt::spread({}, {})", it.s, quote(&sep)));
                continue;
            }
            self.format_value(x, ' ', "", &mut text, &mut values)?;
        }
        let mut name = "println!";
        if end.as_str() != "\n" {
            name = "print!";
            text.push_str(&escape(&end, true));
        }
        if values.is_empty() {
            return Ok(atom(if text.is_empty() { format!("{}()", name) } else { format!("{}(\"{}\")", name, text) }));
        }
        Ok(atom(format!("{}(\"{}\", {})", name, text, values.join(", "))))
    }

    // What a loop goes over.

    // Whether an expression only exists as something to go over.
    fn is_iterator(&self, e: &Expr) -> bool {
        if let Expr::Call(f, _, _) = e {
            if let Some(name) = self.t.builtin_name(f) {
                let name = name.as_str();
                return name == "range" || name == "enumerate" || name == "zip" || name == "reversed" || name == "map";
            }
            if let Expr::Attr(_, m) = &**f {
                return m.as_str() == "items" || m.as_str() == "keys" || m.as_str() == "values";
            }
        }
        matches!(e, Expr::Tuple(_))
    }

    fn range_parts(&mut self, args: &Vec<Expr>) -> C<(String, String, String)> {
        let step = if args.len() == 3 { self.int(&args[2])?.s } else { "1".to_string() };
        if args.len() == 1 {
            return Ok(("0".to_string(), self.int(&args[0])?.s, step));
        }
        let from = self.int(&args[0])?.s;
        Ok((from, self.int(&args[1])?.s, step))
    }

    fn iter_code(&mut self, e: &Expr) -> C<Code> {
        if let Expr::Call(f, args, kwargs) = e {
            if let Some(name) = self.t.builtin_name(f) {
                match name.as_str() {
                    "range" => {
                        if args.len() == 3 {
                            let (a, b, s) = self.range_parts(args)?;
                            return Ok(atom(format!("rt::range({}, {}, {})", a, b, s)));
                        }
                        let from = if args.len() == 2 { wrap(self.int(&args[0])?, LOW + 1) } else { "0".to_string() };
                        let end = &args[args.len() - 1];
                        let to = if literal_only(end) { self.arg(end)? } else { self.int(end)? };
                        return Ok(Code { s: format!("{}..{}", from, wrap(to, LOW + 1)), p: LOW });
                    }
                    "enumerate" => {
                        let it = self.iter_code(&args[0])?;
                        let from = if args.len() > 1 {
                            self.int(&args[1])?.s
                        } else if !kwargs.is_empty() {
                            self.int(&kwargs[0].1)?.s
                        } else {
                            "0".to_string()
                        };
                        return Ok(atom(format!("rt::enumerate({}, {})", it.s, from)));
                    }
                    "zip" => {
                        let a = self.iter_code(&args[0])?;
                        let b = self.iter_code(&args[1])?;
                        return Ok(atom(format!("rt::zip({}, {})", a.s, b.s)));
                    }
                    "reversed" => {
                        if self.t.is_range(&args[0]) {
                            if let Expr::Call(_, args, _) = &args[0] {
                                let (a, b, s) = self.range_parts(args)?;
                                return Ok(atom(format!("rt::range_back({}, {}, {})", a, b, s)));
                            }
                        }
                        return Ok(atom(format!("{}.iter_back()", self.recv(&args[0])?)));
                    }
                    "map" => {
                        let item = self.t.iter_ty(&args[1])?;
                        let it = self.iter_code(&args[1])?;
                        let f = self.key(&args[0], &item)?;
                        return Ok(atom(format!("{}.map({})", wrap(it, ATOM), f)));
                    }
                    _ => {}
                }
            }
            if let Expr::Attr(d, m) = &**f {
                if self.is_iterator(e) && matches!(self.t.value(d)?, Ty::Dict(_, _)) {
                    let m = if m.as_str() == "keys" { "iter" } else { m.as_str() };
                    return Ok(atom(format!("{}.{}()", self.recv(d)?, m)));
                }
            }
        }
        if let Expr::Tuple(items) = e {
            return Ok(atom(format!("rt::List::of(vec![{}]).iter()", self.items(items)?)));
        }
        Ok(atom(format!("{}.iter()", self.recv(e)?)))
    }

    // A closure for a key= function, or for the function of a map().
    fn key(&mut self, f: &Expr, item: &Ty) -> C<String> {
        let rust = self.rust_ty(item)?;
        let depth = self.t.scope.len();
        let (name, c) = if let Expr::Lambda(def) = f {
            let body = self.t.lambda_body(def)?;
            let name = def.params[0].name.clone();
            self.t.scope.push((name.clone(), item.clone()));
            (mangle(&name), self.arg(body)?)
        } else {
            self.t.scope.push(("item__".to_string(), item.clone()));
            ("item__".to_string(), self.call(f, &vec![name_expr("item__")], &Vec::new())?)
        };
        self.t.scope.truncate(depth);
        Ok(format!("|{}: {}| {}", name, rust, c.s))
    }

    // Calls.

    fn call(&mut self, f: &Expr, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>) -> C<Code> {
        if let Expr::Name(n) = f {
            if let Some(i) = self.t.find_function(n) {
                return self.user_call(i, args, kwargs);
            }
        }
        if let Some(name) = self.t.builtin_name(f) {
            return self.builtin(&name, args, kwargs);
        }
        if let Expr::Attr(obj, name) = f {
            if let Expr::Str(s) = &**obj {
                if name.as_str() == "format" {
                    let pieces = self.t.format_pieces(s, args)?;
                    return self.formatted_at_once(&pieces);
                }
            }
            return self.method(obj, name, args, kwargs);
        }
        self.t.err("this call is not supported in compiled programs")
    }

    fn user_call(&mut self, i: usize, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>) -> C<Code> {
        let places = self.t.match_args(i, args, kwargs)?;
        let def = self.t.units[i].def.clone();
        let mut out = Vec::new();
        if self.needs_globals[i] {
            out.push("globals".to_string());
        }
        let mut last = 0;
        let mut k = 0;
        while k < places.len() {
            let arg = match places[k] {
                Some(at) => {
                    if at < last && (args.iter().any(|x| self.effects(x)) || kwargs.iter().any(|x| self.effects(&x.1))) {
                        return self.t.err("give these arguments in the order of the parameters");
                    }
                    last = at;
                    if at < args.len() { &args[at] } else { &kwargs[at - args.len()].1 }
                }
                None => match &def.params[k].default {
                    Some(d) => d,
                    None => return self.t.err("missing argument"),
                },
            };
            let ty = self.t.resolve(&self.t.units[i].vars[k].ty);
            out.push(if is_copy(&ty) { self.code(arg)?.s } else { self.by_ref(arg)? });
            k += 1;
        }
        Ok(atom(format!("{}({})", mangle(&def.name), out.join(", "))))
    }

    fn sort_options(&mut self, item: &Ty, kwargs: &Vec<(String, Expr)>) -> C<(Option<String>, String)> {
        let mut key = None;
        let mut reverse = "false".to_string();
        for (k, v) in kwargs.iter() {
            if k.as_str() == "key" {
                key = Some(self.key(v, item)?);
            } else {
                reverse = self.cond(v)?.s;
            }
        }
        Ok((key, reverse))
    }

    // sum(), any() and all() of a comprehension, without a list.
    fn fold(&mut self, name: &str, x: &Expr, comps: &Vec<Comp>, from: String, loose: bool) -> C<Code> {
        let t = self.temp();
        let depth = self.t.scope.len();
        let mut names = Vec::new();
        expr_names(x, &mut names);
        let label = format!("'{}", t);
        let sum = name == "sum";
        let (open, close) = self.comp_loops(comps, names, &(if sum { String::new() } else { format!("{}: ", label) }))?;
        let ty = self.t.value(x)?;
        let s = if !sum {
            let any = name == "any";
            let c = self.cond(x)?;
            let c = if any { c.s } else { format!("!{}", wrap(c, UNARY)) };
            format!("{{ let mut {} = {}; {}if {} {{ {} = {}; break {}; }}{} {} }}", t, !any, open, c, t, any, label, close, t)
        } else if matches!(ty, Ty::Float) {
            let c = self.code(x)?;
            let value = if loose { "value" } else { "strict_value" };
            format!("{{ let mut {} = rt::FloatSum::new({}); {}{}.add({});{} {}.{}() }}", t, from, open, t, c.s, close, t, value)
        } else {
            let c = self.int(x)?;
            format!("{{ let mut {}: i64 = {}; {}{} = rt::add({}, {});{} {} }}", t, from, open, t, t, c.s, close, t)
        };
        self.t.scope.truncate(depth);
        Ok(Code { s, p: LOW })
    }

    fn builtin(&mut self, name: &str, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>) -> C<Code> {
        let loose = self.loose;
        self.loose = false;
        let c = self.builtin_code(name, args, kwargs, loose);
        self.loose = loose;
        c
    }

    fn builtin_code(&mut self, name: &str, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>, loose: bool) -> C<Code> {
        match name {
            "print" => self.print(args, kwargs),
            "len" => Ok(atom(format!("{}.len()", self.recv(&args[0])?))),
            "bool" => self.cond(&args[0]),
            "int" => match self.t.value(&args[0])? {
                Ty::Float => Ok(atom(format!("rt::to_int({})", self.number(&args[0], true)?.s))),
                Ty::Str => Ok(atom(format!("{}.to_int()", self.recv(&args[0])?))),
                _ => self.int(&args[0]),
            },
            "float" => match self.t.value(&args[0])? {
                Ty::Str => Ok(atom(format!("{}.to_float()", self.recv(&args[0])?))),
                _ => self.number(&args[0], true),
            },
            "str" => match self.t.value(&args[0])? {
                Ty::Str => self.code(&args[0]),
                Ty::Int => Ok(atom(format!("rt::int_text({})", self.int(&args[0])?.s))),
                _ => Ok(atom(format!("rt::text({})", self.ref_alone(&args[0])?))),
            },
            "repr" => Ok(atom(format!("rt::repr({})", self.ref_alone(&args[0])?))),
            "abs" => match self.t.value(&args[0])? {
                Ty::Bool => self.int(&args[0]),
                Ty::Float => Ok(atom(format!("f64::abs({})", self.code(&args[0])?.s))),
                _ => Ok(atom(format!("rt::abs({})", self.code(&args[0])?.s))),
            },
            "min" | "max" => {
                if args.len() > 1 {
                    let mut out = self.arg(&args[0])?.s;
                    for x in args[1..].iter() {
                        out = format!("rt::{}({}, {})", name, out, self.arg(x)?.s);
                    }
                    return Ok(atom(out));
                }
                let item = self.t.iter_ty(&args[0])?;
                let it = self.iter_code(&args[0])?;
                let (key, _) = self.sort_options(&item, kwargs)?;
                Ok(atom(match key {
                    Some(key) => format!("rt::{}_by({}, {})", name, it.s, key),
                    None => format!("rt::{}_of({})", name, it.s),
                }))
            }
            "sum" => {
                let item = self.t.iter_ty(&args[0])?;
                let item = self.t.resolve(&item);
                let float = matches!(item, Ty::Float);
                // A float to start from makes even an empty sum a float.
                let loose = loose || (args.len() == 2 && !matches!(args[1], Expr::Int(0)));
                let from = if args.len() == 2 { self.number(&args[1], float)?.s } else { "0".to_string() };
                let from = if float && from.as_str() == "0" { "0.0".to_string() } else { from };
                if let Expr::ListComp(x, comps) = &args[0] {
                    return self.fold("sum", x, comps, from, loose);
                }
                let it = self.iter_code(&args[0])?;
                Ok(atom(match item {
                    Ty::Float => {
                        let value = if loose { "value" } else { "strict_value" };
                        format!("rt::sum_floats({}, {}).{}()", it.s, from, value)
                    }
                    Ty::Bool => format!("rt::sum_bools({}, {})", it.s, from),
                    _ => format!("rt::sum_ints({}, {})", it.s, from),
                }))
            }
            "any" | "all" => {
                if let Expr::ListComp(x, comps) = &args[0] {
                    return self.fold(name, x, comps, String::new(), false);
                }
                let mut comps = Vec::new();
                let x = "item__";
                let depth = self.t.scope.len();
                let item = self.t.iter_ty(&args[0])?;
                let it = self.iter_code(&args[0])?;
                self.t.scope.push((x.to_string(), item));
                let c = self.cond(&name_expr(x))?;
                self.t.scope.truncate(depth);
                comps.push(c.s);
                Ok(atom(format!("{}.{}(|{}| {})", wrap(it, ATOM), name, x, comps[0])))
            }
            "sorted" => {
                let item = self.t.iter_ty(&args[0])?;
                let it = self.iter_code(&args[0])?;
                let (key, reverse) = self.sort_options(&item, kwargs)?;
                Ok(atom(match key {
                    Some(key) => format!("rt::sorted_by({}, {}, {})", it.s, key, reverse),
                    None => format!("rt::sorted({}, {})", it.s, reverse),
                }))
            }
            "list" => {
                if args.is_empty() {
                    return Ok(atom("rt::List::of(Vec::new())".to_string()));
                }
                if let Expr::ListComp(_, _) = &args[0] {
                    return self.code(&args[0]);
                }
                Ok(atom(format!("rt::List::collect({})", self.iter_code(&args[0])?.s)))
            }
            "dict" => Ok(atom("rt::Dict::new()".to_string())),
            "round" => {
                if matches!(self.t.value(&args[0])?, Ty::Int | Ty::Bool) {
                    return self.int(&args[0]);
                }
                let x = self.number(&args[0], true)?;
                if args.len() == 1 {
                    return Ok(atom(format!("rt::round({})", x.s)));
                }
                Ok(atom(format!("rt::round_to({}, {})", x.s, self.int(&args[1])?.s)))
            }
            "divmod" => {
                let float = matches!(self.t.value(&args[0])?, Ty::Float) || matches!(self.t.value(&args[1])?, Ty::Float);
                let a = self.number(&args[0], float)?;
                let b = self.number(&args[1], float)?;
                Ok(atom(format!("rt::{}({}, {})", if float { "float_divmod" } else { "divmod" }, a.s, b.s)))
            }
            "pow" => {
                if args.len() == 2 {
                    return self.binop("**", &args[0], &args[1]);
                }
                let a = self.int(&args[0])?;
                let b = self.int(&args[1])?;
                Ok(atom(format!("rt::power_modulo({}, {}, {})", a.s, b.s, self.int(&args[2])?.s)))
            }
            "ord" => Ok(atom(format!("{}.ord()", self.recv(&args[0])?))),
            "chr" => Ok(atom(format!("rt::chr({})", self.int(&args[0])?.s))),
            "input" => {
                if args.is_empty() {
                    return Ok(atom("rt::input()".to_string()));
                }
                Ok(atom(format!("rt::ask({})", self.message(&args[0], false)?)))
            }
            "math.sqrt" | "math.exp" | "math.log2" | "math.log10" => {
                Ok(atom(format!("rt::{}({})", &name[5..], self.number(&args[0], true)?.s)))
            }
            "math.sin" | "math.cos" | "math.tan" => {
                Ok(atom(format!("rt::angle({}).{}()", self.number(&args[0], true)?.s, &name[5..])))
            }
            "math.atan" => Ok(atom(format!("f64::atan({})", self.number(&args[0], true)?.s))),
            "math.fabs" => Ok(atom(format!("f64::abs({})", self.number(&args[0], true)?.s))),
            "math.atan2" | "math.hypot" => {
                let a = self.number(&args[0], true)?;
                Ok(atom(format!("f64::{}({}, {})", &name[5..], a.s, self.number(&args[1], true)?.s)))
            }
            "math.log" => {
                let a = self.number(&args[0], true)?;
                if args.len() == 1 {
                    return Ok(atom(format!("rt::log({})", a.s)));
                }
                Ok(atom(format!("rt::float_div(rt::log({}), rt::log({}))", a.s, self.number(&args[1], true)?.s)))
            }
            "math.pow" => {
                let a = self.number(&args[0], true)?;
                Ok(atom(format!("rt::float_power({}, {})", a.s, self.number(&args[1], true)?.s)))
            }
            "math.floor" | "math.ceil" | "math.trunc" => {
                if !matches!(self.t.value(&args[0])?, Ty::Float) {
                    return self.int(&args[0]);
                }
                if name == "math.trunc" {
                    return Ok(atom(format!("rt::to_int({})", self.number(&args[0], true)?.s)));
                }
                Ok(atom(format!("rt::to_int(f64::{}({}))", &name[5..], self.number(&args[0], true)?.s)))
            }
            "math.gcd" => {
                let a = self.int(&args[0])?;
                Ok(atom(format!("rt::gcd({}, {})", a.s, self.int(&args[1])?.s)))
            }
            "math.isqrt" | "math.factorial" => Ok(atom(format!("rt::{}({})", &name[5..], self.int(&args[0])?.s))),
            "time.time" | "time.perf_counter" | "time.monotonic" => Ok(atom("rt::now()".to_string())),
            "sys.setrecursionlimit" => Ok(atom("()".to_string())),
            "sys.exit" | "exit" | "quit" => Ok(atom(self.exit_code(args.first())?)),
            _ => self.t.err(&format!("{}() is not supported here in compiled programs", name)),
        }
    }

    fn method(&mut self, obj: &Expr, name: &str, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>) -> C<Code> {
        let ty = self.t.value(obj)?;
        let a = self.recv(obj)?;
        let n = args.len();
        let s = match ty {
            Ty::List(item) => match name {
                "append" => format!("{}.append({})", a, self.arg(&args[0])?.s),
                "pop" if n == 0 => format!("{}.pop()", a),
                "pop" => format!("{}.pop_at({})", a, self.int(&args[0])?.s),
                "insert" => {
                    let i = self.int(&args[0])?;
                    format!("{}.insert({}, {})", a, i.s, self.arg(&args[1])?.s)
                }
                "remove" | "index" | "count" => format!("{}.{}({})", a, name, self.by_ref(&args[0])?),
                "extend" => {
                    let list = !self.is_iterator(&args[0]) && matches!(self.t.value(&args[0])?, Ty::List(_));
                    if list {
                        format!("{}.extend({})", a, self.by_ref(&args[0])?)
                    } else {
                        format!("{}.extend(&rt::List::collect({}))", a, self.iter_code(&args[0])?.s)
                    }
                }
                "copy" => format!("{}.slice(None, None, 1)", a),
                "sort" => {
                    let (key, reverse) = self.sort_options(&item, kwargs)?;
                    match key {
                        Some(key) => format!("{}.sort_by({}, {})", a, key, reverse),
                        None => format!("{}.sort({})", a, reverse),
                    }
                }
                _ => format!("{}.{}()", a, name),
            },
            Ty::Str => match name {
                "join" => {
                    let list = !self.is_iterator(&args[0]) && matches!(self.t.value(&args[0])?, Ty::List(_));
                    if list {
                        format!("{}.join({})", a, self.by_ref(&args[0])?)
                    } else {
                        format!("{}.join(&rt::List::collect({}))", a, self.iter_code(&args[0])?.s)
                    }
                }
                "strip" | "lstrip" | "rstrip" => {
                    let set = if n == 0 { "None".to_string() } else { format!("Some({})", self.arg(&args[0])?.s) };
                    format!("{}.strip({}, {}, {})", a, set, name != "rstrip", name != "lstrip")
                }
                "split" if n == 1 => format!("{}.split_at({})", a, self.by_ref(&args[0])?),
                "startswith" | "endswith" | "find" | "count" => format!("{}.{}({})", a, name, self.by_ref(&args[0])?),
                "replace" => {
                    let x = self.by_ref(&args[0])?;
                    format!("{}.replace({}, {})", a, x, self.by_ref(&args[1])?)
                }
                "isdigit" => format!("{}.all_are(rt::is_digit)", a),
                "isalpha" => format!("{}.all_are(rt::is_letter)", a),
                "isalnum" => format!("{}.all_are(rt::is_letter_or_digit)", a),
                "isspace" => format!("{}.all_are(rt::is_blank)", a),
                "isupper" => format!("{}.is_case(true)", a),
                "islower" => format!("{}.is_case(false)", a),
                "ljust" | "rjust" | "center" => {
                    let width = self.int(&args[0])?;
                    let fill = if n == 2 { self.str_ref(&args[1])? } else { "\" \"".to_string() };
                    let align = if name == "ljust" { '<' } else if name == "rjust" { '>' } else { '^' };
                    format!("{}.pad({}, {}, '{}')", a, width.s, fill, align)
                }
                "zfill" => format!("{}.zfill({})", a, self.int(&args[0])?.s),
                _ => format!("{}.{}()", a, name),
            },
            _ => match name {
                "get" | "pop" if n == 2 => {
                    let k = self.by_ref(&args[0])?;
                    format!("{}.{}_or({}, {})", a, name, k, self.arg(&args[1])?.s)
                }
                "pop" => format!("{}.pop({})", a, self.by_ref(&args[0])?),
                "setdefault" => {
                    let k = self.arg(&args[0])?;
                    format!("{}.set_default({}, {})", a, k.s, self.arg(&args[1])?.s)
                }
                "update" => format!("{}.update({})", a, self.by_ref(&args[0])?),
                _ => format!("{}.{}()", a, name),
            },
        };
        Ok(atom(s))
    }
}

fn is_name(e: &Expr, name: &str) -> bool {
    match e {
        Expr::Name(n) => n.as_str() == name,
        _ => false,
    }
}

fn count_sets(body: &Vec<Stmt>, name: &str) -> usize {
    let mut n = 0;
    for s in body.iter() {
        let mut sets = Vec::new();
        stmt_sets(s, &mut sets);
        if has(&sets, name) {
            n += 1;
        }
        let mut inner = Vec::new();
        blocks(s, &mut inner);
        for b in inner {
            n += count_sets(b, name);
        }
    }
    n
}

// Whether nothing after this statement in its block can run.
fn ends(s: &Stmt) -> bool {
    matches!(s.kind, Kind::Return(_) | Kind::Raise(_) | Kind::Break | Kind::Continue)
}
