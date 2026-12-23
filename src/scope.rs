// Finds the functions, classes and variables of a program, which variables functions share, and
// which may be read before they have a value.

use crate::ast::*;
use crate::compiler::*;
use crate::types::*;
use std::collections::HashMap;
use std::rc::Rc;

// What is known at one place of a function while it is scanned.
pub struct Scan {
    pub unit: usize,
    // The number of the unit's first variable, and which of its variables have a value here
    first: usize,
    set: Vec<bool>,
    // Whether this place can't be reached
    dead: bool,
    // For each open loop, what is set where `break` leaves it
    breaks: Vec<Option<Vec<bool>>>,
    loops: usize,
    // How many blocks of statements are open
    depth: usize,
    pub comps: Vec<(Sym, usize)>,
    // The names of the class bodies that are open here
    pub bodies: Vec<HashMap<Sym, usize>>,
}

impl Scan {
    pub fn new(unit: usize) -> Scan {
        Scan {
            unit, first: 0, set: Vec::new(), dead: false, breaks: Vec::new(), loops: 0, depth: 0, comps: Vec::new(), bodies: Vec::new(),
        }
    }
}

// The expressions right below an expression. Those in a lambda belong to it, except its defaults.
pub fn children(e: &Expr) -> Vec<&Expr> {
    let mut out: Vec<&Expr> = Vec::new();
    match &e.k {
        Ex::FStr(parts) => add_parts(parts, &mut out),
        Ex::List(items) | Ex::Tuple(items) | Ex::Set(items) | Ex::And(items) | Ex::Or(items) => out.extend(items.iter()),
        Ex::Dict(items) => {
            for (k, v) in items.iter() {
                if let Some(k) = k {
                    out.push(k);
                }
                out.push(v);
            }
        }
        Ex::Bin(a, _, b) | Ex::Index(a, b) => {
            out.push(a);
            out.push(b);
        }
        Ex::Un(_, a) | Ex::Star(a) | Ex::Attr(a, _) | Ex::YieldFrom(a) | Ex::Await(a) | Ex::Walrus(_, a) => out.push(a),
        Ex::Cmp(a, rest) => {
            out.push(a);
            out.extend(rest.iter().map(|(_, b)| b));
        }
        Ex::Call(f, args) => {
            out.push(f);
            out.extend(args.iter().map(|a| &a.value));
        }
        Ex::Slice(a, b, c) => {
            for x in [a, b, c] {
                if let Some(x) = x {
                    out.push(x);
                }
            }
        }
        Ex::Lambda(def) => {
            for p in def.params.iter() {
                if let Some(d) = &p.default {
                    out.push(d);
                }
            }
        }
        Ex::IfExp(c, a, b) => {
            out.push(c);
            out.push(a);
            out.push(b);
        }
        Ex::Comp(_, item, value, fors) => {
            for f in fors.iter() {
                out.push(&f.iter);
                out.extend(f.ifs.iter());
            }
            out.push(item);
            if let Some(v) = value {
                out.push(v);
            }
        }
        Ex::Yield(Some(a)) => out.push(a),
        _ => {}
    }
    out
}

fn add_parts<'a>(parts: &'a Vec<FPart>, out: &mut Vec<&'a Expr>) {
    for p in parts.iter() {
        if let FPart::Value(e, _, spec) = p {
            out.push(e);
            add_parts(spec, out);
        }
    }
}

// Whether some expression in `e` is one that `test` wants
pub fn any_expr(e: &Expr, test: &dyn Fn(&Expr) -> bool) -> bool {
    test(e) || children(e).iter().any(|x| any_expr(x, test))
}

// The expressions right in a statement
pub fn stmt_exprs(s: &Stmt) -> Vec<&Expr> {
    let mut out: Vec<&Expr> = Vec::new();
    match &s.k {
        St::Expr(e) => out.push(e),
        St::Assign(targets, v) => {
            out.push(v);
            out.extend(targets.iter());
        }
        St::Annotated(t, _, v) => {
            if let Some(v) = v {
                out.push(v);
            }
            out.push(t);
        }
        St::Aug(t, _, v) => {
            out.push(t);
            out.push(v);
        }
        St::If(c, _, _) | St::While(c, _, _) => out.push(c),
        St::For(t, i, _, _, _) => {
            out.push(i);
            out.push(t);
        }
        St::Return(Some(e)) => out.push(e),
        St::Raise(a, b) => {
            for x in [a, b] {
                if let Some(x) = x {
                    out.push(x);
                }
            }
        }
        St::Assert(a, b) => {
            out.push(a);
            if let Some(b) = b {
                out.push(b);
            }
        }
        St::Del(items) => out.extend(items.iter()),
        St::Try(_, handlers, _, _) => {
            for h in handlers.iter() {
                if let Some(t) = &h.typ {
                    out.push(t);
                }
            }
        }
        St::With(items, _, _) => {
            for (e, t) in items.iter() {
                out.push(e);
                if let Some(t) = t {
                    out.push(t);
                }
            }
        }
        St::Match(e, cases) => {
            out.push(e);
            for c in cases.iter() {
                if let Some(g) = &c.guard {
                    out.push(g);
                }
            }
        }
        St::Def(d) => {
            out.extend(d.decorators.iter());
            for p in d.params.iter() {
                if let Some(x) = &p.default {
                    out.push(x);
                }
            }
        }
        St::Class(c) => {
            out.extend(c.decorators.iter());
            out.extend(c.bases.iter().map(|a| &a.value));
        }
        _ => {}
    }
    out
}

// The blocks right in a statement
pub fn stmt_blocks(s: &Stmt) -> Vec<&Vec<Stmt>> {
    match &s.k {
        St::If(_, a, b) | St::While(_, a, b) | St::For(_, _, a, b, _) => vec![a, b],
        St::Try(a, handlers, b, c) => {
            let mut out = vec![a];
            for h in handlers.iter() {
                out.push(&h.body);
            }
            out.push(b);
            out.push(c);
            out
        }
        St::With(_, a, _) => vec![a],
        St::Match(_, cases) => cases.iter().map(|c| &c.body).collect(),
        _ => Vec::new(),
    }
}

// Whether some expression of a block, but not of the functions in it, is one that `test` wants
pub fn any_in(body: &Vec<Stmt>, test: &dyn Fn(&Expr) -> bool) -> bool {
    body.iter().any(|s| stmt_exprs(s).iter().any(|e| any_expr(e, test)) || stmt_blocks(s).iter().any(|b| any_in(b, test)))
}

pub fn any_stmt(body: &Vec<Stmt>, test: &dyn Fn(&Stmt) -> bool) -> bool {
    body.iter().any(|s| test(s) || stmt_blocks(s).iter().any(|b| any_stmt(b, test)))
}

fn add(out: &mut Vec<Sym>, name: Sym) {
    if !out.contains(&name) {
        out.push(name);
    }
}

pub fn target_names(t: &Expr, out: &mut Vec<Sym>) {
    match &t.k {
        Ex::Name(n) => add(out, *n),
        Ex::Tuple(items) | Ex::List(items) => {
            for x in items.iter() {
                target_names(x, out);
            }
        }
        Ex::Star(x) => target_names(x, out),
        _ => {}
    }
}

fn walrus_names(e: &Expr, out: &mut Vec<Sym>) {
    if let Ex::Walrus(n, _) = &e.k {
        add(out, *n);
    }
    for x in children(e) {
        walrus_names(x, out);
    }
}

pub fn pattern_names(p: &Pattern, out: &mut Vec<Sym>) {
    match p {
        Pattern::Any(Some(n)) | Pattern::Rest(Some(n)) => add(out, *n),
        Pattern::Seq(items) | Pattern::Or(items) => {
            for x in items.iter() {
                pattern_names(x, out);
            }
        }
        Pattern::Map(items, rest) => {
            for (_, x) in items.iter() {
                pattern_names(x, out);
            }
            if let Some(n) = rest {
                add(out, *n);
            }
        }
        Pattern::Class(_, items, named) => {
            for x in items.iter() {
                pattern_names(x, out);
            }
            for (_, x) in named.iter() {
                pattern_names(x, out);
            }
        }
        Pattern::As(x, n) => {
            pattern_names(x, out);
            add(out, *n);
        }
        _ => {}
    }
}

// The first part of a module's path, which `import a.b` binds
pub fn first_part(path: &str) -> &str {
    match path.split('.').next() {
        Some(p) => p,
        None => path,
    }
}

// The names that a block binds, and those that it says are of a scope outside
pub fn bound_names(body: &Vec<Stmt>, out: &mut Vec<Sym>, outside: &mut Vec<Sym>) {
    for s in body.iter() {
        for e in stmt_exprs(s) {
            walrus_names(e, out);
        }
        match &s.k {
            St::Assign(targets, _) => {
                for t in targets.iter() {
                    target_names(t, out);
                }
            }
            St::Annotated(t, _, _) | St::Aug(t, _, _) | St::For(t, _, _, _, _) => target_names(t, out),
            St::Def(d) => add(out, d.name),
            St::Class(c) => add(out, c.name),
            St::Global(names) | St::Nonlocal(names) => {
                for n in names.iter() {
                    add(outside, *n);
                }
            }
            St::Try(_, handlers, _, _) => {
                for h in handlers.iter() {
                    if let Some(n) = h.name {
                        add(out, n);
                    }
                }
            }
            St::Del(items) => {
                for t in items.iter() {
                    target_names(t, out);
                }
            }
            St::Import(items) => {
                for (path, other) in items.iter() {
                    add(out, match other {
                        Some(n) => *n,
                        None => sym(first_part(path)),
                    });
                }
            }
            St::From(_, _, names) => {
                for (n, other) in names.iter() {
                    add(out, match other {
                        Some(o) => *o,
                        None => *n,
                    });
                }
            }
            St::With(items, _, _) => {
                for (_, t) in items.iter() {
                    if let Some(t) = t {
                        target_names(t, out);
                    }
                }
            }
            St::Match(_, cases) => {
                for c in cases.iter() {
                    pattern_names(&c.pattern, out);
                }
            }
            _ => {}
        }
        for b in stmt_blocks(s) {
            bound_names(b, out, outside);
        }
    }
}

