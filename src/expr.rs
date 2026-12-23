// Expressions

use crate::ast::*;
use crate::compiler::*;
use crate::stmt::{builtin_class_id, op_name};
use crate::types::*;
use std::rc::Rc;

// The text of a string literal in the code that is written, with its quotes
pub fn literal_str(v: &Val) -> Option<&str> {
    if v.ty != Ty::Str || !v.code.starts_with("Str::new(\"") {
        return None;
    }
    let mut skip = false;
    for (at, c) in v.code[10..].char_indices() {
        if skip {
            skip = false;
        } else if c == '\\' {
            skip = true;
        } else if c == '"' {
            // The literal has to be all of it.
            let end = 10 + at + 1;
            return if &v.code[end..] == ")" { Some(&v.code[9..end]) } else { None };
        }
    }
    None
}

pub fn is_int(t: &Ty) -> bool {
    matches!(t, Ty::Int | Ty::Bool)
}

// The parts of a slice: where it starts and stops, and its step
pub type Slice<'a> = (&'a Option<Box<Expr>>, &'a Option<Box<Expr>>, &'a Option<Box<Expr>>);

pub fn special(op: &str) -> (&'static str, &'static str) {
    match op {
        "+" => ("__add__", "__radd__"),
        "-" => ("__sub__", "__rsub__"),
        "*" => ("__mul__", "__rmul__"),
        "@" => ("__matmul__", "__rmatmul__"),
        "/" => ("__truediv__", "__rtruediv__"),
        "//" => ("__floordiv__", "__rfloordiv__"),
        "%" => ("__mod__", "__rmod__"),
        "**" => ("__pow__", "__rpow__"),
        "<<" => ("__lshift__", "__rlshift__"),
        ">>" => ("__rshift__", "__rrshift__"),
        "&" => ("__and__", "__rand__"),
        "|" => ("__or__", "__ror__"),
        "^" => ("__xor__", "__rxor__"),
        "<" => ("__lt__", "__gt__"),
        "<=" => ("__le__", "__ge__"),
        ">" => ("__gt__", "__lt__"),
        ">=" => ("__ge__", "__le__"),
        "==" => ("__eq__", "__eq__"),
        _ => ("__ne__", "__ne__"),
    }
}

// What map() and filter() call for each item
enum Applied {
    Builtin(String),
    Function(Val),
    // The item itself is the result.
    Itself,
}

// The parts of a text for `%`: what comes before a value, how the value is shown as in format(), and its kind,
// which is `%` for the end. None if only the runtime can tell.
fn percent_parts(text: &str) -> Option<Vec<(String, String, char)>> {
    let c: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut lit = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] != '%' {
            lit.push(c[i]);
            i += 1;
            continue;
        }
        i += 1;
        if i < c.len() && c[i] == '%' {
            lit.push('%');
            i += 1;
            continue;
        }
        let (mut left, mut sign, mut alternate, mut zero) = (false, "", "", "");
        while i < c.len() && matches!(c[i], '-' | '+' | ' ' | '#' | '0') {
            match c[i] {
                '-' => left = true,
                '+' => sign = "+",
                ' ' => if sign.is_empty() {
                    sign = " ";
                },
                '#' => alternate = "#",
                _ => zero = "0",
            }
            i += 1;
        }
        let mut size = String::new();
        while i < c.len() && (c[i].is_ascii_digit() || c[i] == '.') {
            size.push(c[i]);
            i += 1;
        }
        let kind = *c.get(i)?;
        let kind = if matches!(kind, 'i' | 'u') { 'd' } else { kind };
        let odd = !sign.is_empty() || !alternate.is_empty() || !zero.is_empty();
        if !matches!(kind, 's' | 'r' | 'd' | 'x' | 'X' | 'o' | 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | 'c') || matches!(kind, 's' | 'r' | 'c') && odd
            || size.ends_with('.') || size.starts_with('.') && matches!(kind, 'd' | 'x' | 'X' | 'o') || !alternate.is_empty()
        {
            return None;
        }
        i += 1;
        let spec = format!("{}{}{}{}", if left { "<" } else { "" }, sign, if left { "" } else { zero }, size);
        out.push((std::mem::replace(&mut lit, String::new()), spec, kind));
    }
    if !lit.is_empty() {
        out.push((lit, String::new(), '%'));
    }
    Some(out)
}

fn set_operation(op: &str) -> &'static str {
    match op {
        "|" => "union",
        "&" => "intersection",
        "-" => "difference",
        _ => "symmetric_difference",
    }
}

// Whether a value is known without its code, which still has something to do
fn is_known(v: &Val) -> bool {
    (is_single(&v.ty) || v.ty == Ty::None) && !is_idle(v)
}

impl Gen {
    // A value that never comes, since the code leaves with an error first
    pub fn throw(&self, exc: &str) -> Val {
        own(format!("({{ if true {{ {}; }} V::None }})", self.fail(exc)), Ty::Bot)
    }

    pub fn str_literal(&mut self, s: &str) -> Val {
        if s.len() <= 22 {
            return quiet(format!("Str::new({})", quote(s)), Ty::Str);
        }
        let i = match self.text_numbers.get(s) {
            Some(i) => *i,
            None => {
                self.texts.push(s.to_string());
                self.text_numbers.insert(s.to_string(), self.texts.len() - 1);
                self.texts.len() - 1
            }
        };
        self.g();
        reference(format!("(&g.{})", self.program_code("text", i)), Ty::Str)
    }

    // The variable of an open class body that a name means, and the number of the body
    pub fn body_var(&self, n: Sym) -> Option<(usize, String)> {
        if let Some(v) = self.lookup(n) {
            // A comprehension within the body has a variable with that name.
            if self.vars[v].comp && !self.is_body_name(v) {
                return None;
            }
        }
        match self.fun.body.last() {
            Some((c, key)) => match self.classes[*c].names.get(&n) {
                Some(v) => Some((*v, key.clone())),
                None => None,
            },
            None => None,
        }
    }

    // Whether the variable has the name of a builtin, which stands for that until the module sets it
    pub fn may_be_builtin(&self, v: usize) -> bool {
        let var = &self.vars[v];
        if (var.firm && !var.early) || var.comp || self.units[var.unit].kind != UnitKind::Module {
            return false;
        }
        let text = var.name.text();
        crate::calls::is_builtin(&text) || builtin_class_id(&text).is_some()
    }

    // Whether the program gives the name no meaning of its own
    pub fn is_free(&self, n: Sym) -> bool {
        match self.lookup(n) {
            Some(v) => self.vars[v].ty == Ty::Bot && self.may_be_builtin(v),
            None => true,
        }
    }

    fn name(&mut self, n: Sym) -> C<Val> {
        if let Some((v, _)) = self.body_var(n) {
            let outer = self.outer_name(n)?;
            let outer = self.dynamic(&outer)?;
            return Ok(quiet(format!("(match &{} {{ Some(v) => v.clone(), None => {} }})", self.var_code(v), outer), Ty::Dyn));
        }
        if let (true, Some((_, key))) = (n.is("__annotations__"), self.fun.body.last()) {
            let code = format!("getitem(&ns{}, &V::Str(Str::new(\"__annotations__\")))", key);
            return Ok(own(self.q(&code), Ty::Dyn));
        }
        // A class body inside another sees the names of the function around, but not those of the outer body.
        self.outer_name(n)
    }

    fn outer_name(&mut self, n: Sym) -> C<Val> {
        if let Some(v) = self.lookup(n) {
            if !self.vars[v].comp || !self.is_body_name(v) {
                if !self.may_be_builtin(v) {
                    return Ok(self.read_var(v));
                }
                // The name of a builtin, which the module may have set or not
                let other = self.builtin_name(&n.text())?;
                self.want(v);
                if self.vars[v].ty == Ty::Bot {
                    return Ok(other);
                }
                self.flow_var(v, &Ty::Dyn);
                if !self.vars[v].global {
                    self.vars[v].global = true;
                    self.change("a name of a builtin");
                }
                let g = self.g();
                let field = format!("{}.{}", g, self.global_code(v));
                let field = if self.is_static(v) { format!("{}.get()", field) } else { format!("&*{}.borrow()", field) };
                return Ok(own(format!("(match {} {{ Some(v) => v.clone(), None => {} }})", field, other.code), Ty::Dyn));
            }
        }
        let text = n.text();
        let module = self.units[self.fun.unit].module;
        Ok(match text.as_str() {
            "__name__" => {
                let name = self.modules[module].name.clone();
                self.str_literal(&name)
            }
            "__file__" => {
                let file = self.modules[module].file.clone();
                self.str_literal(&file)
            }
            "__doc__" => quiet("V::None".to_string(), Ty::Dyn),
            "__debug__" => quiet("true".to_string(), Ty::Bool),
            "NotImplemented" => quiet("V::NotImplemented".to_string(), Ty::Dyn),
            "Ellipsis" => quiet("V::Ellipsis".to_string(), Ty::Dyn),
            "__class__" => match self.class_around(self.fun.unit) {
                Some(c) => self.class_value(c)?,
                None => self.throw("undefined(\"__class__\")"),
            },
            "globals" => {
                self.note_any_attr();
                self.fun.errs.push(String::new());
                let code = self.globals_dict();
                self.fun.errs.pop();
                let code = code?;
                quiet(format!("native(\"globals\", Rc::new(|_: &[V], _: &[Kw]| -> R<V> {{ let g: G = globals(); Ok({}) }}))", code), Ty::Dyn)
            }
            _ => {
                if crate::calls::runs_text(&text) {
                    self.note_any_attr();
                    return Ok(quiet(format!("native({}, Rc::new(script::b_{}))", quote(&text), text), Ty::Dyn));
                }
                // An imported part of a package is a name in it.
                if let Some((_, part)) = self.modules[module].parts.iter().find(|(p, _)| *p == n) {
                    return Ok(quiet("()".to_string(), Ty::Module(*part)));
                }
                if self.modules[module].open && !crate::calls::is_builtin(&text) && builtin_class_id(&text).is_none() {
                    let object = self.module_value(module)?;
                    return Ok(own(self.q(&format!("late_global(&{}, {})", object, quote(&text))), Ty::Dyn));
                }
                self.builtin_name(&text)?
            }
        })
    }

    // A builtin function or class as a value
    pub fn builtin_name(&mut self, text: &str) -> C<Val> {
        if text == "Ellipsis" || text == "NotImplemented" {
            return Ok(quiet(format!("V::{}", text), Ty::Dyn));
        }
        if let Some(id) = builtin_class_id(text) {
            return Ok(quiet(format!("V::Class(builtin_class({}))", id), Ty::Dyn));
        }
        if crate::calls::runs_text(text) {
            return Ok(quiet(format!("native({}, Rc::new(script::b_{}))", quote(text), text), Ty::Dyn));
        }
        if crate::calls::is_builtin(text) {
            let code = self.q(&format!("builtin({})", quote(text)));
            return Ok(quiet(code, Ty::Dyn));
        }
        // A program may put names of its own into the module builtins, as gettext.install() does.
        if self.modules.iter().any(|m| m.name == "builtins" && m.used) {
            self.note_any_attr();
            return Ok(own(self.q(&format!("late_builtin({})", quote(text))), Ty::Dyn));
        }
        Ok(self.throw(&format!("undefined({})", quote(text))))
    }

    // `globals()`
    pub fn is_globals(&self, e: &Expr) -> bool {
        matches!(&e.k, Ex::Call(f, args) if args.is_empty() && crate::scope::is_name(f, "globals")) && self.is_free(sym("globals"))
    }

    // The module at hand, whose names the program sets by name
    pub fn open_module(&mut self) -> C<String> {
        let m = self.units[self.fun.unit].module;
        if !self.modules[m].open {
            self.modules[m].open = true;
            self.change("names set in globals()");
        }
        self.module_value(m)
    }

    fn is_body_name(&self, v: usize) -> bool {
        self.fun.body.iter().any(|(c, _)| self.classes[*c].names.values().any(|w| *w == v))
    }

