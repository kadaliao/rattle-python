// Works out a type for every variable and function of a program, for the compiler.
//
// Each variable has one type. The types come from how the program uses its variables: the
// analysis goes over the program again and again until it learns nothing new, and then once more
// to check everything. What has no single type, or doesn't exist in compiled programs, is an
// error with its line number.

use crate::ast::*;
use std::rc::Rc;

// The exceptions that a compiled program can raise. Nothing catches them, so they only have a name.
const EXCEPTIONS: [&str; 24] = [
    "ArithmeticError", "AssertionError", "AttributeError", "BufferError", "EOFError", "Exception", "FloatingPointError",
    "ImportError", "IndexError", "KeyError", "LookupError", "MemoryError", "NameError", "NotImplementedError", "OSError",
    "OverflowError", "RecursionError", "ReferenceError", "RuntimeError", "SystemError", "SystemExit", "TypeError",
    "ValueError", "ZeroDivisionError",
];

#[derive(Clone, PartialEq)]
pub enum Ty {
    Unknown,
    Var(usize),
    None,
    Int,
    Float,
    Bool,
    Str,
    List(Box<Ty>),
    Dict(Box<Ty>, Box<Ty>),
    Tuple(Vec<Ty>),
}

pub type C<T> = Result<T, String>;

pub struct Local {
    pub name: String,
    pub ty: Ty,
    pub line: usize,
}

// A function. The first one is the module itself.
pub struct Unit {
    pub def: Rc<FuncDef>,
    pub line: usize,
    pub ret: Ty,
    // The parameters come first.
    pub vars: Vec<Local>,
    pub globals: Vec<String>,
    // The variables that only live inside the `for` loops that set them.
    pub loop_vars: Vec<String>,
    pub reached: bool,
}

pub struct Types {
    pub units: Vec<Unit>,
    pub cur: usize,
    pub line: usize,
    // The variables of the comprehensions, lambdas and loops around the current expression.
    pub scope: Vec<(String, Ty)>,
    imports: Vec<(String, String)>,
    binds: Vec<Option<Ty>>,
    changed: bool,
    strict: bool,
}

// A part of a formatted string: text, or a value with its conversion and its format.
pub enum Piece<'a> {
    Lit(String),
    Value(&'a Expr, char, String),
}

pub fn has(names: &Vec<String>, name: &str) -> bool {
    names.iter().any(|n| n.as_str() == name)
}

pub fn add_name(names: &mut Vec<String>, name: &str) {
    if !has(names, name) {
        names.push(name.to_string());
    }
}

// Walking the syntax tree.

// The names that an expression reads, without those that its comprehensions and lambdas define.
pub fn expr_names(e: &Expr, out: &mut Vec<String>) {
    match e {
        Expr::Name(n) => add_name(out, n),
        Expr::FStr(parts) => {
            for p in parts.iter() {
                if let FPart::Expr(e, _, _) = p {
                    expr_names(e, out);
                }
            }
        }
        Expr::List(items) | Expr::Tuple(items) => {
            for x in items.iter() {
                expr_names(x, out);
            }
        }
        Expr::Dict(pairs) => {
            for (k, v) in pairs.iter() {
                expr_names(k, out);
                expr_names(v, out);
            }
        }
        Expr::BinOp(a, _, b) | Expr::And(a, b) | Expr::Or(a, b) | Expr::Index(a, b) => {
            expr_names(a, out);
            expr_names(b, out);
        }
        Expr::Unary(_, a) | Expr::Not(a) | Expr::Star(a) | Expr::Attr(a, _) => expr_names(a, out),
        Expr::Compare(first, rest) => {
            expr_names(first, out);
            for (_, x) in rest.iter() {
                expr_names(x, out);
            }
        }
        Expr::Call(f, args, kwargs) => {
            expr_names(f, out);
            for x in args.iter() {
                expr_names(x, out);
            }
            for (_, x) in kwargs.iter() {
                expr_names(x, out);
            }
        }
        Expr::Slice(a, lo, hi, step) => {
            expr_names(a, out);
            for part in [lo, hi, step] {
                if let Some(x) = part {
                    expr_names(x, out);
                }
            }
        }
        Expr::Lambda(def) => {
            let mut inner = Vec::new();
            let mut own = Vec::new();
            for s in def.body.iter() {
                stmt_names(s, &mut inner);
            }
            for p in def.params.iter() {
                own.push(p.name.clone());
            }
            leave_out(inner, &own, out);
        }
        Expr::IfExp(c, a, b) => {
            expr_names(c, out);
            expr_names(a, out);
            expr_names(b, out);
        }
        Expr::ListComp(x, comps) => {
            let mut inner = Vec::new();
            expr_names(x, &mut inner);
            comp_names(comps, inner, out);
        }
        Expr::DictComp(k, v, comps) => {
            let mut inner = Vec::new();
            expr_names(k, &mut inner);
            expr_names(v, &mut inner);
            comp_names(comps, inner, out);
        }
        _ => {}
    }
}

fn leave_out(names: Vec<String>, own: &Vec<String>, out: &mut Vec<String>) {
    for n in names {
        if !has(own, &n) {
            add_name(out, &n);
        }
    }
}

fn comp_names(comps: &Vec<Comp>, inner: Vec<String>, out: &mut Vec<String>) {
    let mut inner = inner;
    let mut own = Vec::new();
    for c in comps.iter() {
        target_names(&c.target, &mut own);
        expr_names(&c.iter, &mut inner);
        for x in c.ifs.iter() {
            expr_names(x, &mut inner);
        }
    }
    leave_out(inner, &own, out);
}

// The names that an assignment to a target sets.
pub fn target_names(t: &Expr, out: &mut Vec<String>) {
    match t {
        Expr::Name(n) => add_name(out, n),
        Expr::Tuple(items) | Expr::List(items) => {
            for x in items.iter() {
                target_names(x, out);
            }
        }
        _ => {}
    }
}

// The names that an assignment to a target reads, as in `a[i] = 1`.
fn target_reads(t: &Expr, out: &mut Vec<String>) {
    match t {
        Expr::Name(_) => {}
        Expr::Tuple(items) | Expr::List(items) => {
            for x in items.iter() {
                target_reads(x, out);
            }
        }
        _ => expr_names(t, out),
    }
}

// What a statement itself reads, without the blocks inside it.
pub fn stmt_reads(s: &Stmt, out: &mut Vec<String>) {
    match &s.kind {
        Kind::Expr(e) | Kind::While(e, _, _) | Kind::If(e, _, _) => expr_names(e, out),
        Kind::Assign(targets, v) => {
            expr_names(v, out);
            for t in targets.iter() {
                target_reads(t, out);
            }
        }
        Kind::Annotated(_, _, v) | Kind::Return(v) | Kind::Raise(v) => {
            if let Some(v) = v {
                expr_names(v, out);
            }
        }
        Kind::AugAssign(t, _, v) => {
            expr_names(t, out);
            expr_names(v, out);
        }
        Kind::For(t, iter, _, _) => {
            expr_names(iter, out);
            target_reads(t, out);
        }
        Kind::Assert(c, m) => {
            expr_names(c, out);
            if let Some(m) = m {
                expr_names(m, out);
            }
        }
        Kind::Del(items) => {
            for x in items.iter() {
                expr_names(x, out);
            }
        }
        _ => {}
    }
}

// What a statement itself sets.
pub fn stmt_sets(s: &Stmt, out: &mut Vec<String>) {
    match &s.kind {
        Kind::Assign(targets, _) => {
            for t in targets.iter() {
                target_names(t, out);
            }
        }
        Kind::Annotated(t, _, v) => {
            if v.is_some() {
                target_names(t, out);
            }
        }
        Kind::AugAssign(t, _, _) | Kind::For(t, _, _, _) => target_names(t, out),
        _ => {}
    }
}

pub fn blocks<'a>(s: &'a Stmt, out: &mut Vec<&'a Vec<Stmt>>) {
    match &s.kind {
        Kind::If(_, a, b) | Kind::While(_, a, b) | Kind::For(_, _, a, b) => {
            out.push(a);
            out.push(b);
        }
        _ => {}
    }
}

// All the names in a statement and the blocks inside it.
pub fn stmt_names(s: &Stmt, out: &mut Vec<String>) {
    stmt_reads(s, out);
    stmt_sets(s, out);
    let mut inner = Vec::new();
    blocks(s, &mut inner);
    for b in inner {
        for s in b.iter() {
            stmt_names(s, out);
        }
    }
}

pub fn block_sets(body: &Vec<Stmt>, out: &mut Vec<String>) {
    for s in body.iter() {
        stmt_sets(s, out);
        let mut inner = Vec::new();
        blocks(s, &mut inner);
        for b in inner {
            block_sets(b, out);
        }
    }
}