// The names that functions in a block say are of the module
fn global_names(body: &Vec<Stmt>, out: &mut Vec<Sym>) {
    for s in body.iter() {
        match &s.k {
            St::Global(names) => for n in names.iter() {
                add(out, *n);
            },
            St::Def(d) => global_names(&d.body, out),
            St::Class(c) => global_names(&c.body, out),
            _ => {}
        }
        for b in stmt_blocks(s) {
            global_names(b, out);
        }
    }
}

fn has_yield(body: &Vec<Stmt>) -> bool {
    any_in(body, &|e| matches!(e.k, Ex::Yield(_) | Ex::YieldFrom(_)))
}

// Whether a generator expression is an async generator
fn waits(item: &Expr, fors: &Vec<For>) -> bool {
    let test = |e: &Expr| any_expr(e, &|x| matches!(x.k, Ex::Await(_)));
    test(item) || fors.iter().any(|f| f.is_async || f.ifs.iter().any(|c| test(c))) || fors.iter().skip(1).any(|f| test(&f.iter))
}

pub fn is_name(e: &Expr, name: &str) -> bool {
    matches!(&e.k, Ex::Name(n) if n.is(name))
}

// `a.b.c` as text, for expressions that are such a path
pub fn dotted(e: &Expr) -> Option<String> {
    match &e.k {
        Ex::Name(n) => Some(n.text().to_string()),
        Ex::Attr(a, n) => match dotted(a) {
            Some(a) => Some(format!("{}.{}", a, n.text())),
            None => None,
        },
        _ => None,
    }
}

// The methods of `x = property(get, set)` in a class
fn property_parts(c: &Class, v: &Expr) -> Option<(Sym, Option<Sym>)> {
    let (f, args) = match &v.k {
        Ex::Call(f, args) => (f, args),
        _ => return None,
    };
    if !is_name(f, "property") || args.is_empty() || args.len() > 2 {
        return None;
    }
    let mut parts = Vec::new();
    for a in args.iter() {
        let name = match &a.value.k {
            Ex::Name(n) if a.kind == ArgKind::Pos => *n,
            _ => return None,
        };
        let plain = |s: &Stmt| matches!(&s.k, St::Def(d) if d.name == name && d.decorators.is_empty());
        if !c.body.iter().any(plain) {
            return None;
        }
        parts.push(name);
    }
    Some((parts[0], parts.get(1).copied()))
}

impl Gen {
    pub fn new_var(&mut self, name: Sym, unit: usize) -> usize {
        self.vars.push(Var {
            name,
            unit,
            ty: Ty::Bot,
            global: false,
            captured: false,
            shared: false,
            param: false,
            flagged: false,
            sets: 0,
            looped: false,
            first_set: 0,
            firm: false,
            early: false,
            first_use: usize::MAX,
            def: None,
            class: None,
            comp: false,
            sure: false,
            literal: None,
            used: false,
            wanted: false,
        });
        self.vars.len() - 1
    }

    pub fn new_unit(&mut self, kind: UnitKind, def: Rc<Def>, parent: Option<usize>, module: usize) -> usize {
        let yields = self.new_slot(Ty::Bot);
        let name = def.name;
        let qual = match parent {
            Some(p) if self.units[p].kind != UnitKind::Module && !self.says_global(p, name) => format!("{}.<locals>.{}", self.units[p].qual, crate::private::shown(name)),
            _ => crate::private::shown(name).to_string(),
        };
        self.units.push(Unit {
            kind,
            name,
            qual,
            module,
            parent,
            is_gen: false,
            is_agen: false,
            direct: false,
            made: false,
            tidy: false,
            def,
            fors: None,
            item: None,
            expr_id: 0,
            names: HashMap::new(),
            outside: Vec::new(),
            around: Vec::new(),
            params: Vec::new(),
            locals: Vec::new(),
            captures: Vec::new(),
            given: Vec::new(),
            needs: Vec::new(),
            class: None,
            reached: false,
            as_value: false,
            ret: Ty::Bot,
            yields,
            falls: false,
            defaults: Vec::new(),
            value: None,
            uses_g: false,
            calls: Vec::new(),
            recursive: false,
        });
        self.units.len() - 1
    }

    pub fn fresh_scan(&self, unit: usize) -> Scan {
        Scan::new(unit)
    }

    // Scans a module, whose unit exists already.
    pub fn scan_module(&mut self, unit: usize) -> C<()> {
        let def = self.units[unit].def.clone();
        self.scan_unit(unit)?;
        self.find_sure(&def.body);
        Ok(())
    }

    fn scan_unit(&mut self, unit: usize) -> C<()> {
        let def = self.units[unit].def.clone();
        let mut names = Vec::new();
        let mut outside = Vec::new();
        bound_names(&def.body, &mut names, &mut outside);
        if self.units[unit].kind == UnitKind::Module {
            global_names(&def.body, &mut names);
        }
        let fresh = self.fresh_scan(unit);
        let old = std::mem::replace(&mut self.scan, fresh);
        self.scan.first = self.vars.len();
        let is_module = self.units[unit].kind == UnitKind::Module;
        for p in def.params.iter() {
            let v = self.new_var(p.name, unit);
            self.vars[v].param = true;
            self.vars[v].sets = 1;
            self.units[unit].names.insert(p.name, v);
            self.units[unit].params.push(v);
            self.units[unit].locals.push(v);
            self.scan.set.push(true);
        }
        for n in names.iter() {
            if self.units[unit].names.contains_key(n) || (outside.contains(n) && !is_module) {
                continue;
            }
            let v = self.new_var(*n, unit);
            self.vars[v].global = is_module && unit != 0;
            self.units[unit].names.insert(*n, v);
            self.units[unit].locals.push(v);
            self.scan.set.push(false);
        }
        self.units[unit].outside = outside;
        self.units[unit].is_gen = def.is_async || has_yield(&def.body);
        self.units[unit].is_agen = def.is_async && has_yield(&def.body);
        self.scan_block(&def.body)?;
        self.units[unit].falls = !self.scan.dead;
        self.scan = old;
        Ok(())
    }

    // The variable that a name means in the unit that is scanned or compiled
    pub fn lookup(&self, name: Sym) -> Option<usize> {
        let mut i = self.scan.comps.len();
        while i > 0 {
            i -= 1;
            if self.scan.comps[i].0 == name {
                return Some(self.scan.comps[i].1);
            }
        }
        for b in self.scan.bodies.iter().rev() {
            if let Some(v) = b.get(&name) {
                return Some(*v);
            }
        }
        self.lookup_from(self.scan.unit, name)
    }

    fn lookup_from(&self, unit: usize, name: Sym) -> Option<usize> {
        let mut at = Some(unit);
        let mut only_module = false;
        while let Some(u) = at {
            let unit = &self.units[u];
            if !only_module || unit.kind == UnitKind::Module {
                if let Some(v) = unit.names.get(&name) {
                    return Some(*v);
                }
            }
            if unit.outside.contains(&name) && self.is_global_name(u, name) {
                only_module = true;
            }
            if !only_module {
                for (n, v) in unit.around.iter().rev() {
                    if *n == name {
                        return Some(*v);
                    }
                }
            }
            at = unit.parent;
        }
        None
    }

    fn says_global(&self, unit: usize, name: Sym) -> bool {
        self.units[unit].outside.contains(&name) && self.is_global_name(unit, name)
    }

    // Whether a name that a unit takes from outside is one of the module: no function around has it.
    fn is_global_name(&self, unit: usize, name: Sym) -> bool {
        let mut at = self.units[unit].parent;
        while let Some(u) = at {
            if self.units[u].kind == UnitKind::Module {
                return true;
            }
            if self.units[u].names.contains_key(&name) {
                return self.units[unit].def.body.iter().any(|s| matches!(&s.k, St::Global(names) if names.contains(&name)));
            }
            at = self.units[u].parent;
        }
        true
    }

    // Notes that the unit uses a variable, which may be one of a unit around it.
    fn use_var(&mut self, v: usize) {
        self.vars[v].used = true;
        let owner = self.vars[v].unit;
        if owner == self.scan.unit {
            if !self.vars[v].comp && v >= self.scan.first && v - self.scan.first < self.scan.set.len() {
                if !self.scan.set[v - self.scan.first] && !self.scan.dead {
                    self.vars[v].early = true;
                    self.flag_with_captures(v);
                }
            }
            return;
        }
        if self.units[owner].kind == UnitKind::Module && !self.vars[v].comp {
            self.vars[v].global = true;
            return;
        }
        self.vars[v].captured = true;
        if self.position < self.vars[v].first_use {
            self.vars[v].first_use = self.position;
        }
        let mut at = self.scan.unit;
        while at != owner {
            if !self.units[at].captures.contains(&v) {
                self.units[at].captures.push(v);
            }
            match self.units[at].parent {
                Some(p) => at = p,
                None => break,
            }
        }
    }

    fn note_slices(&mut self) {
        if !self.modules[self.units[self.scan.unit].module].library {
            self.has_slices = true;
        }
    }

    fn use_name(&mut self, name: Sym) {
        if name.is("slice") {
            self.note_slices();
        }
        if let Some(v) = self.lookup(name) {
            self.use_var(v);
            // In the body of a class, a name that isn't set yet is one from outside.
            if self.scan.bodies.iter().any(|b| b.contains_key(&name)) {
                if let Some(v) = self.lookup_from(self.scan.unit, name) {
                    self.use_var(v);
                }
            }
        }
    }