    pub fn expr(&mut self, e: &Expr) -> C<Val> {
        if e.line > 0 {
            self.line = e.line;
        }
        Ok(match &e.k {
            Ex::Int(i) => quiet(int_literal(*i), Ty::Int),
            Ex::Big(digits, base) => {
                let code = self.q(&format!("parse_int(&Str::new({}), {})", quote(digits), base));
                quiet(code, Ty::Dyn)
            }
            Ex::Float(x) => quiet(float_literal(*x), Ty::Float),
            Ex::Imag(x) => quiet(format!("complex(0.0, {})", float_literal(*x)), Ty::Dyn),
            Ex::Str(s) => self.str_literal(s),
            Ex::Bytes(b) => {
                let parts: Vec<String> = b.iter().map(|x| format!("{}", x)).collect();
                quiet(format!("V::Bytes(Rc::new(vec![{}]))", parts.join(", ")), Ty::Dyn)
            }
            Ex::FStr(parts) => self.fstring(parts)?,
            Ex::Bool(b) => quiet((if *b { "true" } else { "false" }).to_string(), Ty::Bool),
            Ex::None => none(),
            Ex::Ellipsis => quiet("V::Ellipsis".to_string(), Ty::Dyn),
            Ex::Name(n) => self.name(*n)?,
            Ex::List(items) | Ex::Set(items) => {
                let is_list = matches!(e.k, Ex::List(_));
                let s = self.site(e.id, 0);
                let ty = if is_list { Ty::List(s) } else { Ty::Set(s) };
                let kind = if is_list { "List" } else { "Set" };
                if items.iter().any(|x| matches!(x.k, Ex::Star(_))) {
                    let code = self.star_items(items, s)?;
                    let made = format!("{}::of({})", kind, code);
                    own(if is_list { made } else { self.q(&made) }, ty)
                } else {
                    let (parts, is_quiet) = self.items(items, s)?;
                    if items.is_empty() {
                        quiet(format!("{}::<{}>::new()", kind, self.rty(&self.slot(s))), ty)
                    } else {
                        let made = format!("{}::of(vec![{}])", kind, parts.join(", "));
                        Val { quiet: is_quiet, ..own(if is_list { made } else { self.q(&made) }, ty) }
                    }
                }
            }
            Ex::Tuple(items) => self.tuple(e, items)?,
            Ex::Dict(items) => {
                let (k, w) = (self.site(e.id, 0), self.site(e.id, 1));
                let ty = Ty::Dict(k, w);
                if items.is_empty() {
                    return Ok(quiet(format!("Dict::<{}, {}>::new()", self.rty(&self.slot(k)), self.rty(&self.slot(w))), ty));
                }
                if items.iter().any(|(k, _)| k.is_none()) {
                    let t = self.temp("d");
                    let mut code = String::new();
                    for (key, v) in items.iter() {
                        let v = self.expr(v)?;
                        let run = match key {
                            Some(key) => {
                                let key = self.expr(key)?;
                                let key = self.into_slot(&key, k)?;
                                let v = self.into_slot(&v, w)?;
                                format!("{}.set({}, {})", t, key, v)
                            }
                            None => match &v.ty {
                                Ty::Dict(a, b) => {
                                    self.unify(k, *a);
                                    self.unify(w, *b);
                                    format!("{}.update({})", t, self.by_ref(&v))
                                }
                                _ => {
                                    self.flow_slot(k, &Ty::Dyn);
                                    self.flow_slot(w, &Ty::Dyn);
                                    let v = self.dynamic(&v)?;
                                    format!("update_dict(&{}, &[{}], &[])", t, v)
                                }
                            },
                        };
                        code.push_str(&self.q(&run));
                        code.push_str("; ");
                    }
                    let ty_code = format!("Dict<{}, {}>", self.rty(&self.slot(k)), self.rty(&self.slot(w)));
                    return Ok(own(format!("({{ let {}: {} = Dict::new(); {}{} }})", t, ty_code, code, t), ty));
                }
                let mut parts = Vec::new();
                for (key, v) in items.iter() {
                    if let Some(key) = key {
                        let key = self.expr(key)?;
                        let v = self.expr(v)?;
                        parts.push(format!("({}, {})", self.into_slot(&key, k)?, self.into_slot(&v, w)?));
                    }
                }
                own(self.q(&format!("Dict::of(vec![{}])", parts.join(", "))), ty)
            }
            Ex::Bin(a, "%", b) if matches!(&a.k, Ex::Str(_)) => {
                let text = match &a.k {
                    Ex::Str(s) => s.to_string(),
                    _ => String::new(),
                };
                match self.percent_text(&text, b)? {
                    Some(v) => v,
                    None => {
                        let (a, b) = (self.expr(a)?, self.expr(b)?);
                        self.binary("%", a, b)?
                    }
                }
            }
            Ex::Bin(a, op, b) => {
                if let (Ex::Int(x), "**", Ex::Int(y)) = (&a.k, *op, &b.k) {
                    if *y >= 0 && *y < 64 {
                        if let Some(v) = x.checked_pow(*y as u32) {
                            return Ok(quiet(int_literal(v), Ty::Int));
                        }
                    }
                }
                if let (Ex::List(items), "*") = (&a.k, *op) {
                    if items.len() == 1 && !matches!(items[0].k, Ex::Star(_)) {
                        let v = self.expr(&items[0])?;
                        let n = self.expr(b)?;
                        if is_int(&n.ty) {
                            let s = self.site(a.id, 0);
                            let item = self.into_slot(&v, s)?;
                            let n = self.convert(&n, &Ty::Int)?;
                            return Ok(Val { quiet: v.quiet, ..own(format!("List::filled({}, {})", item, n), Ty::List(s)) });
                        }
                    }
                }
                let a = self.expr(a)?;
                let b = self.expr(b)?;
                self.binary(op, a, b)?
            }
            Ex::Un(op, a) => {
                if *op == "not" {
                    return Ok(match self.known_test(e)? {
                        Some(b) => quiet(format!("{}", b), Ty::Bool),
                        None => {
                            let c = self.cond(a)?;
                            own(format!("(!{})", c), Ty::Bool)
                        }
                    });
                }
                let a = self.expr(a)?;
                self.unary(op, a)?
            }
            Ex::And(items) | Ex::Or(items) => self.logic(items, matches!(e.k, Ex::And(_)))?,
            Ex::Cmp(a, rest) => {
                if let Some(b) = self.known_test(e)? {
                    return Ok(quiet(format!("{}", b), Ty::Bool));
                }
                if rest.len() == 1 && self.rich_compare {
                    let op = rest[0].0;
                    if !matches!(op, "in" | "not in" | "is" | "is not") {
                        let (x, y) = (self.expr(a)?, self.expr(&rest[0].1)?);
                        if x.ty == Ty::Dyn || y.ty == Ty::Dyn {
                            let (x, y) = (self.dynamic_ref(&x)?, self.dynamic_ref(&y)?);
                            return Ok(own(self.q(&format!("rich({}, {}, {})", quote(op), x, y)), Ty::Dyn));
                        }
                        if matches!(x.ty, Ty::Inst(_)) || matches!(y.ty, Ty::Inst(_)) {
                            let (name, other) = special(op);
                            let mut lets = String::new();
                            let x = self.settle(x, &mut lets);
                            let y = self.settle(y, &mut lets);
                            if let Some(out) = self.special_binary(&x, &y, name, other)? {
                                return Ok(Val { code: self.wrap(&lets, &out.code), ..out });
                            }
                        }
                    }
                }
                self.comparison(a, rest)?
            }
            Ex::Call(f, args) => self.call(e, f, args)?,
            Ex::Star(_) => return self.err("a starred expression can't be here"),
            Ex::Attr(obj, name) => {
                // object.__getattribute__(x, name) reads an attribute of any name.
                if name.is("__getattribute__") {
                    self.note_any_attr();
                }
                let label = if name.is("__name__") { self.class_label(obj)? } else { None };
                match label {
                    Some(v) => v,
                    None => {
                        let obj = self.expr(obj)?;
                        self.get_attr(obj, *name)?
                    }
                }
            }
            Ex::Index(obj, i) => {
                self.note_module_name(obj, i)?;
                self.index(e, obj, i)?
            }
            Ex::Slice(a, b, c) => {
                let mut parts = Vec::new();
                for x in [a, b, c] {
                    parts.push(match x {
                        Some(x) => {
                            let v = self.expr(x)?;
                            self.dynamic(&v)?
                        }
                        None => "V::None".to_string(),
                    });
                }
                own(format!("slice_of({})", parts.join(", ")), Ty::Dyn)
            }
            Ex::Lambda(def) => {
                let u = match self.unit_of.get(&def.id) {
                    Some(u) => *u,
                    // sort() of something that isn't a list
                    None if self.inline.contains_key(&def.id) => return self.keep_whole(e.line),
                    None => return self.err("a function can't be here"),
                };
                let has_defaults = self.units[u].defaults.iter().any(|d| d.is_some());
                if has_defaults {
                    // Its defaults belong to this very function.
                    let code = self.capture(&mut |g: &mut Gen| g.set_defaults(u, def))?;
                    self.free(u);
                    let made = self.make_function(u)?;
                    return Ok(own(format!("({{ {} {} }})", code, made), Ty::Dyn));
                }
                quiet("()".to_string(), Ty::Func(u))
            }
            Ex::IfExp(c, a, b) => {
                match self.known_test(c)? {
                    Some(true) => return self.expr(a),
                    Some(false) => return self.expr(b),
                    None => {}
                }
                let test = self.cond(c)?;
                let (a, b) = (self.expr(a)?, self.expr(b)?);
                let ty = self.kept_join(&a.ty, &b.ty);
                let is_quiet = a.quiet && b.quiet && is_calm(&test);
                let (a, b) = (self.convert(&a, &ty)?, self.convert(&b, &ty)?);
                Val { quiet: is_quiet, ..own(format!("(if {} {{ {} }} else {{ {} }})", test, a, b), ty) }
            }
            Ex::Comp(kind, item, value, fors) => self.comp(e, *kind, item, value, fors)?,
            Ex::Yield(v) => {
                let v = match v {
                    Some(v) => self.expr(v)?,
                    None => none(),
                };
                self.give(&v)?
            }
            Ex::YieldFrom(v) => match self.waited(v)? {
                (v, true) => v,
                (v, false) => self.give_all(v)?,
            },
            Ex::Await(v) => match self.waited(v)? {
                (v, true) => v,
                (v, false) => self.await_val(v)?,
            },
            Ex::Walrus(n, v) => {
                let v = self.expr(v)?;
                let v2 = v.clone();
                // In the body of a class, it sets a name of the class.
                if let Some((target, _)) = self.body_var(*n) {
                    let name = *n;
                    let _ = target;
                    let code = self.capture(&mut |g: &mut Gen| g.set_name(name, v2.clone(), false))?;
                    let read = self.name(name)?;
                    let ty = read.ty.clone();
                    return Ok(own(format!("({{ {} {} }})", code, self.owned(&read)), ty));
                }
                let target = match self.outer_var(*n) {
                    Some(v) => v,
                    None => return self.err("no variable for :="),
                };
                let code = self.capture(&mut |g: &mut Gen| g.set_var(target, &v2))?;
                let read = self.read_var(target);
                let ty = read.ty.clone();
                own(format!("({{ {} {} }})", code, self.owned(&read)), ty)
            }
        })
    }

    // Two types as one for a value that is either
    pub fn kept_join(&mut self, a: &Ty, b: &Ty) -> Ty {
        if a == b && is_single(a) {
            return a.clone();
        }
        let a = if is_single(a) && *b != Ty::Bot { self.kept(a) } else { a.clone() };
        let b = if is_single(b) && a != Ty::Bot { self.kept(b) } else { b.clone() };
        self.join(&a, &b)
    }

    fn into_slot(&mut self, v: &Val, s: Slot) -> C<String> {
        self.flow_slot(s, &v.ty);
        let ty = self.slot(s);
        self.convert(v, &ty)
    }

    // The code of the items of a display, whose types all go to a slot
    fn items(&mut self, items: &Vec<Expr>, s: Slot) -> C<(Vec<String>, bool)> {
        let mut vals = Vec::new();
        for x in items.iter() {
            let v = self.expr(x)?;
            self.flow_slot(s, &v.ty);
            vals.push(v);
        }
        let ty = self.slot(s);
        let mut parts = Vec::new();
        for v in vals.iter() {
            parts.push(self.convert(v, &ty)?);
        }
        Ok((parts, vals.iter().all(|v| v.quiet)))
    }

    // A vector of items, some of which are `*xs`
    fn star_items(&mut self, items: &Vec<Expr>, s: Slot) -> C<String> {
        let t = self.temp("v");
        let code = self.capture(&mut |g: &mut Gen| {
            for x in items.iter() {
                if let Ex::Star(x) = &x.k {
                    let label = g.temp("l");
                    let out = t.clone();
                    g.each(x, &label, &mut |g: &mut Gen, v: Val| {
                        let v = g.into_slot(&v, s)?;
                        g.line(&format!("{}.push({});", out, v));
                        Ok(())
                    })?;
                } else {
                    let v = g.expr(x)?;
                    let v = g.into_slot(&v, s)?;
                    g.line(&format!("{}.push({});", t, v));
                }
            }
            Ok(())
        })?;
        Ok(format!("({{ let mut {}: Vec<{}> = Vec::new(); {} {} }})", t, self.rty(&self.slot(s)), code, t))
    }

    fn tuple(&mut self, e: &Expr, items: &Vec<Expr>) -> C<Val> {
        if items.iter().any(|x| matches!(x.k, Ex::Star(_))) {
            let s = self.site(e.id, 0);
            self.flow_slot(s, &Ty::Dyn);
            let code = self.star_items(items, s)?;
            return Ok(own(format!("tuple({})", code), Ty::Dyn));
        }
        let mut vals = Vec::new();
        for x in items.iter() {
            vals.push(self.expr(x)?);
        }
        self.tuple_val(vals)
    }

    pub fn tuple_val(&mut self, vals: Vec<Val>) -> C<Val> {
        let is_quiet = vals.iter().all(|v| v.quiet);
        let mut tys = Vec::new();
        for v in vals.iter() {
            tys.push(self.kept(&v.ty));
        }
        let ty = tuple_of(tys.clone());
        if ty == Ty::Dyn {
            let mut parts = Vec::new();
            for v in vals.iter() {
                parts.push(self.dynamic(v)?);
            }
            return Ok(Val { quiet: is_quiet, ..own(tuple_with(&parts), Ty::Dyn) });
        }
        let mut parts = Vec::new();
        for (v, t) in vals.iter().zip(tys.iter()) {
            parts.push(format!("{},", self.convert(v, t)?));
        }
        Ok(Val { quiet: is_quiet, ..own(format!("({})", parts.join(" ")), ty) })
    }

    // Conditions

    // Whether a test is known from the types alone
    pub fn known_test(&mut self, e: &Expr) -> C<Option<bool>> {
        // The unit that `__name__` is about
        self.scan.unit = self.fun.unit;
        if let Some(b) = self.static_test(e) {
            return Ok(Some(b));
        }
        Ok(match &e.k {
            Ex::Un("not", a) => self.known_test(a)?.map(|b| !b),
            Ex::And(items) => {
                let mut all = true;
                for x in items.iter() {
                    match self.known_test(x)? {
                        Some(false) => return Ok(if all { Some(false) } else { None }),
                        Some(true) => {}
                        None => all = false,
                    }
                }
                if all { Some(true) } else { None }
            }
            Ex::Or(items) => {
                let mut all = true;
                for x in items.iter() {
                    match self.known_test(x)? {
                        Some(true) => return Ok(if all { Some(true) } else { None }),
                        Some(false) => {}
                        None => all = false,
                    }
                }
                if all { Some(false) } else { None }
            }
            Ex::Cmp(a, rest) if rest.len() == 1 && matches!(rest[0].0, "is" | "is not") && matches!(rest[0].1.k, Ex::None) => {
                if !matches!(a.k, Ex::Name(_)) {
                    return Ok(None);
                }
                let ty = self.expr(a)?.ty;
                let is_none = match ty {
                    Ty::None => true,
                    Ty::Bot | Ty::Dyn | Ty::Opt(_) => return Ok(None),
                    _ => false,
                };
                Some(is_none == (rest[0].0 == "is"))
            }
            Ex::Call(f, args) if args.len() == 2 && crate::scope::is_name(f, "isinstance") && self.is_free(sym("isinstance")) => {
                if !matches!(args[0].value.k, Ex::Name(_)) {
                    return Ok(None);
                }
                let v = self.expr(&args[0].value)?;
                self.known_instance(&v.ty, &args[1].value)?
            }
            // In the library: whether an int needs more than 64 bits
            Ex::Call(f, args) if args.len() == 1 && crate::scope::is_name(f, "is_big") && self.modules[self.units[self.fun.unit].module].library => {
                if self.expr(&args[0].value)?.ty == Ty::Int { Some(false) } else { None }
            }
            // And whether something has to be made an int with its __index__
            Ex::Call(f, args) if args.len() == 1 && crate::scope::is_name(f, "needs_index") && self.modules[self.units[self.fun.unit].module].library => {
                let ty = self.expr(&args[0].value)?.ty;
                if is_int(&ty) || matches!(&ty, Ty::Opt(t) if is_int(t)) { Some(false) } else { None }
            }
            _ => None,
        })
    }

    // The code of a test, of type bool
    pub fn cond(&mut self, e: &Expr) -> C<String> {
        if let Some(b) = self.known_test(e)? {
            return Ok(format!("{}", b));
        }
        match &e.k {
            Ex::And(items) | Ex::Or(items) => {
                let mut parts = Vec::new();
                for x in items.iter() {
                    parts.push(self.cond(x)?);
                }
                Ok(format!("({})", parts.join(if matches!(e.k, Ex::And(_)) { " && " } else { " || " })))
            }
            Ex::Un("not", a) => Ok(format!("(!{})", self.cond(a)?)),
            Ex::Cmp(a, rest) => {
                let v = self.comparison(a, rest)?;
                self.truthy(&v)
            }
            _ => {
                let v = self.expr(e)?;
                self.truthy(&v)
            }
        }
    }

    pub fn truthy(&mut self, v: &Val) -> C<String> {
        Ok(match &v.ty {
            Ty::Bool => self.owned(v),
            Ty::Int => format!("({} != 0)", self.owned(v)),
            Ty::Float => format!("({} != 0.0)", self.owned(v)),
            Ty::None => if is_idle(v) { "false".to_string() } else { format!("({{ let _ = {}; false }})", v.code) },
            Ty::Str | Ty::List(_) | Ty::Set(_) | Ty::Dict(_, _) | Ty::Row(_) | Ty::Frozen(_) => self.brief(&[v], format!("(!{}.is_empty())", self.peek(v))),
            Ty::Tuple(_) => if is_idle(v) { "true".to_string() } else { format!("({{ let _ = {}; true }})", v.code) },
            Ty::Func(_) | Ty::Class(_) | Ty::Module(_) | Ty::Native(_) => "true".to_string(),
            Ty::Opt(x) => {
                if self.always_true(x) {
                    self.brief(&[v], format!("{}.is_some()", self.peek(v)))
                } else {
                    let t = self.temp("x");
                    let test = self.truthy(&reference(t.clone(), (**x).clone()))?;
                    format!("(match {} {{ Some({}) => {}, None => false }})", self.by_ref(v), t, test)
                }
            }
            Ty::Inst(c) => {
                if self.always_true(&v.ty) {
                    return Ok(if is_idle(v) { "true".to_string() } else { format!("({{ let _ = {}; true }})", v.code) });
                }
                let parts = self.split(v, &["__bool__", "__len__"], &mut |g: &mut Gen, v: &Val| Ok(own(g.truthy(v)?, Ty::Bool)))?;
                if let Some(out) = parts {
                    return Ok(out.code);
                }
                let name = if self.any_member(*c, sym("__bool__")) { "__bool__" } else { "__len__" };
                let out = self.method_of(v.clone(), sym(name), Vec::new())?;
                match (name, &out.ty) {
                    ("__bool__", Ty::Bool) => self.owned(&out),
                    ("__bool__", _) => {
                        let out = self.dynamic_ref(&out)?;
                        self.q(&format!("bool_of({})", out))
                    }
                    _ => {
                        let out = self.dynamic_ref(&out)?;
                        self.q(&format!("has_len({})", out))
                    }
                }
            }
            Ty::Iter(_) | Ty::Method(_, _) => format!("({{ let _ = {}; true }})", self.by_ref(v)),
            Ty::Num | Ty::Range => self.q(&format!("{}.truth()", self.recv(v))),
            Ty::Dyn | Ty::Bot => self.q(&format!("truth({})", self.by_ref(v))),
        })
    }

    fn always_true(&self, t: &Ty) -> bool {
        match t {
            Ty::Inst(c) => !self.any_member(*c, sym("__bool__")) && !self.any_member(*c, sym("__len__")),
            _ => false,
        }
    }