// Whether a `break` leaves the loop with this body.
pub fn has_break(body: &Vec<Stmt>) -> bool {
    for s in body.iter() {
        match &s.kind {
            Kind::Break => return true,
            Kind::If(_, a, b) => {
                if has_break(a) || has_break(b) {
                    return true;
                }
            }
            Kind::While(_, _, b) | Kind::For(_, _, _, b) => {
                if has_break(b) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

// Finds the loop variables that something outside their loops uses.
fn scan_loops(body: &Vec<Stmt>, inside: &mut Vec<String>, seen: &mut Vec<String>, outer: &mut Vec<String>) {
    for s in body.iter() {
        let mut names = Vec::new();
        stmt_reads(s, &mut names);
        if let Kind::For(target, _, body, orelse) = &s.kind {
            leave_out(names, inside, outer);
            let mut own = Vec::new();
            target_names(target, &mut own);
            for n in own.iter() {
                add_name(seen, n);
                // The inner loop changes the variable of the outer one.
                if has(inside, n) {
                    add_name(outer, n);
                }
            }
            let depth = inside.len();
            for n in own.iter() {
                inside.push(n.clone());
            }
            scan_loops(body, inside, seen, outer);
            inside.truncate(depth);
            scan_loops(orelse, inside, seen, outer);
            continue;
        }
        stmt_sets(s, &mut names);
        leave_out(names, inside, outer);
        let mut inner = Vec::new();
        blocks(s, &mut inner);
        for b in inner {
            scan_loops(b, inside, seen, outer);
        }
    }
}

fn is_main_guard(e: &Expr) -> bool {
    if let Expr::Compare(a, rest) = e {
        if let Expr::Name(n) = &**a {
            if n.as_str() == "__name__" && rest.len() == 1 && rest[0].0.as_str() == "==" {
                if let Expr::Str(s) = &rest[0].1 {
                    return s.as_str() == "__main__";
                }
            }
        }
    }
    false
}

fn returns_value(body: &Vec<Stmt>) -> bool {
    for s in body.iter() {
        if let Kind::Return(Some(e)) = &s.kind {
            if !matches!(e, Expr::None) {
                return true;
            }
        }
        let mut inner = Vec::new();
        blocks(s, &mut inner);
        for b in inner {
            if returns_value(b) {
                return true;
            }
        }
    }
    false
}

fn is_literal(e: &Expr) -> bool {
    match e {
        Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Str(_) => true,
        Expr::Unary(op, x) => op.as_str() == "-" && matches!(**x, Expr::Int(_) | Expr::Float(_)),
        _ => false,
    }
}

// Formats.

// Checks a format such as `>8,.2f` against what the runtime can do with this type.
fn check_spec(spec: &str, ty: &Ty) -> bool {
    let c: Vec<char> = spec.chars().collect();
    let n = c.len();
    if n == 0 {
        return true;
    }
    let mut i = 0;
    let mut aligned = false;
    if n >= 2 && (c[1] == '<' || c[1] == '>' || c[1] == '^') {
        i = 2;
        aligned = true;
    } else if c[0] == '<' || c[0] == '>' || c[0] == '^' {
        i = 1;
        aligned = true;
    }
    let number = matches!(ty, Ty::Int | Ty::Float);
    if i < n && (c[i] == '+' || c[i] == '-') {
        if !number {
            return false;
        }
        i += 1;
    }
    let mut zero = false;
    if i < n && c[i] == '0' {
        zero = true;
        i += 1;
    }
    let digits = i;
    while i < n && c[i].is_ascii_digit() {
        i += 1;
    }
    if i - digits > 6 || (zero && !number) {
        return false;
    }
    let mut comma = false;
    if i < n && c[i] == ',' {
        comma = true;
        i += 1;
        if !number || (zero && !aligned) {
            return false;
        }
    }
    let mut precise = false;
    if i < n && c[i] == '.' {
        precise = true;
        i += 1;
        let digits = i;
        while i < n && c[i].is_ascii_digit() {
            i += 1;
        }
        if i == digits || i - digits > 4 {
            return false;
        }
    }
    let kind = if i < n { c[i] } else { ' ' };
    if i < n {
        i += 1;
    }
    if i != n {
        return false;
    }
    match ty {
        Ty::Int => {
            kind == 'f' || kind == 'F' || kind == '%'
                || (!precise && (kind == ' ' || kind == 'd'))
                || (!precise && !comma && (kind == 'x' || kind == 'X' || kind == 'b' || kind == 'o'))
        }
        Ty::Float => kind == 'f' || kind == 'F' || kind == '%' || (kind == ' ' && !precise),
        Ty::Str => kind == ' ' || kind == 's',
        _ => false,
    }
}

pub fn fstring_pieces(parts: &Vec<FPart>) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    for p in parts.iter() {
        match p {
            FPart::Lit(s) => out.push(Piece::Lit(s.clone())),
            FPart::Expr(e, conv, spec) => out.push(Piece::Value(e, *conv, spec.clone())),
        }
    }
    out
}

impl Types {
    pub fn new(program: Vec<Stmt>) -> C<Types> {
        let mut out = Types {
            units: Vec::new(),
            cur: 0,
            line: 0,
            scope: Vec::new(),
            imports: Vec::new(),
            binds: Vec::new(),
            changed: false,
            strict: false,
        };
        let mut body = Vec::new();
        for s in program {
            let line = s.line;
            match s.kind {
                Kind::If(c, then, orelse) => {
                    if is_main_guard(&c) && orelse.is_empty() {
                        body.extend(then);
                    } else {
                        body.push(Stmt { line, kind: Kind::If(c, then, orelse) });
                    }
                }
                kind => body.push(Stmt { line, kind }),
            }
        }
        let mut defs = Vec::new();
        for s in body.iter() {
            if let Kind::Def(def) = &s.kind {
                defs.push((s.line, def.clone()));
            }
        }
        out.read_imports(&body)?;
        let module =
            FuncDef { name: String::new(), params: Vec::new(), vararg: None, kwarg: None, returns: None, body };
        out.add_unit(0, Rc::new(module))?;
        for (line, def) in defs {
            out.line = line;
            if out.find_function(&def.name).is_some() {
                return out.err(&format!("a second function called '{}' is not supported", def.name));
            }
            if out.units[0].vars.iter().any(|v| v.name == def.name) || has(&out.units[0].loop_vars, &def.name) {
                return out.err(&format!("'{}' is both a function and a variable, which is not supported", def.name));
            }
            out.add_unit(line, def)?;
        }
        out.units[0].reached = true;
        out.solve()?;
        Ok(out)
    }

    pub fn err<T>(&self, msg: &str) -> C<T> {
        Err(format!("line {}: {}", self.line, msg))
    }

    fn read_imports(&mut self, body: &Vec<Stmt>) -> C<()> {
        for s in body.iter() {
            self.line = s.line;
            if let Kind::Import(text) = &s.kind {
                let text = text.replace(",", " , ").replace("(", " ").replace(")", " ");
                let words: Vec<&str> = text.split_whitespace().collect();
                let from = words[0] == "from";
                if words.len() < 2 {
                    return self.err("invalid syntax");
                }
                let mut i = if from { 3 } else { 1 };
                let module = words[1];
                if from && (module == "__future__" || module == "typing") {
                    continue;
                }
                while i < words.len() {
                    let mut name = words[i].to_string();
                    let what = if from { format!("{}.{}", module, name) } else { name.clone() };
                    let owner = if from { module } else { words[i] };
                    if owner != "math" && owner != "time" && owner != "sys" {
                        return self.err(&format!("the module '{}' is not supported in compiled programs", owner));
                    }
                    if i + 2 < words.len() && words[i + 1] == "as" {
                        name = words[i + 2].to_string();
                        i += 2;
                    }
                    self.imports.push((name, what));
                    i += 1;
                    if i < words.len() && words[i] == "," {
                        i += 1;
                    }
                }
            }
            let mut inner = Vec::new();
            blocks(s, &mut inner);
            for b in inner {
                self.read_imports(b)?;
            }
            if let Kind::Def(def) = &s.kind {
                self.read_imports(&def.body)?;
            }
        }
        Ok(())
    }

    fn check_name(&self, name: &str) -> C<()> {
        if name.starts_with("t__") || name.starts_with("has__") || name.starts_with("item__") || !name.is_ascii() {
            return self.err(&format!("the name '{}' is not supported in compiled programs", name));
        }
        Ok(())
    }

    fn add_unit(&mut self, line: usize, def: Rc<FuncDef>) -> C<()> {
        self.line = line;
        let mut vars = Vec::new();
        let mut params = Vec::new();
        self.check_name(&def.name)?;
        if def.vararg.is_some() || def.kwarg.is_some() {
            return self.err("*args and **kwargs are not supported in compiled programs");
        }
        for p in def.params.iter() {
            self.check_name(&p.name)?;
            let ty = self.fresh();
            if let Some(t) = &p.typ {
                let t = self.annotation(t);
                self.join(&ty, &t);
            }
            if let Some(d) = &p.default {
                if !is_literal(d) {
                    return self.err(&format!("the default of '{}' must be a number, a string or a bool", p.name));
                }
            }
            params.push(p.name.clone());
            vars.push(Local { name: p.name.clone(), ty, line });
        }
        let mut globals = Vec::new();
        self.find_globals(&def.body, &mut globals);
        let mut seen = Vec::new();
        let mut outer = Vec::new();
        scan_loops(&def.body, &mut Vec::new(), &mut seen, &mut outer);
        let mut loop_vars = Vec::new();
        for n in seen {
            if !has(&outer, &n) && !has(&globals, &n) && !has(&params, &n) {
                loop_vars.push(n);
            }
        }
        // The module's loop variables are variables of the module when a function reads them.
        if self.units.is_empty() {
            let mut used = Vec::new();
            for s in def.body.iter() {
                if let Kind::Def(f) = &s.kind {
                    for s in f.body.iter() {
                        stmt_names(s, &mut used);
                    }
                }
            }
            loop_vars.retain(|n| !has(&used, n));
        }
        let mut names: Vec<(String, usize)> = Vec::new();
        self.find_locals(&def.body, &mut names)?;
        for (n, line) in names {
            if !has(&globals, &n) && !has(&loop_vars, &n) && !has(&params, &n) {
                let ty = self.fresh();
                vars.push(Local { name: n, ty, line });
            }
        }
        let ret = if returns_value(&def.body) { self.fresh() } else { Ty::None };
        if let Some(t) = &def.returns {
            let t = self.annotation(t);
            if !matches!(t, Ty::None) && !matches!(ret, Ty::None) {
                self.join(&ret, &t);
            }
        }
        self.units.push(Unit { def, line, ret, vars, globals, loop_vars, reached: false });
        Ok(())
    }

    fn find_globals(&self, body: &Vec<Stmt>, out: &mut Vec<String>) {
        for s in body.iter() {
            if let Kind::Global(names) = &s.kind {
                for n in names.iter() {
                    add_name(out, n);
                }
            }
            let mut inner = Vec::new();
            blocks(s, &mut inner);
            for b in inner {
                self.find_globals(b, out);
            }
        }
    }

    // The variables that a block sets, with the line that first does.
    fn find_locals(&mut self, body: &Vec<Stmt>, out: &mut Vec<(String, usize)>) -> C<()> {
        for s in body.iter() {
            self.line = s.line;
            let mut names = Vec::new();
            stmt_sets(s, &mut names);
            if let Kind::Annotated(t, _, _) = &s.kind {
                target_names(t, &mut names);
            }
            for n in names {
                self.check_name(&n)?;
                if !out.iter().any(|x| x.0 == n) {
                    out.push((n, s.line));
                }
            }
            let mut inner = Vec::new();
            blocks(s, &mut inner);
            for b in inner {
                self.find_locals(b, out)?;
            }
        }
        Ok(())
    }

    pub fn find_function(&self, name: &str) -> Option<usize> {
        let mut i = 1;
        while i < self.units.len() {
            if self.units[i].def.name.as_str() == name {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    // The unit of a variable, and its place in it.
    pub fn find_var(&self, name: &str) -> Option<(usize, usize)> {
        let mut unit = self.cur;
        loop {
            let mut i = 0;
            while i < self.units[unit].vars.len() {
                if self.units[unit].vars[i].name.as_str() == name {
                    return Some((unit, i));
                }
                i += 1;
            }
            if unit == 0 {
                return None;
            }
            unit = 0;
        }
    }

    pub fn find_scope(&self, name: &str) -> Option<usize> {
        let mut i = self.scope.len();
        while i > 0 {
            i -= 1;
            if self.scope[i].0.as_str() == name {
                return Some(i);
            }
        }
        None
    }

    fn is_variable(&self, name: &str) -> bool {
        self.find_scope(name).is_some() || self.find_var(name).is_some()
    }

    // The builtin function that a call goes to, such as `len` or `math.sqrt`.
    pub fn builtin_name(&self, f: &Expr) -> Option<String> {
        match f {
            Expr::Name(n) => {
                if self.is_variable(n) || self.find_function(n).is_some() {
                    return None;
                }
                for (name, what) in self.imports.iter() {
                    if name == n {
                        return Some(what.clone());
                    }
                }
                Some(n.clone())
            }
            Expr::Attr(m, f) => {
                if let Expr::Name(m) = &**m {
                    if self.is_variable(m) {
                        return None;
                    }
                    for (name, what) in self.imports.iter() {
                        if name == m && !what.contains(".") {
                            return Some(format!("{}.{}", what, f));
                        }
                    }
                }
                None
            }
            _ => None,
        }
    }

    // Types.

    fn fresh(&mut self) -> Ty {
        self.binds.push(None);
        Ty::Var(self.binds.len() - 1)
    }

    fn shallow(&self, t: &Ty) -> Ty {
        let mut t = t.clone();
        loop {
            let next = match &t {
                Ty::Var(i) => match &self.binds[*i] {
                    Some(b) => b.clone(),
                    None => return t,
                },
                _ => return t,
            };
            t = next;
        }
    }

    pub fn resolve(&self, t: &Ty) -> Ty {
        match self.shallow(t) {
            Ty::List(x) => Ty::List(Box::new(self.resolve(&x))),
            Ty::Dict(k, v) => Ty::Dict(Box::new(self.resolve(&k)), Box::new(self.resolve(&v))),
            Ty::Tuple(items) => Ty::Tuple(items.iter().map(|x| self.resolve(x)).collect()),
            other => other,
        }
    }

    // Gives each unknown part a variable of its own, so that it can be learned later.
    fn with_vars(&mut self, t: &Ty) -> Ty {
        match self.shallow(t) {
            Ty::Unknown => self.fresh(),
            Ty::List(x) => Ty::List(Box::new(self.with_vars(&x))),
            Ty::Dict(k, v) => {
                let k = self.with_vars(&k);
                Ty::Dict(Box::new(k), Box::new(self.with_vars(&v)))
            }
            Ty::Tuple(items) => {
                let mut out = Vec::new();
                for x in items.iter() {
                    out.push(self.with_vars(x));
                }
                Ty::Tuple(out)
            }
            other => other,
        }
    }

    fn occurs(&self, var: usize, t: &Ty) -> bool {
        match self.shallow(t) {
            Ty::Var(i) => i == var,
            Ty::List(x) => self.occurs(var, &x),
            Ty::Dict(k, v) => self.occurs(var, &k) || self.occurs(var, &v),
            Ty::Tuple(items) => items.iter().any(|x| self.occurs(var, x)),
            _ => false,
        }
    }

    fn bind(&mut self, var: usize, t: &Ty) -> bool {
        if self.occurs(var, t) {
            return false;
        }
        let t = self.with_vars(t);
        self.binds[var] = Some(t);
        self.changed = true;
        true
    }

    // Makes two types one, or gives None when they differ.
    fn join(&mut self, a: &Ty, b: &Ty) -> Option<Ty> {
        let a = self.shallow(a);
        let b = self.shallow(b);
        match (&a, &b) {
            (Ty::Unknown, _) => Some(b),
            (_, Ty::Unknown) => Some(a),
            (Ty::Var(x), Ty::Var(y)) => {
                if x == y || self.bind(*x, &b) {
                    return Some(b);
                }
                None
            }
            (Ty::Var(x), _) => if self.bind(*x, &b) { Some(a) } else { None },
            (_, Ty::Var(y)) => if self.bind(*y, &a) { Some(b) } else { None },
            (Ty::List(x), Ty::List(y)) => Some(Ty::List(Box::new(self.join(x, y)?))),
            (Ty::Dict(k, v), Ty::Dict(l, w)) => {
                let k = self.join(k, l)?;
                Some(Ty::Dict(Box::new(k), Box::new(self.join(v, w)?)))
            }
            (Ty::Tuple(x), Ty::Tuple(y)) => {
                if x.len() != y.len() {
                    return None;
                }
                let mut out = Vec::new();
                let mut i = 0;
                while i < x.len() {
                    out.push(self.join(&x[i], &y[i])?);
                    i += 1;
                }
                Some(Ty::Tuple(out))
            }
            _ => if a == b { Some(a) } else { None },
        }
    }

    pub fn show(&self, t: &Ty) -> String {
        match self.shallow(t) {
            Ty::Unknown | Ty::Var(_) => "?".to_string(),
            Ty::None => "None".to_string(),
            Ty::Int => "int".to_string(),
            Ty::Float => "float".to_string(),
            Ty::Bool => "bool".to_string(),
            Ty::Str => "str".to_string(),
            Ty::List(x) => format!("list[{}]", self.show(&x)),
            Ty::Dict(k, v) => format!("dict[{}, {}]", self.show(&k), self.show(&v)),
            Ty::Tuple(items) => {
                let mut out = String::new();
                for x in items.iter() {
                    if !out.is_empty() {
                        out.push_str(", ");
                    }
                    out.push_str(&self.show(x));
                }
                format!("tuple[{}]", out)
            }
        }
    }

    fn hint(&self, a: &Ty, b: &Ty) -> &'static str {
        match (self.shallow(a), self.shallow(b)) {
            (Ty::Int, Ty::Float) | (Ty::Float, Ty::Int) => " (write 0.0 instead of 0 for a float)",
            (Ty::None, _) | (_, Ty::None) => " (None is not supported as a value)",
            _ => "",
        }
    }

    // An annotation. What it doesn't understand tells it nothing.
    fn annotation(&mut self, e: &Expr) -> Ty {
        match e {
            Expr::Name(n) => match n.as_str() {
                "int" => Ty::Int,
                "float" => Ty::Float,
                "bool" => Ty::Bool,
                "str" => Ty::Str,
                "list" | "List" => Ty::List(Box::new(Ty::Unknown)),
                "dict" | "Dict" => Ty::Dict(Box::new(Ty::Unknown), Box::new(Ty::Unknown)),
                _ => Ty::Unknown,
            },
            Expr::None => Ty::None,
            Expr::Index(base, arg) => {
                let name = match &**base {
                    Expr::Name(n) => n.clone(),
                    _ => return Ty::Unknown,
                };
                if name.as_str() == "list" || name.as_str() == "List" {
                    return Ty::List(Box::new(self.annotation(arg)));
                }
                if let Expr::Tuple(items) = &**arg {
                    if items.iter().any(|x| matches!(x, Expr::None)) {
                        return Ty::Unknown;
                    }
                    if (name.as_str() == "dict" || name.as_str() == "Dict") && items.len() == 2 {
                        let k = self.annotation(&items[0]);
                        return Ty::Dict(Box::new(k), Box::new(self.annotation(&items[1])));
                    }
                    if name.as_str() == "tuple" || name.as_str() == "Tuple" {
                        let mut out = Vec::new();
                        for x in items.iter() {
                            out.push(self.annotation(x));
                        }
                        return Ty::Tuple(out);
                    }
                }
                Ty::Unknown
            }
            _ => Ty::Unknown,
        }
    }

    // Going over the program.

    fn pass(&mut self) -> C<()> {
        let mut i = 0;
        while i < self.units.len() {
            if self.units[i].reached {
                self.cur = i;
                let def = self.units[i].def.clone();
                if i > 0 {
                    let mut k = 0;
                    while k < def.params.len() {
                        if let Some(d) = &def.params[k].default {
                            self.line = self.units[i].line;
                            let t = self.infer(d)?;
                            let ty = self.units[i].vars[k].ty.clone();
                            if self.join(&ty, &t).is_none() {
                                return self.err(&format!(
                                    "'{}' is {}, but its default is {}{}",
                                    def.params[k].name, self.show(&ty), self.show(&t), self.hint(&ty, &t)
                                ));
                            }
                        }
                        k += 1;
                    }
                }
                self.block(&def.body)?;
            }
            i += 1;
        }
        Ok(())
    }

    fn settle(&mut self) -> C<()> {
        let mut rounds = 0;
        loop {
            self.changed = false;
            let reached = self.units.iter().filter(|u| u.reached).count();
            self.pass()?;
            if !self.changed && reached == self.units.iter().filter(|u| u.reached).count() {
                return Ok(());
            }
            rounds += 1;
            if rounds > 1000 {
                return Err("the types of this program don't settle".to_string());
            }
        }
    }

    fn solve(&mut self) -> C<()> {
        self.settle()?;
        // A list that nothing is ever put into can have any type.
        let mut i = 0;
        while i < self.units.len() {
            let mut k = 0;
            while k < self.units[i].vars.len() {
                let ty = self.units[i].vars[k].ty.clone();
                self.fill_empty(&ty, false);
                k += 1;
            }
            i += 1;
        }
        self.settle()?;
        self.strict = true;
        self.pass()?;
        let mut i = 0;
        while i < self.units.len() {
            if self.units[i].reached {
                for v in self.units[i].vars.iter() {
                    if matches!(self.shallow(&v.ty), Ty::Var(_) | Ty::Unknown) {
                        self.line = v.line;
                        return self.err(&format!("cannot tell the type of '{}': add an annotation such as {}: int", v.name, v.name));
                    }
                }
                if matches!(self.shallow(&self.units[i].ret), Ty::Var(_)) {
                    self.line = self.units[i].line;
                    return self.err(&format!("cannot tell what {}() returns: add an annotation", self.units[i].def.name));
                }
            }
            i += 1;
        }
        Ok(())
    }

    fn fill_empty(&mut self, t: &Ty, inside: bool) {
        match self.shallow(t) {
            Ty::Var(i) => {
                if inside {
                    self.bind(i, &Ty::Int);
                }
            }
            Ty::List(x) => self.fill_empty(&x, true),
            Ty::Dict(k, v) => {
                self.fill_empty(&k, true);
                self.fill_empty(&v, true);
            }
            _ => {}
        }
    }

    fn block(&mut self, body: &Vec<Stmt>) -> C<()> {
        for s in body.iter() {
            self.line = s.line;
            self.stmt(s)?;
        }
        Ok(())
    }

    fn stmt(&mut self, s: &Stmt) -> C<()> {
        match &s.kind {
            Kind::Expr(e) => {
                self.infer(e)?;
            }
            Kind::Assign(targets, v) => {
                if let Expr::Tuple(names) = &targets[0] {
                    if self.is_map(v) && targets.len() == 1 {
                        let item = self.iter_ty(v)?;
                        for t in names.iter() {
                            self.assign(t, &item)?;
                        }
                        return Ok(());
                    }
                }
                let ty = self.value(v)?;
                for t in targets.iter() {
                    self.assign(t, &ty)?;
                }
            }
            Kind::Annotated(target, typ, v) => {
                let ty = self.annotation(typ);
                self.assign(target, &ty)?;
                if let Some(v) = v {
                    let ty = self.value(v)?;
                    self.assign(target, &ty)?;
                }
            }
            Kind::AugAssign(target, op, v) => {
                let a = self.value(target)?;
                let r = if op.as_str() == "+" && matches!(self.shallow(&a), Ty::List(_)) {
                    let item = self.iter_ty(v)?;
                    self.same(&a, &Ty::List(Box::new(item)), "+=")?
                } else {
                    let b = self.value(v)?;
                    self.binop(op, &a, &b)?
                };
                self.assign(target, &r)?;
            }
            Kind::If(c, a, b) => {
                self.condition(c)?;
                self.block(a)?;
                self.block(b)?;
            }
            Kind::While(c, a, b) => {
                self.condition(c)?;
                self.block(a)?;
                self.block(b)?;
            }
            Kind::For(target, iter, body, orelse) => {
                let item = self.iter_ty(iter)?;
                let depth = self.scope.len();
                self.open_loop(target, &item)?;
                self.block(body)?;
                self.scope.truncate(depth);
                self.block(orelse)?;
            }
            Kind::Return(v) => {
                if self.cur == 0 {
                    return self.err("'return' outside function");
                }
                let ty = match v {
                    Some(v) => self.infer(v)?,
                    None => Ty::None,
                };
                let ret = self.units[self.cur].ret.clone();
                if self.join(&ret, &ty).is_none() {
                    let name = self.units[self.cur].def.name.clone();
                    return self.err(&format!(
                        "{}() returns {} here, but {} elsewhere{}",
                        name, self.show(&ty), self.show(&ret), self.hint(&ret, &ty)
                    ));
                }
            }
            Kind::Assert(c, m) => {
                self.condition(c)?;
                if let Some(m) = m {
                    self.value(m)?;
                }
            }
            Kind::Raise(Some(e)) => {
                let (_, message) = self.exception(e)?;
                if let Some(m) = message {
                    self.value(m)?;
                }
            }
            Kind::Del(items) => {
                for x in items.iter() {
                    match x {
                        Expr::Index(a, i) => {
                            let a = self.value(a)?;
                            let i = self.value(i)?;
                            match self.shallow(&a) {
                                Ty::List(_) => self.same(&Ty::Int, &i, "the index")?,
                                Ty::Dict(k, _) => self.same(&k, &i, "the key")?,
                                Ty::Unknown | Ty::Var(_) => self.unknown("this")?,
                                _ => return self.err("this 'del' is not supported in compiled programs"),
                            };
                        }
                        _ => return self.err("this 'del' is not supported in compiled programs"),
                    }
                }
            }
            Kind::Def(def) => {
                if self.cur != 0 || self.find_function(&def.name).is_none() {
                    return self.err("a function inside another block is not supported in compiled programs");
                }
            }
            Kind::Global(_) => {}
            Kind::Pass | Kind::Break | Kind::Continue | Kind::Import(_) => {}
            Kind::Nonlocal(_) => return self.err("'nonlocal' is not supported in compiled programs"),
            Kind::Class(_, _, _) => return self.err("classes are not supported in compiled programs yet"),
            Kind::Try(_, _, _, _) => return self.err("'try' is not supported in compiled programs yet"),
            Kind::Raise(None) => return self.err("a bare 'raise' is not supported in compiled programs"),
        }
        Ok(())
    }

    // The type and the message of an exception to raise.
    pub fn exception<'a>(&self, e: &'a Expr) -> C<(String, Option<&'a Expr>)> {
        let (name, message) = match e {
            Expr::Name(n) => (n, None),
            Expr::Call(f, args, kwargs) => match &**f {
                Expr::Name(n) => {
                    if args.len() > 1 || !kwargs.is_empty() {
                        return self.err("an exception takes at most one message in compiled programs");
                    }
                    (n, args.first())
                }
                _ => return self.err("this 'raise' is not supported in compiled programs"),
            },
            _ => return self.err("this 'raise' is not supported in compiled programs"),
        };
        if !EXCEPTIONS.iter().any(|x| *x == name.as_str()) {
            return self.err(&format!("the exception '{}' is not defined, or is not supported in compiled programs", name));
        }
        Ok((name.clone(), message))
    }

    // Sets the variables of a `for` loop. Those that only live inside it go in scope.
    pub fn open_loop(&mut self, target: &Expr, item: &Ty) -> C<()> {
        match target {
            Expr::Name(n) if has(&self.units[self.cur].loop_vars, n) => {
                self.scope.push((n.clone(), item.clone()));
                Ok(())
            }
            Expr::Tuple(items) | Expr::List(items) => {
                let parts = self.parts(item, items.len())?;
                let mut i = 0;
                while i < items.len() {
                    self.open_loop(&items[i], &parts[i])?;
                    i += 1;
                }
                Ok(())
            }
            _ => self.assign(target, item),
        }
    }

    // The types that unpacking a value into `n` variables gives.
    pub fn parts(&self, ty: &Ty, n: usize) -> C<Vec<Ty>> {
        match self.shallow(ty) {
            Ty::Tuple(parts) => {
                if parts.len() != n {
                    return self.err(&format!("cannot unpack {} values into {}", parts.len(), n));
                }
                Ok(parts)
            }
            Ty::List(x) => Ok(vec![*x; n]),
            Ty::Unknown | Ty::Var(_) => {
                self.unknown("the value to unpack")?;
                Ok(vec![Ty::Unknown; n])
            }
            other => self.err(&format!("unpacking {} is not supported in compiled programs", self.show(&other))),
        }
    }

    pub fn assign(&mut self, target: &Expr, ty: &Ty) -> C<()> {
        if matches!(self.shallow(ty), Ty::None) {
            return self.err("this is None, which is not supported as a value in compiled programs");
        }
        match target {
            Expr::Name(n) => {
                if let Some(i) = self.find_scope(n) {
                    let old = self.scope[i].1.clone();
                    if self.join(&old, ty).is_none() {
                        return self.err(&format!(
                            "'{}' is {} and {}: a variable has one type in compiled programs{}",
                            n, self.show(&old), self.show(ty), self.hint(&old, ty)
                        ));
                    }
                    return Ok(());
                }
                let (u, i) = match self.find_var(n) {
                    Some(x) => x,
                    None => return self.err(&format!("name '{}' is not defined", n)),
                };
                let old = self.units[u].vars[i].ty.clone();
                if self.join(&old, ty).is_none() {
                    let line = self.units[u].vars[i].line;
                    return self.err(&format!(
                        "'{}' is {} on line {}, but {} here: a variable has one type in compiled programs{}",
                        n, self.show(&old), line, self.show(ty), self.hint(&old, ty)
                    ));
                }
                Ok(())
            }
            Expr::Tuple(items) | Expr::List(items) => {
                let parts = self.parts(ty, items.len())?;
                let mut i = 0;
                while i < items.len() {
                    self.assign(&items[i], &parts[i])?;
                    i += 1;
                }
                Ok(())
            }
            Expr::Index(a, i) => {
                let a = self.value(a)?;
                let i = self.value(i)?;
                match self.shallow(&a) {
                    Ty::List(x) => {
                        self.index(&i)?;
                        self.same(&x, ty, "this list")?;
                    }
                    Ty::Dict(k, v) => {
                        self.same(&k, &i, "the set of keys of this dict")?;
                        self.same(&v, ty, "the values of this dict")?;
                    }
                    Ty::Unknown | Ty::Var(_) => {
                        self.unknown("this")?;
                    }
                    other => return self.err(&format!("'{}' object does not support item assignment", self.show(&other))),
                }
                Ok(())
            }
            Expr::Slice(_, _, _, _) => self.err("assigning to a slice is not supported in compiled programs"),
            _ => self.err("this assignment is not supported in compiled programs"),
        }
    }

    // Joins two types that must be the same.
    fn same(&mut self, a: &Ty, b: &Ty, what: &str) -> C<Ty> {
        match self.join(a, b) {
            Some(t) => Ok(t),
            None => self.err(&format!(
                "{} mixes {} and {}, which is not supported in compiled programs{}",
                what, self.show(a), self.show(b), self.hint(a, b)
            )),
        }
    }

    fn unknown(&self, what: &str) -> C<Ty> {
        if self.strict {
            return self.err(&format!("cannot tell the type of {}: add an annotation", what));
        }
        Ok(Ty::Unknown)
    }

    fn index(&self, t: &Ty) -> C<()> {
        match self.shallow(t) {
            Ty::Int | Ty::Bool | Ty::Unknown | Ty::Var(_) => Ok(()),
            other => self.err(&format!("indices must be integers, not {}", self.show(&other))),
        }
    }

    pub fn condition(&mut self, e: &Expr) -> C<()> {
        match e {
            Expr::And(a, b) | Expr::Or(a, b) => {
                self.condition(a)?;
                self.condition(b)
            }
            Expr::Not(a) => self.condition(a),
            _ => {
                let t = self.value(e)?;
                match self.shallow(&t) {
                    Ty::Tuple(_) => self.err("the truth of a tuple is not supported in compiled programs"),
                    Ty::Unknown | Ty::Var(_) => {
                        self.unknown("this condition")?;
                        Ok(())
                    }
                    _ => Ok(()),
                }
            }
        }
    }

    // The type of an expression whose value is used.
    pub fn value(&mut self, e: &Expr) -> C<Ty> {
        let t = self.infer(e)?;
        if matches!(self.shallow(&t), Ty::None) {
            return self.err("this is None, which is not supported as a value in compiled programs");
        }
        Ok(self.shallow(&t))
    }

    pub fn infer(&mut self, e: &Expr) -> C<Ty> {
        match e {
            Expr::Int(_) => Ok(Ty::Int),
            Expr::Float(_) => Ok(Ty::Float),
            Expr::Bool(_) => Ok(Ty::Bool),
            Expr::Str(_) => Ok(Ty::Str),
            Expr::None => Ok(Ty::None),
            Expr::FStr(parts) => {
                let pieces = fstring_pieces(parts);
                self.check_pieces(&pieces)?;
                Ok(Ty::Str)
            }
            Expr::Name(n) => {
                if let Some(i) = self.find_scope(n) {
                    return Ok(self.scope[i].1.clone());
                }
                if let Some((u, i)) = self.find_var(n) {
                    return Ok(self.units[u].vars[i].ty.clone());
                }
                if n.as_str() == "__name__" {
                    return Ok(Ty::Str);
                }
                if self.find_function(n).is_some() {
                    return self.err(&format!("the function '{}' is not supported as a value in compiled programs", n));
                }
                match self.builtin_name(e) {
                    Some(what) => self.constant(&what),
                    None => self.err(&format!("name '{}' is not defined", n)),
                }
            }
            Expr::Attr(_, name) => match self.builtin_name(e) {
                Some(what) => self.constant(&what),
                None => self.err(&format!("the attribute '{}' is not supported in compiled programs", name)),
            },
            Expr::List(items) => {
                let mut t = Ty::Unknown;
                for x in items.iter() {
                    let x = self.value(x)?;
                    t = self.same(&t, &x, "this list")?;
                }
                Ok(Ty::List(Box::new(t)))
            }
            Expr::Tuple(items) => {
                if items.len() < 2 || items.len() > 4 {
                    return self.err("only tuples of 2, 3 or 4 values are supported in compiled programs");
                }
                let mut out = Vec::new();
                for x in items.iter() {
                    out.push(self.value(x)?);
                }
                Ok(Ty::Tuple(out))
            }
            Expr::Dict(pairs) => {
                let mut kt = Ty::Unknown;
                let mut vt = Ty::Unknown;
                for (k, v) in pairs.iter() {
                    let k = self.value(k)?;
                    kt = self.same(&kt, &k, "the set of keys of this dict")?;
                    let v = self.value(v)?;
                    vt = self.same(&vt, &v, "the values of this dict")?;
                }
                Ok(Ty::Dict(Box::new(kt), Box::new(vt)))
            }
            Expr::BinOp(a, op, b) => {
                if op.as_str() == "%" {
                    if let Expr::Str(f) = &**a {
                        let pieces = self.percent_pieces(f, b)?;
                        self.check_pieces(&pieces)?;
                        return Ok(Ty::Str);
                    }
                }
                let x = self.value(a)?;
                let y = self.value(b)?;
                if op.as_str() == "**" && matches!(x, Ty::Int | Ty::Bool) && is_literal(b) && matches!(**b, Expr::Unary(_, _)) {
                    return Ok(Ty::Float);
                }
                self.binop(op, &x, &y)
            }
            Expr::Unary(op, a) => {
                let t = self.value(a)?;
                match t {
                    Ty::Int | Ty::Bool => Ok(Ty::Int),
                    Ty::Float => if op.as_str() == "~" { self.err("bad operand type for unary ~: 'float'") } else { Ok(Ty::Float) },
                    Ty::Unknown | Ty::Var(_) => self.unknown("this"),
                    other => self.err(&format!("bad operand type for unary {}: '{}'", op, self.show(&other))),
                }
            }
            Expr::Not(a) => {
                self.condition(a)?;
                Ok(Ty::Bool)
            }
            Expr::And(a, b) | Expr::Or(a, b) => {
                let x = self.value(a)?;
                let y = self.value(b)?;
                self.same(&x, &y, "this 'and' or 'or'")
            }
            Expr::Compare(first, rest) => {
                let mut a = self.value(first)?;
                for (op, x) in rest.iter() {
                    let b = if (op.as_str() == "in" || op.as_str() == "not in") && matches!(x, Expr::Tuple(_)) {
                        Ty::List(Box::new(self.iter_ty(x)?))
                    } else {
                        self.value(x)?
                    };
                    self.compare(op, &a, &b)?;
                    a = b;
                }
                Ok(Ty::Bool)
            }
            Expr::IfExp(c, a, b) => {
                self.condition(c)?;
                let x = self.value(a)?;
                let y = self.value(b)?;
                self.same(&x, &y, "this 'if' expression")
            }
            Expr::Index(a, i) => {
                let t = self.value(a)?;
                let it = self.value(i)?;
                match t {
                    Ty::List(x) => {
                        self.index(&it)?;
                        Ok(*x)
                    }
                    Ty::Str => {
                        self.index(&it)?;
                        Ok(Ty::Str)
                    }
                    Ty::Dict(k, v) => {
                        self.same(&k, &it, "the set of keys of this dict")?;
                        Ok(*v)
                    }
                    Ty::Tuple(parts) => {
                        let at = self.tuple_place(i, parts.len())?;
                        Ok(parts[at].clone())
                    }
                    Ty::Unknown | Ty::Var(_) => self.unknown("this"),
                    other => self.err(&format!("'{}' object is not subscriptable", self.show(&other))),
                }
            }
            Expr::Slice(a, lo, hi, step) => {
                let t = self.value(a)?;
                for part in [lo, hi, step] {
                    if let Some(x) = part {
                        let x = self.value(x)?;
                        self.index(&x)?;
                    }
                }
                match t {
                    Ty::List(_) | Ty::Str => Ok(t),
                    Ty::Unknown | Ty::Var(_) => self.unknown("this"),
                    other => self.err(&format!("slicing {} is not supported in compiled programs", self.show(&other))),
                }
            }
            Expr::ListComp(x, comps) => {
                let depth = self.scope.len();
                self.comps(comps)?;
                let t = self.value(x)?;
                self.scope.truncate(depth);
                Ok(Ty::List(Box::new(t)))
            }
            Expr::DictComp(k, v, comps) => {
                let depth = self.scope.len();
                self.comps(comps)?;
                let k = self.value(k)?;
                let v = self.value(v)?;
                self.scope.truncate(depth);
                Ok(Ty::Dict(Box::new(k), Box::new(v)))
            }
            Expr::Call(f, args, kwargs) => self.call(f, args, kwargs),
            Expr::Lambda(_) => self.err("a lambda is only supported as a key= in compiled programs"),
            Expr::Star(_) => self.err("this '*' is not supported in compiled programs"),
        }
    }

    // The place in a tuple that a literal index names.
    pub fn tuple_place(&self, i: &Expr, len: usize) -> C<usize> {
        let at = match i {
            Expr::Int(v) => *v,
            Expr::Unary(op, x) => match &**x {
                Expr::Int(v) if op.as_str() == "-" => len as i64 - *v,
                _ => -1,
            },
            _ => return self.err("the index of a tuple must be a literal in compiled programs"),
        };
        if at < 0 || at >= len as i64 {
            return self.err("tuple index out of range");
        }
        Ok(at as usize)
    }

    fn constant(&self, what: &str) -> C<Ty> {
        match what {
            "math.pi" | "math.e" | "math.tau" | "math.inf" | "math.nan" => Ok(Ty::Float),
            "sys.maxsize" => Ok(Ty::Int),
            _ if what.contains(".") => self.err(&format!("'{}' is not supported as a value in compiled programs", what)),
            _ => self.err(&format!("name '{}' is not defined", what)),
        }
    }

    // Brings the variables of a comprehension in scope.
    fn comps(&mut self, comps: &Vec<Comp>) -> C<()> {
        for c in comps.iter() {
            let item = self.iter_ty(&c.iter)?;
            self.open_comp(&c.target, &item)?;
            for x in c.ifs.iter() {
                self.condition(x)?;
            }
        }
        Ok(())
    }

    pub fn open_comp(&mut self, target: &Expr, item: &Ty) -> C<()> {
        match target {
            Expr::Name(n) => {
                self.check_name(n)?;
                self.scope.push((n.clone(), item.clone()));
                Ok(())
            }
            Expr::Tuple(items) => {
                let parts = self.parts(item, items.len())?;
                let mut i = 0;
                while i < items.len() {
                    self.open_comp(&items[i], &parts[i])?;
                    i += 1;
                }
                Ok(())
            }
            _ => self.err("this loop variable is not supported in compiled programs"),
        }
    }

    pub fn is_map(&self, e: &Expr) -> bool {
        if let Expr::Call(f, _, _) = e {
            if let Some(name) = self.builtin_name(f) {
                return name.as_str() == "map";
            }
        }
        false
    }

    // The type of the items that a loop over this expression gets.
    pub fn iter_ty(&mut self, e: &Expr) -> C<Ty> {
        if let Expr::Call(f, args, kwargs) = e {
            if let Some(name) = self.builtin_name(f) {
                match name.as_str() {
                    "range" => {
                        self.count(&name, args, kwargs, 1, 3)?;
                        for x in args.iter() {
                            let x = self.value(x)?;
                            self.index(&x)?;
                        }
                        return Ok(Ty::Int);
                    }
                    "enumerate" => {
                        if args.is_empty() || args.len() + kwargs.len() > 2 || kwargs.iter().any(|k| k.0.as_str() != "start") {
                            return self.err("this enumerate() is not supported in compiled programs");
                        }
                        let item = self.iter_ty(&args[0])?;
                        for x in args[1..].iter() {
                            let x = self.value(x)?;
                            self.index(&x)?;
                        }
                        for (_, x) in kwargs.iter() {
                            let x = self.value(x)?;
                            self.index(&x)?;
                        }
                        return Ok(Ty::Tuple(vec![Ty::Int, item]));
                    }
                    "zip" => {
                        self.count(&name, args, kwargs, 2, 2)?;
                        let a = self.iter_ty(&args[0])?;
                        let b = self.iter_ty(&args[1])?;
                        return Ok(Ty::Tuple(vec![a, b]));
                    }
                    "reversed" => {
                        self.count(&name, args, kwargs, 1, 1)?;
                        if self.is_range(&args[0]) {
                            return self.iter_ty(&args[0]);
                        }
                        return match self.value(&args[0])? {
                            Ty::List(x) => Ok(*x),
                            Ty::Unknown | Ty::Var(_) => self.unknown("this"),
                            other => self.err(&format!("reversed() of {} is not supported in compiled programs", self.show(&other))),
                        };
                    }
                    "map" => {
                        self.count(&name, args, kwargs, 2, 2)?;
                        let item = self.iter_ty(&args[1])?;
                        return self.apply(&args[0], &item);
                    }
                    _ => {}
                }
            }
            if let Expr::Attr(d, m) = &**f {
                if (m.as_str() == "items" || m.as_str() == "keys" || m.as_str() == "values") && self.builtin_name(f).is_none() {
                    let d = self.value(d)?;
                    return match d {
                        Ty::Dict(k, v) => Ok(if m.as_str() == "items" {
                            Ty::Tuple(vec![*k, *v])
                        } else if m.as_str() == "keys" {
                            *k
                        } else {
                            *v
                        }),
                        Ty::Unknown | Ty::Var(_) => self.unknown("this"),
                        other => self.err(&format!("'{}' object has no attribute '{}'", self.show(&other), m)),
                    };
                }
            }
        }
        if let Expr::Tuple(items) = e {
            let mut t = Ty::Unknown;
            for x in items.iter() {
                let x = self.value(x)?;
                t = self.same(&t, &x, "this tuple")?;
            }
            return Ok(t);
        }
        match self.value(e)? {
            Ty::List(x) => Ok(*x),
            Ty::Str => Ok(Ty::Str),
            Ty::Dict(k, _) => Ok(*k),
            Ty::Unknown | Ty::Var(_) => self.unknown("what this goes over"),
            other => self.err(&format!("going over {} is not supported in compiled programs", self.show(&other))),
        }
    }

    pub fn is_range(&self, e: &Expr) -> bool {
        if let Expr::Call(f, _, _) = e {
            if let Some(name) = self.builtin_name(f) {
                return name.as_str() == "range";
            }
        }
        false
    }

    // The type that a key= function, or the function of a map(), gives for an item.
    pub fn apply(&mut self, f: &Expr, item: &Ty) -> C<Ty> {
        let depth = self.scope.len();
        let t = match f {
            Expr::Lambda(def) => {
                let body = self.lambda_body(def)?;
                self.scope.push((def.params[0].name.clone(), item.clone()));
                self.value(body)?
            }
            Expr::Name(_) | Expr::Attr(_, _) => {
                self.scope.push(("item__".to_string(), item.clone()));
                self.call(f, &vec![Expr::Name("item__".to_string())], &Vec::new())?
            }
            _ => return self.err("this function is not supported in compiled programs"),
        };
        self.scope.truncate(depth);
        if matches!(self.shallow(&t), Ty::None) {
            return self.err("this function returns None, which is not supported as a value in compiled programs");
        }
        Ok(t)
    }

    pub fn lambda_body<'a>(&self, def: &'a FuncDef) -> C<&'a Expr> {
        if def.params.len() == 1 && def.vararg.is_none() && def.kwarg.is_none() && def.params[0].default.is_none() {
            if let Kind::Return(Some(e)) = &def.body[0].kind {
                return Ok(e);
            }
        }
        self.err("only a lambda with one parameter is supported in compiled programs")
    }

    fn compare(&mut self, op: &str, a: &Ty, b: &Ty) -> C<()> {
        let a = self.shallow(a);
        let b = self.shallow(b);
        if op == "is" || op == "is not" {
            return self.err("'is' is not supported in compiled programs");
        }
        if op == "in" || op == "not in" {
            match &b {
                Ty::List(x) => {
                    self.same(x, &a, "this 'in'")?;
                }
                Ty::Dict(k, _) => {
                    self.same(k, &a, "this 'in'")?;
                }
                Ty::Str => {
                    self.same(&Ty::Str, &a, "this 'in'")?;
                }
                Ty::Unknown | Ty::Var(_) => {
                    self.unknown("this")?;
                }
                other => return self.err(&format!("'in' for {} is not supported in compiled programs", self.show(other))),
            }
            return Ok(());
        }
        let number = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Bool);
        if number(&a) && number(&b) {
            return Ok(());
        }
        if matches!(a, Ty::Unknown | Ty::Var(_)) || matches!(b, Ty::Unknown | Ty::Var(_)) {
            if self.strict {
                self.unknown("what this compares")?;
            }
            return Ok(());
        }
        if self.join(&a, &b).is_none() {
            return self.err(&format!("comparing {} with {} is not supported in compiled programs", self.show(&a), self.show(&b)));
        }
        if matches!(a, Ty::Dict(_, _)) && op != "==" && op != "!=" {
            return self.err(&format!("'{}' not supported between dicts", op));
        }
        Ok(())
    }

    pub fn binop(&mut self, op: &str, a: &Ty, b: &Ty) -> C<Ty> {
        let a = self.shallow(a);
        let b = self.shallow(b);
        if matches!(a, Ty::Unknown | Ty::Var(_)) || matches!(b, Ty::Unknown | Ty::Var(_)) {
            if self.strict {
                return self.unknown("an operand here");
            }
            return Ok(if op == "/" { Ty::Float } else { Ty::Unknown });
        }
        let number = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Bool);
        if number(&a) && number(&b) {
            let float = matches!(a, Ty::Float) || matches!(b, Ty::Float);
            match op {
                "/" => return Ok(Ty::Float),
                "+" | "-" | "*" | "//" | "%" | "**" => return Ok(if float { Ty::Float } else { Ty::Int }),
                "&" | "|" | "^" => {
                    if matches!(a, Ty::Bool) && matches!(b, Ty::Bool) {
                        return Ok(Ty::Bool);
                    }
                    if !float {
                        return Ok(Ty::Int);
                    }
                }
                "<<" | ">>" => {
                    if !float {
                        return Ok(Ty::Int);
                    }
                }
                _ => {}
            }
        }
        match (op, &a, &b) {
            ("+", Ty::Str, Ty::Str) | ("*", Ty::Str, Ty::Int) | ("*", Ty::Int, Ty::Str) => return Ok(Ty::Str),
            ("+", Ty::List(_), Ty::List(_)) => return self.same(&a, &b, "this '+'"),
            ("*", Ty::List(_), Ty::Int) => return Ok(a),
            ("*", Ty::Int, Ty::List(_)) => return Ok(b),
            _ => {}
        }
        self.err(&format!("unsupported operand type(s) for {}: '{}' and '{}'", op, self.show(&a), self.show(&b)))
    }

    fn check_pieces(&mut self, pieces: &Vec<Piece<'_>>) -> C<()> {
        for p in pieces.iter() {
            if let Piece::Value(e, conv, spec) = p {
                let mut t = self.value(e)?;
                if matches!(t, Ty::Unknown | Ty::Var(_)) {
                    self.unknown("this value")?;
                    continue;
                }
                if *conv == 'r' || *conv == 's' {
                    t = Ty::Str;
                } else if *conv != ' ' && *conv != 'd' && *conv != 'f' {
                    return self.err(&format!("the conversion '!{}' is not supported in compiled programs", conv));
                }
                if spec.contains("{") || !check_spec(spec, &t) {
                    return self.err(&format!(
                        "the format '{}' is not supported for {} in compiled programs",
                        spec, self.show(&t)
                    ));
                }
            }
        }
        Ok(())
    }

    // The parts of `"..." % args`.
    pub fn percent_pieces<'a>(&self, format: &str, args: &'a Expr) -> C<Vec<Piece<'a>>> {
        let mut values: Vec<&'a Expr> = Vec::new();
        match args {
            Expr::Tuple(items) => {
                for x in items.iter() {
                    values.push(x);
                }
            }
            other => values.push(other),
        }
        let c: Vec<char> = format.chars().collect();
        let mut out = Vec::new();
        let mut text = String::new();
        let mut used = 0;
        let mut i = 0;
        while i < c.len() {
            if c[i] != '%' {
                text.push(c[i]);
                i += 1;
                continue;
            }
            i += 1;
            if i < c.len() && c[i] == '%' {
                text.push('%');
                i += 1;
                continue;
            }
            let mut left = false;
            let mut spec = String::new();
            while i < c.len() && (c[i] == '-' || c[i] == '0' || c[i] == '+') {
                if c[i] == '-' {
                    left = true;
                } else {
                    spec.push(c[i]);
                }
                i += 1;
            }
            while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
                spec.push(c[i]);
                i += 1;
            }
            let kind = if i < c.len() { c[i] } else { ' ' };
            i += 1;
            if used >= values.len() {
                return self.err("not enough arguments for format string");
            }
            let value = values[used];
            used += 1;
            // Unlike in an f-string, `%5s` aligns to the right.
            let align = if left { "<" } else { ">" };
            let zero = spec.starts_with("0") || spec.starts_with("+0");
            if zero && left {
                return self.err("this format is not supported in compiled programs");
            }
            let piece = match kind {
                's' => {
                    if spec.starts_with("+") || zero {
                        return self.err("this format is not supported in compiled programs");
                    }
                    Piece::Value(value, 's', if spec.is_empty() { spec } else { format!("{}{}", align, spec) })
                }
                'd' | 'i' | 'x' => {
                    let spec = if spec.is_empty() || zero { spec } else { format!("{}{}", align, spec) };
                    Piece::Value(value, 'd', format!("{}{}", spec, if kind == 'x' { "x" } else { "d" }))
                }
                'f' => {
                    let spec = if zero { spec } else { format!("{}{}", align, spec) };
                    Piece::Value(value, 'f', format!("{}f", spec))
                }
                'r' => Piece::Value(value, 'r', if spec.is_empty() { spec } else { format!("{}{}", align, spec) }),
                _ => return self.err(&format!("the format '%{}' is not supported in compiled programs", kind)),
            };
            if !text.is_empty() {
                out.push(Piece::Lit(text));
                text = String::new();
            }
            out.push(piece);
        }
        if used < values.len() {
            return self.err("not all arguments converted during string formatting");
        }
        if !text.is_empty() {
            out.push(Piece::Lit(text));
        }
        Ok(out)
    }

    // The parts of `"...".format(args)`.
    pub fn format_pieces<'a>(&self, format: &str, args: &'a Vec<Expr>) -> C<Vec<Piece<'a>>> {
        let c: Vec<char> = format.chars().collect();
        let mut out = Vec::new();
        let mut text = String::new();
        let mut next = 0;
        let mut i = 0;
        while i < c.len() {
            if (c[i] == '{' || c[i] == '}') && i + 1 < c.len() && c[i + 1] == c[i] {
                text.push(c[i]);
                i += 2;
                continue;
            }
            if c[i] != '{' {
                if c[i] == '}' {
                    return self.err("Single '}' encountered in format string");
                }
                text.push(c[i]);
                i += 1;
                continue;
            }
            i += 1;
            let mut field = String::new();
            while i < c.len() && c[i] != '}' && c[i] != ':' {
                field.push(c[i]);
                i += 1;
            }
            let mut spec = String::new();
            if i < c.len() && c[i] == ':' {
                i += 1;
                while i < c.len() && c[i] != '}' {
                    spec.push(c[i]);
                    i += 1;
                }
            }
            if i >= c.len() {
                return self.err("expected '}' before end of string");
            }
            i += 1;
            let at = if field.is_empty() {
                next += 1;
                next - 1
            } else {
                match field.parse::<usize>() {
                    Ok(at) => at,
                    Err(_) => return self.err("only {} and {0} fields are supported in compiled programs"),
                }
            };
            if at >= args.len() {
                return self.err(&format!("Replacement index {} out of range for positional args tuple", at));
            }
            if !text.is_empty() {
                out.push(Piece::Lit(text));
                text = String::new();
            }
            out.push(Piece::Value(&args[at], ' ', spec));
        }
        if !text.is_empty() {
            out.push(Piece::Lit(text));
        }
        Ok(out)
    }

    // Calls.

    fn count(&self, name: &str, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>, from: usize, to: usize) -> C<()> {
        if !kwargs.is_empty() {
            return self.err(&format!("{}() with keyword arguments is not supported in compiled programs", name));
        }
        if args.len() < from || args.len() > to {
            return self.err(&format!("{}() with {} arguments is not supported in compiled programs", name, args.len()));
        }
        Ok(())
    }

    // Which argument each parameter gets: a place in `args`, then in `kwargs`, or None for the default.
    pub fn match_args(&self, f: usize, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>) -> C<Vec<Option<usize>>> {
        let def = &self.units[f].def;
        let name = &def.name;
        if args.len() > def.params.len() {
            return self.err(&format!("{}() takes {} arguments but {} were given", name, def.params.len(), args.len()));
        }
        for (k, _) in kwargs.iter() {
            if !def.params.iter().any(|p| p.name == *k) {
                return self.err(&format!("{}() got an unexpected keyword argument '{}'", name, k));
            }
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i < def.params.len() {
            let p = &def.params[i];
            let mut found = if i < args.len() { Some(i) } else { None };
            let mut k = 0;
            while k < kwargs.len() {
                if kwargs[k].0 == p.name {
                    if found.is_some() {
                        return self.err(&format!("{}() got multiple values for argument '{}'", name, p.name));
                    }
                    found = Some(args.len() + k);
                }
                k += 1;
            }
            if found.is_none() && p.default.is_none() {
                return self.err(&format!("{}() missing the argument '{}'", name, p.name));
            }
            out.push(found);
            i += 1;
        }
        Ok(out)
    }

    fn call(&mut self, f: &Expr, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>) -> C<Ty> {
        if let Expr::Name(n) = f {
            if self.is_variable(n) {
                return self.err(&format!("calling the variable '{}' is not supported in compiled programs", n));
            }
            if let Some(i) = self.find_function(n) {
                let places = self.match_args(i, args, kwargs)?;
                self.units[i].reached = true;
                let mut k = 0;
                while k < places.len() {
                    if let Some(at) = places[k] {
                        let arg = if at < args.len() { &args[at] } else { &kwargs[at - args.len()].1 };
                        let t = self.value(arg)?;
                        let p = self.units[i].vars[k].ty.clone();
                        if self.join(&p, &t).is_none() {
                            return self.err(&format!(
                                "{}() gets {} for '{}' here, but {} elsewhere{}",
                                n, self.show(&t), self.units[i].vars[k].name, self.show(&p), self.hint(&p, &t)
                            ));
                        }
                    }
                    k += 1;
                }
                return Ok(self.units[i].ret.clone());
            }
        }
        if let Some(name) = self.builtin_name(f) {
            return self.builtin(&name, args, kwargs);
        }
        if let Expr::Attr(obj, name) = f {
            if let Expr::Str(s) = &**obj {
                if name.as_str() == "format" && kwargs.is_empty() {
                    let pieces = self.format_pieces(s, args)?;
                    self.check_pieces(&pieces)?;
                    return Ok(Ty::Str);
                }
            }
            let t = self.value(obj)?;
            return self.method(&t, name, args, kwargs);
        }
        self.err("this call is not supported in compiled programs")
    }

    // key= and reverse=
    fn sort_options(&mut self, item: &Ty, kwargs: &Vec<(String, Expr)>) -> C<()> {
        for (k, v) in kwargs.iter() {
            if k.as_str() == "key" {
                self.apply(v, item)?;
            } else if k.as_str() == "reverse" {
                self.condition(v)?;
            } else {
                return self.err(&format!("'{}' is an invalid keyword argument for sort()", k));
            }
        }
        Ok(())
    }

    // The type of a number, or of what takes numbers of any type.
    fn number(&mut self, name: &str, e: &Expr) -> C<Ty> {
        match self.value(e)? {
            Ty::Int | Ty::Bool => Ok(Ty::Int),
            Ty::Float => Ok(Ty::Float),
            Ty::Unknown | Ty::Var(_) => self.unknown("this"),
            other => self.err(&format!("{}() of {} is not supported in compiled programs", name, self.show(&other))),
        }
    }

    fn whole(&mut self, name: &str, e: &Expr) -> C<()> {
        if matches!(self.number(name, e)?, Ty::Float) {
            return self.err(&format!("{}() needs an int here", name));
        }
        Ok(())
    }

    fn builtin(&mut self, name: &str, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>) -> C<Ty> {
        match name {
            "print" => {
                for x in args.iter() {
                    let t = match x {
                        Expr::Star(x) => self.iter_ty(x)?,
                        _ => self.value(x)?,
                    };
                    if matches!(self.shallow(&t), Ty::Unknown | Ty::Var(_)) {
                        self.unknown("this")?;
                    }
                }
                for (k, v) in kwargs.iter() {
                    if (k.as_str() != "sep" && k.as_str() != "end") || !matches!(v, Expr::Str(_)) {
                        return self.err("print() only supports sep= and end=, with literal strings, in compiled programs");
                    }
                }
                Ok(Ty::None)
            }
            "len" => {
                self.count(name, args, kwargs, 1, 1)?;
                match self.value(&args[0])? {
                    Ty::List(_) | Ty::Str | Ty::Dict(_, _) => Ok(Ty::Int),
                    Ty::Unknown | Ty::Var(_) => {
                        self.unknown("this")?;
                        Ok(Ty::Int)
                    }
                    other => self.err(&format!("len() of {} is not supported in compiled programs", self.show(&other))),
                }
            }
            "int" | "float" | "str" | "bool" | "repr" => {
                self.count(name, args, kwargs, 1, 1)?;
                if name == "bool" {
                    self.condition(&args[0])?;
                    return Ok(Ty::Bool);
                }
                let t = self.value(&args[0])?;
                if matches!(t, Ty::Unknown | Ty::Var(_)) {
                    self.unknown("this")?;
                }
                if name == "str" || name == "repr" {
                    return Ok(Ty::Str);
                }
                if matches!(t, Ty::List(_) | Ty::Dict(_, _) | Ty::Tuple(_)) {
                    return self.err(&format!("{}() argument must be a string or a number, not '{}'", name, self.show(&t)));
                }
                Ok(if name == "int" { Ty::Int } else { Ty::Float })
            }
            "abs" => {
                self.count(name, args, kwargs, 1, 1)?;
                self.number(name, &args[0])
            }
            "min" | "max" => {
                if args.is_empty() {
                    return self.err(&format!("{}() expected at least 1 argument, got 0", name));
                }
                if args.len() > 1 {
                    if !kwargs.is_empty() {
                        return self.err(&format!("{}() of several values with a key= is not supported in compiled programs", name));
                    }
                    let mut t = Ty::Unknown;
                    for x in args.iter() {
                        let x = self.value(x)?;
                        t = self.same(&t, &x, &format!("{}()", name))?;
                    }
                    return Ok(t);
                }
                let item = self.iter_ty(&args[0])?;
                for (k, v) in kwargs.iter() {
                    if k.as_str() != "key" {
                        return self.err(&format!("{}() with {}= is not supported in compiled programs", name, k));
                    }
                    self.apply(v, &item)?;
                }
                Ok(item)
            }
            "sum" => {
                self.count(name, args, kwargs, 1, 2)?;
                let item = self.iter_ty(&args[0])?;
                let item = match self.shallow(&item) {
                    Ty::Int | Ty::Bool => Ty::Int,
                    Ty::Float => Ty::Float,
                    Ty::Unknown | Ty::Var(_) => return self.unknown("what this adds"),
                    other => return self.err(&format!("sum() of {} is not supported in compiled programs", self.show(&other))),
                };
                if args.len() == 2 {
                    let from = self.number(name, &args[1])?;
                    if !matches!(args[1], Expr::Int(0)) {
                        self.same(&item, &from, "this sum()")?;
                    }
                }
                Ok(item)
            }
            "any" | "all" => {
                self.count(name, args, kwargs, 1, 1)?;
                self.iter_ty(&args[0])?;
                Ok(Ty::Bool)
            }
            "sorted" => {
                if args.len() != 1 {
                    return self.err("sorted() expected 1 argument");
                }
                let item = self.iter_ty(&args[0])?;
                self.sort_options(&item, kwargs)?;
                Ok(Ty::List(Box::new(item)))
            }
            "list" => {
                self.count(name, args, kwargs, 0, 1)?;
                let item = if args.is_empty() { Ty::Unknown } else { self.iter_ty(&args[0])? };
                Ok(Ty::List(Box::new(item)))
            }
            "dict" => {
                self.count(name, args, kwargs, 0, 0)?;
                Ok(Ty::Dict(Box::new(Ty::Unknown), Box::new(Ty::Unknown)))
            }
            "round" => {
                self.count(name, args, kwargs, 1, 2)?;
                let t = self.number(name, &args[0])?;
                if args.len() == 1 {
                    return Ok(Ty::Int);
                }
                self.whole(name, &args[1])?;
                if matches!(t, Ty::Int) {
                    return self.err("round() of an int to a number of digits is not supported in compiled programs");
                }
                Ok(t)
            }
            "divmod" => {
                self.count(name, args, kwargs, 2, 2)?;
                let a = self.value(&args[0])?;
                let b = self.value(&args[1])?;
                let t = self.binop("%", &a, &b)?;
                Ok(Ty::Tuple(vec![t.clone(), t]))
            }
            "pow" => {
                self.count(name, args, kwargs, 2, 3)?;
                if args.len() == 3 {
                    for x in args.iter() {
                        self.whole(name, x)?;
                    }
                    return Ok(Ty::Int);
                }
                let a = self.value(&args[0])?;
                let b = self.value(&args[1])?;
                self.binop("**", &a, &b)
            }
            "ord" => {
                self.count(name, args, kwargs, 1, 1)?;
                let t = self.value(&args[0])?;
                self.same(&Ty::Str, &t, "ord()")?;
                Ok(Ty::Int)
            }
            "chr" => {
                self.count(name, args, kwargs, 1, 1)?;
                self.whole(name, &args[0])?;
                Ok(Ty::Str)
            }
            "input" => {
                self.count(name, args, kwargs, 0, 1)?;
                for x in args.iter() {
                    self.value(x)?;
                }
                Ok(Ty::Str)
            }
            "math.sqrt" | "math.exp" | "math.sin" | "math.cos" | "math.tan" | "math.atan" | "math.log2" | "math.log10"
            | "math.fabs" => {
                self.count(name, args, kwargs, 1, 1)?;
                self.number(name, &args[0])?;
                Ok(Ty::Float)
            }
            "math.log" | "math.pow" | "math.atan2" | "math.hypot" => {
                self.count(name, args, kwargs, if name == "math.log" { 1 } else { 2 }, 2)?;
                for x in args.iter() {
                    self.number(name, x)?;
                }
                Ok(Ty::Float)
            }
            "math.floor" | "math.ceil" | "math.trunc" => {
                self.count(name, args, kwargs, 1, 1)?;
                self.number(name, &args[0])?;
                Ok(Ty::Int)
            }
            "math.gcd" | "math.isqrt" | "math.factorial" => {
                let n = if name == "math.gcd" { 2 } else { 1 };
                self.count(name, args, kwargs, n, n)?;
                for x in args.iter() {
                    self.whole(name, x)?;
                }
                Ok(Ty::Int)
            }
            "time.time" | "time.perf_counter" | "time.monotonic" => {
                self.count(name, args, kwargs, 0, 0)?;
                Ok(Ty::Float)
            }
            "sys.setrecursionlimit" => {
                self.count(name, args, kwargs, 1, 1)?;
                self.whole(name, &args[0])?;
                Ok(Ty::None)
            }
            "sys.exit" | "exit" | "quit" => {
                self.count(name, args, kwargs, 0, 1)?;
                for x in args.iter() {
                    self.value(x)?;
                }
                Ok(Ty::None)
            }
            "range" | "enumerate" | "zip" | "reversed" | "map" => {
                self.err(&format!("{}() is only supported in a loop, or inside list(), sum() and the like, in compiled programs", name))
            }
            _ => self.err(&format!("'{}' is not defined, or is not supported in compiled programs", name)),
        }
    }

    fn method(&mut self, t: &Ty, name: &str, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>) -> C<Ty> {
        if name != "sort" && !kwargs.is_empty() {
            return self.err(&format!("{}() with keyword arguments is not supported in compiled programs", name));
        }
        let n = args.len();
        match t {
            Ty::List(x) => {
                if name == "sort" && n == 0 {
                    self.sort_options(x, kwargs)?;
                    return Ok(Ty::None);
                }
                if name == "extend" && n == 1 {
                    let item = self.iter_ty(&args[0])?;
                    self.same(x, &item, "this list")?;
                    return Ok(Ty::None);
                }
                let mut types = Vec::new();
                for a in args.iter() {
                    types.push(self.value(a)?);
                }
                match (name, n) {
                    ("append", 1) | ("remove", 1) => {
                        self.same(x, &types[0], "this list")?;
                        Ok(Ty::None)
                    }
                    ("insert", 2) => {
                        self.index(&types[0])?;
                        self.same(x, &types[1], "this list")?;
                        Ok(Ty::None)
                    }
                    ("pop", 0) => Ok((**x).clone()),
                    ("pop", 1) => {
                        self.index(&types[0])?;
                        Ok((**x).clone())
                    }
                    ("index", 1) | ("count", 1) => {
                        self.same(x, &types[0], "this list")?;
                        Ok(Ty::Int)
                    }
                    ("reverse", 0) | ("clear", 0) => Ok(Ty::None),
                    ("copy", 0) => Ok(t.clone()),
                    _ => self.err(&format!("this list method is not supported in compiled programs: {}()", name)),
                }
            }
            Ty::Str => {
                if name == "join" && n == 1 {
                    let item = self.iter_ty(&args[0])?;
                    self.same(&Ty::Str, &item, "join()")?;
                    return Ok(Ty::Str);
                }
                let mut types = Vec::new();
                for a in args.iter() {
                    types.push(self.value(a)?);
                }
                match (name, n) {
                    ("upper", 0) | ("lower", 0) | ("strip", 0) | ("lstrip", 0) | ("rstrip", 0) => Ok(Ty::Str),
                    ("strip", 1) | ("lstrip", 1) | ("rstrip", 1) => {
                        self.same(&Ty::Str, &types[0], name)?;
                        Ok(Ty::Str)
                    }
                    ("split", 0) => Ok(Ty::List(Box::new(Ty::Str))),
                    ("split", 1) => {
                        self.same(&Ty::Str, &types[0], name)?;
                        Ok(Ty::List(Box::new(Ty::Str)))
                    }
                    ("startswith", 1) | ("endswith", 1) => {
                        self.same(&Ty::Str, &types[0], name)?;
                        Ok(Ty::Bool)
                    }
                    ("find", 1) | ("count", 1) => {
                        self.same(&Ty::Str, &types[0], name)?;
                        Ok(Ty::Int)
                    }
                    ("replace", 2) => {
                        self.same(&Ty::Str, &types[0], name)?;
                        self.same(&Ty::Str, &types[1], name)?;
                        Ok(Ty::Str)
                    }
                    ("isdigit", 0) | ("isalpha", 0) | ("isalnum", 0) | ("isspace", 0) | ("isupper", 0) | ("islower", 0) => {
                        Ok(Ty::Bool)
                    }
                    ("ljust", 1) | ("rjust", 1) | ("center", 1) | ("zfill", 1) => {
                        self.index(&types[0])?;
                        Ok(Ty::Str)
                    }
                    ("ljust", 2) | ("rjust", 2) | ("center", 2) => {
                        self.index(&types[0])?;
                        self.same(&Ty::Str, &types[1], name)?;
                        Ok(Ty::Str)
                    }
                    _ => self.err(&format!("{}() of a string, with these arguments, is not supported in compiled programs", name)),
                }
            }
            Ty::Dict(k, v) => {
                let mut types = Vec::new();
                for a in args.iter() {
                    types.push(self.value(a)?);
                }
                match (name, n) {
                    ("get", 2) | ("pop", 2) | ("setdefault", 2) => {
                        self.same(k, &types[0], "the set of keys of this dict")?;
                        self.same(v, &types[1], "the values of this dict")
                    }
                    ("pop", 1) => {
                        self.same(k, &types[0], "the set of keys of this dict")?;
                        Ok((**v).clone())
                    }
                    ("clear", 0) => Ok(Ty::None),
                    ("copy", 0) => Ok(t.clone()),
                    ("update", 1) => {
                        self.same(t, &types[0], "update()")?;
                        Ok(Ty::None)
                    }
                    ("get", 1) => self.err("get() without a default can be None, which is not supported in compiled programs"),
                    ("keys", 0) | ("values", 0) | ("items", 0) => {
                        self.err(&format!("{}() is only supported in a loop or inside list() in compiled programs", name))
                    }
                    _ => self.err(&format!("this dict method is not supported in compiled programs: {}()", name)),
                }
            }
            Ty::Unknown | Ty::Var(_) => {
                for a in args.iter() {
                    self.infer(a)?;
                }
                self.unknown("this")
            }
            other => self.err(&format!("'{}' object has no attribute '{}'", self.show(other), name)),
        }
    }
}