    fn set_var_at(&mut self, v: usize) {
        self.position += 1;
        let position = self.position;
        let elsewhere = self.vars[v].unit != self.scan.unit;
        if elsewhere {
            self.use_var(v);
            self.vars[v].sets += 1;
        }
        let looped = self.scan.loops > 0;
        let firm = !elsewhere && self.scan.depth <= 1;
        let var = &mut self.vars[v];
        var.firm = var.firm || firm;
        var.sets += 1;
        if var.sets == 1 {
            var.first_set = position;
        }
        var.looped = var.looped || looped;
        if !elsewhere && !var.comp && v >= self.scan.first && v - self.scan.first < self.scan.set.len() {
            self.scan.set[v - self.scan.first] = true;
        }
    }

    pub fn bind_name(&mut self, name: Sym) {
        if let Some(v) = self.lookup(name) {
            self.set_var_at(v);
        }
    }

    // The variable of the function that `:=` sets, also in a comprehension
    pub fn outer_var(&self, name: Sym) -> Option<usize> {
        match self.lookup_from(self.scan.unit, name) {
            Some(v) => Some(v),
            None => self.lookup(name),
        }
    }

    fn scan_target(&mut self, t: &Expr) -> C<()> {
        match &t.k {
            Ex::Name(n) => self.bind_name(*n),
            Ex::Tuple(items) | Ex::List(items) => {
                for x in items.iter() {
                    self.scan_target(x)?;
                }
            }
            Ex::Star(x) => self.scan_target(x)?,
            _ => {
                if let Ex::Index(on, i) = &t.k {
                    // A module that puts another object in its place
                    if is_name(i, "__name__") && matches!(dotted(on), Some(p) if p.as_str() == "sys.modules") {
                        let m = self.units[self.scan.unit].module;
                        self.modules[m].replaced = true;
                    }
                }
                if let Ex::Attr(on, attr) = &t.k {
                    if let Ex::Name(n) = &on.k {
                        self.late_class_var(*n, *attr);
                    }
                }
                for x in children(t) {
                    self.scan_expr(x)?;
                }
            }
        }
        Ok(())
    }

    fn scan_expr(&mut self, e: &Expr) -> C<()> {
        self.line = e.line;
        match &e.k {
            Ex::Str(s) => {
                let m = self.units[self.scan.unit].module;
                // A name without dots counts only in a module that imports by name.
                let top = !s.is_empty() && s.len() < 100 && !s.starts_with(|c: char| c.is_ascii_digit())
                    && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                // A package of the library may name its own parts, as dbm does.
                let own = !self.modules[m].library || !top && s.strip_prefix(self.modules[m].name.as_str()).is_some_and(|rest| rest.starts_with('.'));
                if (crate::modules::is_module_path(s) || top) && own && self.late_seen.insert((s.to_string(), m)) {
                    self.late_names.push((s.to_string(), m));
                }
                if crate::modules::has_type_params(s) && !self.modules[m].library && !self.text_names.iter().any(|n| n == "typing") {
                    // Code that exec() runs takes them from there.
                    self.text_names.push("typing".to_string());
                }
                if !self.modules[m].library {
                    for name in crate::modules::reads_in(s) {
                        self.text_reads.insert(sym(name));
                    }
                }
                if s.contains("import") && !self.modules[m].library {
                    for name in crate::modules::imports_in(s) {
                        if !self.text_names.contains(&name) {
                            self.text_names.push(name);
                        }
                    }
                }
            }
            Ex::Imag(_) => self.any_complex = true,
            Ex::Name(n) => {
                if n.is("complex") && !self.modules[self.units[self.scan.unit].module].library {
                    self.any_complex = true;
                }
                if n.is("super") || n.is("__class__") {
                    if let Some(c) = self.class_around(self.scan.unit) {
                        let v = self.classes[c].value;
                        self.use_var(v);
                        self.classes[c].needs_value = true;
                    }
                }
                self.use_name(*n);
                if !self.runs_text && crate::calls::runs_text(&n.text()) && self.lookup(*n).is_none() {
                    self.runs_text = true;
                }
            }
            Ex::Lambda(def) => {
                for x in children(e) {
                    self.scan_expr(x)?;
                }
                self.nested(UnitKind::Lambda, def, None)?;
            }
            Ex::Call(f, args) => {
                self.scan_expr(f)?;
                if let Ex::Name(n) = &f.k {
                    let u = self.scan.unit;
                    let looks = match n.text().as_str() {
                        "exec" | "eval" | "locals" => true,
                        "vars" | "dir" => args.is_empty(),
                        _ => false,
                    };
                    if looks && self.units[u].kind != UnitKind::Module && self.lookup(*n).is_none() {
                        let all: Vec<usize> = self.units[u].names.values().copied().collect();
                        for v in all {
                            self.use_var(v);
                        }
                    }
                }
                if let Some((path, _)) = Gen::plain_import(f, args) {
                    for p in crate::modules::prefixes(&path) {
                        self.load_imported(&p)?;
                    }
                } else if !self.modules[self.units[self.scan.unit].module].library {
                    self.note_late(f, args);
                }
                // importlib.resources.files("package") imports the package by its name.
                if let Some(name) = Gen::resource_anchor(f, args) {
                    self.late = true;
                    if !self.late_starts.contains(&name) {
                        self.late_starts.push(name);
                    }
                }
                let folds = self.folds(f, args);
                for a in args.iter() {
                    match &a.value.k {
                        Ex::Comp(CompKind::Gen, item, _, fors) if folds && a.kind == ArgKind::Pos => {
                            self.inline.insert(a.value.id, true);
                            self.scan_comp(a.value.id, item, &None, fors)?;
                        }
                        Ex::Lambda(def) if folds && matches!(a.kind, ArgKind::Kw(n) if n.is("key")) => {
                            self.inline.insert(def.id, true);
                            self.scan_inline(def)?;
                        }
                        _ => self.scan_expr(&a.value)?,
                    }
                }
            }
            Ex::Comp(CompKind::Gen, item, _, fors) => {
                // The first iterable belongs to the scope around.
                self.scan_expr(&fors[0].iter)?;
                self.position += 1;
                let body = Vec::new();
                let def = Rc::new(Def {
                    name: sym("<genexpr>"), line: e.line, id: e.id, params: Vec::new(), returns: None, decorators: Vec::new(), body,
                    is_async: false, types: Vec::new(),
                });
                let parent = self.scan.unit;
                let u = self.new_unit(UnitKind::Gen, def, Some(parent), self.units[parent].module);
                self.units[u].around = self.scan.comps.clone();
                self.units[u].fors = Some(fors.clone());
                self.units[u].item = Some(item.clone());
                let first = self.new_var(sym(".0"), u);
                self.vars[first].param = true;
                self.vars[first].sets = 1;
                self.units[u].params.push(first);
                self.units[u].locals.push(first);
                self.units[u].expr_id = e.id;
                self.units[u].is_gen = true;
                self.units[u].is_agen = waits(item, fors);
                self.units[u].falls = true;
                self.unit_of.insert(e.id, u);
                let mut fresh = self.fresh_scan(u);
                fresh.first = usize::MAX;
                fresh.bodies = self.scan.bodies.clone();
                let old = std::mem::replace(&mut self.scan, fresh);
                self.scan_fors(e.id, fors, false)?;
                self.scan_expr(item)?;
                self.scan = old;
                // What it takes from here may have no value yet.
                for v in self.units[u].captures.clone() {
                    if self.vars[v].unit == parent && !self.vars[v].comp && v >= self.scan.first && v - self.scan.first < self.scan.set.len()
                        && !self.scan.set[v - self.scan.first]
                    {
                        self.flag_with_captures(v);
                    }
                }
            }
            Ex::Comp(_, item, value, fors) => self.scan_comp(e.id, item, value, fors)?,
            Ex::Walrus(n, v) => {
                self.scan_expr(v)?;
                // It sets a variable of the function, also in a comprehension.
                match self.lookup_from(self.scan.unit, *n) {
                    Some(v) => self.set_var_at(v),
                    None => self.bind_name(*n),
                }
            }
            Ex::IfExp(c, a, b) => {
                self.scan_expr(c)?;
                let set = self.scan.set.clone();
                self.scan.depth += 1;
                self.scan_expr(a)?;
                let one = std::mem::replace(&mut self.scan.set, set);
                self.scan_expr(b)?;
                self.scan.depth -= 1;
                meet(&mut self.scan.set, &one);
            }
            Ex::And(items) | Ex::Or(items) => {
                self.scan_expr(&items[0])?;
                let set = self.scan.set.clone();
                self.scan.depth += 1;
                for x in items[1..].iter() {
                    self.scan_expr(x)?;
                }
                self.scan.depth -= 1;
                self.scan.set = set;
            }
            _ => {
                for x in children(e) {
                    self.scan_expr(x)?;
                }
            }
        }
        Ok(())
    }

    // Whether a call takes a generator expression or a key function apart, so that they need no function of their own
    fn folds(&self, f: &Expr, args: &Vec<Arg>) -> bool {
        match &f.k {
            Ex::Name(n) => {
                let text = n.text();
                self.lookup(*n).is_none() && matches!(text.as_str(), "sum" | "any" | "all" | "min" | "max" | "list" | "set" | "dict"
                    | "tuple" | "sorted" | "frozenset")
                    && args.iter().filter(|a| a.kind == ArgKind::Pos).count() <= 2
                    && args.iter().all(|a| !matches!(a.kind, ArgKind::Star | ArgKind::DStar))
            }
            Ex::Attr(_, n) => n.is("join") && args.len() == 1 || n.is("sort") && args.iter().all(|a| {
                matches!(a.kind, ArgKind::Kw(_)) && !self.whole_keys.contains(&(self.module_of_unit(self.scan.unit), a.value.line))
            }),
            _ => false,
        }
    }