    // `a and b`, `a or b` as a value
    fn logic(&mut self, items: &Vec<Expr>, is_and: bool) -> C<Val> {
        let mut vals = Vec::new();
        for x in items.iter() {
            vals.push(self.expr(x)?);
        }
        if vals.iter().all(|v| v.ty == Ty::Bool) {
            let parts: Vec<String> = vals.iter().map(|v| self.owned(v)).collect();
            let is_quiet = vals.iter().all(|v| v.quiet);
            return Ok(Val { quiet: is_quiet, ..own(format!("({})", parts.join(if is_and { " && " } else { " || " })), Ty::Bool) });
        }
        let last = vals.len() - 1;
        let mut ty = Ty::Bot;
        for (i, v) in vals.iter().enumerate() {
            // `x or y` with an x that may be None gives a None only from y.
            let t = match &v.ty {
                Ty::Opt(x) if !is_and && i < last => (**x).clone(),
                Ty::None if !is_and && i < last => continue,
                t => t.clone(),
            };
            ty = self.kept_join(&ty, &t);
        }
        let mut code = self.convert(&vals[last], &ty)?;
        for v in vals[..last].iter().rev() {
            if is_single(&v.ty) {
                let this = self.convert(v, &ty)?;
                code = if !is_and { this } else if is_idle(v) { code } else { format!("({{ let _ = {}; {} }})", v.code, code) };
                continue;
            }
            // A variable needs no copy to be looked at.
            let stays = matches!(v.how, How::Place | How::Ref) && !is_copy(&v.ty) && v.code.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            let t = if stays { self.owned(v) } else { self.temp("a") };
            let held = if stays { v.clone() } else { place(t.clone(), v.ty.clone()) };
            let test = self.truthy(&held)?;
            let this = match &v.ty {
                Ty::None if !is_and => {
                    code = format!("({{ let _ = {}; {} }})", v.code, code);
                    continue;
                }
                Ty::Opt(x) if !is_and && !self.same_ty(&v.ty, &ty) => {
                    let inner = (**x).clone();
                    let got = self.q(&format!("own_operand({}, \"or\")", t));
                    self.cast(got, &inner, &ty)?
                }
                _ => {
                    let from = v.ty.clone();
                    self.cast(t.clone(), &from, &ty)?
                }
            };
            let first = if stays { String::new() } else { format!("let {}: {} = {};", t, self.rty(&v.ty), self.owned(v)) };
            code = if is_and {
                format!("({{ {} if {} {{ {} }} else {{ {} }} }})", first, test, code, this)
            } else {
                format!("({{ {} if {} {{ {} }} else {{ {} }} }})", first, test, this, code)
            };
        }
        Ok(own(code, ty))
    }

    // Comparisons

    fn comparison(&mut self, a: &Expr, rest: &Vec<(&'static str, Expr)>) -> C<Val> {
        if rest.len() == 1 {
            let (op, b) = &rest[0];
            if *op == "in" || *op == "not in" {
                let code = self.is_in(a, b)?;
                return Ok(own(if *op == "in" { code } else { format!("(!{})", code) }, Ty::Bool));
            }
            let (x, y) = (self.expr(a)?, self.expr(b)?);
            let is_quiet = x.quiet && y.quiet && !self.runs_code(&x.ty) && !self.runs_code(&y.ty);
            let mut lets = String::new();
            let x = if is_number(&x.ty) && is_number(&y.ty) { x } else { self.first(x, &y, &mut lets) };
            let code = self.compare(op, &x, &y)?;
            let code = self.wrap(&lets, &code);
            return Ok(Val { quiet: is_quiet, ..own(code, Ty::Bool) });
        }
        // `a < b < c` works out b once, and c only if the first test holds.
        let mut lets = String::new();
        let left = self.expr(a)?;
        let mut left = self.settle(left, &mut lets);
        let mut closing = 0;
        let mut code = lets;
        for (i, (op, b)) in rest.iter().enumerate() {
            let mut lets = String::new();
            let right = self.expr(b)?;
            let right = self.settle(right, &mut lets);
            code.push_str(&lets);
            let test = if *op == "in" || *op == "not in" {
                let c = self.contains(&right, &left)?;
                if *op == "in" { c } else { format!("(!{})", c) }
            } else {
                self.compare(op, &left, &right)?
            };
            if i + 1 == rest.len() {
                code.push_str(&test);
            } else {
                code.push_str(&format!("if !{} {{ false }} else {{ ", test));
                closing += 1;
            }
            left = right;
        }
        for _ in 0..closing {
            code.push_str(" }");
        }
        Ok(own(format!("({{ {} }})", code), Ty::Bool))
    }

    // Whether comparing or hashing values of the type may run code of the program
    pub fn runs_code(&self, t: &Ty) -> bool {
        match t {
            Ty::Dyn | Ty::Inst(_) | Ty::Bot | Ty::Class(_) | Ty::Method(_, _) => true,
            Ty::List(a) | Ty::Set(a) | Ty::Iter(a) | Ty::Row(a) | Ty::Frozen(a) => self.runs_code(&self.slot(*a)),
            Ty::Dict(a, b) => self.runs_code(&self.slot(*a)) || self.runs_code(&self.slot(*b)),
            Ty::Tuple(items) => items.iter().any(|x| self.runs_code(x)),
            Ty::Opt(x) => self.runs_code(x),
            _ => false,
        }
    }

    fn as_float(&mut self, v: &Val) -> C<String> {
        if v.ty == Ty::Int && v.code.ends_with("i64") && is_plain_code(&v.code) {
            return Ok(format!("{}.0f64", &v.code[..v.code.len() - 3]));
        }
        if v.ty == Ty::Bool {
            return Ok(format!("({} as i64 as f64)", self.owned(v)));
        }
        self.convert(v, &Ty::Float)
    }

    fn as_num(&mut self, v: &Val) -> C<String> {
        if v.ty == Ty::Bool {
            return Ok(format!("Num::I({} as i64)", self.owned(v)));
        }
        self.convert(v, &Ty::Num)
    }

    // An operation on two values where only some of the classes of one of them have the method for it
    fn split_pair(&mut self, a: &Val, b: &Val, name: &str, other: &str, run: &mut dyn FnMut(&mut Gen, &Val, &Val) -> C<Val>) -> C<Option<Val>> {
        if let Some(out) = self.split(a, &[name], &mut |g: &mut Gen, a: &Val| run(g, a, b))? {
            return Ok(Some(out));
        }
        let c = match &b.ty {
            Ty::Inst(c) if self.is_partial(*c, sym(other)) => *c,
            _ => return Ok(None),
        };
        let _ = c;
        let mut lets = String::new();
        let a = self.settle(a.clone(), &mut lets);
        let out = self.split(b, &[other], &mut |g: &mut Gen, b: &Val| run(g, &a, b))?;
        Ok(out.map(|out| Val { code: self.wrap(&lets, &out.code), ..out }))
    }

    pub fn compare(&mut self, op: &str, a: &Val, b: &Val) -> C<String> {
        if self.is_open(a) || self.is_open(b) {
            return Ok("false".to_string());
        }
        if !op.starts_with("is") && (matches!(a.ty, Ty::Inst(_)) || matches!(b.ty, Ty::Inst(_))) {
            let (name, other) = special(if op == "!=" { "==" } else { op });
            let out = self.split_pair(a, b, name, other, &mut |g: &mut Gen, a: &Val, b: &Val| Ok(own(g.compare(op, a, b)?, Ty::Bool)))?;
            if let Some(out) = out {
                return Ok(out.code);
            }
        }
        if matches!(op, "<" | "<=" | ">" | ">=") && a.quiet && b.quiet {
            // None has no order, so what is there has to be a value.
            let plain = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Num | Ty::Str);
            let known = |g: &mut Gen, v: &Val, x: &Ty, left: &str, right: &str| {
                let code = g.q(&format!("known_order({}, {}, {}, {})", g.by_ref(v), quote(op), quote(left), quote(right)));
                if is_copy(x) { quiet(format!("(*{})", code), x.clone()) } else { reference(code, x.clone()) }
            };
            if let (Ty::Opt(x), y) = (&a.ty, &b.ty) {
                if plain(x) && plain(y) {
                    let other = self.py_name(y);
                    let a = known(self, a, x, "NoneType", &other);
                    return self.compare(op, &a, b);
                }
            }
            if let (x, Ty::Opt(y)) = (&a.ty, &b.ty) {
                if plain(x) && plain(y) {
                    let other = self.py_name(x);
                    let b = known(self, b, y, &other, "NoneType");
                    return self.compare(op, a, &b);
                }
            }
        }
        match op {
            "is" => return self.is_same(a, b),
            "is not" => return Ok(format!("(!{})", self.is_same(a, b)?)),
            "==" => return self.equals(a, b),
            "!=" => {
                if let Ty::Inst(c) = &a.ty {
                    if self.has_member(*c, sym("__ne__")) {
                        let out = self.method_of(a.clone(), sym("__ne__"), vec![b.clone()])?;
                        return self.truthy(&out);
                    }
                }
                if a.ty == Ty::Dyn || b.ty == Ty::Dyn {
                    if !matches!(a.ty, Ty::None) && !matches!(b.ty, Ty::None) && literal_str(a).is_none() && literal_str(b).is_none() {
                        let (a, b) = (self.shown(a)?, self.shown(b)?);
                        return Ok(self.q(&format!("ne({}, {})", a, b)));
                    }
                }
                return Ok(format!("(!{})", self.equals(a, b)?));
            }
            _ => {}
        }
        if is_number(&a.ty) && is_number(&b.ty) {
            if is_int(&a.ty) && is_int(&b.ty) {
                return Ok(format!("({} {} {})", self.convert(a, &Ty::Int)?, op, self.convert(b, &Ty::Int)?));
            }
            let plain_int = |v: &Val| v.ty == Ty::Int && is_plain_code(&v.code) && v.code.len() < 18;
            if (a.ty == Ty::Float || plain_int(a)) && (b.ty == Ty::Float || plain_int(b)) {
                return Ok(format!("({} {} {})", self.as_float(a)?, op, self.as_float(b)?));
            }
            return Ok(format!("(num_order({}, {}) {} 0.0)", self.as_num(a)?, self.as_num(b)?, op));
        }
        match (&a.ty, &b.ty) {
            (Ty::Str, Ty::Str) => return Ok(self.brief(&[a, b], format!("(str_order({}, {}) {} 0)", self.peek_ref(a), self.peek_ref(b), op))),
            (Ty::Set(x), Ty::Set(y)) if self.rty(&self.slot(*x)) == self.rty(&self.slot(*y)) => {
                let (l, r) = if op.starts_with('<') { (a, b) } else { (b, a) };
                let test = self.q(&format!("{}.is_subset({})", self.recv(l), self.by_ref(r)));
                return Ok(if op.ends_with('=') { test } else { format!("({} && {}.len() < {}.len())", test, self.recv(l), self.recv(r)) });
            }
            (Ty::Frozen(_), Ty::Frozen(_)) if self.rty(&a.ty) == self.rty(&b.ty) => {
                let (l, r) = if op.starts_with('<') { (a, b) } else { (b, a) };
                let test = self.q(&format!("{}.0.is_subset(&{}.0)", self.recv(l), self.recv(r)));
                return Ok(if op.ends_with('=') { test } else { format!("({} && {}.len() < {}.len())", test, self.recv(l), self.recv(r)) });
            }
            (Ty::List(_), Ty::List(_)) | (Ty::Tuple(_), Ty::Tuple(_)) | (Ty::Row(_), Ty::Row(_)) if self.rty(&a.ty) == self.rty(&b.ty) => {
                let (l, r) = if op == "<" || op == ">=" { (a, b) } else { (b, a) };
                let test = self.q(&format!("{}.less({})", self.recv(l), self.by_ref(r)));
                return Ok(if op.ends_with('=') { format!("(!{})", test) } else { test });
            }
            (Ty::Inst(_), _) | (_, Ty::Inst(_)) => {
                let (name, other) = special(op);
                if let Some(out) = self.special_binary(a, b, name, other)? {
                    return self.truthy(&out);
                }
            }
            _ => {}
        }
        let (a, b) = (self.dynamic_ref(a)?, self.dynamic_ref(b)?);
        let name = match op {
            "<" => "lt",
            "<=" => "le",
            ">" => "gt",
            ">=" => "ge",
            _ => "ne",
        };
        Ok(self.q(&format!("{}({}, {})", name, a, b)))
    }

    pub fn equals(&mut self, a: &Val, b: &Val) -> C<String> {
        if self.is_open(a) || self.is_open(b) {
            return Ok("false".to_string());
        }
        if is_known(a) || is_known(b) {
            let mut lets = String::new();
            let (a, b) = (self.settle_all(a.clone(), &mut lets), self.settle_all(b.clone(), &mut lets));
            let code = self.equals(&a, &b)?;
            return Ok(self.wrap(&lets, &code));
        }
        if matches!(a.ty, Ty::Inst(_)) || matches!(b.ty, Ty::Inst(_)) {
            let out = self.split_pair(a, b, "__eq__", "__eq__", &mut |g: &mut Gen, a: &Val, b: &Val| Ok(own(g.equals(a, b)?, Ty::Bool)))?;
            if let Some(out) = out {
                return Ok(out.code);
            }
        }
        if let Some(text) = literal_str(b) {
            return self.equals_text(a, text);
        }
        if let Some(text) = literal_str(a) {
            return self.equals_text(b, text);
        }
        if is_number(&a.ty) && is_number(&b.ty) {
            if a.ty == b.ty && a.ty != Ty::Num {
                return Ok(format!("({} == {})", self.owned(a), self.owned(b)));
            }
            return self.compare_mixed("==", a, b);
        }
        match (&a.ty, &b.ty) {
            (Ty::None, Ty::None) => return Ok("true".to_string()),
            (Ty::Opt(_), Ty::None) => return Ok(self.brief(&[a], format!("{}.is_none()", self.peek(a)))),
            (Ty::None, Ty::Opt(_)) => return Ok(self.brief(&[b], format!("{}.is_none()", self.peek(b)))),
            (Ty::Dyn, Ty::None) => return Ok(self.q(&format!("eq({}, &V::None)", self.by_ref(a)))),
            (Ty::Str, Ty::Str) => {
                let by = if matches!(b.how, How::Held | How::Ref) { "" } else { "&" };
                return Ok(self.brief(&[a, b], format!("{}.same({}{})", self.peek(a), by, self.peek(b))));
            }
            (Ty::Opt(x), t) if !matches!(t, Ty::Opt(_) | Ty::Dyn | Ty::Bot) => {
                let mut lets = String::new();
                let b = self.settle(b.clone(), &mut lets);
                let t = self.temp("x");
                let test = self.equals(&reference(t.clone(), (**x).clone()), &b)?;
                let code = format!("(match {} {{ Some({}) => {}, None => false }})", self.by_ref(a), t, test);
                return Ok(self.wrap(&lets, &code));
            }
            (t, Ty::Opt(_)) if !matches!(t, Ty::Opt(_) | Ty::Dyn | Ty::Bot) => return self.equals(b, a),
            (Ty::Inst(c), Ty::Inst(d)) if self.classes[*c].family == self.classes[*d].family && !self.any_member(*c, sym("__eq__"))
                && !self.any_member(*d, sym("__eq__")) => {
                return Ok(format!("Rc::ptr_eq({}, {})", self.by_ref(a), self.by_ref(b)));
            }
            (Ty::Inst(c), Ty::Inst(d)) if self.same_equality(*c, *d) => return self.equal_objects(a, b),
            (Ty::Inst(_), _) | (_, Ty::Inst(_)) => {
                if let Some(out) = self.special_binary(a, b, "__eq__", "__eq__")? {
                    return self.truthy(&out);
                }
            }
            (Ty::Tuple(items), Ty::Dyn) | (Ty::Dyn, Ty::Tuple(items)) if a.quiet && b.quiet && !items.is_empty() => {
                // Without making a tuple, unless an object may see it
                let (t, v) = if a.ty == Ty::Dyn { (b, a) } else { (a, b) };
                let x = self.temp("x");
                let mut parts = Vec::new();
                for (i, ty) in items.iter().enumerate() {
                    let item = place(format!("{}.{}", self.recv(t), i), ty.clone());
                    parts.push(self.equals(&item, &reference(format!("(&{}[{}])", x, i), Ty::Dyn))?);
                }
                let (l, r) = (self.shown(a)?, self.shown(b)?);
                let other = self.q(&format!("eq({}, {})", l, r));
                return Ok(format!("(match {} {{ V::Tuple({}) => {}.len() == {} && {}, V::Obj(_) | V::Inst(_) => {}, _ => false }})",
                    self.by_ref(v), x, x, items.len(), parts.join(" && "), other));
            }
            (Ty::Dyn | Ty::Bot, _) | (_, Ty::Dyn | Ty::Bot) => {}
            _ => if self.rty(&a.ty) == self.rty(&b.ty) && !is_single(&a.ty) {
                return Ok(self.q(&format!("{}.equal({})", self.recv(a), self.by_ref(b))));
            },
        }
        if let (Ty::Dyn, Ty::Int) = (&a.ty, &b.ty) {
            return Ok(self.q(&format!("eq_int({}, {})", self.by_ref(a), self.owned(b))));
        }
        let (a, b) = (self.shown(a)?, self.shown(b)?);
        Ok(self.q(&format!("eq({}, {})", a, b)))
    }