    // Whether objects of a class of the program may have the method
    pub fn may_be_method(&self, name: Sym) -> bool {
        self.dyn_defs.iter().any(|(_, c, n)| *n == name && self.is_live(*c))
            || self.classes.iter().any(|c| (c.made || !self.modules[c.module].library) && c.members.iter().any(|(n, _)| *n == name))
    }

    // Whether there may be objects of a class: not of one in the library that nothing reads
    pub fn is_live(&self, class: Option<usize>) -> bool {
        let c = match class {
            Some(c) => c,
            None => return true,
        };
        let live = !self.modules[self.classes[c].module].library || self.classes[c].stated
            || self.class_keys(c).iter().any(|k| self.live_classes.contains(k));
        if !live && !self.thought_dead.borrow().contains(&c) {
            self.thought_dead.borrow_mut().push(c);
        }
        live
    }

    fn module_of_unit(&self, unit: usize) -> String {
        self.modules[self.units[unit].module].name.clone()
    }

    // Starts all over, with a function for the key that is on this line
    pub fn keep_whole<T>(&mut self, line: usize) -> C<T> {
        self.whole_keys.push((self.module_of_unit(self.fun.unit), line));
        self.again = true;
        self.err("a key function that needs to be whole")
    }

    // A function that is used in place: its parameters are variables of the unit around it.
    fn scan_inline(&mut self, def: &Rc<Def>) -> C<()> {
        let depth = self.scan.comps.len();
        let mut own = Vec::new();
        self.scan.loops += 1;
        for p in def.params.iter() {
            let v = self.new_var(p.name, self.scan.unit);
            self.vars[v].comp = true;
            own.push((p.name, v));
            self.scan.comps.push((p.name, v));
            self.set_var_at(v);
        }
        self.comp_vars.insert(def.id, own);
        for s in def.body.iter() {
            if let St::Return(Some(e)) = &s.k {
                self.scan_expr(e)?;
            }
        }
        self.scan.loops -= 1;
        self.scan.comps.truncate(depth);
        Ok(())
    }

    fn scan_comp(&mut self, id: usize, item: &Expr, value: &Option<Box<Expr>>, fors: &Rc<Vec<For>>) -> C<()> {
        let depth = self.scan.comps.len();
        self.scan.loops += 1;
        self.scan.depth += 1;
        // What `:=` sets in it has no value after an empty loop.
        let set = self.scan_fors(id, fors, true)?;
        self.scan_expr(item)?;
        if let Some(v) = value {
            self.scan_expr(v)?;
        }
        self.scan.set = set;
        self.scan.depth -= 1;
        self.scan.loops -= 1;
        self.scan.comps.truncate(depth);
        Ok(())
    }

    // Opens the loops of a comprehension, whose variables are its own. Returns what is set once the first has begun.
    fn scan_fors(&mut self, id: usize, fors: &Rc<Vec<For>>, first: bool) -> C<Vec<bool>> {
        let mut own = Vec::new();
        let mut set = Vec::new();
        let mut i = 0;
        for f in fors.iter() {
            if i > 0 || first {
                self.scan_expr(&f.iter)?;
            }
            if i == 0 {
                set = self.scan.set.clone();
            }
            i += 1;
            let mut names = Vec::new();
            target_names(&f.target, &mut names);
            for n in names {
                let v = match own.iter().find(|(m, _): &&(Sym, usize)| *m == n) {
                    Some((_, v)) => *v,
                    None => {
                        let v = self.new_var(n, self.scan.unit);
                        self.vars[v].comp = true;
                        own.push((n, v));
                        self.scan.comps.push((n, v));
                        v
                    }
                };
                self.scan.loops += 1;
                self.set_var_at(v);
                self.scan.loops -= 1;
            }
            self.scan_target(&f.target)?;
            for c in f.ifs.iter() {
                self.scan_expr(c)?;
            }
        }
        self.comp_vars.insert(id, own);
        Ok(set)
    }

    // The annotations of a program that looks at them are worked out, so that they use names.
    fn scan_hint(&mut self, typ: &Expr) -> C<()> {
        let module = &self.modules[self.units[self.scan.unit].module];
        let (hints, texts) = (module.hints, module.hint_texts);
        // The names in those that are texts are looked up in the module by typing.get_type_hints().
        if texts || hints && any_expr(typ, &|x| matches!(x.k, Ex::Str(_))) {
            let text = crate::written::written(typ);
            for word in text.split(|c: char| c != '_' && !c.is_alphanumeric()) {
                if word.starts_with(|c: char| c == '_' || c.is_alphabetic()) {
                    let is_part = text.contains(&format!(".{}", word));
                    *self.hint_names.entry(sym(word)).or_insert(false) |= is_part;
                }
            }
        }
        if hints { self.scan_expr(typ) } else { Ok(()) }
    }

    // Makes the unit of a function here, and scans it.
    fn nested(&mut self, kind: UnitKind, def: &Rc<Def>, class: Option<usize>) -> C<usize> {
        if let Some(u) = self.unit_of.get(&def.id) {
            return Ok(*u);
        }
        self.position += 1;
        let parent = self.scan.unit;
        let u = self.new_unit(kind, def.clone(), Some(parent), self.units[parent].module);
        self.units[u].around = self.scan.comps.clone();
        self.units[u].class = class;
        self.unit_of.insert(def.id, u);
        // A default that isn't a literal is worked out where the function is defined.
        for typ in def.params.iter().filter_map(|p| p.typ.as_ref()).chain(def.returns.iter()) {
            self.scan_hint(typ)?;
        }
        for p in def.params.iter() {
            let slot = match &p.default {
                Some(d) if !is_literal(d) => Some(self.hidden(&format!("{}%{}", p.name.text(), u))),
                _ => None,
            };
            self.units[u].defaults.push(slot);
        }
        for x in def.types.iter() {
            self.scan_expr(x)?;
        }
        if kind == UnitKind::Def {
            let v = self.hidden(&format!("{}%value{}", def.name.text(), u));
            self.vars[v].ty = Ty::Dyn;
            self.units[u].value = Some(v);
        }
        let unit = self.scan.unit;
        if let Some(c) = class {
            self.units[u].qual = format!("{}.{}", self.classes[c].qual, crate::private::shown(def.name));
        }
        self.scan_unit(u)?;
        self.scan.unit = unit;
        if let Some(copy) = self.copies.get(&def.id).cloned() {
            let t = self.new_unit(kind, copy.clone(), Some(parent), self.units[parent].module);
            self.units[t].around = self.scan.comps.clone();
            self.units[t].class = class;
            self.units[t].defaults = self.units[u].defaults.clone();
            self.units[t].value = self.units[u].value;
            self.units[t].qual = self.units[u].qual.clone();
            self.unit_of.insert(copy.id, t);
            self.typed_of.insert(u, t);
            self.scan_unit(t)?;
            self.scan.unit = unit;
        }
        // What it takes from here may have no value yet.
        for v in self.units[u].captures.clone() {
            if self.vars[v].unit == unit && !self.vars[v].comp && v >= self.scan.first && v - self.scan.first < self.scan.set.len()
                && !self.scan.set[v - self.scan.first]
            {
                self.flag_with_captures(v);
            }
        }
        Ok(u)
    }

    // Notes that a variable may have no value, and so may those that a function it holds takes.
    fn flag_with_captures(&mut self, v: usize) {
        self.vars[v].flagged = true;
        if let Some(u) = self.vars[v].def {
            let owner = self.vars[v].unit;
            for c in self.units[u].captures.clone() {
                if self.vars[c].unit == owner {
                    self.vars[c].flagged = true;
                }
            }
        }
    }

    // A variable of the unit that is scanned which the program can't name
    fn hidden(&mut self, name: &str) -> usize {
        let unit = self.scan.unit;
        let v = self.new_var(sym(name), unit);
        self.vars[v].comp = true;
        self.vars[v].global = self.units[unit].kind == UnitKind::Module;
        self.vars[v].flagged = true;
        self.vars[v].sets = 1;
        self.vars[v].first_set = self.position;
        self.vars[v].looped = self.scan.loops > 0;
        self.vars[v].used = true;
        self.units[unit].locals.push(v);
        v
    }

    // The class that a method, or a function in one, belongs to
    pub fn class_around(&self, unit: usize) -> Option<usize> {
        let mut at = Some(unit);
        while let Some(u) = at {
            if self.units[u].class.is_some() {
                return self.units[u].class;
            }
            at = self.units[u].parent;
        }
        None
    }

    fn scan_block(&mut self, body: &Vec<Stmt>) -> C<()> {
        self.scan.depth += 1;
        for s in body.iter() {
            self.line = s.line;
            self.scan_stmt(s)?;
        }
        self.scan.depth -= 1;
        Ok(())
    }

    // Scans the body of a loop, and returns what is set where a `break` leaves it.
    fn scan_loop(&mut self, body: &Vec<Stmt>) -> C<Option<Vec<bool>>> {
        self.scan.breaks.push(None);
        self.scan.loops += 1;
        self.scan_block(body)?;
        self.scan.loops -= 1;
        Ok(self.scan.breaks.pop().unwrap_or(None))
    }

    fn join_state(&mut self, set: Vec<bool>, dead: bool) {
        if dead {
            return;
        }
        if self.scan.dead {
            self.scan.set = set;
            self.scan.dead = false;
        } else {
            meet(&mut self.scan.set, &set);
        }
    }

    fn scan_stmt(&mut self, s: &Stmt) -> C<()> {
        match &s.k {
            St::Expr(e) if matches!(e.k, Ex::Str(_)) => {}
            St::Expr(e) => self.scan_expr(e)?,
            St::Assign(targets, v) => {
                self.scan_expr(v)?;
                for t in targets.iter() {
                    self.scan_target(t)?;
                }
            }
            St::Annotated(t, typ, v) => {
                if let Some(v) = v {
                    self.scan_expr(v)?;
                    self.scan_target(t)?;
                }
                if self.units[self.scan.unit].kind == UnitKind::Module || !self.scan.bodies.is_empty() {
                    self.scan_hint(typ)?;
                }
            }
            St::Aug(t, _, v) => {
                self.scan_expr(t)?;
                self.scan_expr(v)?;
                self.scan_target(t)?;
            }
            St::If(c, a, b) => {
                match self.static_test(c) {
                    Some(true) => return self.scan_block(a),
                    Some(false) => return self.scan_block(b),
                    None => {}
                }
                self.scan_expr(c)?;
                let (set, dead) = (self.scan.set.clone(), self.scan.dead);
                self.scan_block(a)?;
                let one = (std::mem::replace(&mut self.scan.set, set), self.scan.dead);
                self.scan.dead = dead;
                self.scan_block(b)?;
                self.join_state(one.0, one.1);
            }
            St::While(c, a, b) => {
                let forever = self.static_test(c) == Some(true);
                if self.static_test(c) == Some(false) {
                    return self.scan_block(b);
                }
                self.scan.loops += 1;
                self.scan_expr(c)?;
                self.scan.loops -= 1;
                let (set, dead) = (self.scan.set.clone(), self.scan.dead);
                let left = self.scan_loop(a)?;
                self.scan.set = set;
                self.scan.dead = dead || forever;
                if !forever {
                    self.scan_block(b)?;
                }
                if let Some(left) = left {
                    self.join_state(left, false);
                }
            }
            St::For(t, i, a, b, _) => {
                self.scan_expr(i)?;
                let (set, dead) = (self.scan.set.clone(), self.scan.dead);
                self.scan.loops += 1;
                self.scan_target(t)?;
                self.scan.loops -= 1;
                let left = self.scan_loop(a)?;
                self.scan.set = set;
                self.scan.dead = dead;
                self.scan_block(b)?;
                if let Some(left) = left {
                    self.join_state(left, false);
                }
            }
            St::Def(def) => {
                if def.name.is("__getitem__") || def.name.is("__setitem__") || def.name.is("__delitem__") {
                    self.note_slices();
                }
                for d in def.decorators.iter() {
                    self.scan_expr(d)?;
                }
                for p in def.params.iter() {
                    if let Some(d) = &p.default {
                        self.scan_expr(d)?;
                    }
                }
                let u = self.nested(UnitKind::Def, def, None)?;
                if let Some(v) = self.lookup(def.name) {
                    self.set_var_at(v);
                    self.vars[v].def = if self.vars[v].sets == 1 && def.decorators.is_empty() { Some(u) } else { None };
                }
            }
            St::Class(c) => self.scan_class(c)?,
            St::Return(v) => {
                if let Some(v) = v {
                    self.scan_expr(v)?;
                }
                self.scan.dead = true;
            }
            St::Break => {
                if !self.scan.dead {
                    let set = self.scan.set.clone();
                    if let Some(slot) = self.scan.breaks.last_mut() {
                        match slot {
                            Some(old) => meet(old, &set),
                            None => *slot = Some(set),
                        }
                    }
                }
                self.scan.dead = true;
            }
            St::Continue => self.scan.dead = true,
            St::Pass | St::Global(_) | St::Nonlocal(_) => {}
            St::Try(body, handlers, orelse, last) => {
                let (set, dead) = (self.scan.set.clone(), self.scan.dead);
                self.scan_block(body)?;
                self.scan_block(orelse)?;
                let mut after = std::mem::replace(&mut self.scan.set, set.clone());
                let mut after_dead = std::mem::replace(&mut self.scan.dead, dead);
                for h in handlers.iter() {
                    self.scan.set = set.clone();
                    self.scan.dead = dead;
                    if let Some(t) = &h.typ {
                        self.scan_expr(t)?;
                    }
                    if let Some(n) = h.name {
                        self.bind_name(n);
                    }
                    self.scan_block(&h.body)?;
                    self.join_state(after, after_dead);
                    after = self.scan.set.clone();
                    after_dead = self.scan.dead;
                }
                self.scan.set = set.clone();
                self.scan.dead = dead;
                self.scan_block(last)?;
                let ends = self.scan.dead;
                // After a `finally` only what it sets itself is sure, since the body may have been left early.
                if last.is_empty() {
                    self.scan.set = after;
                }
                self.scan.dead = after_dead || ends;
            }
            St::Raise(a, b) => {
                for x in [a, b] {
                    if let Some(x) = x {
                        self.scan_expr(x)?;
                    }
                }
                self.scan.dead = true;
            }
            St::Assert(a, b) => {
                self.scan_expr(a)?;
                if let Some(b) = b {
                    let set = self.scan.set.clone();
                    self.scan_expr(b)?;
                    self.scan.set = set;
                }
            }
            St::Del(items) => {
                for t in items.iter() {
                    self.scan_del(t)?;
                }
            }
            St::Import(items) => {
                for (path, other) in items.iter() {
                    self.scan_import(path)?;
                    self.bind_name(match other {
                        Some(n) => *n,
                        None => sym(first_part(path)),
                    });
                }
            }
            St::From(dots, path, names) => self.scan_from(*dots, path, names)?,
            St::With(items, body, _) => {
                let (set, dead) = (self.scan.set.clone(), self.scan.dead);
                for (e, t) in items.iter() {
                    self.scan_expr(e)?;
                    if let Some(t) = t {
                        self.scan_target(t)?;
                    }
                }
                self.scan_block(body)?;
                // The manager may swallow an exception, and then the body has set nothing.
                let _ = self.scan.dead;
                self.scan.set = set;
                self.scan.dead = dead;
            }
            St::Match(e, cases) => {
                self.scan_expr(e)?;
                let (set, dead) = (self.scan.set.clone(), self.scan.dead);
                let mut after = set.clone();
                let mut after_dead = dead;
                let mut all = false;
                for c in cases.iter() {
                    self.scan.set = set.clone();
                    self.scan.dead = dead;
                    self.scan_pattern(&c.pattern)?;
                    if let Some(g) = &c.guard {
                        self.scan_expr(g)?;
                    }
                    self.scan_block(&c.body)?;
                    if c.guard.is_none() && matches!(c.pattern, Pattern::Any(_)) && !all {
                        // Nothing falls through after this case.
                        all = true;
                    }
                    self.join_state(after, after_dead);
                    after = self.scan.set.clone();
                    after_dead = self.scan.dead;
                }
                self.scan.set = after;
                self.scan.dead = after_dead;
            }
        }
        Ok(())
    }

    fn scan_pattern(&mut self, p: &Pattern) -> C<()> {
        let mut names = Vec::new();
        pattern_names(p, &mut names);
        self.scan_pattern_values(p)?;
        for n in names {
            // A pattern may bind a name and still fail, so what follows doesn't count on it.
            self.scan.loops += 1;
            self.bind_name(n);
            self.scan.loops -= 1;
        }
        Ok(())
    }

    fn scan_pattern_values(&mut self, p: &Pattern) -> C<()> {
        match p {
            Pattern::Value(e) => self.scan_expr(e)?,
            Pattern::Seq(items) | Pattern::Or(items) => {
                for x in items.iter() {
                    self.scan_pattern_values(x)?;
                }
            }
            Pattern::Map(items, _) => {
                for (k, x) in items.iter() {
                    self.scan_expr(k)?;
                    self.scan_pattern_values(x)?;
                }
            }
            Pattern::Class(c, items, named) => {
                self.scan_expr(c)?;
                for x in items.iter() {
                    self.scan_pattern_values(x)?;
                }
                for (_, x) in named.iter() {
                    self.scan_pattern_values(x)?;
                }
            }
            Pattern::As(x, _) => self.scan_pattern_values(x)?,
            _ => {}
        }
        Ok(())
    }

    // Whether a name of a package is only that of a part which it imported something from
    pub fn is_unset_part(&self, unit: usize, n: Sym) -> bool {
        let u = &self.units[unit];
        u.kind == UnitKind::Module && self.modules[u.module].parts.iter().any(|(p, _)| *p == n) && match u.names.get(&n) {
            Some(v) => self.vars[*v].sets == 0,
            None => true,
        }
    }

    fn scan_del(&mut self, t: &Expr) -> C<()> {
        match &t.k {
            Ex::Name(n) => {
                if self.is_unset_part(self.scan.unit, *n) {
                    return Ok(());
                }
                self.use_name(*n);
                self.bind_name(*n);
                if let Some(v) = self.lookup(*n) {
                    // From here on it has no value.
                    self.vars[v].flagged = true;
                    self.vars[v].sets += 1;
                    if v >= self.scan.first && v - self.scan.first < self.scan.set.len() {
                        self.scan.set[v - self.scan.first] = false;
                    }
                }
            }
            Ex::Tuple(items) | Ex::List(items) => {
                for x in items.iter() {
                    self.scan_del(x)?;
                }
            }
            _ => {
                for x in children(t) {
                    self.scan_expr(x)?;
                }
            }
        }
        Ok(())
    }

    // Classes