    // Whether the objects of two classes all have the same method __eq__, one that may answer NotImplemented
    fn same_equality(&self, c: usize, d: usize) -> bool {
        let name = sym("__eq__");
        if self.classes[c].family != self.classes[d].family || !self.may_refuse(c, name) {
            return false;
        }
        let first = match self.find_member(c, name) {
            Some((_, Member::Method(u))) => u,
            _ => return false,
        };
        (0..self.classes.len()).all(|k| !(self.is_below(k, c) || self.is_below(k, d))
            || matches!(self.find_member(k, name), Some((_, Member::Method(u))) if u == first))
    }

    // `a == b` for them: as `b == a` if the first refuses, and whether they are the same if both do
    fn equal_objects(&mut self, a: &Val, b: &Val) -> C<String> {
        let mut lets = String::new();
        let (a, b) = (self.settle(a.clone(), &mut lets), self.settle(b.clone(), &mut lets));
        let there = self.method_of(a.clone(), sym("__eq__"), vec![b.clone()])?;
        if there.ty != Ty::Dyn {
            let test = self.truthy(&there)?;
            return Ok(self.wrap(&lets, &test));
        }
        let back = self.method_of(b.clone(), sym("__eq__"), vec![a.clone()])?;
        let (there, back) = (self.owned(&there), self.owned(&back));
        let (x, y) = (self.temp("x"), self.temp("y"));
        let (first, second) = (self.q(&format!("truth(&{})", x)), self.q(&format!("truth(&{})", y)));
        let same = format!("Rc::ptr_eq({}, {})", self.by_ref(&a), self.by_ref(&b));
        Ok(self.wrap(&lets, &format!(
            "(match {} {{ V::NotImplemented => match {} {{ V::NotImplemented => {}, {} => {} }}, {} => {} }})", there, back, same, y, second, x, first)))
    }

    fn compare_mixed(&mut self, op: &str, a: &Val, b: &Val) -> C<String> {
        if is_int(&a.ty) && is_int(&b.ty) {
            return Ok(format!("({} {} {})", self.convert(a, &Ty::Int)?, op, self.convert(b, &Ty::Int)?));
        }
        let plain_int = |v: &Val| v.ty == Ty::Int && is_plain_code(&v.code) && v.code.len() < 18;
        if (a.ty == Ty::Float || plain_int(a)) && (b.ty == Ty::Float || plain_int(b)) {
            return Ok(format!("({} {} {})", self.as_float(a)?, op, self.as_float(b)?));
        }
        Ok(format!("(num_order({}, {}) {} 0.0)", self.as_num(a)?, self.as_num(b)?, op))
    }

    fn equals_text(&mut self, a: &Val, text: &str) -> C<String> {
        Ok(match &a.ty {
            Ty::Str => self.brief(&[a], format!("{}.is({})", self.peek(a), text)),
            Ty::Dyn => self.q(&format!("is_text({}, {})", self.by_ref(a), text)),
            Ty::Opt(x) if **x == Ty::Str => format!("(match {} {{ Some(x) => x.is({}), None => false }})", self.by_ref(a), text),
            _ => {
                let a = self.shown(a)?;
                self.q(&format!("eq({}, &V::Str(Str::new({})))", a, text))
            }
        })
    }

    // `a is b`
    pub fn is_same(&mut self, a: &Val, b: &Val) -> C<String> {
        if self.is_open(a) || self.is_open(b) {
            return Ok("false".to_string());
        }
        if is_known(a) || is_known(b) {
            let mut lets = String::new();
            let (a, b) = (self.settle_all(a.clone(), &mut lets), self.settle_all(b.clone(), &mut lets));
            let code = self.is_same(&a, &b)?;
            return Ok(self.wrap(&lets, &code));
        }
        Ok(match (&a.ty, &b.ty) {
            (Ty::None, Ty::None) => "true".to_string(),
            (Ty::Opt(_), Ty::None) => self.brief(&[a], format!("{}.is_none()", self.peek(a))),
            (Ty::None, Ty::Opt(_)) => self.brief(&[b], format!("{}.is_none()", self.peek(b))),
            (Ty::Dyn | Ty::Bot, Ty::None) => self.brief(&[a], format!("matches!({}, V::None)", self.peek(a))),
            (Ty::None, Ty::Dyn | Ty::Bot) => self.brief(&[b], format!("matches!({}, V::None)", self.peek(b))),
            (Ty::Dyn, Ty::Bool) if matches!(b.code.as_str(), "true" | "false") => self.brief(&[a], format!("matches!({}, V::Bool({}))", self.peek(a), b.code)),
            (Ty::Int, Ty::Int) | (Ty::Bool, Ty::Bool) => format!("({} == {})", self.owned(a), self.owned(b)),
            (Ty::Inst(c), Ty::Inst(d)) if self.classes[*c].family == self.classes[*d].family => {
                format!("Rc::ptr_eq({}, {})", self.by_ref(a), self.by_ref(b))
            }
            (Ty::Opt(x), Ty::Inst(_)) if matches!(**x, Ty::Inst(_)) => {
                let t = self.temp("x");
                let test = self.is_same(&reference(t.clone(), (**x).clone()), b)?;
                format!("(match {} {{ Some({}) => {}, None => false }})", self.by_ref(a), t, test)
            }
            (Ty::Inst(_), Ty::Opt(x)) if matches!(**x, Ty::Inst(_)) => self.is_same(b, a)?,
            (Ty::List(x), Ty::List(y)) | (Ty::Set(x), Ty::Set(y)) if self.rty(&self.slot(*x)) == self.rty(&self.slot(*y)) => {
                format!("{}.same({})", self.recv(a), self.by_ref(b))
            }
            (Ty::Dict(_, _), Ty::Dict(_, _)) | (Ty::Row(_), Ty::Row(_)) | (Ty::Frozen(_), Ty::Frozen(_)) if self.rty(&a.ty) == self.rty(&b.ty) => {
                format!("{}.same({})", self.recv(a), self.by_ref(b))
            }
            (Ty::None, _) | (_, Ty::None) => {
                format!("({{ let _ = ({}, {}); false }})", self.by_ref(a), self.by_ref(b))
            }
            _ => {
                if let (Some(v), Some(id)) = (class_of_code(&a.code), builtin_type_code(&b.code)) {
                    return Ok(format!("is_exactly({}, {})", v, id));
                }
                let (a, b) = (self.dynamic_ref(a)?, self.dynamic_ref(b)?);
                format!("same({}, {})", a, b)
            }
        })
    }

    fn is_in(&mut self, a: &Expr, b: &Expr) -> C<String> {
        if let Ex::Tuple(items) | Ex::List(items) | Ex::Set(items) = &b.k {
            if items.len() <= 8 && !items.is_empty() && items.iter().all(|x| crate::scope::is_literal(x) || matches!(x.k, Ex::Name(_))) {
                let x = self.expr(a)?;
                let mut lets = String::new();
                let x = self.settle(x, &mut lets);
                let mut parts = Vec::new();
                for y in items.iter() {
                    let y = self.expr(y)?;
                    parts.push(if y.ty == Ty::None { self.is_same(&x, &y)? } else { self.equals(&x, &y)? });
                }
                return Ok(self.wrap(&lets, &format!("({})", parts.join(" || "))));
            }
        }
        let x = self.expr(a)?;
        let c = self.expr(b)?;
        let mut lets = String::new();
        let keeps = is_plain_code(&x.code) || c.quiet && x.quiet && (is_idle(&x) || is_idle(&c));
        let x = if keeps { x } else { self.settle_all(x, &mut lets) };
        let code = self.contains(&c, &x)?;
        Ok(self.wrap(&lets, &code))
    }

    pub fn contains(&mut self, c: &Val, x: &Val) -> C<String> {
        let c = &self.unwrap(c.clone(), "in");
        if self.is_open(c) || self.is_open(x) {
            return Ok("false".to_string());
        }
        match &c.ty {
            Ty::Str if x.ty == Ty::Str => {
                if let Some(text) = literal_str(c) {
                    let text = text.to_string();
                    return Ok(self.brief(&[x], format!("{}.contains({}.as_str())", text, self.peek(x))));
                }
                return Ok(self.brief(&[c, x], format!("{}.contains({})", self.peek(c), self.peek_ref(x))));
            }
            Ty::List(s) | Ty::Set(s) | Ty::Dict(s, _) | Ty::Row(s) | Ty::Frozen(s) => {
                if let Ty::Opt(t) = &x.ty {
                    let item = self.slot(*s);
                    if self.rty(&item) == self.rty(t) && !self.runs_code(&item) {
                        let y = self.temp("x");
                        let test = self.contains(c, &reference(y.clone(), (**t).clone()))?;
                        return Ok(format!("(match {} {{ Some({}) => {}, None => false }})", self.by_ref(x), y, test));
                    }
                }
                if let (Ty::Int | Ty::Float, Ty::Int | Ty::Float | Ty::Num) = (self.slot(*s), &x.ty) {
                    self.flow_slot(*s, &x.ty);
                }
                let item = self.slot(*s);
                // Looking for a value of another type doesn't change what the container holds.
                let fits = self.rty(&item) == self.rty(&x.ty) || matches!((&item, &x.ty), (Ty::Dyn, _) | (Ty::Opt(_), Ty::None))
                    || matches!((&item, &x.ty), (Ty::Num, Ty::Int | Ty::Float));
                if fits || item == Ty::Bot {
                    let x = if self.rty(&item) == self.rty(&x.ty) { self.by_ref(x) } else if item == Ty::Dyn { self.shown(x)? } else {
                        format!("&{}", self.convert(x, &item)?)
                    };
                    let plain = !self.runs_code(&item);
                    let code = if plain && c.quiet { self.peek(c) } else { self.recv(c) };
                    // A set stands for the frozen one with the same items.
                    let how = if item == Ty::Dyn && matches!(c.ty, Ty::Set(_) | Ty::Frozen(_)) { "holds" } else { "contains" };
                    return Ok(self.brief(&[c], self.q(&format!("{}.{}({})", code, how, x))));
                }
                let is_simple = matches!(self.slot(*s), Ty::Str | Ty::Int | Ty::Float | Ty::Num | Ty::Bool);
                if x.ty == Ty::Dyn && (is_simple || !matches!(c.ty, Ty::List(_))) {
                    return Ok(self.q(&format!("{}.has_v({})", self.recv(c), self.by_ref(x))));
                }
            }
            Ty::Range if x.ty == Ty::Int => return Ok(format!("{}.contains({})", self.recv(c), self.owned(x))),
            Ty::Tuple(items) => {
                let mut lets = String::new();
                let t = self.settle(c.clone(), &mut lets);
                let x = self.settle(x.clone(), &mut lets);
                let mut parts = Vec::new();
                for (i, ty) in items.iter().enumerate() {
                    parts.push(self.equals(&place(format!("{}.{}", t.code, i), ty.clone()), &x)?);
                }
                return Ok(self.wrap(&lets, &format!("({})", parts.join(" || "))));
            }
            Ty::Inst(i) if self.has_member(*i, sym("__contains__")) => {
                let out = self.method_of(c.clone(), sym("__contains__"), vec![x.clone()])?;
                return self.truthy(&out);
            }
            _ => {}
        }
        let (c, x) = (self.dynamic_ref(c)?, self.dynamic_ref(x)?);
        Ok(self.q(&format!("contains({}, {})", c, x)))
    }

    // Operators

    pub fn binary(&mut self, op: &'static str, a: Val, b: Val) -> C<Val> {
        let a = if matches!(b.ty, Ty::Dyn) { a } else { self.unwrap(a, op) };
        let b = if matches!(a.ty, Ty::Dyn) { b } else { self.unwrap(b, op) };
        let is_quiet = a.quiet && b.quiet;
        if matches!(a.ty, Ty::Inst(_)) || matches!(b.ty, Ty::Inst(_)) {
            let (name, other) = special(op);
            if let Some(out) = self.split_pair(&a, &b, name, other, &mut |g: &mut Gen, a: &Val, b: &Val| g.binary(op, a.clone(), b.clone()))? {
                return Ok(out);
            }
        }
        if is_number(&a.ty) && is_number(&b.ty) && op != "@" {
            let out = self.numeric(op, &a, &b)?;
            return Ok(Val { quiet: is_quiet, ..out });
        }
        if !b.quiet {
            let mut lets = String::new();
            let a = self.first(a.clone(), &b, &mut lets);
            if !lets.is_empty() {
                let out = self.binary(op, a, b)?;
                let code = self.owned(&out);
                return Ok(own(self.wrap(&lets, &code), out.ty));
            }
        }
        let out = match (&a.ty, op, &b.ty) {
            (Ty::Str, "+", Ty::Str) => {
                let right = match literal_str(&b) {
                    Some(text) => text.to_string(),
                    None => format!("{}.as_str()", self.peek(&b)),
                };
                Some(quiet(self.brief(&[&a, &b], format!("{}.add({})", self.peek(&a), right)), Ty::Str))
            }
            (Ty::Str, "*", Ty::Int | Ty::Bool) => {
                let n = self.convert(&b, &Ty::Int)?;
                Some(quiet(self.q(&format!("{}.repeat({})", self.recv(&a), n)), Ty::Str))
            }
            (Ty::Int | Ty::Bool, "*", Ty::Str | Ty::List(_)) => return self.binary(op, b, a),
            (Ty::Str, "%", _) => {
                let args = self.shown(&b)?;
                Some(own(self.q(&format!("percent({}.as_str(), {})", self.recv(&a), args)), Ty::Str))
            }
            (Ty::List(s), "+", Ty::List(t)) => {
                self.unify(*s, *t);
                Some(quiet(match (a.how, b.how) {
                    (How::Own, How::Own) => format!("{}.join({})", a.code, b.code),
                    (How::Own, _) => format!("{}.plus({})", a.code, self.by_ref(&b)),
                    _ => format!("{}.add({})", self.recv(&a), self.by_ref(&b)),
                }, a.ty.clone()))
            }
            (Ty::List(_), "*", Ty::Int | Ty::Bool) => {
                let n = self.convert(&b, &Ty::Int)?;
                Some(quiet(format!("{}.repeat({})", self.recv(&a), n), a.ty.clone()))
            }
            (Ty::Tuple(x), "+", Ty::Tuple(y)) if x.len() + y.len() <= 8 => {
                let mut lets = String::new();
                let (l, r) = (self.settle(a.clone(), &mut lets), self.settle(b.clone(), &mut lets));
                let mut vals = Vec::new();
                for (i, t) in x.iter().enumerate() {
                    vals.push(place(format!("{}.{}", l.code, i), t.clone()));
                }
                for (i, t) in y.iter().enumerate() {
                    vals.push(place(format!("{}.{}", r.code, i), t.clone()));
                }
                let made = self.tuple_val(vals)?;
                Some(own(self.wrap(&lets, &made.code), made.ty))
            }
            (Ty::Row(s), "+", Ty::Row(t)) => {
                self.unify(*s, *t);
                Some(quiet(format!("{}.add({})", self.recv(&a), self.by_ref(&b)), a.ty.clone()))
            }
            (Ty::Row(_), "*", Ty::Int | Ty::Bool) => {
                let n = self.convert(&b, &Ty::Int)?;
                Some(quiet(format!("{}.repeat({})", self.recv(&a), n), a.ty.clone()))
            }
            (Ty::Frozen(s), "|" | "&" | "-" | "^", Ty::Frozen(t) | Ty::Set(t)) => {
                self.unify(*s, *t);
                let name = set_operation(op);
                let other = format!("&{}{}", self.recv(&b), if let Ty::Set(_) = &b.ty { "" } else { ".0" });
                Some(own(format!("Frozen({})", self.q(&format!("{}.0.{}({})", self.recv(&a), name, other))), a.ty.clone()))
            }
            (Ty::Set(s), "|" | "&" | "-" | "^", Ty::Frozen(t)) => {
                self.unify(*s, *t);
                Some(own(self.q(&format!("{}.{}(&{}.0)", self.recv(&a), set_operation(op), self.recv(&b))), a.ty.clone()))
            }
            (Ty::Set(s), "|" | "&" | "-" | "^", Ty::Set(t)) => {
                self.unify(*s, *t);
                let name = set_operation(op);
                Some(own(self.q(&format!("{}.{}({})", self.recv(&a), name, self.by_ref(&b))), a.ty.clone()))
            }
            (Ty::Dict(k, v), "|", Ty::Dict(l, w)) => {
                self.unify(*k, *l);
                self.unify(*v, *w);
                Some(own(self.q(&format!("{}.merged({})", self.recv(&a), self.by_ref(&b))), a.ty.clone()))
            }
            (Ty::Inst(_), _, _) | (_, _, Ty::Inst(_)) => {
                let (name, other) = special(op);
                self.special_binary(&a, &b, name, other)?
            }
            _ => None,
        };
        if let Some(v) = out {
            return Ok(Val { quiet: v.quiet && is_quiet, ..v });
        }
        if self.is_unset(&a) {
            return Ok(Val { ty: Ty::Bot, ..a });
        }
        if self.is_unset(&b) {
            return Ok(Val { ty: Ty::Bot, ..b });
        }
        if self.gives_float(op, &a.ty, &b.ty) {
            let code = if a.ty == Ty::Float {
                format!("float_and({}, {}, {})", op_name(op), self.owned(&a), self.by_ref(&b))
            } else if b.ty == Ty::Float {
                format!("and_float({}, {}, {})", op_name(op), self.by_ref(&a), self.owned(&b))
            } else {
                format!("div_v({}, {})", self.dynamic_ref(&a)?, self.dynamic_ref(&b)?)
            };
            return Ok(own(self.q(&code), Ty::Float));
        }
        if op == "**" && !self.any_complex && !is_int(&b.ty) && !(is_number(&a.ty) && is_number(&b.ty)) {
            // A negative number to the power of a fraction
            self.any_complex = true;
            self.change("a complex number");
        }
        let (x, y) = (self.dynamic_ref(&a)?, self.dynamic_ref(&b)?);
        let code = match op {
            "+" => format!("add_v({}, {})", x, y),
            "-" => format!("sub_v({}, {})", x, y),
            "*" => format!("mul_v({}, {})", x, y),
            _ => format!("binary({}, {}, {})", op_name(op), x, y),
        };
        Ok(own(self.q(&code), Ty::Dyn))
    }