    // Whether the objects of a class can be structs, and the class it comes from.
    fn fits_struct(&mut self, c: &Rc<Class>) -> Option<Option<usize>> {
        if self.units[self.scan.unit].kind != UnitKind::Module || self.scan.loops > 0 || !self.scan.bodies.is_empty() {
            return None;
        }
        let module = self.units[self.scan.unit].module;
        if self.plain_modules.contains(&module) {
            return None;
        }
        if self.dynamic_names.contains(&(module, c.name)) {
            return None;
        }
        if self.modules[module].asks_hints && c.body.iter().any(|s| matches!(&s.k, St::Annotated(..))) {
            return None;
        }
        for d in c.decorators.iter() {
            if !self.is_dataclass(d) || self.dynamic_names.contains(&crate::compiler::all_dataclasses()) {
                return None;
            }
        }
        let mut base = None;
        for b in c.bases.iter() {
            if b.kind != ArgKind::Pos || base.is_some() {
                return None;
            }
            match &b.value.k {
                Ex::Name(n) => match self.lookup(*n) {
                    Some(v) => match self.vars[v].class {
                        Some(above) if self.classes[above].fixed && self.vars[v].sets == 1 => base = Some(above),
                        _ => return None,
                    },
                    None if n.is("object") => {}
                    None => return None,
                },
                // Generic[T] adds nothing when the program runs.
                Ex::Index(g, _) if is_name(g, "Generic") || is_name(g, "type%Generic%") => {}
                _ => return None,
            }
        }
        let mut defs: Vec<Sym> = Vec::new();
        for s in c.body.iter() {
            match &s.k {
                St::Pass => {}
                St::Expr(e) if matches!(e.k, Ex::Str(_) | Ex::Ellipsis) => {}
                St::Def(d) => {
                    let name = d.name.text();
                    if matches!(name.as_str(), "__getattr__" | "__getattribute__" | "__setattr__" | "__delattr__" | "__new__" | "__del__"
                        | "__init_subclass__" | "__class_getitem__" | "__set_name__" | "__get__" | "__set__" | "__delete__"
                        | "__prepare__" | "__mro_entries__" | "__instancecheck__" | "__subclasscheck__" | "__dir__" | "__await__"
                        | "__aiter__" | "__class__") {
                        return None;
                    }
                    if d.decorators.len() > 1 {
                        return None;
                    }
                    for x in d.decorators.iter() {
                        let fits = match &x.k {
                            Ex::Name(n) => n.is("staticmethod") || n.is("classmethod") || n.is("property"),
                            Ex::Attr(a, n) => n.is("setter") && matches!(&a.k, Ex::Name(p) if *p == d.name && defs.contains(p)),
                            _ => false,
                        };
                        if !fits {
                            return None;
                        }
                    }
                    if d.is_async || (defs.contains(&d.name) && d.decorators.is_empty()) {
                        return None;
                    }
                    defs.push(d.name);
                }
                St::Assign(targets, v) => {
                    if targets.len() != 1 || !matches!(targets[0].k, Ex::Name(_)) {
                        return None;
                    }
                    if is_name(&targets[0], "__slots__") || property_parts(c, v).is_some() {
                        continue;
                    }
                    let odd = |e: &Expr| matches!(&e.k, Ex::Call(f, _) if matches!(dotted(f), Some(p)
                        if matches!(p.as_str(), "property" | "staticmethod" | "classmethod" | "TypeVar")));
                    if any_expr(v, &odd) && !is_name(&targets[0], "__class_getitem__") || any_expr(v, &|e| matches!(e.k, Ex::Lambda(_) | Ex::Comp(_, _, _, _))) {
                        return None;
                    }
                    // `f = C.f` makes what is a method there one of this class.
                    if any_expr(v, &|e| match &e.k {
                        Ex::Attr(on, name) => match &on.k {
                            Ex::Name(n) => match self.lookup(*n).and_then(|x| self.vars[x].class) {
                                Some(other) if self.classes[other].fixed => {
                                    matches!(self.find_member(other, *name), Some((_, m)) if !matches!(m, Member::Var(_)))
                                }
                                Some(_) => matches!(v.k, Ex::Attr(_, _)),
                                None => false,
                            },
                            _ => false,
                        },
                        _ => false,
                    }) {
                        return None;
                    }
                    // `x = x` takes the one from outside. A list of methods needs them as values.
                    if any_expr(v, &|e| matches!(&e.k, Ex::Name(n) if is_name(&targets[0], &n.text())
                        || defs.contains(n) && !matches!(v.k, Ex::Name(_)))) {
                        return None;
                    }
                }
                // @dataclass refuses such a default.
                St::Annotated(_, _, Some(v)) if !c.decorators.is_empty() && matches!(v.k, Ex::List(_) | Ex::Dict(_) | Ex::Set(_)) => return None,
                St::Annotated(t, _, _) if matches!(t.k, Ex::Name(_)) => {}
                _ => return None,
            }
        }
        Some(base)
    }

    fn is_dataclass(&self, d: &Expr) -> bool {
        let path = match &d.k {
            Ex::Call(f, args) => {
                let known = args.iter().all(|a| matches!(a.kind, ArgKind::Kw(n)
                    if matches!(n.text().as_str(), "eq" | "order" | "frozen" | "slots" | "repr" | "unsafe_hash" | "init"))
                    && matches!(a.value.k, Ex::Bool(_)));
                if !known {
                    return false;
                }
                dotted(f)
            }
            _ => dotted(d),
        };
        matches!(path, Some(p) if p.as_str() == "dataclass" || p.as_str() == "dataclasses.dataclass")
    }

    fn scan_class(&mut self, c: &Rc<Class>) -> C<()> {
        for d in c.decorators.iter() {
            self.scan_expr(d)?;
        }
        for b in c.bases.iter() {
            self.scan_expr(&b.value)?;
        }
        let unit = self.scan.unit;
        let module = self.units[unit].module;
        let fits = self.fits_struct(c);
        let i = self.classes.len();
        let value = self.hidden(&format!("{}%class{}", c.name.text(), i));
        self.vars[value].ty = Ty::Dyn;
        let outer = match self.open_classes.last() {
            Some(o) if self.classes[*o].unit == unit => format!("{}.", self.classes[*o].qual),
            _ if self.units[unit].kind == UnitKind::Module || self.says_global(unit, c.name) => String::new(),
            _ => format!("{}.<locals>.", self.units[unit].qual),
        };
        let mut info = ClassInfo {
            name: c.name,
            qual: format!("{}{}", outer, crate::private::shown(c.name)),
            module,
            def: c.clone(),
            unit,
            fixed: fits.is_some(),
            family: i,
            base: None,
            below: Vec::new(),
            members: Vec::new(),
            names: HashMap::new(),
            value,
            fields: Vec::new(),
            escapes: false,
            needs_value: false,
            as_value: false,
            made: false,
            stated: false,
            mixed: false,
            only: None,
        };
        let fits = match fits {
            Some(None) => Some(self.mixed_base(module, c.name)),
            _ => fits,
        };
        let i = self.classes.len();
        info.family = i;
        if let Some(Some(b)) = fits {
            info.base = Some(b);
            info.family = self.classes[b].family;
            self.classes[b].below.push(i);
        }
        self.classes.push(info);
        self.class_of.insert(c.id, i);
        self.open_classes.push(i);
        if fits.is_some() {
            self.scan_fixed(i, c)?;
        } else {
            for s in c.body.iter() {
                let name = match &s.k {
                    St::Def(d) => Some(d.name),
                    St::Assign(targets, _) => match &targets[0].k {
                        Ex::Name(n) => Some(*n),
                        _ => None,
                    },
                    _ => None,
                };
                match name {
                    Some(n) if crate::classes::is_special(&n.text()) => self.dyn_defs.push((module, Some(i), n)),
                    _ => {}
                }
            }
            self.scan_body(c)?;
        }
        self.open_classes.pop();
        self.position += 1;
        if let Some(v) = self.lookup(c.name) {
            self.set_var_at(v);
            let plain = c.decorators.iter().all(|d| self.is_dataclass(d));
            self.vars[v].class = if self.vars[v].sets == 1 && fits.is_some() && plain { Some(i) } else { None };
        }
        Ok(())
    }

    // The class above a class that the program uses together with others that have no common base
    fn mixed_base(&mut self, module: usize, name: Sym) -> Option<usize> {
        let at = self.unions.iter().position(|u| u.contains(&(module, name)))?;
        if let Some(i) = self.mixed.get(&at) {
            return Some(*i);
        }
        let i = self.classes.len();
        let value = self.hidden(&format!("%mixed{}", i));
        self.vars[value].ty = Ty::Dyn;
        self.classes.push(ClassInfo {
            name: sym("object"),
            qual: "object".to_string(),
            module,
            def: Rc::new(Class { name: sym("object"), line: 0, id: 0, bases: Vec::new(), decorators: Vec::new(), body: Vec::new() }),
            unit: self.scan.unit,
            fixed: true,
            family: i,
            base: None,
            below: Vec::new(),
            members: Vec::new(),
            names: HashMap::new(),
            value,
            fields: Vec::new(),
            escapes: false,
            needs_value: false,
            as_value: false,
            made: false,
            stated: false,
            mixed: true,
            only: None,
        });
        self.mixed.insert(at, i);
        Some(i)
    }

    // The body of a class whose objects are structs
    fn scan_fixed(&mut self, i: usize, c: &Rc<Class>) -> C<()> {
        let mut names = Vec::new();
        // `:=` in the body sets a name of the class too.
        let mut set_by_walrus = Vec::new();
        for s in c.body.iter() {
            match &s.k {
                St::Assign(_, v) if property_parts(c, v).is_some() => {}
                St::Assign(targets, v) => {
                    target_names(&targets[0], &mut names);
                    walrus_names(v, &mut set_by_walrus);
                }
                St::Annotated(t, _, Some(v)) => {
                    target_names(t, &mut names);
                    walrus_names(v, &mut set_by_walrus);
                }
                St::Expr(e) => walrus_names(e, &mut set_by_walrus),
                _ => {}
            }
        }
        for n in set_by_walrus.iter() {
            add(&mut names, *n);
        }
        let data = !c.decorators.is_empty();
        let mut own = HashMap::new();
        for n in names {
            if n.is("__slots__") {
                continue;
            }
            let v = self.new_var(n, self.scan.unit);
            self.vars[v].comp = true;
            self.vars[v].global = true;
            self.vars[v].sets = 2;
            self.vars[v].used = true;
            own.insert(n, v);
        }
        self.classes[i].names = own.clone();
        self.scan.bodies.push(own);
        for s in c.body.iter() {
            self.line = s.line;
            match &s.k {
                St::Def(d) => {
                    for p in d.params.iter() {
                        if let Some(x) = &p.default {
                            self.scan_expr(x)?;
                        }
                    }
                    // Its body doesn't see the names of the class.
                    let bodies = std::mem::replace(&mut self.scan.bodies, Vec::new());
                    let u = self.nested(UnitKind::Def, d, Some(i))?;
                    self.scan.bodies = bodies;
                    let member = match d.decorators.first() {
                        None => Member::Method(u),
                        Some(x) => match &x.k {
                            Ex::Name(n) if n.is("staticmethod") => Member::Static(u),
                            Ex::Name(n) if n.is("classmethod") => Member::ClassMethod(u),
                            Ex::Name(_) => Member::Property(u, None),
                            _ => {
                                let old = self.classes[i].members.iter().position(|(n, _)| *n == d.name);
                                match old {
                                    Some(at) => {
                                        let (_, old) = self.classes[i].members.remove(at);
                                        match old {
                                            Member::Property(get, _) => Member::Property(get, Some(u)),
                                            _ => return self.err("a setter needs a property"),
                                        }
                                    }
                                    None => return self.err("a setter needs a property"),
                                }
                            }
                        },
                    };
                    self.classes[i].members.push((d.name, member));
                }
                St::Assign(targets, v) => {
                    if let Ex::Name(n) = &targets[0].k {
                        if n.is("__slots__") {
                            continue;
                        }
                        if let Some((get, set)) = property_parts(c, v) {
                            let find = |m: Sym| match self.classes[i].members.iter().find(|(x, _)| *x == m) {
                                Some((_, Member::Method(u))) => Some(*u),
                                _ => None,
                            };
                            if let Some(get) = find(get) {
                                let set = match set {
                                    Some(m) => find(m),
                                    None => None,
                                };
                                self.classes[i].members.push((*n, Member::Property(get, set)));
                                continue;
                            }
                        }
                        // `__rmul__ = __mul__` gives a method, or a property, another name.
                        if let Ex::Name(m) = &v.k {
                            let same = self.classes[i].members.iter().find(|(x, _)| x == m).map(|(_, x)| x.clone());
                            if let Some(member @ (Member::Method(_) | Member::Static(_) | Member::ClassMethod(_) | Member::Property(_, _))) = same {
                                self.classes[i].members.push((*n, member));
                                self.scan.bodies.pop();
                                self.classes[i].names.remove(n);
                                let own = self.classes[i].names.clone();
                                self.scan.bodies.push(own);
                                continue;
                            }
                        }
                        self.scan_expr(v)?;
                        self.add_class_var(i, *n);
                    }
                }
                St::Annotated(t, typ, v) => {
                    if let (Ex::Name(n), Some(v)) = (&t.k, v) {
                        self.scan_expr(v)?;
                        self.add_class_var(i, *n);
                    }
                    self.scan_hint(typ)?;
                }
                _ => {}
            }
        }
        for n in set_by_walrus {
            self.add_class_var(i, n);
        }
        self.scan.bodies.pop();
        if data {
            self.add_data_methods(i, c)?;
        }
        Ok(())
    }

    // `C.name = value` after the class gives it a variable that it doesn't have so far.
    fn late_class_var(&mut self, class: Sym, name: Sym) {
        let c = match self.lookup(class) {
            Some(v) => match self.vars[v].class {
                Some(c) if self.classes[c].fixed => c,
                _ => return,
            },
            None => return,
        };
        if crate::classes::is_special(&name.text()) || self.find_member(c, name).is_some() {
            return;
        }
        let v = self.new_var(name, self.classes[c].unit);
        self.vars[v].comp = true;
        self.vars[v].global = true;
        self.vars[v].sets = 2;
        self.vars[v].used = true;
        if self.scan.depth > 1 || self.units[self.scan.unit].kind != UnitKind::Module {
            // It may never get a value, so it has to show whether it has one.
            self.vars[v].ty = Ty::Dyn;
        }
        self.classes[c].members.push((name, Member::Var(v)));
    }

    fn add_class_var(&mut self, i: usize, name: Sym) {
        if let Some(v) = self.classes[i].names.get(&name) {
            let v = *v;
            if !self.classes[i].members.iter().any(|(n, _)| *n == name) {
                self.classes[i].members.push((name, Member::Var(v)));
            }
        }
    }

    // The fields of a dataclass and of those above it: the name, and whether it has a default
    fn data_fields(&self, i: usize) -> Vec<(Sym, usize, usize)> {
        let mut out = match self.classes[i].base {
            Some(b) => self.data_fields(b),
            None => Vec::new(),
        };
        if self.classes[i].def.decorators.is_empty() {
            return out;
        }
        let mut at = 0;
        for s in self.classes[i].def.body.iter() {
            if let St::Annotated(t, typ, _) = &s.k {
                if let Ex::Name(n) = &t.k {
                    let path = match &typ.k {
                        Ex::Index(a, _) => dotted(a),
                        _ => dotted(typ),
                    };
                    let shared = matches!(path, Some(p) if p.as_str() == "ClassVar" || p.as_str() == "typing.ClassVar");
                    if !shared {
                        match out.iter().position(|(m, _, _)| m == n) {
                            Some(old) => out[old] = (*n, i, at),
                            None => out.push((*n, i, at)),
                        }
                    }
                }
            }
            at += 1;
        }
        out
    }

    // Writes the methods that @dataclass adds, as Python code.
    fn add_data_methods(&mut self, i: usize, c: &Rc<Class>) -> C<()> {
        let mut options = Vec::new();
        if let Ex::Call(_, args) = &c.decorators[0].k {
            for a in args.iter() {
                if let (ArgKind::Kw(n), Ex::Bool(b)) = (a.kind, &a.value.k) {
                    options.push((n.text().to_string(), *b));
                }
            }
        }
        let option = |name: &str, default: bool| match options.iter().find(|(n, _)| n.as_str() == name) {
            Some((_, b)) => *b,
            None => default,
        };
        let fields = self.data_fields(i);
        let mut params = String::from("self");
        let mut body = String::new();
        let mut shown = Vec::new();
        let mut compared = Vec::new();
        for (name, owner, at) in fields.iter() {
            let text = name.text().to_string();
            let owner = self.classes[*owner].def.clone();
            let mut default = None;
            let (mut init, mut repr, mut compare) = (true, true, true);
            if let St::Annotated(_, _, Some(v)) = &owner.body[*at].k {
                default = Some(format!("{}.{}", owner.name.text(), text));
                if let Ex::Call(f, args) = &v.k {
                    if matches!(dotted(f), Some(p) if p.as_str() == "field" || p.as_str() == "dataclasses.field") {
                        default = None;
                        for a in args.iter() {
                            let off = matches!(a.value.k, Ex::Bool(false));
                            match a.kind {
                                ArgKind::Kw(n) if n.is("default_factory") => match dotted(&a.value) {
                                    Some(p) => {
                                        params.push_str(&format!(", {}=None", text));
                                        body.push_str(&format!("    self.{} = {}() if {} is None else {}\n", text, p, text, text));
                                        default = Some(String::new());
                                    }
                                    None => return self.err("a default_factory here has to be the name of a function or class"),
                                },
                                ArgKind::Kw(n) if n.is("default") => default = Some(match literal_text(&a.value) {
                                    Some(t) => t,
                                    None => return self.err("a default in field() has to be a literal"),
                                }),
                                ArgKind::Kw(n) if n.is("init") => init = !off,
                                ArgKind::Kw(n) if n.is("repr") => repr = !off,
                                ArgKind::Kw(n) if n.is("compare") => compare = !off,
                                _ => {}
                            }
                        }
                        // The class itself has no such attribute.
                        self.classes[i].members.retain(|(n, _)| n != name);
                    }
                }
            }
            if repr {
                shown.push(text.clone());
            }
            if compare {
                compared.push(text.clone());
            }
            match default {
                Some(d) if d.is_empty() => {}
                Some(d) if init => {
                    params.push_str(&format!(", {}={}", text, d));
                    body.push_str(&format!("    self.{} = {}\n", text, text));
                }
                Some(d) => body.push_str(&format!("    self.{} = {}\n", text, d)),
                None if init => {
                    params.push_str(&format!(", {}", text));
                    body.push_str(&format!("    self.{} = {}\n", text, text));
                }
                None => {}
            }
        }
        let has = |g: &Gen, name: &str| g.classes[i].members.iter().any(|(n, _)| n.is(name));
        if self.find_member(i, sym("__post_init__")).is_some() {
            body.push_str("    self.__post_init__()\n");
        }
        if body.is_empty() {
            body.push_str("    pass\n");
        }
        let mut src = String::new();
        if option("init", true) && !has(self, "__init__") {
            src.push_str(&format!("def __init__({}):\n{}", params, body));
        }
        if option("repr", true) && !has(self, "__repr__") {
            let parts: Vec<String> = shown.iter().map(|f| format!("{}={{self.{}!r}}", f, f)).collect();
            src.push_str(&format!("def __repr__(self):\n    return f\"{}({})\"\n", c.name.text(), parts.join(", ")));
        }
        let tuple = |who: &str| -> String {
            let parts: Vec<String> = compared.iter().map(|f| format!("{}.{}, ", who, f)).collect();
            format!("({})", parts.join(""))
        };
        if option("eq", true) && !has(self, "__eq__") {
            let name = c.name.text();
            src.push_str(&format!(
                "def __eq__(self, other):\n    if not isinstance(other, {}):\n        return NotImplemented\n    return {} == {}\n",
                name, tuple("self"), tuple("other")));
            if (option("frozen", false) || option("unsafe_hash", false)) && !has(self, "__hash__") {
                src.push_str(&format!("def __hash__(self):\n    return hash({})\n", tuple("self")));
            }
        }
        if option("order", false) {
            for (name, op) in [("__lt__", "<"), ("__le__", "<="), ("__gt__", ">"), ("__ge__", ">=")] {
                src.push_str(&format!("def {}(self, other):\n    return {} {} {}\n", name, tuple("self"), op, tuple("other")));
            }
        }
        let (stmts, next) = match crate::parser::parse(&src, self.next_id) {
            Ok(done) => done,
            Err(e) => return self.err(&e),
        };
        self.next_id = next;
        for s in stmts.iter() {
            if let St::Def(d) = &s.k {
                for p in d.params.iter() {
                    if let Some(x) = &p.default {
                        self.scan_expr(x)?;
                    }
                }
                let u = self.nested(UnitKind::Def, d, Some(i))?;
                self.classes[i].members.push((d.name, Member::Method(u)));
                self.added.push((i, u));
            }
        }
        Ok(())
    }