    // Whether an operator with a dynamic value gives a float or an error: one side is a float, or it's `/`, and the
    // program has nothing else that takes part in it.
    fn gives_float(&self, op: &str, a: &Ty, b: &Ty) -> bool {
        let number = |t: &Ty| matches!(t, Ty::Int | Ty::Float | Ty::Num | Ty::Bool);
        if !matches!(op, "+" | "-" | "*" | "/") || self.any_complex || !(matches!(a, Ty::Dyn) || matches!(b, Ty::Dyn)) {
            return false;
        }
        let (name, other) = special(op);
        if *a == Ty::Float {
            return !self.is_taken(sym(other), a);
        }
        if *b == Ty::Float {
            return !self.is_taken(sym(name), b);
        }
        op == "/" && (number(a) || !self.is_taken(sym(name), b)) && (number(b) || !self.is_taken(sym(other), a))
            && (*a == Ty::Dyn || number(a)) && (*b == Ty::Dyn || number(b))
    }

    // Whether a dynamic value may have the method for an operator, one that takes a value of type `with`
    fn is_taken(&self, name: Sym, with: &Ty) -> bool {
        // A module that knows nothing of timedelta doesn't get one, as long as the program itself has none.
        let here = self.units[self.fun.unit].module;
        let timed = self.timed.iter().any(|m| *m == here || !self.modules[*m].library);
        let exempt = |m: usize| self.modules[m].library && match self.modules[m].name.as_str() {
            "numbers" => true,
            "datetime" | "_pydatetime" => !timed,
            // These give a float with a float, or an error.
            "fractions" | "decimal" | "_pydecimal" => *with == Ty::Float,
            // These want no numbers, but for the lists and texts that are repeated with an int.
            "collections" | "_collections_abc" | "ipaddress" | "pathlib" | "pathlib._abc" | "pathlib._local" => *with != Ty::Dyn,
            // A proxy gives what its object gives, and the class of that counts itself.
            "_weakref" => true,
            _ => false,
        };
        self.dyn_defs.iter().any(|(m, c, n)| *n == name && !exempt(*m) && self.is_live(*c)) || self.classes.iter().any(|c| {
            c.fixed && !exempt(c.module) && self.classes[c.family].escapes && c.members.iter().any(|(n, _)| *n == name)
        })
    }

    fn numeric(&mut self, op: &'static str, a: &Val, b: &Val) -> C<Val> {
        if is_int(&a.ty) && is_int(&b.ty) {
            if a.ty == Ty::Bool && b.ty == Ty::Bool && matches!(op, "&" | "|" | "^") {
                return Ok(own(format!("({} {} {})", self.owned(a), op, self.owned(b)), Ty::Bool));
            }
            let (x, y) = (self.convert(a, &Ty::Int)?, self.convert(b, &Ty::Int)?);
            // A constant that needs more than 64 bits
            if let (Some(p), Some(q)) = (literal_int(&x), literal_int(&y)) {
                let known = match op {
                    "**" if q >= 0 => Some(if q <= 64 { p.checked_pow(q as u32) } else { None }),
                    "<<" if q >= 0 => Some(if q < 63 { (1i64 << q).checked_mul(p) } else { None }),
                    "*" => Some(p.checked_mul(q)),
                    "+" => Some(p.checked_add(q)),
                    "-" => Some(p.checked_sub(q)),
                    _ => None,
                };
                match known {
                    Some(Some(n)) => return Ok(quiet(int_literal(n), Ty::Int)),
                    Some(None) => {
                        return Ok(own(self.q(&format!("binary({}, &V::Int({}), &V::Int({}))", op_name(op), x, y)), Ty::Dyn));
                    }
                    None => {}
                }
            }
            if self.is_wide() && matches!(op, "+" | "-" | "*" | "<<") {
                let name = match op {
                    "+" => "add_v",
                    "-" => "sub_v",
                    "*" => "mul_v",
                    _ => return Ok(own(self.q(&format!("binary(Op::Shl, &V::Int({}), &V::Int({}))", x, y)), Ty::Dyn)),
                };
                return Ok(own(self.q(&format!("{}(&V::Int({}), &V::Int({}))", name, x, y)), Ty::Dyn));
            }
            let call = match op {
                "+" => "add",
                "-" => "sub",
                "*" => "mul",
                "//" => "floordiv",
                "%" => "modulo",
                "<<" => "shl",
                ">>" => "shr",
                "/" => return Ok(own(self.q(&format!("truediv({}, {})", x, y)), Ty::Float)),
                "**" => {
                    if b.code.starts_with("(-") && is_plain_code(b.code[2..].trim_end_matches(')')) {
                        return Ok(own(self.q(&format!("float_power({} as f64, {} as f64)", x, y)), Ty::Float));
                    }
                    if is_plain_code(&b.code) && !self.is_wide() {
                        return Ok(own(self.q(&format!("power({}, {})", x, y)), Ty::Int));
                    }
                    return Ok(own(self.q(&format!("binary(Op::Pow, &V::Int({}), &V::Int({}))", x, y)), Ty::Dyn));
                }
                _ => return Ok(own(format!("({} {} {})", x, op, y), Ty::Int)),
            };
            return Ok(own(self.q(&format!("{}({}, {})", call, x, y)), Ty::Int));
        }
        if matches!(op, "&" | "|" | "^" | "<<" | ">>") {
            let (x, y) = (self.dynamic_ref(a)?, self.dynamic_ref(b)?);
            return Ok(own(self.q(&format!("binary({}, {}, {})", op_name(op), x, y)), Ty::Dyn));
        }
        if a.ty == Ty::Float || b.ty == Ty::Float {
            let (x, y) = (self.as_float(a)?, self.as_float(b)?);
            let code = match op {
                "+" | "-" | "*" => return Ok(own(format!("({} {} {})", x, op, y), Ty::Float)),
                "/" => {
                    if is_plain_code(&y) && y.trim_end_matches("f64").chars().any(|c| c >= '1' && c <= '9') {
                        return Ok(own(format!("({} / {})", x, y), Ty::Float));
                    }
                    format!("float_div({}, {})", x, y)
                }
                "//" => format!("float_floordiv({}, {})", x, y),
                "%" => format!("float_modulo({}, {})", x, y),
                _ => {
                    if y == "2.0f64" {
                        format!("square({})", x)
                    } else if is_plain_code(&y) && y.ends_with(".0f64") || is_plain_code(&x) {
                        format!("float_power({}, {})", x, y)
                    } else {
                        // A negative base gives a complex number.
                        format!("float_power({}, {})", x, y)
                    }
                }
            };
            return Ok(own(self.q(&code), Ty::Float));
        }
        let (x, y) = (self.as_num(a)?, self.as_num(b)?);
        let (name, ty) = match op {
            "+" => ("num_add", Ty::Num),
            "-" => ("num_sub", Ty::Num),
            "*" => ("num_mul", Ty::Num),
            "/" => ("num_div", Ty::Float),
            "//" => ("num_floordiv", Ty::Num),
            "%" => ("num_modulo", Ty::Num),
            _ => ("num_power", Ty::Num),
        };
        Ok(own(self.q(&format!("{}({}, {})", name, x, y)), ty))
    }

    // An operator on an object of the program, by its special methods. None if only the runtime can tell.
    fn special_binary(&mut self, a: &Val, b: &Val, name: &'static str, other: &'static str) -> C<Option<Val>> {
        if let Ty::Inst(c) = &a.ty {
            if self.any_member(*c, sym(name)) {
                if self.may_refuse(*c, sym(name)) {
                    return Ok(None);
                }
                return Ok(Some(self.method_of(a.clone(), sym(name), vec![b.clone()])?));
            }
        }
        if let Ty::Inst(d) = &b.ty {
            if self.any_member(*d, sym(other)) && !matches!(a.ty, Ty::Dyn | Ty::Bot) && !self.may_refuse(*d, sym(other)) {
                let mut lets = String::new();
                let a = self.settle(a.clone(), &mut lets);
                let out = self.method_of(b.clone(), sym(other), vec![a])?;
                return Ok(Some(Val { code: self.wrap(&lets, &out.code), ..out }));
            }
        }
        Ok(None)
    }

    pub fn unary(&mut self, op: &str, a: Val) -> C<Val> {
        let a = self.unwrap(a, op);
        let is_quiet = a.quiet;
        let out = match (op, &a.ty) {
            ("-", Ty::Int | Ty::Bool) => {
                let x = self.convert(&a, &Ty::Int)?;
                own(self.q(&format!("neg({})", x)), Ty::Int)
            }
            ("-", Ty::Float) => own(format!("(-{})", self.owned(&a)), Ty::Float),
            ("-", Ty::Num) => own(self.q(&format!("num_neg({})", self.owned(&a))), Ty::Num),
            ("+", Ty::Int | Ty::Bool) => own(self.convert(&a, &Ty::Int)?, Ty::Int),
            ("+", Ty::Float | Ty::Num) => a.clone(),
            ("~", Ty::Int | Ty::Bool) => own(format!("(!{})", self.convert(&a, &Ty::Int)?), Ty::Int),
            (_, Ty::Inst(c)) => {
                let name = match op {
                    "-" => "__neg__",
                    "+" => "__pos__",
                    _ => "__invert__",
                };
                if self.has_member(*c, sym(name)) {
                    return self.method_of(a.clone(), sym(name), Vec::new());
                }
                if let Some(out) = self.split(&a, &[name], &mut |g: &mut Gen, a: &Val| g.unary(op, a.clone()))? {
                    return Ok(out);
                }
                return Ok(self.throw(&format!("type_error({})",
                    quote(&format!("bad operand type for unary {}: '{}'", op, self.py_name(&a.ty))))));
            }
            _ => {
                if self.is_open(&a) {
                    return Ok(a);
                }
                let v = self.dynamic_ref(&a)?;
                let name = match op {
                    "-" => "neg_v",
                    "+" => "pos_v",
                    _ => "invert_v",
                };
                return Ok(own(self.q(&format!("{}({})", name, v)), Ty::Dyn));
            }
        };
        Ok(Val { quiet: is_quiet, ..out })
    }

    // Items

    fn slice_parts(&mut self, s: Slice<'_>) -> C<(Vec<String>, bool)> {
        let mut out = Vec::new();
        let mut is_quiet = true;
        for (i, x) in [s.0, s.1, s.2].iter().enumerate() {
            let code = match x {
                None => if i == 2 { "1i64".to_string() } else { "None".to_string() },
                Some(x) => {
                    let v = self.expr(x)?;
                    is_quiet = is_quiet && v.quiet;
                    match (&v.ty, i) {
                        (Ty::None, 2) => "1i64".to_string(),
                        (Ty::None, _) => "None".to_string(),
                        (Ty::Int | Ty::Bool, 2) => self.convert(&v, &Ty::Int)?,
                        (Ty::Int | Ty::Bool, _) => format!("Some({})", self.convert(&v, &Ty::Int)?),
                        (Ty::Opt(t), 0 | 1) if **t == Ty::Int => self.owned(&v),
                        _ => {
                            let v = self.dynamic_ref(&v)?;
                            let part = self.q(&format!("slice_part({})", v));
                            if i == 2 { format!("{}.unwrap_or(1)", part) } else { part }
                        }
                    }
                }
            };
            out.push(code);
        }
        Ok((out, is_quiet))
    }

    fn index(&mut self, e: &Expr, obj: &Expr, i: &Expr) -> C<Val> {
        let _ = e;
        if crate::scope::is_name(i, "__name__") && matches!(crate::scope::dotted(obj), Some(p) if p.as_str() == "sys.modules") {
            let m = self.units[self.fun.unit].module;
            let code = self.module_value(m)?;
            return Ok(own(code, Ty::Dyn));
        }
        if let Ex::Slice(a, b, c) = &i.k {
            let v = self.expr(obj)?;
            let v = self.unwrap(v, "[]");
            return self.slice(v, i, (a, b, c));
        }
        // `m[i][j]` goes without a reference to the row.
        if let Ex::Index(m, first) = &obj.k {
            if !matches!(first.k, Ex::Slice(_, _, _)) {
                let m = self.expr(m)?;
                if let Ty::List(s) = &m.ty {
                    if let Ty::List(t) = self.slot(*s) {
                        let (x, y) = (self.expr(first)?, self.expr(i)?);
                        if !y.quiet {
                            let v = self.get_item(m, x)?;
                            return self.get_item(v, y);
                        }
                        if is_int(&x.ty) && is_int(&y.ty) {
                            let is_quiet = m.quiet && x.quiet && y.quiet;
                            let (x, y) = (self.convert(&x, &Ty::Int)?, self.convert(&y, &Ty::Int)?);
                            let from = if is_quiet { self.peek(&m) } else { self.recv(&m) };
                            let code = self.brief(&[&m], self.q(&format!("{}.get2({}, {})", from, x, y)));
                            return Ok(Val { quiet: is_quiet, ..own(code, self.slot(t)) });
                        }
                    }
                }
                let first = self.expr(first)?;
                let v = self.get_item(m, first)?;
                let i = self.expr(i)?;
                return self.get_item(v, i);
            }
        }
        let v = self.expr(obj)?;
        // `Stack[int]` is Stack.
        if let Ty::Class(c) = &v.ty {
            if self.classes[*c].fixed {
                return Ok(v);
            }
        }
        let i = self.expr(i)?;
        self.get_item(v, i)
    }

    fn slice(&mut self, v: Val, whole: &Expr, s: Slice<'_>) -> C<Val> {
        match &v.ty {
            Ty::List(_) | Ty::Str | Ty::Range | Ty::Row(_) => {
                let (parts, is_quiet) = self.slice_parts(s)?;
                let recv = if is_quiet { self.peek(&v) } else { self.recv(&v) };
                let code = self.brief(&[&v], self.q(&format!("{}.slice({})", recv, parts.join(", "))));
                Ok(Val { quiet: is_quiet && v.quiet, ..own(code, v.ty.clone()) })
            }
            Ty::Tuple(items) => {
                // With literal bounds the result is known.
                let bound = |x: &Option<Box<Expr>>| -> Option<Option<i64>> {
                    match x {
                        None => Some(None),
                        Some(x) => match &x.k {
                            Ex::Int(i) => Some(Some(*i)),
                            _ => None,
                        },
                    }
                };
                let n = items.len() as i64;
                if let (Some(a), Some(b), None) = (bound(s.0), bound(s.1), s.2) {
                    let fix = |x: i64| if x < 0 { (x + n).max(0) } else { x.min(n) };
                    let (from, to) = (fix(a.unwrap_or(0)), fix(b.unwrap_or(n)));
                    if from < to {
                        let mut lets = String::new();
                        let t = self.settle(v.clone(), &mut lets);
                        let mut vals = Vec::new();
                        for i in from..to {
                            vals.push(place(format!("{}.{}", t.code, i), items[i as usize].clone()));
                        }
                        let made = self.tuple_val(vals)?;
                        return Ok(own(self.wrap(&lets, &made.code), made.ty));
                    }
                }
                let (parts, _) = self.slice_parts(s)?;
                let v = self.dynamic_ref(&v)?;
                Ok(own(self.q(&format!("getslice({}, {})", v, parts.join(", "))), Ty::Dyn))
            }
            Ty::Inst(c) if self.has_member(*c, sym("__getitem__")) => {
                // The class that has the method
                let mut at = *c;
                while !self.classes[at].members.iter().any(|(n, _)| n.is("__getitem__")) {
                    match self.classes[at].base {
                        Some(b) => at = b,
                        None => break,
                    }
                }
                if self.sliced.insert(at) {
                    self.change("a slice for __getitem__");
                }
                let i = self.expr(whole)?;
                self.method_of(v, sym("__getitem__"), vec![i])
            }
            _ => {
                if self.is_unset(&v) {
                    return Ok(Val { ty: Ty::Bot, ..v });
                }
                let v = self.dynamic_ref(&v)?;
                let i = self.expr(whole)?;
                Ok(own(self.q(&format!("getitem({}, {})", v, self.by_ref(&i))), Ty::Dyn))
            }
        }
    }

    // The index that a key is, for a list or a text (`kind`). A value that is only known when the program runs is
    // one too, unless the program makes slices that have names.
    pub fn int_key(&mut self, key: &Val, kind: &str) -> C<Option<String>> {
        Ok(match &key.ty {
            Ty::Int | Ty::Bool => Some(self.convert(key, &Ty::Int)?),
            // `obj[a:b]` gives __getitem__ a slice, which it may pass on.
            Ty::Dyn if !self.has_slices && !self.modules[self.units[self.fun.unit].module].library && !self.in_getitem() => {
                Some(self.q(&format!("item_index({}, {})", self.by_ref(key), quote(kind))))
            }
            _ => None,
        })
    }

    // Whether this is a __getitem__ that may be given a slice
    fn in_getitem(&self) -> bool {
        let unit = &self.units[self.fun.unit];
        unit.def.name.is("__getitem__") && unit.class.is_some_and(|c| self.sliced.contains(&c))
    }

    // An int for range() and the like
    fn range_key(&mut self, v: &Val) -> C<Option<String>> {
        Ok(match &v.ty {
            Ty::Int | Ty::Bool => Some(self.convert(v, &Ty::Int)?),
            Ty::Dyn => Some(self.q(&format!("to_index({})", self.by_ref(v)))),
            Ty::Opt(t) if **t == Ty::Int => Some(self.q(&format!("known_index({})", self.by_ref(v)))),
            _ if self.is_unset(v) => Some("0i64".to_string()),
            _ => None,
        })
    }

    pub fn get_item(&mut self, v: Val, key: Val) -> C<Val> {
        let v = self.unwrap(v, "[]");
        let is_quiet = v.quiet && key.quiet;
        if self.is_unset(&v) {
            return Ok(Val { ty: Ty::Bot, ..v });
        }
        if self.is_open(&key) {
            // What the key is isn't known so far, which says nothing about what holds the item.
            let ty = match &v.ty {
                Ty::List(s) | Ty::Row(s) => self.slot(*s),
                Ty::Str => Ty::Str,
                Ty::Dict(_, w) => self.slot(*w),
                _ => Ty::Bot,
            };
            return Ok(Val { ty, ..key });
        }
        match &v.ty {
            Ty::List(s) => {
                if let Some(i) = self.int_key(&key, "list")? {
                    let recv = if key.quiet { self.peek(&v) } else { self.recv(&v) };
                    let ty = self.slot(*s);
                    return Ok(Val { quiet: is_quiet, ..own(self.brief(&[&v], self.q(&format!("{}.get({})", recv, i))), ty) });
                }
            }
            Ty::Row(s) => {
                if let Some(i) = self.int_key(&key, "tuple")? {
                    let recv = if key.quiet { self.peek(&v) } else { self.recv(&v) };
                    let ty = self.slot(*s);
                    return Ok(Val { quiet: is_quiet, ..own(self.brief(&[&v], self.q(&format!("{}.get({})", recv, i))), ty) });
                }
            }
            Ty::Str => {
                if let Some(i) = self.int_key(&key, "str")? {
                    let recv = if key.quiet { self.peek(&v) } else { self.recv(&v) };
                    return Ok(Val { quiet: is_quiet, ..own(self.brief(&[&v], self.q(&format!("{}.get({})", recv, i))), Ty::Str) });
                }
            }
            Ty::Range if is_int(&key.ty) => {
                let i = self.convert(&key, &Ty::Int)?;
                return Ok(Val { quiet: is_quiet, ..own(self.q(&format!("{}.get({})", self.recv(&v), i)), Ty::Int) });
            }
            Ty::Dict(k, w) => {
                self.flow_slot(*k, &key.ty);
                let (kt, wt) = (self.slot(*k), self.slot(*w));
                let k = self.key_ref(&key, &kt)?;
                let plain = !self.runs_code(&kt);
                let recv = if plain && key.quiet { self.peek(&v) } else { self.recv(&v) };
                return Ok(Val { quiet: is_quiet && plain, ..own(self.brief(&[&v], self.q(&format!("{}.get({})", recv, k))), wt) });
            }
            Ty::Tuple(items) if is_int(&key.ty) => {
                let n = items.len() as i64;
                let text = key.code.trim_start_matches('(').trim_end_matches(')').trim_end_matches("i64");
                if let Ok(i) = text.parse::<i64>() {
                    let i = if i < 0 { i + n } else { i };
                    if i < 0 || i >= n {
                        return Ok(self.throw("index_error(\"tuple index out of range\")"));
                    }
                    let ty = items[i as usize].clone();
                    return Ok(match v.how {
                        How::Place | How::Ref => Val { quiet: v.quiet, ..place(format!("{}.{}", v.code, i), ty) },
                        How::Own => own(format!("{}.{}", v.code, i), ty),
                        How::Held => own(format!("{}.{}", self.owned(&v), i), ty),
                    });
                }
                let mut ty = Ty::Bot;
                for t in items.iter() {
                    ty = self.join(&ty, t);
                }
                let mut lets = String::new();
                let t = self.settle(v.clone(), &mut lets);
                let i = self.settle(key, &mut lets);
                let mut arms = String::new();
                for (at, from) in items.iter().enumerate() {
                    let code = self.convert(&place(format!("{}.{}", t.code, at), from.clone()), &ty)?;
                    arms.push_str(&format!("{} => {}, ", at, code));
                }
                let end = self.fail("index_error(\"tuple index out of range\")");
                let i = self.convert(&i, &Ty::Int)?;
                let code = format!("(match place({}, {}) {{ {}_ => {} }})", i, n, arms, end);
                return Ok(own(self.wrap(&lets, &code), ty));
            }
            Ty::Inst(c) if self.has_member(*c, sym("__getitem__")) => {
                return self.method_of(v.clone(), sym("__getitem__"), vec![key]);
            }
            _ => {}
        }
        if self.is_open(&v) {
            return Ok(v);
        }
        let (v, key) = (self.dynamic_ref(&v)?, self.dynamic_ref(&key)?);
        Ok(own(self.q(&format!("getitem({}, {})", v, key)), Ty::Dyn))
    }

    // A reference to a key of the type that a dict or set has
    pub fn key_ref(&mut self, key: &Val, ty: &Ty) -> C<String> {
        if self.rty(&key.ty) == self.rty(ty) && !is_single(&key.ty) {
            return Ok(self.by_ref(key));
        }
        Ok(format!("&{}", self.convert(key, ty)?))
    }

    pub fn set_item(&mut self, obj: &Expr, i: &Expr, val: Val) -> C<()> {
        if self.is_globals(obj) {
            let object = self.open_module()?;
            let key = self.expr(i)?;
            let key = self.dynamic_ref(&key)?;
            let v = self.dynamic_ref(&val)?;
            let code = self.q(&format!("set_global(&{}, {}, {})", object, key, v));
            self.line(&format!("{};", code));
            return Ok(());
        }
        if let Ex::Slice(a, b, c) = &i.k {
            let v = self.expr(obj)?;
            if let Ty::List(s) = &v.ty {
                let items = match &val.ty {
                    Ty::List(t) => {
                        self.unify(*s, *t);
                        if val.how == How::Own { format!("{}.into_items()", val.code) } else {
                            format!("{}.items()", self.recv(&val))
                        }
                    }
                    _ => {
                        let (steps, ty) = self.steps_of(val)?;
                        self.flow_slot(*s, &ty);
                        let to = self.slot(*s);
                        let x = self.cast("x".to_string(), &ty, &to)?;
                        let all = self.q(&format!("gather({})", steps));
                        if x == "x" { all } else { format!("{}.into_iter().map(|x| {}).collect()", all, x) }
                    }
                };
                let (parts, _) = self.slice_parts((a, b, c))?;
                let code = self.q(&format!("{}.set_slice({}, {})", self.recv(&v), parts.join(", "), items));
                self.line(&format!("{};", code));
                return Ok(());
            }
            let key = self.expr(i)?;
            return self.put_item(v, key, val);
        }
        if let Ex::Index(m, first) = &obj.k {
            if !matches!(first.k, Ex::Slice(_, _, _)) {
                let m = self.expr(m)?;
                if let Ty::List(s) = &m.ty {
                    if let Ty::List(t) = self.slot(*s) {
                        let (x, y) = (self.expr(first)?, self.expr(i)?);
                        if !y.quiet {
                            let v = self.get_item(m, x)?;
                            return self.put_item(v, y, val);
                        }
                        if is_int(&x.ty) && is_int(&y.ty) {
                            let val = self.into_slot(&val, t)?;
                            let is_quiet = m.quiet && x.quiet && y.quiet;
                            let (x, y) = (self.convert(&x, &Ty::Int)?, self.convert(&y, &Ty::Int)?);
                            let m = if is_quiet { self.peek(&m) } else { self.recv(&m) };
                            let code = self.q(&format!("{}.set2({}, {}, {})", m, x, y, val));
                            self.line(&format!("{};", code));
                            return Ok(());
                        }
                    }
                }
                let first = self.expr(first)?;
                let v = self.get_item(m, first)?;
                let key = self.expr(i)?;
                return self.put_item(v, key, val);
            }
        }
        let v = self.expr(obj)?;
        let key = self.expr(i)?;
        self.put_item(v, key, val)
    }

    pub fn put_item(&mut self, v: Val, key: Val, val: Val) -> C<()> {
        let v = self.unwrap(v, "[]");
        if self.is_unset(&v) {
            return Ok(());
        }
        if self.is_open(&key) {
            if let Ty::List(s) | Ty::Dict(_, s) = &v.ty {
                self.flow_slot(*s, &val.ty);
            }
            return Ok(());
        }
        let code = match &v.ty {
            Ty::List(s) if is_int(&key.ty) || key.ty == Ty::Dyn => {
                match self.int_key(&key, "list")? {
                    Some(i) => {
                        let val = self.into_slot(&val, *s)?;
                        let recv = if key.quiet { self.peek(&v) } else { self.recv(&v) };
                        self.q(&format!("{}.set({}, {})", recv, i, val))
                    }
                    None => {
                        let (v, key) = (self.dynamic_ref(&v)?, self.dynamic_ref(&key)?);
                        let val = self.dynamic_ref(&val)?;
                        self.q(&format!("setitem({}, {}, {})", v, key, val))
                    }
                }
            }
            Ty::Dict(k, w) => {
                let key = self.into_slot(&key, *k)?;
                let val = self.into_slot(&val, *w)?;
                self.q(&format!("{}.set({}, {})", self.recv(&v), key, val))
            }
            Ty::Inst(c) if self.has_member(*c, sym("__setitem__")) => {
                let out = self.method_of(v.clone(), sym("__setitem__"), vec![key, val])?;
                self.owned(&out)
            }
            _ => {
                let v = self.dynamic_ref(&v)?;
                let key = self.dynamic_ref(&key)?;
                let val = self.dynamic_ref(&val)?;
                self.q(&format!("setitem({}, {}, {})", v, key, val))
            }
        };
        self.line(&format!("let _ = {};", code));
        Ok(())
    }

    pub fn delete_item(&mut self, obj: &Expr, i: &Expr) -> C<()> {
        let v = self.expr(obj)?;
        if let (Ex::Slice(a, b, c), Ty::List(_)) = (&i.k, &v.ty) {
            let (parts, _) = self.slice_parts((a, b, c))?;
            let code = self.q(&format!("{}.delete_slice({})", self.recv(&v), parts.join(", ")));
            self.line(&format!("{};", code));
            return Ok(());
        }
        let key = self.expr(i)?;
        if self.is_open(&v) || self.is_open(&key) {
            return Ok(());
        }
        let code = match &v.ty {
            Ty::List(_) if is_int(&key.ty) || key.ty == Ty::Dyn && !self.has_slices => {
                let i = match self.int_key(&key, "list")? {
                    Some(i) => i,
                    None => self.convert(&key, &Ty::Int)?,
                };
                self.q(&format!("{}.delete({})", self.recv(&v), i))
            }
            Ty::Dict(k, _) => {
                self.flow_slot(*k, &key.ty);
                let kt = self.slot(*k);
                let key = self.key_ref(&key, &kt)?;
                self.q(&format!("{}.delete({})", self.recv(&v), key))
            }
            Ty::Inst(c) if self.has_member(*c, sym("__delitem__")) => {
                let out = self.method_of(v.clone(), sym("__delitem__"), vec![key])?;
                self.owned(&out)
            }
            _ => {
                let (v, key) = (self.dynamic_ref(&v)?, self.dynamic_ref(&key)?);
                self.q(&format!("delitem({}, {})", v, key))
            }
        };
        self.line(&format!("let _ = {};", code));
        Ok(())
    }

    // Text

    // Code that adds the text of a value to the string `out`
    pub fn show_into(&mut self, v: &Val, out: &str) -> C<String> {
        if let Some(text) = literal_str(v) {
            return Ok(format!("{}.push_str({});", out, text));
        }
        Ok(match &v.ty {
            Ty::Str => format!("{}.push_str({}.as_str());", out, self.peek(v)),
            Ty::None if v.quiet => format!("{}.push_str(\"None\");", out),
            Ty::Dyn | Ty::Bot => format!("{};", self.q(&format!("show_v({}, &mut {})", self.by_ref(v), out))),
            t if is_single(t) => {
                let v = self.dynamic_ref(v)?;
                format!("{};", self.q(&format!("show_v({}, &mut {})", v, out)))
            }
            _ => format!("{};", self.q(&format!("{}.show(&mut {})", self.recv(v), out))),
        })
    }