    pub fn find_member(&self, class: usize, name: Sym) -> Option<(usize, Member)> {
        let mut at = Some(class);
        while let Some(c) = at {
            if let Some((_, m)) = self.classes[c].members.iter().find(|(n, _)| *n == name) {
                return Some((c, m.clone()));
            }
            at = self.classes[c].base;
        }
        None
    }

    // The body of a class that is made when the program runs, which runs as part of the function around it
    fn scan_body(&mut self, c: &Rc<Class>) -> C<()> {
        let mut names = Vec::new();
        let mut outside = Vec::new();
        bound_names(&c.body, &mut names, &mut outside);
        let mut own = HashMap::new();
        let i = self.classes.len() - 1;
        for n in names {
            let v = self.new_var(n, self.scan.unit);
            self.vars[v].comp = true;
            self.vars[v].ty = Ty::Dyn;
            own.insert(n, v);
        }
        self.classes[i].names = own.clone();
        self.scan.bodies.push(own);
        self.scan_class_block(&c.body, i)?;
        self.scan.bodies.pop();
        Ok(())
    }

    fn scan_class_block(&mut self, body: &Vec<Stmt>, i: usize) -> C<()> {
        for s in body.iter() {
            self.line = s.line;
            match &s.k {
                St::Def(d) => {
                    for x in d.decorators.iter() {
                        self.scan_expr(x)?;
                    }
                    for p in d.params.iter() {
                        if let Some(x) = &p.default {
                            self.scan_expr(x)?;
                        }
                    }
                    let bodies = std::mem::replace(&mut self.scan.bodies, Vec::new());
                    let u = self.nested(UnitKind::Def, d, Some(i))?;
                    self.scan.bodies = bodies;
                    let _ = u;
                }
                St::If(c, a, b) => {
                    self.scan_expr(c)?;
                    self.scan_class_block(a, i)?;
                    self.scan_class_block(b, i)?;
                }
                St::Class(_) => {
                    self.scan_stmt(s)?;
                }
                _ => {
                    let (set, dead) = (self.scan.set.clone(), self.scan.dead);
                    self.scan_stmt(s)?;
                    if self.scan.set.len() == set.len() {
                        self.scan.dead = dead;
                    }
                }
            }
        }
        Ok(())
    }

    // Once all is scanned: which variables functions share through a cell
    pub fn find_shared(&mut self) {
        if self.has_finalizers() {
            // The variables of the modules live until the program has ended.
            for v in 0..self.vars.len() {
                let unit = self.vars[v].unit;
                if !self.vars[v].comp && self.units[unit].kind == UnitKind::Module && !self.modules[self.units[unit].module].library {
                    self.vars[v].global = true;
                }
            }
        }
        for v in self.vars.iter_mut() {
            if v.captured && !v.global {
                v.shared = v.sets > 1 || v.looped && !v.param || v.first_use <= v.first_set || (v.flagged && !v.param);
            }
            if v.sets != 1 {
                v.def = None;
                v.class = None;
            }
        }
    }

    // Finds the variables of a module that have their value before any function of the program runs.
    fn find_sure(&mut self, body: &Vec<Stmt>) {
        for s in body.iter() {
            let quiet = stmt_exprs(s).iter().all(|e| self.is_quiet(e)) && stmt_blocks(s).is_empty();
            if let St::If(c, a, b) = &s.k {
                if self.static_test(c).is_none() && !(self.is_quiet(c) && self.are_quiet(a) && self.are_quiet(b)) {
                    return;
                }
                if let Some(test) = self.static_test(c) {
                    if !self.are_quiet(if test { a } else { b }) {
                        return;
                    }
                }
                continue;
            }
            match &s.k {
                St::Class(c) => {
                    let fixed = matches!(self.class_of.get(&c.id), Some(i) if self.classes[*i].fixed);
                    if !quiet || !fixed || !c.body.iter().all(|s| stmt_exprs(s).iter().all(|e| self.is_quiet(e))) {
                        return;
                    }
                    if let Some(i) = self.class_of.get(&c.id) {
                        let mut vars: Vec<usize> = Vec::new();
                        for (n, m) in self.classes[*i].members.iter() {
                            // Only those that the class itself gives a value
                            if let (Member::Var(v), true) = (m, self.classes[*i].names.contains_key(n)) {
                                vars.push(*v);
                            }
                        }
                        for v in vars {
                            self.vars[v].sure = true;
                        }
                    }
                }
                St::Import(_) | St::From(_, _, _) => {}
                _ => if !quiet {
                    return;
                },
            }
            let single = match &s.k {
                St::Assign(targets, v) => {
                    for t in targets.iter() {
                        self.mark_sure(t);
                    }
                    if targets.len() == 1 { Some((&targets[0], v)) } else { None }
                }
                St::Annotated(t, _, Some(v)) => {
                    self.mark_sure(t);
                    Some((t, v))
                }
                _ => None,
            };
            if let Some((t, v)) = single {
                if let Ex::Name(n) = &t.k {
                    if let Some(i) = self.lookup_from(self.units.len() - 1, *n) {
                        let _ = i;
                    }
                    let text = match &v.k {
                        Ex::Int(_) | Ex::Float(_) | Ex::Bool(_) => literal_text(v),
                        _ => None,
                    };
                    if let (Some(i), Some(text)) = (self.module_var(*n), text) {
                        if self.vars[i].sets == 1 {
                            self.vars[i].literal = Some(text);
                        }
                    }
                }
            }
        }
    }

    // Whether a class of the program has a `__del__`
    pub fn has_finalizers(&self) -> bool {
        self.dyn_defs.iter().any(|(m, _, n)| !self.modules[*m].library && n.is("__del__"))
    }

    fn module_var(&self, name: Sym) -> Option<usize> {
        self.units[self.scanned_module].names.get(&name).copied()
    }

    fn mark_sure(&mut self, t: &Expr) {
        let mut names = Vec::new();
        target_names(t, &mut names);
        for n in names {
            if let Some(v) = self.module_var(n) {
                self.vars[v].sure = true;
            }
        }
    }

    fn are_quiet(&self, body: &Vec<Stmt>) -> bool {
        body.iter().all(|s| !matches!(s.k, St::Class(_)) && stmt_exprs(s).iter().all(|e| self.is_quiet(e))
            && stmt_blocks(s).iter().all(|b| self.are_quiet(b)))
    }

    // Whether an expression runs no function of the program
    fn is_quiet(&self, e: &Expr) -> bool {
        let loud = |x: &Expr| match &x.k {
            Ex::Call(f, args) => {
                let calls_back = args.iter().any(|a| matches!(a.kind, ArgKind::Kw(_)));
                match &f.k {
                    Ex::Name(n) => self.module_var(*n).is_some() || calls_back || n.is("map") || n.is("filter") || n.is("sorted"),
                    Ex::Attr(a, _) => match &a.k {
                        Ex::Str(_) => false,
                        Ex::Name(m) => !matches!(m.text().as_str(), "math" | "time" | "sys" | "random" | "string"),
                        _ => true,
                    },
                    _ => true,
                }
            }
            Ex::Attr(a, _) => !matches!(a.k, Ex::Name(_)),
            _ => false,
        };
        !any_expr(e, &loud)
    }
}

fn meet(a: &mut Vec<bool>, b: &Vec<bool>) {
    let mut i = 0;
    while i < a.len() && i < b.len() {
        a[i] = a[i] && b[i];
        i += 1;
    }
}

// Whether an expression is a constant that can be written wherever it is needed
pub fn is_literal(e: &Expr) -> bool {
    match &e.k {
        Ex::Int(_) | Ex::Float(_) | Ex::Str(_) | Ex::Bool(_) | Ex::None | Ex::Ellipsis => true,
        Ex::Tuple(items) => items.is_empty(),
        _ => false,
    }
}

// The Python code of a literal
pub fn literal_text(e: &Expr) -> Option<String> {
    match &e.k {
        Ex::Int(i) => Some(format!("{}", i)),
        Ex::Float(x) => Some(if *x == x.floor() && x.abs() < 1e16 { format!("{:.1}", x) } else { format!("{:e}", x) }),
        Ex::Bool(b) => Some((if *b { "True" } else { "False" }).to_string()),
        Ex::None => Some("None".to_string()),
        Ex::Str(s) => {
            let mut out = String::from("\"");
            for c in s.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    c => out.push(c),
                }
            }
            out.push('"');
            Some(out)
        }
        _ => None,
    }
}