    // Adds str(v) to a Builder
    fn build_into(&mut self, v: &Val, out: &str) -> C<String> {
        if literal_str(v).is_some() || v.ty == Ty::None && v.quiet {
            return self.show_into(v, out);
        }
        Ok(match &v.ty {
            Ty::Str => format!("{}.add({}.as_bytes());", out, self.peek(v)),
            Ty::Int => format!("{}.add(int_text({}).as_bytes());", out, self.owned(v)),
            Ty::Dyn | Ty::Bot => format!("{};", self.q(&format!("{}.show({})", out, self.by_ref(v)))),
            t if is_single(t) => {
                let v = self.dynamic_ref(v)?;
                format!("{};", self.q(&format!("{}.show({})", out, v)))
            }
            _ => format!("{};", self.q(&format!("{}.show_typed({})", out, self.by_ref(v)))),
        })
    }

    pub fn fstring(&mut self, parts: &Vec<FPart>) -> C<Val> {
        let out = self.temp("s");
        let mut code = format!("({{ let mut {} = Builder::new(); ", out);
        self.add_parts(parts, &out, &mut code)?;
        code.push_str(&format!("{}.end() }})", out));
        Ok(own(code, Ty::Str))
    }

    // `text % values`, taken apart here so that each value keeps its type. None leaves it to the runtime.
    fn percent_text(&mut self, text: &str, values: &Expr) -> C<Option<Val>> {
        let parts = match percent_parts(text) {
            Some(parts) => parts,
            None => return Ok(None),
        };
        let mut vals = Vec::new();
        match &values.k {
            Ex::Tuple(items) if !items.iter().any(|x| matches!(x.k, Ex::Star(_))) => {
                for x in items.iter() {
                    vals.push(self.expr(x)?);
                }
            }
            _ => {
                let v = self.expr(values)?;
                match &v.ty {
                    Ty::Bot if self.is_open(&v) => return Ok(Some(Val { ty: Ty::Str, ..v })),
                    Ty::Int | Ty::Bool | Ty::Float | Ty::Num | Ty::Str | Ty::None | Ty::Inst(_) | Ty::List(_) | Ty::Set(_) => vals.push(v),
                    _ => return Ok(None),
                }
            }
        }
        if parts.iter().filter(|(_, _, kind)| *kind != '%').count() != vals.len() {
            return Ok(None);
        }
        // All values are there before the first one shows itself.
        let mut lets = String::new();
        if vals.len() > 1 {
            vals = vals.into_iter().map(|v| if is_idle(&v) && !matches!(v.how, How::Held) { v } else { self.settle_all(v, &mut lets) }).collect();
        }
        let out = self.temp("s");
        let mut code = format!("let mut {} = Builder::new(); ", out);
        let mut at = 0;
        for (lit, spec, kind) in parts.iter() {
            if !lit.is_empty() {
                code.push_str(&format!("{}.push_str({}); ", out, quote(lit)));
            }
            if *kind == '%' {
                continue;
            }
            let v = vals[at].clone();
            at += 1;
            let v = if v.ty == Ty::Bool && !matches!(kind, 's' | 'r') { own(self.convert(&v, &Ty::Int)?, Ty::Int) } else { v };
            let shown = spec.is_empty();
            let line = match (kind, &v.ty) {
                ('s', _) if shown => self.build_into(&v, &out)?,
                ('r', _) if shown => {
                    let v = self.text_of(&v, true)?;
                    self.build_into(&v, &out)?
                }
                ('s' | 'r', _) => {
                    let v = self.text_of(&v, *kind == 'r')?;
                    let spec = if spec.starts_with('<') || spec.starts_with('.') { spec.to_string() } else { format!(">{}", spec) };
                    let made = self.format_val(&v, &quote(&spec))?;
                    format!("{}.add({}.as_bytes());", out, made)
                }
                ('d', Ty::Int) if shown => self.build_into(&v, &out)?,
                ('d' | 'x' | 'X' | 'o', Ty::Int) if !spec.contains('.') => {
                    let made = self.format_val(&v, &quote(&format!("{}{}", spec, kind)))?;
                    format!("{}.add({}.as_bytes());", out, made)
                }
                ('f' | 'F' | 'e' | 'E' | 'g' | 'G', Ty::Int | Ty::Float) => {
                    let made = self.format_val(&v, &quote(&format!("{}{}", spec, kind)))?;
                    format!("{}.add({}.as_bytes());", out, made)
                }
                _ => {
                    let x = self.dynamic(&v)?;
                    let spec = match spec.strip_prefix('<') {
                        Some(rest) => format!("-{}", rest),
                        None => spec.to_string(),
                    };
                    let made = self.q(&format!("percent({}, &tuple(vec![{}]))", quote(&format!("%{}{}", spec, kind)), x));
                    format!("{}.add({}.as_bytes());", out, made)
                }
            };
            code.push_str(&line);
            code.push(' ');
        }
        Ok(Some(own(format!("({{ {}{}{}.end() }})", lets, code, out), Ty::Str)))
    }

    fn add_parts(&mut self, parts: &Vec<FPart>, out: &str, code: &mut String) -> C<()> {
        for p in parts.iter() {
            match p {
                FPart::Lit(s) => code.push_str(&format!("{}.push_str({}); ", out, quote(s))),
                FPart::Value(e, conv, spec) => {
                    let mut v = self.expr(e)?;
                    if *conv != ' ' {
                        v = if *conv == 'a' {
                            let x = self.shown(&v)?;
                            own(self.q(&format!("convert({}, 'a')", x)), Ty::Dyn)
                        } else {
                            self.text_of(&v, *conv == 'r')?
                        };
                    }
                    if spec.is_empty() {
                        let show = self.plain_part(v, out)?;
                        code.push_str(&show);
                        code.push(' ');
                        continue;
                    }
                    let spec_code = if spec.len() == 1 {
                        match &spec[0] {
                            FPart::Lit(s) => quote(s),
                            _ => format!("{}.as_str()", self.fstring(spec)?.code),
                        }
                    } else {
                        format!("{}.as_str()", self.fstring(spec)?.code)
                    };
                    let made = self.format_val(&v, &spec_code)?;
                    code.push_str(&format!("{}.add({}.as_bytes()); ", out, made));
                }
            }
        }
        Ok(())
    }

    // Adds format(v) to a Builder
    pub fn plain_part(&mut self, v: Val, out: &str) -> C<String> {
        let mut v = v;
        if matches!(v.ty, Ty::Dyn | Ty::Inst(_)) && self.has_format {
            let x = self.dynamic_ref(&v)?;
            v = own(self.q(&format!("format_v({}, \"\")", x)), Ty::Str);
        }
        self.build_into(&v, out)
    }

    // format(v, spec), where `spec` is code of type &str
    pub fn format_val(&mut self, v: &Val, spec: &str) -> C<String> {
        let code = match &v.ty {
            Ty::Int => format!("format_int({}, {})", self.owned(v), spec),
            Ty::Float => format!("format_float({}, {})", self.owned(v), spec),
            Ty::Str => format!("format_str({}, {})", self.by_ref(v), spec),
            _ => {
                let v = self.shown(v)?;
                format!("format_v({}, {})", v, spec)
            }
        };
        Ok(self.q(&code))
    }

    // str(v) or repr(v)
    pub fn text_of(&mut self, v: &Val, repr: bool) -> C<Val> {
        if v.ty == Ty::Str && !repr {
            return Ok(v.clone());
        }
        let name = if repr { "repr" } else { "text" };
        let code = match &v.ty {
            Ty::Int => return Ok(Val { quiet: v.quiet, ..own(format!("int_text({})", self.owned(v)), Ty::Str) }),
            t if is_single(t) => {
                let v = self.dynamic_ref(v)?;
                format!("{}({})", name, v)
            }
            _ => format!("{}({})", name, self.by_ref(v)),
        };
        Ok(own(self.q(&code), Ty::Str))
    }

    // Comprehensions and generators

    fn comp(&mut self, e: &Expr, kind: CompKind, item: &Expr, value: &Option<Box<Expr>>, fors: &Rc<Vec<For>>) -> C<Val> {
        if kind == CompKind::Gen && !self.inline.contains_key(&e.id) {
            return self.genexp(e, fors);
        }
        let out = self.temp("c");
        let s = self.site(e.id, 0);
        let w = self.site(e.id, 1);
        let code = self.capture(&mut |g: &mut Gen| {
            g.loops(e.id, fors, None, &mut |g: &mut Gen, _| {
                match (kind, value) {
                    (CompKind::Dict, Some(value)) => {
                        let k = g.expr(item)?;
                        let k = g.into_slot(&k, s)?;
                        let v = g.expr(value)?;
                        let v = g.into_slot(&v, w)?;
                        let run = g.q(&format!("{}.set({}, {})", out, k, v));
                        g.line(&format!("{};", run));
                    }
                    (CompKind::Set, _) => {
                        let v = g.expr(item)?;
                        let v = g.into_slot(&v, s)?;
                        let run = g.q(&format!("{}.add({})", out, v));
                        g.line(&format!("{};", run));
                    }
                    _ => {
                        let v = g.expr(item)?;
                        let v = g.into_slot(&v, s)?;
                        g.line(&format!("{}.push({});", out, v));
                    }
                }
                Ok(())
            })
        })?;
        let item = self.rty(&self.slot(s));
        Ok(match kind {
            CompKind::Dict => {
                let value = self.rty(&self.slot(w));
                own(format!("({{ let {}: Dict<{}, {}> = Dict::new();\n{}{} }})", out, item, value, code, out), Ty::Dict(s, w))
            }
            CompKind::Set => own(format!("({{ let {}: Set<{}> = Set::new();\n{}{} }})", out, item, code, out), Ty::Set(s)),
            _ => own(format!("({{ let mut {}: Vec<{}> = Vec::new();\n{}List::of({}) }})", out, item, code, out), Ty::List(s)),
        })
    }

    // Writes the loops of a comprehension around what `body` writes. `body` gets the label of the innermost loop.
    pub fn loops(
        &mut self, id: usize, fors: &Rc<Vec<For>>, first: Option<Val>, body: &mut dyn FnMut(&mut Gen, &str) -> C<()>,
    ) -> C<()> {
        let depth = self.scan.comps.len();
        self.declare_comp_vars(id);
        let done = self.loop_at(id, fors, 0, first, depth, body);
        self.scan.comps.truncate(depth);
        done
    }

    fn loop_at(
        &mut self, id: usize, fors: &Rc<Vec<For>>, at: usize, first: Option<Val>, depth: usize,
        body: &mut dyn FnMut(&mut Gen, &str) -> C<()>,
    ) -> C<()> {
        let f = &fors[at];
        let label = self.temp("l");
        let own_vars = match self.comp_vars.get(&id) {
            Some(own) => own.clone(),
            None => Vec::new(),
        };
        let open = |g: &mut Gen| {
            // The names of this loop are in reach from here on.
            let mut names = Vec::new();
            pattern_of(&f.target, &mut names);
            for n in names {
                if !g.scan.comps[depth..].iter().any(|(m, _)| *m == n) {
                    if let Some((_, v)) = own_vars.iter().find(|(m, _)| *m == n) {
                        g.scan.comps.push((n, *v));
                    }
                }
            }
        };
        let inner = label.clone();
        let mut within = |g: &mut Gen, item: Val| -> C<()> {
            open(g);
            g.assign(&f.target, item, true)?;
            for c in f.ifs.iter() {
                match g.known_test(c)? {
                    Some(true) => continue,
                    Some(false) => {
                        g.line(&format!("if true {{ continue '{}; }}", inner));
                        continue;
                    }
                    None => {}
                }
                let test = g.cond(c)?;
                g.line(&format!("if !{} {{ continue '{}; }}", test, inner));
            }
            if at + 1 < fors.len() {
                g.loop_at(id, fors, at + 1, None, depth, body)
            } else {
                body(g, &inner)
            }
        };
        // Only the first iterable sees the names of a class body around.
        let mut step = |g: &mut Gen, item: Val| -> C<()> {
            let hidden = std::mem::take(&mut g.fun.body);
            let done = within(g, item);
            g.fun.body = hidden;
            done
        };
        if f.is_async {
            let it = match first {
                Some(v) => v,
                None => self.expr(&f.iter)?,
            };
            return self.each_async(it, &label, &mut step);
        }
        match first {
            Some(v) => {
                let (steps, ty) = self.steps_of(v)?;
                self.each_step(&steps, ty, &label, &mut step)
            }
            None => self.each(&f.iter, &label, &mut step),
        }
    }

    fn genexp(&mut self, e: &Expr, fors: &Rc<Vec<For>>) -> C<Val> {
        let u = match self.unit_of.get(&e.id) {
            Some(u) => *u,
            None => return self.err("an unknown generator expression"),
        };
        if fors[0].is_async {
            let it = self.expr(&fors[0].iter)?;
            let it = self.dynamic(&it)?;
            let first = self.q(&format!("async_iter(&{})", it));
            let p = self.units[u].params[0];
            self.flow_var(p, &Ty::Dyn);
            let given = self.given_args(u)?;
            let code = self.unit_call(u, given, vec![format!("&{}", first)]);
            return Ok(self.finish_call(u, code));
        }
        let (steps, ty) = self.steps(&fors[0].iter, true)?;
        let s = self.site(e.id, 0);
        self.flow_slot(s, &ty);
        let to = self.slot(s);
        let first = self.boxed_steps(steps, &ty, &to)?;
        let p = self.units[u].params[0];
        self.flow_var(p, &Ty::Iter(s));
        let kept = self.vars[p].ty.clone();
        let first = if kept == Ty::Dyn { self.cast(first, &Ty::Iter(s), &kept)? } else { first };
        let given = self.given_args(u)?;
        let code = self.unit_call(u, given, vec![format!("&{}", first)]);
        Ok(self.finish_call(u, code))
    }

    // Steps as an iterator of its own, of a given item type
    pub fn boxed_steps(&mut self, steps: String, from: &Ty, to: &Ty) -> C<String> {
        if self.rty(from) == self.rty(to) {
            return Ok(if steps.starts_with("Iter::new(") { steps } else { format!("Iter::new({})", steps) });
        }
        let x = self.cast("x".to_string(), from, to)?;
        Ok(format!("Iter::new(same_steps({}, |x| Ok({})))", steps, x))
    }

    pub fn write_genexp(&mut self, u: usize) -> C<()> {
        let fors = match &self.units[u].fors {
            Some(f) => f.clone(),
            None => return Ok(()),
        };
        let id = self.units[u].expr_id;
        let item = match &self.units[u].item {
            Some(item) => item.clone(),
            None => return Ok(()),
        };
        let p = self.units[u].params[0];
        let first = self.read_var(p);
        self.loops(id, &fors, Some(first), &mut |g: &mut Gen, _| {
            let v = g.expr(&item)?;
            let v = g.give(&v)?;
            g.line(&format!("let _ = {};", v.code));
            Ok(())
        })
    }

    // `yield v`
    fn give(&mut self, v: &Val) -> C<Val> {
        let s = self.units[self.fun.unit].yields;
        if self.units[self.fun.unit].is_agen {
            self.flow_slot(s, &Ty::Dyn);
            let code = self.dynamic(v)?;
            return Ok(own(self.q(&format!("co.give_item({}).await", code)), Ty::Dyn));
        }
        let code = self.into_slot(v, s)?;
        Ok(own(self.q(&format!("co.give({}).await", code)), Ty::Dyn))
    }

    // A value that is waited for, and whether that is done: a call of a function that the compiler knows makes no
    // generator or coroutine.
    fn waited(&mut self, v: &Expr) -> C<(Val, bool)> {
        let before = std::mem::replace(&mut self.awaited, false);
        self.direct = if let Ex::Call(_, _) = &v.k { Some(v.id) } else { None };
        let out = self.expr(v)?;
        self.direct = None;
        Ok((out, std::mem::replace(&mut self.awaited, before)))
    }

    pub fn give_all(&mut self, v: Val) -> C<Val> {
        let s = self.units[self.fun.unit].yields;
        if self.is_unset(&v) {
            return Ok(Val { ty: Ty::Bot, ..v });
        }
        let v = self.unwrap(v, "iteration");
        if let Ty::Inst(c) = &v.ty {
            if self.has_member(*c, sym("__iter__")) {
                let before = std::mem::replace(&mut self.awaited, false);
                let args = crate::calls::Args { direct: true, ..crate::calls::plain_args(Vec::new()) };
                let it = self.method_val(v, sym("__iter__"), &args)?;
                return if std::mem::replace(&mut self.awaited, before) { Ok(it) } else { self.give_all(it) };
            }
        }
        if let Ty::Iter(t) = &v.ty {
            self.unify(s, *t);
            return Ok(own(self.q(&format!("co.give_all({}).await", self.owned(&v))), Ty::Dyn));
        }
        if !matches!(v.ty, Ty::Dyn | Ty::Bot) {
            let (steps, ty) = self.steps_of(v)?;
            self.flow_slot(s, &ty);
            let code = self.capture(&mut |g: &mut Gen| {
                let label = g.temp("l");
                g.each_step(&steps, ty.clone(), &label, &mut |g: &mut Gen, x: Val| {
                    let x = g.give(&x)?;
                    g.line(&format!("let _ = {};", x.code));
                    Ok(())
                })
            })?;
            return Ok(own(format!("({{ {} V::None }})", code), Ty::Dyn));
        }
        self.flow_slot(s, &Ty::Dyn);
        let v = self.dynamic(&v)?;
        Ok(own(self.q(&format!("give_from(&co, {}).await", v)), Ty::Dyn))
    }

    pub fn await_val(&mut self, v: Val) -> C<Val> {
        if self.is_unset(&v) {
            return Ok(Val { ty: Ty::Bot, ..v });
        }
        let s = self.units[self.fun.unit].yields;
        self.flow_slot(s, &Ty::Dyn);
        let v = self.dynamic(&v)?;
        Ok(own(self.q(&format!("wait_for(&co, {}).await", v)), Ty::Dyn))
    }

    // Loops

    // `async for`
    pub fn each_async(&mut self, it: Val, label: &str, body: &mut dyn FnMut(&mut Gen, Val) -> C<()>) -> C<()> {
        let s = self.units[self.fun.unit].yields;
        self.flow_slot(s, &Ty::Dyn);
        let (m, x) = (self.temp("m"), self.temp("x"));
        let it = self.dynamic(&it)?;
        let it = self.q(&format!("async_iter(&{})", it));
        self.line("{");
        self.line(&format!("let {}: V = {};", m, it));
        self.line(&format!("'{}: loop {{", label));
        let step = self.q(&format!("next_async(&co, &{}).await", m));
        self.line(&format!("let {}: V = match {} {{ Some(x) => x, None => break '{} }};", x, step, label));
        body(self, place(x, Ty::Dyn))?;
        self.line("}");
        self.line("}");
        Ok(())
    }

    // Writes a loop over what an expression gives.
    pub fn each(&mut self, e: &Expr, label: &str, body: &mut dyn FnMut(&mut Gen, Val) -> C<()>) -> C<()> {
        if let Ex::Comp(CompKind::Gen, item, _, fors) = &e.k {
            if self.inline.contains_key(&e.id) {
                return self.loops(e.id, fors, None, &mut |g: &mut Gen, _| {
                    let v = g.expr(item)?;
                    body(g, v)
                });
            }
        }
        if let Some(args) = self.builtin_args(e, "range") {
            let mut vals = Vec::new();
            for a in args.iter() {
                let v = self.expr(&a.value)?;
                vals.push(match &v.ty {
                    Ty::Opt(t) if **t == Ty::Int => own(self.range_key(&v)?.unwrap_or_default(), Ty::Int),
                    _ => v,
                });
            }
            let step = match args.len() {
                3 => match &args[2].value.k {
                    Ex::Int(i) if *i != 0 => Some(*i),
                    _ => None,
                },
                _ => Some(1),
            };
            if let (true, Some(step)) = (vals.iter().all(|v| is_int(&v.ty)) && !vals.is_empty() && vals.len() <= 3, step) {
                let (n, end) = (self.temp("n"), self.temp("z"));
                let (start, stop) = if vals.len() == 1 { ("0i64".to_string(), self.convert(&vals[0], &Ty::Int)?) } else {
                    (self.convert(&vals[0], &Ty::Int)?, self.convert(&vals[1], &Ty::Int)?)
                };
                self.line(&format!("let mut {}: i64 = {};", n, start));
                self.line(&format!("let {}: i64 = {};", end, stop));
                self.line(&format!("'{}: while {} {} {} {{", label, n, if step > 0 { "<" } else { ">" }, end));
                let i = self.temp("i");
                self.line(&format!("let {}: i64 = {};", i, n));
                let next = if step == 1 { format!("{}.wrapping_add(1)", n) } else { format!("{}.saturating_add({})", n, step) };
                self.line(&format!("{} = {};", n, next));
                body(self, quiet(i, Ty::Int))?;
                self.line("}");
                return Ok(());
            }
        }
        if let Some(args) = self.builtin_args(e, "map") {
            if args.len() == 2 {
                if let Some(f) = self.plain_function(&args[0].value)? {
                    return self.each(&args[1].value, label, &mut |g: &mut Gen, x: Val| {
                        let y = g.apply(&f, x)?;
                        body(g, y)
                    });
                }
            }
        }
        if let Some(args) = self.builtin_args(e, "filter") {
            if args.len() == 2 {
                if let Some(f) = self.plain_function(&args[0].value)? {
                    let inner = label.to_string();
                    return self.each(&args[1].value, label, &mut |g: &mut Gen, x: Val| {
                        let mut lets = String::new();
                        let x = g.settle(x, &mut lets);
                        g.line(&lets);
                        let y = g.apply(&f, x.clone())?;
                        let test = g.truthy(&y)?;
                        g.line(&format!("if !{} {{ continue '{}; }}", test, inner));
                        body(g, x)
                    });
                }
            }
        }
        let (steps, ty) = self.steps(e, false)?;
        self.each_step(&steps, ty, label, body)
    }

    pub fn each_step(&mut self, steps: &str, ty: Ty, label: &str, body: &mut dyn FnMut(&mut Gen, Val) -> C<()>) -> C<()> {
        let (it, x) = (self.temp("it"), self.temp("x"));
        // The iterator goes right after the loop, with what a generator still has to do.
        self.line("{");
        self.line(&format!("let mut {} = {};", it, steps));
        self.line(&format!("'{}: loop {{", label));
        let step = self.q(&format!("{}.step()", it));
        let line = format!("let {}: {} = match {} {{ Some(x) => x, None => break '{} }};", x, self.rty(&ty), step, label);
        self.line(&line);
        body(self, quiet(x, ty))?;
        self.line("}");
        self.line("}");
        Ok(())
    }

    // The arguments of a call of a builtin function, if the expression is one with plain arguments only
    pub fn builtin_args<'a>(&self, e: &'a Expr, name: &str) -> Option<&'a Vec<Arg>> {
        match &e.k {
            Ex::Call(f, args) => {
                if crate::scope::is_name(f, name) && self.is_free(sym(name)) && args.iter().all(|a| a.kind == ArgKind::Pos) {
                    Some(args)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    // A function that map() or filter() gets, if the types say which it is
    fn plain_function(&mut self, e: &Expr) -> C<Option<Applied>> {
        if let Ex::Name(n) = &e.k {
            let text = n.text();
            if self.is_free(*n) && crate::calls::is_plain_builtin(&text) {
                return Ok(Some(Applied::Builtin(text.to_string())));
            }
        }
        let f = self.expr(e)?;
        Ok(match &f.ty {
            Ty::Func(_) | Ty::Native(_) => Some(Applied::Function(f)),
            Ty::None => Some(Applied::Itself),
            _ => None,
        })
    }

    fn apply(&mut self, f: &Applied, x: Val) -> C<Val> {
        match f {
            Applied::Builtin(name) => self.call_builtin(name, vec![x]),
            Applied::Function(f) => self.call_value(f.clone(), vec![x]),
            Applied::Itself => Ok(x),
        }
    }

    // Whether enumerate() starts from a number that has 64 bits
    pub fn counts_plainly(&mut self, start: &Arg) -> C<bool> {
        let ty = self.expr(&start.value)?.ty;
        Ok(ty != Ty::Dyn || self.is_open(&own(String::new(), ty)))
    }

    // Code of a type that has `step`, for the items that an expression gives. With `keep` it has to outlive
    // this function.
    pub fn steps(&mut self, e: &Expr, keep: bool) -> C<(String, Ty)> {
        if let Some(args) = self.builtin_args(e, "range") {
            if args.len() >= 1 && args.len() <= 3 {
                if let Some(r) = self.range(args)? {
                    return Ok((format!("{}.iter()", r), Ty::Int));
                }
            }
        }
        if let Ex::Call(f, args) = &e.k {
            if crate::scope::is_name(f, "enumerate") && self.is_free(sym("enumerate")) && (args.len() == 1 || args.len() == 2)
                && args[0].kind == ArgKind::Pos && args.iter().all(|a| !matches!(a.kind, ArgKind::Star | ArgKind::DStar))
                && (args.len() == 1 || self.counts_plainly(&args[1])?)
            {
                let (steps, ty) = self.steps(&args[0].value, keep)?;
                let from = if args.len() == 2 {
                    let v = self.expr(&args[1].value)?;
                    match self.range_key(&v)? {
                        Some(i) => i,
                        None => return self.err("enumerate() needs an int to start from"),
                    }
                } else {
                    "0i64".to_string()
                };
                return Ok((format!("enumerate({}, {})", steps, from), tuple_of(vec![Ty::Int, ty])));
            }
        }
        if let Some(args) = self.builtin_args(e, "map") {
            if args.len() == 2 {
                let f = self.plain_function(&args[0].value)?;
                let f = match f {
                    Some(Applied::Function(_)) if keep => None,
                    f => f,
                };
                if let Some(f) = f {
                    let (steps, ty) = self.steps(&args[1].value, keep)?;
                    let x = self.temp("x");
                    self.fun.errs.push(String::new());
                    let y = self.apply(&f, own(x.clone(), ty.clone()))?;
                    let out = self.kept(&y.ty);
                    let code = self.convert(&y, &out)?;
                    self.fun.errs.pop();
                    return Ok((format!("map_steps({}, |{}: {}| -> R<{}> {{ Ok({}) }})", steps, x, self.rty(&ty), self.rty(&out), code), out));
                }
            }
        }
        if let Some(args) = self.builtin_args(e, "zip") {
            if args.len() == 2 || args.len() == 3 {
                let mut parts = Vec::new();
                let mut tys = Vec::new();
                for a in args.iter() {
                    let (steps, ty) = self.steps(&a.value, keep)?;
                    parts.push(steps);
                    tys.push(ty);
                }
                return Ok((format!("{}({})", if args.len() == 2 { "zip" } else { "zip3" }, parts.join(", ")), tuple_of(tys)));
            }
        }
        if let Some(args) = self.builtin_args(e, "reversed") {
            if args.len() == 1 {
                if let Some(parts) = self.builtin_args(&args[0].value, "range") {
                    if let Some(r) = self.range(parts)? {
                        return Ok((format!("{}.iter_back()", r), Ty::Int));
                    }
                }
                let v = self.expr(&args[0].value)?;
                match &v.ty {
                    Ty::List(s) => return Ok((format!("{}.iter_back()", self.recv(&v)), self.slot(*s))),
                    Ty::Row(s) => return Ok((format!("List::of({}.items()).iter_back()", self.recv(&v)), self.slot(*s))),
                    Ty::Range => return Ok((format!("{}.iter_back()", self.recv(&v)), Ty::Int)),
                    Ty::Dict(k, _) => return Ok((format!("{}.iter_back()", self.recv(&v)), self.slot(*k))),
                    Ty::Tuple(_) => {
                        let (code, ty) = self.tuple_list(&v)?;
                        return Ok((format!("{}.iter_back()", code), ty));
                    }
                    _ => {
                        let out = self.call_builtin("reversed", vec![v])?;
                        return self.steps_of(out);
                    }
                }
            }
        }
        if let Ex::Call(f, args) = &e.k {
            if let (Ex::Attr(obj, name), true) = (&f.k, args.is_empty()) {
                if name.is("items") || name.is("values") || name.is("keys") {
                    let v = self.expr(obj)?;
                    if let Ty::Dict(k, w) = &v.ty {
                        let (kt, wt) = (self.slot(*k), self.slot(*w));
                        let recv = self.recv(&v);
                        return Ok(match name.text().as_str() {
                            "items" => (format!("{}.items()", recv), tuple_of(vec![kt, wt])),
                            "values" => (format!("{}.values()", recv), wt),
                            _ => (format!("{}.iter()", recv), kt),
                        });
                    }
                    let out = self.method_of(v, *name, Vec::new())?;
                    return self.steps_of(out);
                }
            }
        }
        let v = self.expr(e)?;
        self.steps_of(v)
    }

    pub fn range(&mut self, args: &Vec<Arg>) -> C<Option<String>> {
        let mut parts = Vec::new();
        for a in args.iter() {
            let v = self.expr(&a.value)?;
            match self.range_key(&v)? {
                Some(i) => parts.push(i),
                None => return Ok(None),
            }
        }
        if parts.is_empty() || parts.len() > 3 {
            return Ok(None);
        }
        if parts.len() == 1 {
            parts.insert(0, "0i64".to_string());
        }
        if parts.len() == 2 {
            parts.push("1i64".to_string());
        }
        Ok(Some(self.q(&format!("Range::new({})", parts.join(", ")))))
    }

    // A tuple as a list, for a loop
    fn tuple_list(&mut self, v: &Val) -> C<(String, Ty)> {
        let items = match &v.ty {
            Ty::Tuple(items) => items.clone(),
            _ => return self.err("a tuple was needed"),
        };
        let mut ty = Ty::Bot;
        for t in items.iter() {
            ty = self.join(&ty, t);
        }
        let mut lets = String::new();
        let t = self.settle(v.clone(), &mut lets);
        let mut parts = Vec::new();
        for (i, from) in items.iter().enumerate() {
            parts.push(self.convert(&place(format!("{}.{}", t.code, i), from.clone()), &ty)?);
        }
        Ok((self.wrap(&lets, &format!("List::of(vec![{}])", parts.join(", "))), ty))
    }

    pub fn steps_of(&mut self, v: Val) -> C<(String, Ty)> {
        let v = self.unwrap(v, "iteration");
        Ok(match &v.ty {
            Ty::List(s) | Ty::Set(s) | Ty::Dict(s, _) | Ty::Row(s) | Ty::Frozen(s) => (format!("{}.iter()", self.recv(&v)), self.slot(*s)),
            Ty::Str => (format!("{}.iter()", self.recv(&v)), Ty::Str),
            Ty::Range => (format!("{}.iter()", self.recv(&v)), Ty::Int),
            Ty::Iter(s) => (self.owned(&v), self.slot(*s)),
            Ty::Tuple(_) => {
                let (code, ty) = self.tuple_list(&v)?;
                (format!("{}.iter()", code), ty)
            }
            Ty::Inst(c) if self.has_member(*c, sym("__iter__")) => {
                let it = self.method_of(v.clone(), sym("__iter__"), Vec::new())?;
                if let Ty::Inst(d) = &it.ty {
                    if self.has_member(*d, sym("__next__")) {
                        let t = self.temp("n");
                        self.fun.errs.push(String::new());
                        let next = self.method_of(place(t.clone(), it.ty.clone()), sym("__next__"), Vec::new())?;
                        self.fun.errs.pop();
                        let ty = self.kept(&next.ty);
                        let code = self.convert(&next, &ty)?;
                        return Ok((format!("next_steps({{ let {} = {}; move || -> R<{}> {{ Ok({}) }} }})",
                            t, self.owned(&it), self.rty(&ty), code), ty));
                    }
                }
                self.steps_of(it)?
            }
            _ => {
                let ty = if self.is_unset(&v) { Ty::Bot } else { Ty::Dyn };
                let v = self.dynamic_ref(&v)?;
                (self.q(&format!("each({})", v)), ty)
            }
        })
    }
}

fn pattern_of(t: &Expr, out: &mut Vec<Sym>) {
    match &t.k {
        Ex::Name(n) => out.push(*n),
        Ex::Tuple(items) | Ex::List(items) => {
            for x in items.iter() {
                pattern_of(x, out);
            }
        }
        Ex::Star(x) => pattern_of(x, out),
        _ => {}
    }
}

// The value of an int that the code gives as it is
fn literal_int(code: &str) -> Option<i64> {
    let code = code.strip_prefix('(').and_then(|c| c.strip_suffix(')')).unwrap_or(code);
    match code.strip_suffix("i64") {
        Some(digits) => digits.parse::<i64>().ok(),
        None => None,
    }
}

// The reference whose class code gives as a value
fn class_of_code(code: &str) -> Option<&str> {
    let v = code.strip_prefix("V::Class(class_of(")?.strip_suffix("))")?;
    let mut depth = 0;
    for c in v.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth -= 1,
            '"' | '\'' => return None,
            _ => {}
        }
        if depth < 0 {
            return None;
        }
    }
    Some(v)
}
