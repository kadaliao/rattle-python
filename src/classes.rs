// Classes: those whose objects are structs, and those that are made when the program runs

use crate::ast::*;
use crate::calls::{plain_args, Args};
use crate::compiler::*;
use crate::scope::{any_expr, any_in, is_name, stmt_blocks, stmt_exprs};
use crate::stmt::builtin_class_id;
use crate::types::*;
use crate::written::written;
use std::rc::Rc;

// What `compile` gives when a class can't be a struct after all, and all has to start again
pub const RESTART: &str = "%restart";

// A class that a value is tested against
enum Test {
    Builtin(usize),
    Fixed(usize),
    Other(Val),
}

pub fn is_special(name: &str) -> bool {
    name.starts_with("__") && name.ends_with("__")
}

// The value that a field has until __init__ sets it
fn zero(t: &Ty) -> Option<String> {
    Some(match t {
        Ty::None => "()".to_string(),
        Ty::Bool => "false".to_string(),
        Ty::Int => "0i64".to_string(),
        Ty::Float => "0.0f64".to_string(),
        Ty::Num => "Num::I(0)".to_string(),
        Ty::Opt(x) if is_copy(x) => "None".to_string(),
        Ty::Tuple(items) => {
            let mut parts = Vec::new();
            for x in items.iter() {
                parts.push(format!("{},", zero(x)?));
            }
            format!("({})", parts.join(" "))
        }
        _ => return None,
    })
}

// The number of the builtin class that values of a type have
fn type_id(t: &Ty) -> Option<usize> {
    Some(match t {
        Ty::None => 19,
        Ty::Bool => 3,
        Ty::Int => 2,
        Ty::Float => 4,
        Ty::Str => 6,
        Ty::Range => 14,
        Ty::List(_) => 9,
        Ty::Set(_) => 12,
        Ty::Row(_) => 10,
        Ty::Frozen(_) => 13,
        Ty::Dict(_, _) => 11,
        Ty::Tuple(_) => 10,
        Ty::Native(i) if crate::modules::native_class(*i).is_some() => 1,
        Ty::Func(_) | Ty::Native(_) => 16,
        Ty::Class(_) => 1,
        Ty::Module(_) => 22,
        _ => return None,
    })
}

// Whether a statement has a name in it, also in the functions in it
fn mentions(s: &Stmt, me: Sym) -> bool {
    stmt_exprs(s).iter().any(|e| any_expr(e, &|x| matches!(&x.k, Ex::Name(n) if *n == me) || matches!(x.k, Ex::Lambda(_))))
        || matches!(s.k, St::Def(_) | St::Class(_))
        || stmt_blocks(s).iter().any(|b| b.iter().any(|s| mentions(s, me)))
}

fn has_return(body: &Vec<Stmt>) -> bool {
    body.iter().any(|s| matches!(s.k, St::Return(_)) || stmt_blocks(s).iter().any(|b| has_return(b)))
}

// Whether objects of a builtin type have the method
fn has_method(t: &Ty, name: &str) -> bool {
    match t {
        Ty::List(_) => matches!(name, "append" | "extend" | "insert" | "pop" | "remove" | "index" | "count" | "reverse" | "clear" | "copy" | "sort"),
        Ty::Set(_) => matches!(name, "add" | "remove" | "discard" | "pop" | "clear" | "copy" | "update" | "union" | "intersection"
            | "difference" | "issubset" | "issuperset" | "isdisjoint"),
        Ty::Dict(_, _) => matches!(name, "get" | "pop" | "popitem" | "setdefault" | "update" | "clear" | "copy" | "keys" | "values" | "items"),
        Ty::Str => matches!(name, "join" | "startswith" | "endswith" | "split" | "strip" | "lstrip" | "rstrip" | "lower" | "upper" | "find"
            | "rfind" | "index" | "rindex" | "replace" | "count" | "format" | "encode" | "splitlines" | "partition" | "rpartition" | "rsplit"
            | "isdigit" | "isalpha" | "isalnum" | "isspace" | "isupper" | "islower" | "isidentifier" | "zfill" | "ljust" | "rjust" | "center"
            | "title" | "capitalize" | "swapcase" | "translate" | "expandtabs"),
        _ => false,
    }
}

impl Gen {
    // Asks to start again with a class, and those that come from it, made when the program runs
    pub fn make_dynamic<T>(&mut self, c: usize) -> C<T> {
        let name = crate::private::shown(self.classes[c].name);
        self.explain(format!("the objects of {} are made when the program runs", name));
        let mut keys = self.class_keys(c);
        if keys.len() > 1 && !self.classes[c].mixed {
            // Only the class at the top of its own line, not all that it is used together with
            let mut top = c;
            while let Some(b) = self.classes[top].base {
                if self.classes[b].mixed {
                    break;
                }
                top = b;
            }
            keys = vec![(self.classes[top].module, self.classes[top].name)];
        }
        for key in keys {
            if !self.dynamic_names.contains(&key) {
                self.dynamic_names.push(key);
            }
        }
        Err(RESTART.to_string())
    }

    // In a large program, one walk collects several classes that have to be dynamic: each start costs time.
    pub fn collects(&self) -> bool {
        self.dynamic_names.len() >= 3
    }

    // As make_dynamic, but a large program goes on to look for others
    fn mark_dynamic(&mut self, c: usize) -> C<()> {
        let is_large = self.collects();
        match self.make_dynamic(c) {
            Err(_) if is_large => {
                self.starts_again = true;
                Ok(())
            }
            other => other,
        }
    }

    pub fn note_get(&mut self, name: Sym) {
        if !self.dyn_gets.contains(&name) {
            self.dyn_gets.push(name);
            self.change("a dynamic read");
        }
    }

    pub fn note_set(&mut self, name: Sym, t: &Ty) {
        let t = if is_single(t) { Ty::Dyn } else { t.clone() };
        if !self.dyn_sets.iter().any(|(n, u)| *n == name && self.same_ty(u, &t)) {
            self.dyn_sets.push((name, t));
            self.change("a dynamic write");
        }
    }

    // A struct has all its fields for good, so a class whose objects lose one is made when the program runs.
    pub fn note_deletion(&mut self, v: &Val, name: Option<Sym>) -> C<()> {
        if let Ty::Inst(c) = &v.ty {
            return self.make_dynamic(*c);
        }
        if v.ty == Ty::Dyn && !self.is_own(v) && !self.dyn_dels.contains(&name) {
            self.dyn_dels.push(name);
            self.change("a dynamic deletion");
        }
        Ok(())
    }

    // Whether the value is `self` in a method
    fn is_own(&self, v: &Val) -> bool {
        let unit = &self.units[self.fun.unit];
        unit.class.is_some() && matches!(unit.params.first(), Some(me) if v.code == self.var_code(*me))
    }

    pub fn note_call(&mut self, name: Sym, args: Option<Vec<Ty>>) {
        let known = self.dyn_calls.iter().any(|(n, other)| {
            *n == name && match (other, &args) {
                (None, None) => true,
                (Some(a), Some(b)) => a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| self.same_ty(x, y)),
                _ => false,
            }
        });
        if !known {
            self.dyn_calls.push((name, args));
            self.change("a dynamic call");
        }
    }

    // Notes that sys.stdout may be an object of the program, which gets what print() shows bit by bit.
    pub fn note_stdout(&mut self) {
        if !self.sets_stdout {
            self.sets_stdout = true;
            self.change("another sys.stdout");
        }
    }

    pub fn note_any_attr(&mut self) {
        let module = self.units[self.fun.unit].module;
        if !self.any_attr && !self.modules[module].library {
            self.any_attr = true;
            self.change("an attribute by any name");
        }
    }

    // Notes that an attribute of any name may be set on an object that only the runtime knows.
    pub fn note_any_set(&mut self) {
        if !self.any_set {
            self.any_set = true;
            self.any_attr = true;
            self.change("a write to an attribute by any name");
        }
    }

    // Whether objects of the class can have attributes besides those that the program names
    fn has_extra(&self, c: usize) -> bool {
        self.any_set && self.classes[self.classes[c].family].escapes
    }

    pub fn note_named_attr(&mut self, name: &Val) {
        match crate::expr::literal_str(name) {
            Some(text) => {
                let text = text[1..text.len() - 1].to_string();
                self.note_get(sym(&text));
            }
            None => self.note_any_attr(),
        }
    }

    // Members

    // Whether a class, one above it or one below it has the member
    pub fn any_member(&self, c: usize, name: Sym) -> bool {
        self.find_member(c, name).is_some() || self.member_below(c, name)
    }

    fn member_below(&self, c: usize, name: Sym) -> bool {
        self.classes[c].below.iter().any(|b| self.classes[*b].members.iter().any(|(n, _)| *n == name) || self.member_below(*b, name))
    }

    // An attribute of the class `c`, read from the class itself or from an object
    pub fn read_class_var(&mut self, x: usize, c: usize, from_class: bool) -> Val {
        let v = self.read_var(x);
        let name = self.vars[x].name.text();
        // The error if it has no value yet
        let shown = format!("{}{}.{}", if from_class { "type " } else { "" }, crate::private::shown(self.classes[c].name), name);
        Val { code: v.code.replace(&format!(", {})", quote(&name)), &format!(", {})", quote(&shown))), name: if v.name == *name { shown } else { v.name }, ..v }
    }

    fn any_method(&self, c: usize, name: Sym) -> bool {
        let is_method = |m: &Member| matches!(m, Member::Method(_) | Member::Static(_) | Member::ClassMethod(_));
        matches!(self.find_member(c, name), Some((_, m)) if is_method(&m)) || self.method_below(c, name)
    }

    fn method_below(&self, c: usize, name: Sym) -> bool {
        self.classes[c].below.iter().any(|b| self.classes[*b].members.iter().any(|(n, m)| {
            *n == name && matches!(m, Member::Method(_) | Member::Static(_) | Member::ClassMethod(_))
        }) || self.method_below(*b, name))
    }

    // Whether a method may give NotImplemented, so that only the runtime can tell what happens next
    pub fn may_refuse(&self, c: usize, name: Sym) -> bool {
        self.classes.iter().enumerate().any(|(i, info)| {
            info.fixed && info.family == self.classes[c].family && (self.is_below(i, c) || self.is_below(c, i))
                && info.members.iter().any(|(n, m)| match m {
                    Member::Method(u) if *n == name => {
                        any_in(&self.units[*u].def.body, &|e| is_name(e, "NotImplemented"))
                            || self.units[*u].def.body.iter().any(|s| matches!(&s.k, St::Return(Some(e)) if is_name(e, "NotImplemented")))
                    }
                    _ => false,
                })
        })
    }

    pub fn note_made(&mut self, c: usize) {
        if !self.classes[c].made {
            self.classes[c].made = true;
            self.change("a class with objects");
        }
    }

    pub fn is_made(&self, family: usize) -> bool {
        self.classes.iter().any(|c| c.fixed && c.family == family && c.made)
    }

    // The classes at or below `c` that the program makes objects of
    fn made_below(&self, c: usize) -> Vec<usize> {
        let mut out = Vec::new();
        for i in c..self.classes.len() {
            if self.classes[i].fixed && self.classes[i].made && self.is_below(i, c) {
                out.push(i);
            }
        }
        out
    }

    // What a name means for objects of the classes at or below `c`, with the classes that share each meaning
    fn groups(&self, c: usize, name: Sym) -> Vec<(Option<(usize, Member)>, Vec<usize>)> {
        let mut out: Vec<(Option<(usize, Member)>, Vec<usize>)> = Vec::new();
        for i in self.made_below(c) {
            let found = self.find_member(i, name);
            // Each class without the member is on its own, as what happens then tells its name.
            match out.iter().position(|(m, _)| m.is_some() && *m == found) {
                Some(at) => out[at].1.push(i),
                None => out.push((found, vec![i])),
            }
        }
        if out.is_empty() {
            out.push((self.find_member(c, name), vec![c]));
        }
        out
    }

    // Whether some of the classes at or below `c` have the member, but not all
    pub fn is_partial(&self, c: usize, name: Sym) -> bool {
        let made = self.made_below(c);
        made.len() > 1 && made.iter().any(|d| self.find_member(*d, name).is_some())
            && !made.iter().all(|d| self.find_member(*d, name).is_some())
    }

    // Whether the objects of a class all have the method
    pub fn has_member(&self, c: usize, name: Sym) -> bool {
        self.any_member(c, name) && !self.is_partial(c, name)
    }

    // Where only some of the classes that an object may be of have one of the methods, does what `run` does
    // with the object for each class on its own.
    pub fn split(&mut self, v: &Val, names: &[&str], run: &mut dyn FnMut(&mut Gen, &Val) -> C<Val>) -> C<Option<Val>> {
        let c = match &v.ty {
            Ty::Inst(c) if names.iter().any(|n| self.is_partial(*c, sym(n))) => *c,
            _ => return Ok(None),
        };
        let mut lets = String::new();
        let obj = self.settle(v.clone(), &mut lets);
        let mut arms = Vec::new();
        for d in self.made_below(c) {
            let only = self.exactly(d);
            let out = run(self, &Val { ty: Ty::Inst(only), ..obj.clone() })?;
            arms.push((vec![d], out));
        }
        let out = self.by_class(&obj.code, arms)?;
        Ok(Some(own(self.wrap(&lets, &out.code), out.ty)))
    }

    // The type of the objects of a class that are of no class below it: a class of its own, with nothing below
    fn exactly(&mut self, c: usize) -> usize {
        if self.classes[c].below.is_empty() {
            return c;
        }
        if let Some(only) = self.classes[c].only {
            return only;
        }
        let of = &self.classes[c];
        let info = ClassInfo {
            name: of.name, qual: of.qual.clone(), module: of.module, def: of.def.clone(), unit: of.unit, fixed: true, family: of.family,
            base: Some(c), below: Vec::new(), members: Vec::new(), names: Default::default(), value: of.value, fields: Vec::new(),
            escapes: false, needs_value: false, as_value: false, made: false, stated: false, mixed: false, only: None,
        };
        let only = self.classes.len();
        self.classes.push(info);
        self.classes[c].only = Some(only);
        only
    }

    fn is_multi(&self, c: usize) -> bool {
        !self.classes[self.classes[c].family].below.is_empty()
    }

    // Code of a `match` on the class of an object
    fn by_class(&mut self, obj: &str, arms: Vec<(Vec<usize>, Val)>) -> C<Val> {
        let mut ty = Ty::Bot;
        for (_, v) in arms.iter() {
            ty = self.kept_join(&ty, &v.ty);
        }
        // A struct literal needs brackets in front of the arms.
        let mut code = if obj.starts_with("Method {") { format!("(match ({}).class {{ ", obj) } else { format!("(match {}.class {{ ", obj) };
        let last = arms.len() - 1;
        for (i, (classes, v)) in arms.iter().enumerate() {
            let shown: Vec<String> = classes.iter().map(|c| format!("{}", c)).collect();
            let value = self.convert(v, &ty)?;
            code.push_str(&format!("{} => {{ {} }}, ", if i == last { "_".to_string() } else { shown.join(" | ") }, value));
        }
        code.push_str("})");
        Ok(own(code, ty))
    }

    // Fields

    fn field(&self, c: usize, name: Sym) -> Option<usize> {
        let f = self.classes[c].family;
        self.classes[f].fields.iter().position(|x| x.name == name)
    }

    fn add_field(&mut self, c: usize, name: Sym) -> usize {
        if let Some(i) = self.field(c, name) {
            return i;
        }
        let f = self.classes[c].family;
        self.classes[f].fields.push(Field { name, ty: Ty::Bot });
        self.change("a field");
        self.classes[f].fields.len() - 1
    }

    fn flow_field(&mut self, c: usize, i: usize, t: &Ty) {
        let f = self.classes[c].family;
        let old = self.classes[f].fields[i].ty.clone();
        let t = self.kept(t);
        if old == t || t == Ty::Bot {
            return;
        }
        let new = self.join(&old, &t);
        if !self.same_ty(&old, &new) {
            let name = self.classes[f].fields[i].name.text();
            if new == Ty::Dyn {
                self.explain_types(&format!("the attribute {}", name), &old, &t);
            }
            self.change(&format!("field {}", name));
            self.classes[f].fields[i].ty = new;
        }
    }

    // Notes that objects of a class may have a field.
    fn note_owner(&mut self, d: usize, name: Sym) {
        if self.owners.get(&name).is_some_and(|all| all.contains(&d)) {
            return;
        }
        match self.owners.get_mut(&name) {
            Some(all) => all.push(d),
            None => {
                self.owners.insert(name, vec![d]);
            }
        }
        self.change("a class with a field");
    }

    pub fn is_owner(&self, d: usize, name: Sym) -> bool {
        self.owners.get(&name).is_some_and(|all| all.contains(&d))
    }

    // The error for a field that an object doesn't have, where `obj` is the code of the object
    fn missing(&self, c: usize, obj: &str, name: &str) -> String {
        let made = self.made_below(c);
        if made.len() < 2 {
            let shown = crate::private::shown(self.classes[if made.is_empty() { c } else { made[0] }].name);
            return format!("no_attribute({}, {})", quote(&shown), quote(name));
        }
        let mut arms = String::new();
        for (at, d) in made.iter().enumerate() {
            let head = if at + 1 == made.len() { "_".to_string() } else { format!("{}", d) };
            arms.push_str(&format!("{} => {}, ", head, quote(&crate::private::shown(self.classes[*d].name))));
        }
        let obj = if obj.starts_with("Method {") { format!("({})", obj) } else { obj.to_string() };
        format!("no_attribute(match {}.class {{ {}}}, {})", obj, arms, quote(name))
    }

    // Whether the objects that have the field all get its value in __init__, before anything can read it
    fn is_sure(&mut self, c: usize, i: usize) -> bool {
        let f = self.classes[c].family;
        if !is_copy(&self.classes[f].fields[i].ty) || zero(&self.classes[f].fields[i].ty).is_none() {
            return false;
        }
        let name = self.classes[f].fields[i].name;
        for d in self.made_below(f) {
            if self.is_owner(d, name) && !self.sure_set(d).contains(&name) {
                return false;
            }
        }
        true
    }

    fn sure_set(&mut self, c: usize) -> Vec<Sym> {
        if let Some(s) = self.sure_sets.get(&c) {
            return s.clone();
        }
        let mut out = Vec::new();
        if let Some((owner, Member::Method(u))) = self.find_member(c, sym("__init__")) {
            let def = self.units[u].def.clone();
            if let Some(p) = def.params.first() {
                self.sure_in(c, owner, &def.body, p.name, &mut out);
            }
        }
        self.sure_sets.insert(c, out.clone());
        out
    }

    // Whether an expression uses the object only to read fields that are set already
    fn keeps(e: &Expr, me: Sym, out: &Vec<Sym>) -> bool {
        match &e.k {
            Ex::Name(n) => *n != me,
            Ex::Attr(a, n) if matches!(&a.k, Ex::Name(m) if *m == me) => out.contains(n),
            Ex::Lambda(_) => false,
            _ => crate::scope::children(e).iter().all(|x| Gen::keeps(x, me, out)),
        }
    }

    // Goes through the start of __init__ and notes the fields that it sets for certain. Gives whether the
    // object is still known to nobody else at the end.
    fn sure_in(&self, c: usize, owner: usize, body: &Vec<Stmt>, me: Sym, out: &mut Vec<Sym>) -> bool {
        for s in body.iter() {
            let (targets, v): (Vec<&Expr>, &Expr) = match &s.k {
                St::Assign(targets, v) => (targets.iter().collect(), v),
                St::Annotated(t, _, Some(v)) => (vec![t], v),
                St::Expr(e) => {
                    if let Ex::Call(f, args) = &e.k {
                        if let Ex::Attr(a, n) = &f.k {
                            if n.is("__init__") && args.iter().all(|a| Gen::keeps(&a.value, me, out) || matches!(&a.value.k, Ex::Name(n) if *n == me)) {
                                let is_super = matches!(&a.k, Ex::Call(s, _) if is_name(s, "super"));
                                let base = self.classes[owner].base;
                                let named = matches!((&a.k, base), (Ex::Name(n), Some(b)) if self.classes[b].name == *n);
                                if is_super || named {
                                    let found = match base {
                                        Some(b) => self.find_member(b, sym("__init__")),
                                        None => None,
                                    };
                                    if let Some((above, Member::Method(u))) = found {
                                        let def = self.units[u].def.clone();
                                        if let Some(p) = def.params.first() {
                                            if !self.sure_in(c, above, &def.body, p.name, out) {
                                                return false;
                                            }
                                        }
                                    }
                                    continue;
                                }
                            }
                        }
                    }
                    if !Gen::keeps(e, me, out) {
                        return false;
                    }
                    continue;
                }
                _ => {
                    if mentions(s, me) || stmt_blocks(s).iter().any(|b| has_return(b)) || matches!(s.k, St::Return(_)) {
                        return false;
                    }
                    continue;
                }
            };
            if !Gen::keeps(v, me, out) {
                return false;
            }
            let mut all: Vec<&Expr> = Vec::new();
            for t in targets {
                match &t.k {
                    Ex::Tuple(items) => all.extend(items.iter()),
                    _ => all.push(t),
                }
            }
            for t in all {
                match &t.k {
                    Ex::Attr(a, n) if matches!(&a.k, Ex::Name(m) if *m == me) => {
                        if matches!(self.find_member(c, *n), Some((_, Member::Property(_, _)))) {
                            return false;
                        }
                        if !out.contains(n) {
                            out.push(*n);
                        }
                    }
                    _ => if !Gen::keeps(t, me, out) {
                        return false;
                    },
                }
            }
        }
        true
    }

    fn field_code(&self, c: usize, i: usize) -> String {
        format!("a_{}", mangle(&self.classes[self.classes[c].family].fields[i].name.text()))
    }

    fn read_field(&mut self, obj: &Val, c: usize, i: usize) -> Val {
        let f = self.classes[c].family;
        let ty = self.classes[f].fields[i].ty.clone();
        let code = self.field_code(c, i);
        let field = self.classes[f].fields[i].name;
        let made = self.made_below(c);
        let shown = crate::private::shown(self.classes[if made.len() == 1 { made[0] } else { c }].name);
        let mut name = format!("{}.{}", shown, field.text());
        if made.len() > 1 && obj.quiet && matches!(obj.how, How::Place | How::Ref) {
            name = format!("label_{}({}.class, {})", f, obj.code, i);
        }
        if made.len() > 1 && !(obj.quiet && matches!(obj.how, How::Place | How::Ref)) && made.iter().any(|d| !self.sure_set(*d).contains(&field)) {
            // The error needs the object once more.
            let mut lets = String::new();
            let obj = self.settle(obj.clone(), &mut lets);
            if !lets.is_empty() {
                let out = self.read_field(&obj, c, i);
                let read = self.owned(&out);
                return own(self.wrap(&lets, &read), ty);
            }
        }
        let lacking: Vec<usize> = made.iter().filter(|d| !self.is_owner(**d, field)).map(|d| *d).collect();
        if self.settled && !lacking.is_empty() && is_copy(&ty) && self.is_sure(c, i) {
            // The field has a value in objects of any class, but these don't have the field.
            let mut lets = String::new();
            let obj = self.settle(obj.clone(), &mut lets);
            let ids: Vec<String> = lacking.iter().map(|d| format!("{}", d)).collect();
            let test = if lacking.len() == made.len() { "true".to_string() } else {
                format!("matches!({}.class, {})", obj.code, ids.join(" | "))
            };
            let fail = self.fail(&self.missing(c, &obj.code, &field.text()));
            let read = format!("({{ if {} {{ {}; }} {}.{}.get() }})", test, fail, obj.code, code);
            return own(self.wrap(&lets, &read), ty);
        }
        if is_copy(&ty) {
            let read = self.brief(&[obj], format!("{}.{}.get()", self.peek(obj), code));
            let read = if self.is_sure(c, i) { read } else { self.q(&format!("defined({}, {})", read, crate::compiler::shown_field(&name))) };
            return Val { quiet: obj.quiet, ..own(read, ty) };
        }
        let code = format!("{}.{}", self.recv(obj), code);
        Val { code, ty, how: How::Held, quiet: obj.quiet, name }
    }

    fn write_field(&mut self, obj: &Val, c: usize, i: usize, val: &Val) -> C<()> {
        self.flow_field(c, i, &val.ty);
        let f = self.classes[c].family;
        let name = self.classes[f].fields[i].name;
        for d in self.made_below(c) {
            self.note_owner(d, name);
        }
        let ty = self.classes[f].fields[i].ty.clone();
        let value = self.convert(val, &ty)?;
        let code = format!("{}.{}", self.recv(obj), self.field_code(c, i));
        let line = if is_copy(&ty) {
            if self.is_sure(c, i) { format!("{}.set({});", code, value) } else { format!("{}.set(Some({}));", code, value) }
        } else {
            format!("store(&{}, {});", code, value)
        };
        self.line(&line);
        Ok(())
    }

    // Attributes

    pub fn get_attr(&mut self, v: Val, name: Sym) -> C<Val> {
        let text = name.text().to_string();
        let v = self.unwrap(v, &format!(".{}", text));
        if self.is_unset(&v) && !is_special(&text) {
            return Ok(Val { ty: Ty::Bot, ..v });
        }
        if is_single(&v.ty) && !is_idle(&v) {
            let mut lets = String::new();
            let v = self.settle(v, &mut lets);
            let out = self.get_attr(v, name)?;
            return Ok(self.after(&lets, &out));
        }
        match &v.ty {
            Ty::Bot => return Ok(v),
            Ty::Module(m) => return self.module_attr(*m, name),
            Ty::Class(c) => {
                let c = *c;
                match self.find_member(c, name) {
                    Some((_, Member::Var(x))) => return Ok(self.read_class_var(x, c, true)),
                    Some((_, Member::Method(u) | Member::Static(u))) => return Ok(quiet("()".to_string(), Ty::Func(u))),
                    None if text == "__name__" || text == "__qualname__" => {
                        let shown = if text == "__name__" { crate::private::shown(self.classes[c].name).to_string() } else { self.classes[c].qual.clone() };
                        return Ok(self.str_literal(&shown));
                    }
                    None if !is_special(&text) && text != "mro" => {
                        return Ok(self.throw(&format!("no_class_attribute({}, {})", quote(&crate::private::shown(self.classes[c].name)), quote(&text))));
                    }
                    _ => {}
                }
            }
            // The program may give it another name once it's a value.
            Ty::Func(u) if text == "__name__" && !self.units[*u].as_value => {
                let shown = crate::private::shown(self.units[*u].name);
                return Ok(self.str_literal(&shown));
            }
            Ty::Inst(c) => return self.inst_attr(v.clone(), *c, name),
            Ty::List(_) | Ty::Set(_) | Ty::Dict(_, _) | Ty::Str if has_method(&v.ty, &text) => return Ok(self.bound(&v, name)),
            _ => {}
        }
        self.dynamic_attr(&v, name)
    }

    // A method with its object
    fn bound(&mut self, v: &Val, name: Sym) -> Val {
        let id = self.name_id(name);
        let code = format!("Method {{ object: {}, name: {} }}", self.owned(v), id);
        Val { quiet: v.quiet, ..own(code, Ty::Method(Rc::new(v.ty.clone()), name)) }
    }

    fn dynamic_attr(&mut self, v: &Val, name: Sym) -> C<Val> {
        self.note_get(name);
        let v = self.dynamic_ref(v)?;
        let id = self.name_id(name);
        Ok(own(self.q(&format!("getattr({}, {})", v, id)), Ty::Dyn))
    }

    fn inst_attr(&mut self, v: Val, c: usize, name: Sym) -> C<Val> {
        let text = name.text().to_string();
        if text == "__class__" {
            return self.type_of(v);
        }
        if text == "__dict__" {
            return self.make_dynamic(c);
        }
        let field = self.field(c, name);
        let groups = self.groups(c, name);
        if groups.iter().all(|(m, _)| m.is_none()) {
            return match field {
                Some(i) => Ok(self.read_field(&v, c, i)),
                None if is_special(&text) || self.has_extra(c) => self.dynamic_attr(&v, name),
                None => {
                    let mut lets = String::new();
                    let obj = self.settle(v, &mut lets);
                    let out = self.throw(&self.missing(c, &obj.code, &text));
                    Ok(Val { code: self.wrap(&lets, &out.code), ..out })
                }
            };
        }
        if groups.iter().any(|(m, _)| matches!(m, Some((_, Member::Method(_) | Member::Static(_) | Member::ClassMethod(_))))) {
            // A method with its object
            if field.is_none() && groups.len() == 1 {
                if let Some((_, Member::Static(u))) = &groups[0].0 {
                    let mut lets = String::new();
                    self.settle_all(v, &mut lets);
                    return Ok(self.after(&lets, &quiet("()".to_string(), Ty::Func(*u))));
                }
            }
            if field.is_none() && !is_special(&text) && groups.iter().all(|(m, _)| matches!(m, Some((_, Member::Method(_))))) {
                return Ok(self.bound(&v, name));
            }
            return self.dynamic_attr(&v, name);
        }
        let mut lets = String::new();
        let is_read = matches!(groups[0].0, Some((_, Member::Property(_, _))));
        let obj = if groups.len() == 1 && field.is_none() && (is_read || is_idle(&v)) { v } else { self.settle_all(v, &mut lets) };
        let mut arms = Vec::new();
        for (m, classes) in groups {
            let val = match m {
                Some((owner, Member::Property(get, _))) => {
                    let me = Val { ty: Ty::Inst(if self.is_below(c, owner) { c } else { owner }), ..obj.clone() };
                    self.call_unit(get, Some(me), &plain_args(Vec::new()))?
                }
                Some((_, Member::Var(x))) => {
                    let shared = self.read_class_var(x, classes[0], false);
                    match field {
                        Some(i) if self.is_sure(c, i) => self.read_field(&obj, c, i),
                        // The object may have a value of its own.
                        Some(i) => {
                            let f = self.classes[c].family;
                            let ty = self.classes[f].fields[i].ty.clone();
                            let out = self.kept_join(&ty, &shared.ty);
                            let t = self.temp("x");
                            let code = format!("{}.{}", obj.code, self.field_code(c, i));
                            let mine = if is_copy(&ty) { place(t.clone(), ty) } else { reference(t.clone(), ty) };
                            let mine = self.convert(&mine, &out)?;
                            let shared = self.convert(&shared, &out)?;
                            let read = if is_copy(&self.classes[f].fields[i].ty) { format!("{}.get()", code) } else { format!("&*{}.borrow()", code) };
                            quiet(format!("({{ let r = match {} {{ Some({}) => {}, None => {} }}; r }})", read, t, mine, shared), out)
                        }
                        None => shared,
                    }
                }
                _ => match field {
                    Some(i) => {
                        let d = classes[0];
                        self.read_field(&Val { ty: Ty::Inst(d), ..obj.clone() }, d, i)
                    }
                    None => {
                        let shown = crate::private::shown(self.classes[classes[0]].name);
                        self.throw(&format!("no_attribute({}, {})", quote(&shown), quote(&text)))
                    }
                },
            };
            arms.push((classes, val));
        }
        let out = if arms.len() == 1 { arms.remove(0).1 } else { self.by_class(&obj.code, arms)? };
        if lets.is_empty() {
            return Ok(out);
        }
        let code = self.owned(&out);
        Ok(own(self.wrap(&lets, &code), out.ty))
    }

    pub fn set_attr(&mut self, v: Val, name: Sym, val: Val) -> C<()> {
        let text = name.text().to_string();
        let v = self.unwrap(v, &format!(".{}", text));
        if self.is_unset(&v) {
            return Ok(());
        }
        match &v.ty {
            Ty::Bot => return Ok(()),
            Ty::Inst(c) => {
                let c = *c;
                if text == "__class__" || text == "__dict__" {
                    return self.make_dynamic(c);
                }
                if self.any_method(c, name) {
                    return self.make_dynamic(c);
                }
                let groups = self.groups(c, name);
                let is_property = |m: &Option<(usize, Member)>| matches!(m, Some((_, Member::Property(_, _))));
                if groups.iter().any(|(m, _)| is_property(m)) {
                    // In other classes it's a field.
                    let field = if groups.iter().all(|(m, _)| is_property(m)) { None } else { Some(self.add_field(c, name)) };
                    let mut lets = String::new();
                    let obj = if groups.len() == 1 { v } else { self.settle(v, &mut lets) };
                    let val = if groups.len() == 1 { val } else { self.settle(val, &mut lets) };
                    let mut arms = Vec::new();
                    for (m, classes) in groups {
                        if let Some((owner, Member::Property(_, set))) = m {
                            let out = match set {
                                Some(u) => {
                                    let me = Val { ty: Ty::Inst(if self.is_below(c, owner) { c } else { owner }), ..obj.clone() };
                                    self.call_unit(u, Some(me), &plain_args(vec![val.clone()]))?
                                }
                                None => self.throw(&format!("no_setter({}, {})", quote(&crate::private::shown(self.classes[owner].name)), quote(&text))),
                            };
                            arms.push((classes, out));
                        } else if let Some(i) = field {
                            let d = classes[0];
                            let me = Val { ty: Ty::Inst(d), ..obj.clone() };
                            let code = self.capture(&mut |g: &mut Gen| g.write_field(&me, d, i, &val))?;
                            arms.push((classes, own(format!("({{\n{}}})", code), Ty::None)));
                        }
                    }
                    let out = if arms.len() == 1 { arms.remove(0).1 } else { self.by_class(&obj.code, arms)? };
                    let code = self.owned(&out);
                    self.line(&format!("{}let _ = {};", lets, code));
                    return Ok(());
                }
                let i = self.add_field(c, name);
                return self.write_field(&v, c, i, &val);
            }
            Ty::Class(c) => {
                let c = *c;
                return match self.classes[c].members.iter().find(|(n, _)| *n == name) {
                    Some((_, Member::Var(x))) => {
                        let x = *x;
                        let shown = val.clone();
                        self.set_var(x, &val)?;
                        if self.has_value(c) {
                            let class = self.class_value(c)?;
                            let class = self.dynamic_ref(&class)?;
                            let read = self.read_var(x);
                            let now = self.dynamic_ref(&read)?;
                            let id = self.name_id(name);
                            let code = self.q(&format!("setattr({}, {}, {})", class, id, now));
                            self.line(&format!("{};", code));
                        }
                        let _ = shown;
                        Ok(())
                    }
                    _ => self.make_dynamic(c),
                };
            }
            Ty::Module(m) => {
                let m = *m;
                let unit = self.modules[m].unit;
                let found = self.units[unit].names.get(&name).copied();
                return match found {
                    Some(x) => {
                        if self.vars[x].sets < 2 || self.vars[x].sure || self.vars[x].literal.is_some() {
                            self.vars[x].sets = 2;
                            self.vars[x].sure = false;
                            self.vars[x].literal = None;
                            self.vars[x].global = true;
                            self.change("a variable of another module");
                        }
                        self.set_var(x, &val)?;
                        if name.is("stdout") && self.modules[m].name.as_str() == "sys" {
                            let now = self.read_var(x);
                            let now = self.dynamic_ref(&now)?;
                            self.line(&format!("set_stdout({});", now));
                            self.note_stdout();
                        }
                        if name.is("unraisablehook") && self.modules[m].name.as_str() == "sys" {
                            let now = self.read_var(x);
                            let now = self.dynamic_ref(&now)?;
                            self.line(&format!("set_hook({});", now));
                        }
                        Ok(())
                    }
                    None => {
                        // A new name goes with the module as a value.
                        if !self.module_sets.contains(&name) {
                            self.module_sets.push(name);
                            self.change("a new name in a module");
                        }
                        let object = self.module_value(m)?;
                        let value = self.dynamic_ref(&val)?;
                        let id = self.name_id(name);
                        let code = self.q(&format!("setattr(&{}, {}, {})", object, id, value));
                        self.line(&format!("{};", code));
                        Ok(())
                    }
                };
            }
            _ => {}
        }
        let object = self.dynamic_ref(&v)?;
        let value = self.dynamic_ref(&val)?;
        self.note_set(name, &val.ty);
        // `self.x = ...` in a method that runs with any object still says that the class has the field.
        let unit = self.fun.unit;
        let is_own = self.is_own(&v);
        if !is_own && !self.open_sets.contains(&name) {
            self.open_sets.push(name);
            self.change("a dynamic write to any object");
        }
        if let Some(c) = self.units[unit].class {
            if self.classes[c].fixed && is_own {
                let k = self.add_field(c, name);
                let t = if is_single(&val.ty) { Ty::Dyn } else { val.ty.clone() };
                self.flow_field(c, k, &t);
            }
        }
        let id = self.name_id(name);
        let code = self.q(&format!("setattr({}, {}, {})", object, id, value));
        self.line(&format!("{};", code));
        Ok(())
    }

    // Methods

    pub fn inst_method(&mut self, v: Val, name: Sym, args: &Args) -> C<Val> {
        let c = match &v.ty {
            Ty::Inst(c) => *c,
            _ => return self.dynamic_method(v, name, args),
        };
        let text = name.text().to_string();
        let groups = self.groups(c, name);
        let field = self.field(c, name);
        if field.is_some() || groups.iter().all(|(m, _)| m.is_none()) {
            if groups.iter().any(|(m, _)| m.is_some()) {
                return self.dynamic_method(v, name, args);
            }
            if field.is_none() && is_special(&text) {
                return self.dynamic_method(v, name, args);
            }
            let f = self.get_attr(v, name)?;
            return self.call_val(f, args);
        }
        let mut lets = String::new();
        let mut obj = v;
        let mut given = args.clone();
        if groups.len() == 1 && !matches!(groups[0].0, Some((_, Member::Method(_) | Member::Property(_, _)))) && !is_idle(&obj) {
            obj = self.settle_all(obj, &mut lets);
        }
        if groups.len() > 1 {
            obj = self.settle(obj, &mut lets);
            if !args.odd {
                given.pos.clear();
                for a in args.pos.iter() {
                    let a = self.settle(a.clone(), &mut lets);
                    given.pos.push(a);
                }
                given.kw.clear();
                for (n, a) in args.kw.iter() {
                    let a = self.settle(a.clone(), &mut lets);
                    given.kw.push((*n, a));
                }
            }
        }
        given.direct = given.direct && groups.iter().all(|(m, _)| match m {
            Some((_, Member::Method(u) | Member::Static(u) | Member::ClassMethod(u))) => self.is_direct(*u),
            _ => false,
        });
        // What the arguments need runs before the object is looked at.
        let before = std::mem::replace(&mut given.lets, String::new());
        let mut arms = Vec::new();
        for (m, classes) in groups {
            let out = match m {
                Some((owner, Member::Method(u))) => {
                    let me = Val { ty: Ty::Inst(if self.is_below(c, owner) { c } else { owner }), ..obj.clone() };
                    self.call_unit(u, Some(me), &given)?
                }
                Some((_, Member::Static(u))) => self.call_unit(u, None, &given)?,
                Some((_, Member::ClassMethod(u))) => {
                    let class = if classes.len() == 1 { quiet("()".to_string(), Ty::Class(classes[0])) } else { self.type_of(obj.clone())? };
                    self.call_unit(u, Some(class), &given)?
                }
                Some((owner, Member::Property(get, _))) => {
                    let me = Val { ty: Ty::Inst(if self.is_below(c, owner) { c } else { owner }), ..obj.clone() };
                    let f = self.call_unit(get, Some(me), &plain_args(Vec::new()))?;
                    self.call_val(f, &given)?
                }
                Some((_, Member::Var(x))) => {
                    let f = self.read_class_var(x, classes[0], false);
                    match &f.ty {
                        Ty::Func(u) if self.is_loose(*u) => self.call_unit(*u, None, &given)?,
                        Ty::Func(u) => self.call_unit(*u, Some(obj.clone()), &given)?,
                        Ty::Dyn => self.dynamic_method(obj.clone(), name, &given)?,
                        _ => self.call_val(f, &given)?,
                    }
                }
                None => {
                    let shown = crate::private::shown(self.classes[classes[0]].name);
                    self.throw(&format!("no_attribute({}, {})", quote(&shown), quote(&text)))
                }
            };
            arms.push((classes, out));
        }
        let out = if arms.len() == 1 { arms.remove(0).1 } else { self.by_class(&obj.code, arms)? };
        let lets = format!("{}{}", before, lets);
        if lets.is_empty() {
            return Ok(out);
        }
        let code = if is_single(&out.ty) { "()".to_string() } else { self.owned(&out) };
        Ok(own(self.wrap(&lets, &code), out.ty))
    }

    // Making objects

    pub fn construct(&mut self, c: usize, args: &Args) -> C<Val> {
        self.note_made(c);
        let made = format!("new_{}({})", self.class_name(c), if self.is_multi(c) { format!("{}", c) } else { String::new() });
        match self.find_member(c, sym("__init__")) {
            Some((_, Member::Method(u))) => {
                let t = self.temp("o");
                let me = place(t.clone(), Ty::Inst(c));
                let out = self.call_unit(u, Some(me), args)?;
                let code = if is_single(&out.ty) { "()".to_string() } else { self.owned(&out) };
                Ok(own(format!("({{ let {} = {}; let _ = {}; {} }})", t, made, code, t), Ty::Inst(c)))
            }
            _ => {
                if args.odd || !args.pos.is_empty() || !args.kw.is_empty() {
                    let shown = crate::private::shown(self.classes[c].name);
                    let code = self.throw(&format!("type_error({})", quote(&format!("{}() takes no arguments", shown))));
                    return Ok(Val { ty: Ty::Inst(c), code: format!("({{ let _ = {}; {} }})", code.code, made), ..code });
                }
                Ok(own(made, Ty::Inst(c)))
            }
        }
    }

    // Classes as values

    // Whether code that has the class only as a value may put another method in it
    pub fn may_be_patched(&self, c: usize) -> bool {
        let info = &self.classes[c];
        info.fixed && (self.any_class_set || self.class_sets.iter().any(|n| info.members.iter().any(|(m, _)| *m == *n)))
    }

    // Whether what an attribute is set on may be a class, as far as its name tells
    pub fn may_be_class(&self, e: &Expr) -> bool {
        let m = &self.modules[self.units[self.fun.unit].module];
        if m.library && !matches!(m.name.as_str(), "unittest.mock" | "dataclasses") {
            return false;
        }
        match &e.k {
            Ex::Name(n) => !n.is("self") && !only_made(&self.units[self.fun.unit].def.body, *n),
            _ => true,
        }
    }

    // Whether a variable of the function only ever holds new objects of classes that aren't structs
    pub fn holds_made(&self, name: Sym) -> bool {
        let unit = &self.units[self.fun.unit];
        if !only_made(&unit.def.body, name) || !unit.names.contains_key(&name) || unit.params.contains(&unit.names[&name]) {
            return false;
        }
        let mut found = Vec::new();
        makers(&unit.def.body, name, &mut found);
        found.iter().all(|n| match self.lookup(*n) {
            Some(v) => self.vars[v].sets < 2 && self.classes.iter().any(|c| c.name == *n && !c.fixed && c.unit == self.vars[v].unit),
            None => false,
        })
    }

    pub fn note_class_set(&mut self, e: &Expr, name: Sym) {
        if self.may_be_class(e) && !self.class_sets.contains(&name) {
            self.class_sets.push(name);
            self.change("a write to an attribute of a class");
        }
    }

    pub fn class_value(&mut self, c: usize) -> C<Val> {
        if !self.classes[c].needs_value {
            self.classes[c].needs_value = true;
            self.change("a class as a value");
        }
        let v = self.classes[c].value;
        Ok(self.read_var(v))
    }

    fn has_value(&self, c: usize) -> bool {
        let info = &self.classes[c];
        info.needs_value || info.as_value || self.classes[info.family].escapes
    }

    // `type(v).__name__` for an object, which doesn't need its class as a value
    pub fn class_label(&mut self, e: &Expr) -> C<Option<Val>> {
        let obj = match &e.k {
            Ex::Call(f, args) if args.len() == 1 && args[0].kind == ArgKind::Pos && is_name(f, "type") && self.lookup(sym("type")).is_none() => &args[0].value,
            Ex::Attr(x, n) if n.is("__class__") => x,
            _ => return Ok(None),
        };
        if !matches!(obj.k, Ex::Name(_) | Ex::Attr(_, _)) {
            return Ok(None);
        }
        let v = self.expr(obj)?;
        if self.is_open(&v) {
            return Ok(Some(Val { ty: Ty::Str, ..v }));
        }
        let c = match &v.ty {
            Ty::Inst(c) => *c,
            _ => return Ok(None),
        };
        let made = self.made_below(c);
        if made.is_empty() {
            return Ok(None);
        }
        let mut lets = String::new();
        let v = self.settle(v, &mut lets);
        let mut arms = Vec::new();
        for d in made {
            let shown = crate::private::shown(self.classes[d].name).to_string();
            let shown = self.str_literal(&shown);
            arms.push((vec![d], shown));
        }
        let out = if arms.len() == 1 { arms.remove(0).1 } else { self.by_class(&v.code, arms)? };
        let code = self.owned(&out);
        Ok(Some(own(self.wrap(&lets, &code), Ty::Str)))
    }

    // type(v)
    pub fn type_of(&mut self, v: Val) -> C<Val> {
        if !is_idle(&v) && !matches!(v.ty, Ty::Dyn | Ty::Bot | Ty::Opt(_) | Ty::Num | Ty::Iter(_) | Ty::Method(_, _) | Ty::Dict(_, _)) {
            let mut lets = String::new();
            let v = self.settle_all(v, &mut lets);
            let out = self.type_of(v)?;
            return Ok(self.after(&lets, &out));
        }
        match &v.ty {
            Ty::Inst(c) => {
                let c = *c;
                let made = self.made_below(c);
                if made.len() <= 1 {
                    return Ok(quiet("()".to_string(), Ty::Class(if made.is_empty() { c } else { made[0] })));
                }
                let mut lets = String::new();
                let obj = self.settle(v, &mut lets);
                let mut arms = Vec::new();
                for d in made {
                    self.escape(&Ty::Class(d));
                    let class = self.class_value(d)?;
                    arms.push((vec![d], class));
                }
                let out = self.by_class(&obj.code, arms)?;
                Ok(own(self.wrap(&lets, &out.code), out.ty))
            }
            Ty::Dyn | Ty::Bot | Ty::Opt(_) | Ty::Num | Ty::Iter(_) | Ty::Method(_, _) => {
                // The library only asks classes for their names and the like, and doesn't call them.
                let library = self.modules[self.units[self.fun.unit].module].library;
                if !self.only_compared && !self.any_class && !library {
                    self.any_class = true;
                    self.change("the class of a dynamic value");
                }
                let v = self.shown(&v)?;
                Ok(own(format!("V::Class(class_of({}))", v), Ty::Dyn))
            }
            Ty::Dict(_, _) => Ok(own(format!("V::Class(builtin_class({}.kind()))", self.recv(&v)), Ty::Dyn)),
            t => {
                let id = type_id(t).unwrap_or(0);
                let code = if is_idle(&v) { format!("V::Class(builtin_class({}))", id) } else {
                    format!("({{ let _ = {}; V::Class(builtin_class({})) }})", v.code, id)
                };
                Ok(own(code, Ty::Dyn))
            }
        }
    }

    fn tests(&mut self, e: &Expr, out: &mut Vec<Test>) -> C<()> {
        match &e.k {
            Ex::Tuple(items) => {
                for x in items.iter() {
                    self.tests(x, out)?;
                }
                return Ok(());
            }
            Ex::Star(x) => return self.tests(x, out),
            Ex::Bin(a, "|", b) => {
                self.tests(a, out)?;
                return self.tests(b, out);
            }
            Ex::None => {
                out.push(Test::Builtin(19));
                return Ok(());
            }
            Ex::Call(f, args) if is_name(f, "type") && args.len() == 1 && matches!(args[0].value.k, Ex::None) => {
                out.push(Test::Builtin(19));
                return Ok(());
            }
            Ex::Name(n) if self.lookup(*n).is_none() => {
                if let Some(id) = builtin_class_id(&n.text()) {
                    out.push(Test::Builtin(id));
                    return Ok(());
                }
            }
            _ => {}
        }
        let v = self.expr(e)?;
        out.push(match &v.ty {
            Ty::Class(c) => Test::Fixed(*c),
            Ty::Native(i) => match crate::modules::native_class(*i) {
                Some(id) => Test::Builtin(id),
                None => Test::Other(v),
            },
            _ => Test::Other(v),
        });
        Ok(())
    }

    fn known_test_of(&self, t: &Ty, test: &Test) -> Option<bool> {
        match (t, test) {
            (Ty::Dyn | Ty::Bot | Ty::Opt(_), _) => None,
            (_, Test::Builtin(0)) => Some(true),
            (Ty::Num, Test::Builtin(id)) => if *id == 2 || *id == 4 { None } else { Some(false) },
            (Ty::Iter(_), Test::Builtin(id)) => if (2..16).contains(id) { Some(false) } else { None },
            (Ty::Inst(_), Test::Builtin(_)) => Some(false),
            // A defaultdict or an OrderedDict
            (Ty::Dict(_, _), Test::Builtin(id)) if ["defaultdict", "OrderedDict"].iter().any(|n| crate::modules::class_number(n) == *id) => None,
            (_, Test::Builtin(id)) => type_id(t).map(|own| own == *id || own == 3 && *id == 2),
            (Ty::Inst(d), Test::Fixed(c)) => {
                if self.is_below(*d, *c) {
                    return Some(true);
                }
                if self.made_below(*d).iter().any(|x| self.is_below(*x, *c)) { None } else { Some(false) }
            }
            (_, Test::Fixed(_)) => Some(false),
            (_, Test::Other(_)) => None,
        }
    }

    fn known_of(&self, t: &Ty, tests: &Vec<Test>) -> Option<bool> {
        let mut out = Some(false);
        for x in tests.iter() {
            match self.known_test_of(t, x) {
                Some(true) => return Some(true),
                Some(false) => {}
                None => out = None,
            }
        }
        out
    }

    pub fn known_instance(&mut self, t: &Ty, class: &Expr) -> C<Option<bool>> {
        if matches!(t, Ty::Dyn | Ty::Bot) {
            return Ok(None);
        }
        let mut tests = Vec::new();
        self.tests(class, &mut tests)?;
        Ok(self.known_of(t, &tests))
    }

    pub fn is_instance(&mut self, v: &Val, class: &Expr) -> C<String> {
        let mut tests = Vec::new();
        self.tests(class, &mut tests)?;
        self.passes(v, &tests)
    }

    fn passes(&mut self, v: &Val, tests: &Vec<Test>) -> C<String> {
        if let Some(b) = self.known_of(&v.ty, tests) {
            return Ok(if is_idle(v) { format!("{}", b) } else { format!("({{ let _ = {}; {} }})", self.owned(v), b) });
        }
        let mut lets = String::new();
        let v = self.settle(v.clone(), &mut lets);
        if let Ty::Opt(x) = &v.ty {
            let t = self.temp("x");
            let some = self.passes(&reference(t.clone(), (**x).clone()), tests)?;
            let none = tests.iter().any(|t| matches!(t, Test::Builtin(0 | 19)));
            let code = format!("(match {} {{ Some({}) => {}, None => {} }})", self.by_ref(&v), t, some, none);
            return Ok(self.wrap(&lets, &code));
        }
        let mut parts = Vec::new();
        for test in tests.iter() {
            match self.known_test_of(&v.ty, test) {
                Some(false) => continue,
                Some(true) => parts.push("true".to_string()),
                None => {}
            }
            parts.push(match (&v.ty, test) {
                (Ty::Num, Test::Builtin(id)) => {
                    format!("matches!({}, Num::{}(_))", self.owned(&v), if *id == 2 { "I" } else { "F" })
                }
                (Ty::Inst(d), Test::Fixed(c)) => {
                    let ids: Vec<String> = self.made_below(*d).iter().filter(|x| self.is_below(**x, *c)).map(|x| format!("{}", x)).collect();
                    format!("matches!({}.class, {})", self.recv(&v), ids.join(" | "))
                }
                (_, Test::Builtin(id)) => {
                    let v = self.shown(&v)?;
                    format!("is_a({}, {})", v, id)
                }
                (_, Test::Fixed(c)) => {
                    // An object of a class whose objects never become dynamic isn't here.
                    if !self.classes[self.classes[*c].family].escapes {
                        "false".to_string()
                    } else {
                        let class = self.class_value(*c)?;
                        let v = self.dynamic_ref(&v)?;
                        self.q(&format!("isinstance({}, {})", v, self.by_ref(&class)))
                    }
                }
                (_, Test::Other(class)) => {
                    let class = self.dynamic_ref(class)?;
                    let v = self.dynamic_ref(&v)?;
                    self.q(&format!("isinstance({}, {})", v, class))
                }
            });
        }
        if parts.is_empty() {
            parts.push("false".to_string());
        }
        Ok(self.wrap(&lets, &format!("({})", parts.join(" || "))))
    }

    // Statements

    pub fn class_stmt(&mut self, def: &Rc<Class>) -> C<()> {
        let i = match self.class_of.get(&def.id) {
            Some(i) => *i,
            None => return self.err("an unknown class"),
        };
        for b in def.bases.iter() {
            if let Ex::Name(n) = &b.value.k {
                if let Some(v) = self.lookup(*n) {
                    self.want(v);
                }
            }
        }
        self.classes[i].stated = true;
        if self.classes[i].fixed { self.fixed_class(i, def) } else { self.dynamic_class(i, def) }
    }

    fn fixed_class(&mut self, i: usize, def: &Rc<Class>) -> C<()> {
        let names = self.classes[i].names.clone();
        self.scan.bodies.push(names.clone());
        for s in def.body.iter() {
            self.line = s.line;
            let (n, v) = match &s.k {
                St::Def(d) => {
                    if let Some(u) = self.unit_of.get(&d.id) {
                        let u = *u;
                        self.set_defaults(u, d)?;
                        self.set_function(u)?;
                    }
                    continue;
                }
                St::Assign(targets, v) => match &targets[0].k {
                    Ex::Name(n) => (*n, v),
                    _ => continue,
                },
                St::Annotated(t, _, Some(v)) => match &t.k {
                    Ex::Name(n) => (*n, v),
                    _ => continue,
                },
                _ => continue,
            };
            let is_var = self.classes[i].members.iter().any(|(m, x)| *m == n && matches!(x, Member::Var(_)));
            if let (Some(x), true) = (names.get(&n), is_var) {
                let val = self.expr(v)?;
                if val.ty == Ty::Dyn && self.has_descriptors() {
                    // It may have __get__ or __set__, which a struct doesn't ask.
                    return self.make_dynamic(i);
                }
                self.set_var(*x, &val)?;
            }
        }
        self.scan.bodies.pop();
        for (c, u) in self.added.clone() {
            if c == i {
                let d = self.units[u].def.clone();
                self.set_defaults(u, &d)?;
                self.set_function(u)?;
            }
        }
        if self.has_value(i) {
            self.write_class_value(i, def)?;
        }
        self.set_name(def.name, quiet("()".to_string(), Ty::Class(i)), false)
    }

    // Whether the program uses a class whose objects have a say in how they are read as attributes
    fn has_descriptors(&self) -> bool {
        self.classes.iter().any(|c| !c.fixed && (!self.modules[c.module].library || self.vars[c.value].wanted)
            && c.def.body.iter().any(|s| matches!(&s.k, St::Def(d) if d.name.is("__get__") || d.name.is("__set__") || d.name.is("__set_name__"))))
    }

    // Whether the running program may look the member up by its name
    fn is_listed(&self, c: usize, name: Sym, m: &Member) -> bool {
        let text = name.text();
        let got = self.any_attr || self.dyn_gets.contains(&name);
        let called = self.dyn_calls.iter().any(|(n, _)| *n == name);
        match m {
            Member::Method(u) => {
                if text.as_str() == "__init__" {
                    return self.classes[c].as_value || got || called;
                }
                let count = self.units[*u].params.len();
                let plain = self.units[*u].def.params.iter().all(|p| matches!(p.kind, ParamKind::Normal | ParamKind::PosOnly));
                let odd = self.dyn_calls.iter().any(|(n, args)| *n == name && match args {
                    Some(args) => !plain || args.len() + 1 != count,
                    None => true,
                });
                is_special(&text) || got || odd || self.classes[c].as_value && called
            }
            _ => got || called,
        }
    }

    fn write_class_value(&mut self, i: usize, def: &Rc<Class>) -> C<()> {
        let base = match self.classes[i].base {
            Some(b) if !self.classes[b].mixed => {
                let b = self.class_value(b)?;
                self.by_ref(&b)
            }
            _ => String::new(),
        };
        let mut attrs = Vec::new();
        for (name, m) in self.classes[i].members.clone() {
            if !self.is_listed(i, name, &m) {
                continue;
            }
            // What `C.name = value` adds later comes with that statement.
            if matches!(m, Member::Var(_)) && !self.classes[i].names.contains_key(&name) {
                continue;
            }
            let id = self.name_id(name);
            let code = match m {
                Member::Method(u) => match self.units[u].value {
                    Some(v) if self.units[u].as_value => {
                        let v = self.read_var(v);
                        self.dynamic(&v)?
                    }
                    _ => self.make_function(u)?,
                },
                Member::Static(u) => format!("V::Static(Rc::new({}))", self.make_function(u)?),
                Member::ClassMethod(u) => format!("V::ClassMethod(Rc::new({}))", self.make_function(u)?),
                Member::Property(get, set) => {
                    let set = match set {
                        Some(u) => self.make_function(u)?,
                        None => "V::None".to_string(),
                    };
                    format!("property(&{}, &{}, &V::None)", self.make_function(get)?, set)
                }
                Member::Var(x) => {
                    let v = self.read_var(x);
                    self.dynamic(&v)?
                }
            };
            attrs.push(format!("({}, {})", id, code));
        }
        if let Some(text) = doc_of(&def.body) {
            attrs.push(format!("(n::__doc__, V::Str(Str::new({})))", quote(&text)));
        }
        let make = if self.classes[i].as_value {
            self.note_made(i);
            format!("Some(Rc::new(|a: &[V], kw: &[Kw]| -> R<V> {{ let o = new_{}({}).to_v(); init_object(&o, a, kw)?; Ok(o) }}))",
                self.class_name(i), if self.is_multi(i) { format!("{}", i) } else { String::new() })
        } else {
            "None".to_string()
        };
        let module = self.shown_module(self.classes[i].module);
        let code = self.q(&format!("static_class({}, {}, {}, &[{}], vec![{}], {})",
            quote(&crate::private::shown(self.classes[i].name)), quote(&module), quote(&self.classes[i].qual), base.trim_start_matches('&'), attrs.join(", "), make));
        let code = if base.starts_with('&') || base.is_empty() { code } else { code.replace(&format!("&[{}]", base), &format!("&[{}.clone()]", base)) };
        let v = self.classes[i].value;
        self.set_var(v, &own(code, Ty::Dyn))
    }

    fn dynamic_class(&mut self, i: usize, def: &Rc<Class>) -> C<()> {
        let mut decorators = Vec::new();
        for d in def.decorators.iter() {
            decorators.push(self.expr(d)?);
        }
        let t = self.temp("n");
        self.line("{");
        let mut bases = String::new();
        let mut kw = String::new();
        for a in def.bases.iter() {
            let v = self.expr(&a.value)?;
            if let Ty::Class(c) = &v.ty {
                return self.make_dynamic(*c);
            }
            let v = self.dynamic(&v)?;
            match a.kind {
                ArgKind::Pos => bases.push_str(&format!("bases{}.push({}); ", t, v)),
                ArgKind::Star => {
                    let code = self.q(&format!("add_args(&mut bases{}, &{})", t, v));
                    bases.push_str(&format!("{}; ", code));
                }
                ArgKind::Kw(n) => kw.push_str(&format!("kw{}.push((Str::new({}), {})); ", t, quote(&n.text()), v)),
                ArgKind::DStar => {
                    let code = self.q(&format!("add_keywords(&mut kw{}, &{})", t, v));
                    kw.push_str(&format!("{}; ", code));
                }
            }
        }
        self.line(&format!("let mut bases{}: Vec<V> = Vec::new(); {}", t, bases));
        self.line(&format!("let mut kw{}: Vec<Kw> = Vec::new(); {}", t, kw));
        let (name, module, qual) = (
            quote(&crate::private::shown(def.name)), quote(&self.shown_module(self.classes[i].module)), quote(&self.classes[i].qual),
        );
        let code = self.q(&format!("class_namespace({}, {}, {}, &bases{}, &kw{})", name, module, qual, t, t));
        self.line(&format!("let ns{}: V = {};", t, code));
        let mut names: Vec<(Sym, usize)> = self.classes[i].names.iter().map(|(n, v)| (*n, *v)).collect();
        names.sort_by_key(|x| x.1);
        for (_, v) in names {
            let line = format!("let mut {}: Option<V> = None;", self.var_code(v));
            self.line(&line);
        }
        if let Some(text) = doc_of(&def.body) {
            let code = self.q(&format!("setitem(&ns{}, &V::Str(Str::new(\"__doc__\")), &V::Str(Str::new({})))", t, quote(&text)));
            self.line(&format!("{};", code));
        }
        let mut hints = Vec::new();
        // Those that are worked out are added one by one, as they may use names of the body.
        let later = self.modules[self.classes[i].module].hints;
        if later && def.body.iter().any(|s| matches!(s.k, St::Annotated(..))) {
            let code = self.q(&format!("set_hints(&ns{}, &[])", t));
            self.line(&format!("{};", code));
        }
        for s in def.body.iter() {
            if let St::Annotated(target, typ, _) = &s.k {
                if let (Ex::Name(n), false) = (&target.k, later) {
                    let hint = self.hint(typ)?;
                    hints.push(format!("({}, {})", quote(&n.text()), hint));
                }
            }
        }
        if !hints.is_empty() {
            let code = self.q(&format!("set_hints(&ns{}, &[{}])", t, hints.join(", ")));
            self.line(&format!("{};", code));
        }
        self.fun.body.push((i, t.clone()));
        let done = self.block(&def.body);
        self.fun.body.pop();
        done?;
        self.class_cell(i, def, &t)?;
        let code = self.q(&format!("make_class({}, &bases{}, &ns{}, &kw{})", name, t, t, t));
        let value = self.classes[i].value;
        if self.classes[i].needs_value {
            self.line(&format!("let made{}: V = {};", t, code));
            self.set_var(value, &place(format!("made{}", t), Ty::Dyn))?;
        } else {
            self.line(&format!("let made{}: V = {};", t, code));
        }
        let mut val = place(format!("made{}", t), Ty::Dyn);
        for d in decorators.into_iter().rev() {
            val = self.call_value(d, vec![val])?;
        }
        self.set_name(def.name, val, false)?;
        self.line("}");
        Ok(())
    }

    // `super()` in a method knows the class before the metaclass and __init_subclass__() get to run it.
    fn class_cell(&mut self, i: usize, def: &Rc<Class>, t: &str) -> C<()> {
        let v = self.classes[i].value;
        let plain = |a: &Arg| matches!((&a.kind, &a.value.k), (ArgKind::Pos, Ex::Name(n)) if builtin_class_id(&n.text()).is_some());
        // An attribute that a call gives may have a __set_name__().
        let quick = def.bases.iter().all(plain) && !def.body.iter().any(|s| matches!(&s.k, St::Assign(_, x) if matches!(x.k, Ex::Call(..))));
        if !self.classes[i].needs_value || quick || self.vars[v].ty != Ty::Dyn {
            return Ok(());
        }
        let name = self.var_code(v);
        let (before, set) = if self.vars[v].global && self.is_static(v) {
            (String::new(), format!("{}.{}.set(Some(Box::leak(Box::new(made))))", self.g(), self.global_code(v)))
        } else if !self.vars[v].global && self.in_cell(v) {
            (format!("let cell = {}.clone(); ", name), "cell.set(made)".to_string())
        } else {
            return Ok(());
        };
        let code = self.q(&format!("setitem(&ns{}, &V::Str(Str::new(\"__classcell__\")), &class_cell({{ {}Rc::new(move |made: V| {{ {}; }}) }}))", t, before, set));
        self.line(&format!("{};", code));
        Ok(())
    }

    // What the program does with dynamic values may happen to any object that became one.
    pub fn apply_dynamic(&mut self) -> C<()> {
        for i in 0..self.classes.len() {
            if !self.classes[i].fixed {
                continue;
            }
            let family = self.classes[i].family;
            let escapes = self.classes[family].escapes;
            if escapes && self.any_class && self.classes[i].made && !self.classes[i].as_value {
                self.escape(&Ty::Class(i));
            }
            let as_value = self.classes[i].as_value;
            if as_value {
                self.note_made(i);
            }
            if !escapes && !as_value {
                continue;
            }
            for (name, m) in self.classes[i].members.clone() {
                let listed = self.is_listed(i, name, &m);
                match m {
                    Member::Method(u) => {
                        if listed {
                            self.free(u);
                            continue;
                        }
                        for (n, args) in self.dyn_calls.clone() {
                            if n != name {
                                continue;
                            }
                            if let Some(args) = args {
                                self.reach(u);
                                let me = self.units[u].params[0];
                                self.flow_var(me, &Ty::Inst(i));
                                for (k, t) in args.iter().enumerate() {
                                    let p = self.units[u].params[k + 1];
                                    let t = if is_single(t) { Ty::Dyn } else { t.clone() };
                                    self.flow_var(p, &t);
                                }
                                let ret = self.unit_result(u);
                                self.escape(&ret);
                            }
                        }
                    }
                    Member::Static(u) | Member::ClassMethod(u) => if listed {
                        self.free(u);
                    },
                    Member::Property(get, set) => {
                        if listed {
                            self.free(get);
                        }
                        if self.any_attr || self.dyn_sets.iter().any(|(n, _)| *n == name) {
                            if let Some(u) = set {
                                self.free(u);
                            }
                        }
                    }
                    Member::Var(v) => if listed {
                        let t = self.vars[v].ty.clone();
                        self.escape(&t);
                    },
                }
            }
            if !escapes || i != family {
                continue;
            }
            if self.dyn_dels.iter().any(|n| match n {
                Some(n) => self.field(i, *n).is_some() || self.any_member(i, *n),
                None => !self.modules[self.classes[i].module].library,
            }) {
                self.mark_dynamic(i)?;
                continue;
            }
            for k in 0..self.classes[i].fields.len() {
                let name = self.classes[i].fields[k].name;
                if self.any_set || self.dyn_sets.iter().any(|(n, _)| *n == name) {
                    for d in self.made_below(i) {
                        self.note_owner(d, name);
                    }
                }
                if self.is_read(name) {
                    let t = self.classes[i].fields[k].ty.clone();
                    self.escape(&t);
                }
                if self.any_set {
                    self.flow_field(i, k, &Ty::Dyn);
                }
                for (n, t) in self.dyn_sets.clone() {
                    if n == name {
                        self.flow_field(i, k, &t);
                    }
                }
            }
        }
        // A write to an attribute gives it to all structs that the object may be.
        for (name, t) in self.dyn_sets.clone() {
            let mut open = Vec::new();
            let mut found = false;
            for i in 0..self.classes.len() {
                if self.classes[i].fixed && self.classes[i].family == i && self.classes[i].escapes {
                    if self.field(i, name).is_none() && matches!(self.find_member(i, name), Some((_, Member::Var(_)))) {
                        // The object gets a value of its own beside the one of its class.
                        let k = self.add_field(i, name);
                        self.flow_field(i, k, &t);
                    }
                    if self.open_sets.contains(&name) && self.any_method(i, name) {
                        // An object may get a value in place of its method.
                        self.mark_dynamic(i)?;
                        continue;
                    }
                    if self.field(i, name).is_some() || self.any_member(i, name) {
                        found = true;
                    } else {
                        open.push(i);
                    }
                }
            }
            if !found || self.open_sets.contains(&name) {
                for i in open {
                    let k = self.add_field(i, name);
                    self.flow_field(i, k, &t);
                }
            }
        }
        Ok(())
    }

    // Whether the program reads the attribute from a dynamic value
    fn is_read(&self, name: Sym) -> bool {
        self.any_attr || self.dyn_gets.contains(&name) || self.dyn_calls.iter().any(|(n, _)| *n == name)
    }

    // A function of an `impl` block
    fn method_text(&mut self, unit: usize, head: &str, body: &mut dyn FnMut(&mut Gen) -> C<()>) -> C<String> {
        self.fun = fresh_fun(unit);
        self.scan = self.fresh_scan(unit);
        let code = self.capture(body)?;
        let g = if self.fun.uses_g { "let g: G = globals();\n" } else { "" };
        Ok(format!("{} {{\n{}{}}}\n", head, g, code))
    }

    pub fn write_classes(&mut self) -> C<String> {
        let mut out = String::new();
        for f in 0..self.classes.len() {
            if self.classes[f].fixed && self.classes[f].family == f && self.is_made(f) {
                self.write_struct(f, &mut out)?;
            }
        }
        self.write_modules(&mut out)?;
        Ok(out)
    }

    fn write_struct(&mut self, f: usize, out: &mut String) -> C<()> {
        let name = self.class_name(f);
        let multi = self.is_multi(f);
        let escapes = self.classes[f].escapes;
        let unit = self.modules[self.classes[f].module].unit;
        let mut fields = String::new();
        let mut values = String::new();
        if multi {
            fields.push_str("class: u32,\n");
            values.push_str("class,\n");
        }
        if escapes {
            fields.push_str(&format!("me: RefCell<Weak<{}>>,\n", name));
            values.push_str("me: RefCell::new(Weak::new()),\n");
            if self.watched {
                fields.push_str("watch: Watch,\n");
                values.push_str("watch: Watch::new(),\n");
            }
        }
        for i in 0..self.classes[f].fields.len() {
            let ty = self.classes[f].fields[i].ty.clone();
            let code = self.field_code(f, i);
            let shown = self.rty(&ty);
            let (ty, value) = if is_copy(&ty) {
                match (self.is_sure(f, i), zero(&ty)) {
                    (true, Some(zero)) => (format!("Cell<{}>", shown), format!("Cell::new({})", zero)),
                    _ => (format!("Cell<Option<{}>>", shown), "Cell::new(None)".to_string()),
                }
            } else {
                (format!("RefCell<Option<{}>>", shown), "RefCell::new(None)".to_string())
            };
            fields.push_str(&format!("{}: {},\n", code, ty));
            values.push_str(&format!("{}: {},\n", code, value));
        }
        let extra = self.has_extra(f);
        if extra {
            fields.push_str("extra: RefCell<Names>,\n");
            values.push_str("extra: RefCell::new(Names::new()),\n");
        }
        out.push_str(&format!("struct {} {{\n{}}}\n\n", name, fields));
        let param = if multi { "class: u32" } else { "" };
        if escapes {
            out.push_str(&format!(
                "fn new_{}({}) -> Rc<{}> {{\nlet o = Rc::new({} {{\n{}}});\n*o.me.borrow_mut() = Rc::downgrade(&o);\no\n}}\n\n",
                name, param, name, name, values));
        } else {
            out.push_str(&format!("#[inline]\nfn new_{}({}) -> Rc<{}> {{\nRc::new({} {{\n{}}})\n}}\n\n", name, param, name, name, values));
        }

        if multi {
            // The class and field that an error names
            out.push_str(&format!("fn label_{}(class: u32, field: u32) -> &'static str {{\nmatch (class, field) {{\n", f));
            for d in self.made_below(f) {
                for i in 0..self.classes[f].fields.len() {
                    let text = format!("{}.{}", crate::private::shown(self.classes[d].name), self.classes[f].fields[i].name.text());
                    out.push_str(&format!("({}, {}) => {},\n", d, i, quote(&text)));
                }
            }
            out.push_str("_ => \"\",\n}\n}\n\n");
        }

        // Object: what the runtime can do with a dynamic value
        let made = self.made_below(f);
        out.push_str(&format!("impl Object for {} {{\n", name));
        let code = self.method_text(unit, "fn class(&self) -> Class", &mut |g: &mut Gen| {
            if !escapes {
                g.line("builtin_class(0)");
                return Ok(());
            }
            g.g();
            let mut arms = String::new();
            for (at, c) in made.iter().enumerate() {
                let v = g.classes[*c].value;
                g.want(v);
                let code = format!("class_in(g.{}.get())", g.global_code(v));
                if made.len() == 1 {
                    g.line(&code);
                    return Ok(());
                }
                let last = at + 1 == made.len();
                arms.push_str(&format!("{} => {},\n", if last { "_".to_string() } else { format!("{}", c) }, code));
            }
            g.line(&format!("match self.class {{\n{}}}", arms));
            Ok(())
        })?;
        out.push_str(&code);
        out.push_str("fn address(&self) -> usize {\naddress(self)\n}\n");
        if escapes && self.watched {
            out.push_str("fn weak(&self) -> Option<Up> {\nlet me = self.me.borrow().clone();\n\
                Some(Rc::new(move || match me.upgrade() { Some(o) => Some(V::Obj(o)), None => None }))\n}\n\
                fn watch(&self) -> Option<&Watch> {\nSome(&self.watch)\n}\n");
        }
        let code = self.method_text(unit, "fn get(&self, name: u32) -> R<Option<V>>", &mut |g: &mut Gen| {
            g.line("Ok(match name {");
            if escapes {
                for i in 0..g.classes[f].fields.len() {
                    let (name, ty) = (g.classes[f].fields[i].name, g.classes[f].fields[i].ty.clone());
                    if !g.is_read(name) {
                        continue;
                    }
                    let id = g.name_id(name);
                    let code = g.field_code(f, i);
                    let value = if is_copy(&ty) {
                        let shown = g.cast("x".to_string(), &ty, &Ty::Dyn)?;
                        if g.is_sure(f, i) {
                            format!("{{ let x = self.{}.get(); Some({}) }}", code, shown)
                        } else {
                            format!("match self.{}.get() {{ Some(x) => Some({}), None => None }}", code, shown)
                        }
                    } else {
                        let shown = g.dynamic(&reference("x".to_string(), ty.clone()))?;
                        format!("match &*self.{}.borrow() {{ Some(x) => Some({}), None => None }}", code, shown)
                    };
                    g.line(&format!("{} => {},", id, value));
                }
            }
            g.line(if extra { "_ => self.extra.borrow().get(name).cloned()," } else { "_ => None," });
            g.line("})");
            Ok(())
        })?;
        out.push_str(&code);
        let code = self.method_text(unit, "fn set(&self, name: u32, v: &V) -> R<bool>", &mut |g: &mut Gen| {
            g.line("match name {");
            if escapes {
                for i in 0..g.classes[f].fields.len() {
                    let (name, ty) = (g.classes[f].fields[i].name, g.classes[f].fields[i].ty.clone());
                    if !g.any_attr && !g.dyn_sets.iter().any(|(n, _)| *n == name) {
                        continue;
                    }
                    let id = g.name_id(name);
                    let code = g.field_code(f, i);
                    let value = g.cast("v.clone()".to_string(), &Ty::Dyn, &ty)?;
                    let line = if is_copy(&ty) {
                        if g.is_sure(f, i) { format!("self.{}.set({})", code, value) } else { format!("self.{}.set(Some({}))", code, value) }
                    } else {
                        format!("store(&self.{}, {})", code, value)
                    };
                    g.line(&format!("{} => {},", id, line));
                }
            }
            if extra {
                g.line("_ => {");
                g.line("let old = self.extra.borrow_mut().set(name, v.clone());");
                g.line("drop(old);");
                g.line("}");
            } else {
                g.line("_ => return Ok(false),");
            }
            g.line("}");
            g.line("Ok(true)");
            Ok(())
        })?;
        out.push_str(&code);
        let code = self.method_text(unit, "fn call(&self, name: u32, all: &[V], kw: &[Kw]) -> R<Option<V>>", &mut |g: &mut Gen| {
            if escapes { g.call_arms(f) } else {
                g.line("Ok(None)");
                Ok(())
            }
        })?;
        out.push_str(&code);
        if escapes {
            out.push_str(&format!("fn give(&self) {{\nlet me = self.me.borrow().upgrade();\n*globals().{}.borrow_mut() = me;\n}}\n", self.program_code("give", f)));
        } else {
            out.push_str("fn give(&self) {}\n");
        }
        let mut shown = String::new();
        if escapes {
            for i in 0..self.classes[f].fields.len() {
                let name = self.classes[f].fields[i].name;
                if !self.is_read(name) {
                    continue;
                }
                let id = self.name_id(name);
                let code = self.field_code(f, i);
                let ty = self.classes[f].fields[i].ty.clone();
                if is_copy(&ty) && self.is_sure(f, i) {
                    shown.push_str(&format!("out.push({});\n", id));
                } else if is_copy(&ty) {
                    shown.push_str(&format!("if self.{}.get().is_some() {{ out.push({}); }}\n", code, id));
                } else {
                    shown.push_str(&format!("if self.{}.borrow().is_some() {{ out.push({}); }}\n", code, id));
                }
            }
        }
        if extra {
            shown.push_str("for (name, _) in self.extra.borrow().items().iter() { out.push(*name); }\n");
        }
        out.push_str(&format!("fn fields(&self) -> Vec<u32> {{\nlet mut out: Vec<u32> = Vec::new();\n{}out\n}}\n", shown));
        out.push_str(&if escapes {
            format!("fn blank(&self) -> Option<V> {{\nSome(V::Obj(new_{}({})))\n}}\n}}\n\n", name, if multi { "self.class" } else { "" })
        } else {
            "fn blank(&self) -> Option<V> {\nNone\n}\n}\n\n".to_string()
        });

        // Typed: what the runtime can do with a value of the type
        out.push_str(&format!("impl Typed for {} {{\n", name));
        if escapes {
            out.push_str(&format!(
                "fn cast(v: &Rc<dyn Object>) -> Option<Rc<{}>> {{\nlet g = globals();\n*g.{}.borrow_mut() = None;\nv.give();\nlet me = g.{}.borrow_mut().take();\nme\n}}\n",
                name, self.program_code("give", f), self.program_code("give", f)));
        } else {
            out.push_str(&format!("fn cast(_v: &Rc<dyn Object>) -> Option<Rc<{}>> {{\nNone\n}}\n", name));
        }
        let me = place("me".to_string(), Ty::Inst(f));
        for (head, special) in [("repr_of", "__repr__"), ("show_of", "__str__")] {
            let head = format!("fn {}(me: &Rc<{}>, out: &mut String) -> R<()>", head, name);
            let (made, me) = (made.clone(), me.clone());
            let code = self.method_text(unit, &head, &mut |g: &mut Gen| {
                g.each_class(f, &made, special, &mut |g: &mut Gen, found: bool, c: usize| {
                    if found {
                        let v = g.method_of(Val { how: How::Ref, ty: Ty::Inst(c), ..me.clone() }, sym(special), Vec::new())?;
                        let code = if v.ty == Ty::Str { g.show_into(&v, "out")? } else {
                            let v = g.dynamic_ref(&v)?;
                            format!("{}.show(out)?;", v.trim_start_matches('&'))
                        };
                        g.line(&code.replace("&mut out", "out"));
                    } else if special == "__str__" {
                        g.line(&format!("{}::repr_of(me, out)?;", name));
                    } else {
                        let module = g.shown_module(g.classes[c].module);
                        g.line(&format!("object_text({}, address(&**me), out);", quote(&format!("{}.{}", module, g.classes[c].qual))));
                    }
                    Ok(())
                })?;
                g.line("Ok(())");
                Ok(())
            })?;
            out.push_str(&code);
        }
        let head = format!("fn equal_of(me: &Rc<{}>, other: &Rc<{}>) -> R<bool>", name, name);
        let code = self.method_text(unit, &head, &mut |g: &mut Gen| {
            if !g.any_member(f, sym("__eq__")) {
                g.line("Ok(Rc::ptr_eq(me, other))");
                return Ok(());
            }
            let test = g.equals(&reference("me".to_string(), Ty::Inst(f)), &reference("other".to_string(), Ty::Inst(f)))?;
            g.line(&format!("Ok({})", test));
            Ok(())
        })?;
        out.push_str(&code);
        let head = format!("fn less_of(me: &Rc<{}>, other: &Rc<{}>) -> R<bool>", name, name);
        let code = self.method_text(unit, &head, &mut |g: &mut Gen| {
            if !g.any_member(f, sym("__lt__")) && !g.any_member(f, sym("__gt__")) {
                let shown = crate::private::shown(g.classes[f].name);
                g.line(&format!("Err(no_order(\"<\", {}, {}))", quote(&shown), quote(&shown)));
                return Ok(());
            }
            let test = g.compare("<", &reference("me".to_string(), Ty::Inst(f)), &reference("other".to_string(), Ty::Inst(f)))?;
            g.line(&format!("Ok({})", test));
            Ok(())
        })?;
        out.push_str(&code);
        let head = format!("fn hash_of(me: &Rc<{}>) -> R<i64>", name);
        let code = self.method_text(unit, &head, &mut |g: &mut Gen| {
            let me = reference("me".to_string(), Ty::Inst(f));
            let parts = g.split(&me, &["__hash__", "__eq__"], &mut |g: &mut Gen, v: &Val| {
                let c = match &v.ty { Ty::Inst(c) => *c, _ => f };
                if g.any_member(c, sym("__hash__")) {
                    let out = g.method_of(v.clone(), sym("__hash__"), Vec::new())?;
                    let out = g.dynamic_ref(&out)?;
                    return Ok(own(g.q(&format!("to_index({})", out)), Ty::Int));
                }
                if g.any_member(c, sym("__eq__")) {
                    let out = g.throw(&format!("unhashable({})", quote(&crate::private::shown(g.classes[c].name))));
                    return Ok(out);
                }
                Ok(own("(address(&**me) >> 4) as i64".to_string(), Ty::Int))
            })?;
            if let Some(v) = parts {
                let code = g.owned(&v);
                g.line(&format!("Ok({})", code));
                return Ok(());
            }
            let shown = crate::private::shown(g.classes[f].name);
            if g.any_member(f, sym("__hash__")) {
                let v = g.method_of(reference("me".to_string(), Ty::Inst(f)), sym("__hash__"), Vec::new())?;
                let code = if v.ty == Ty::Int { g.owned(&v) } else {
                    let v = g.dynamic_ref(&v)?;
                    format!("to_index({})?", v)
                };
                g.line(&format!("Ok({})", code));
            } else if g.any_member(f, sym("__eq__")) {
                g.line(&format!("Err(unhashable({}))", quote(&shown)));
            } else {
                g.line("Ok((address(&**me) >> 4) as i64)");
            }
            Ok(())
        })?;
        out.push_str(&code);
        let head = format!("fn truth_of(me: &Rc<{}>) -> R<bool>", name);
        let code = self.method_text(unit, &head, &mut |g: &mut Gen| {
            let test = g.truthy(&reference("me".to_string(), Ty::Inst(f)))?;
            g.line(&format!("Ok({})", test));
            Ok(())
        })?;
        out.push_str(&code);
        out.push_str("}\n\n");
        Ok(())
    }

    // Writes code for the classes that have a special method, and other code for those that don't.
    fn each_class(&mut self, f: usize, made: &Vec<usize>, name: &str, write: &mut dyn FnMut(&mut Gen, bool, usize) -> C<()>) -> C<()> {
        let name = sym(name);
        if made.len() == 1 {
            let found = matches!(self.find_member(made[0], name), Some((_, Member::Method(_))));
            return write(self, found, made[0]);
        }
        let _ = f;
        self.line("match me.class {");
        for (at, c) in made.iter().enumerate() {
            let head = if at + 1 == made.len() { "_".to_string() } else { format!("{}", c) };
            self.line(&format!("{} => {{", head));
            let found = matches!(self.find_member(*c, name), Some((_, Member::Method(_))));
            write(self, found, *c)?;
            self.line("}");
        }
        self.line("}");
        Ok(())
    }

    // The arms of Object::call: the methods that dynamic values are asked for
    fn call_arms(&mut self, f: usize) -> C<()> {
        let mut names: Vec<Sym> = Vec::new();
        for c in self.made_below(f) {
            let mut at = Some(c);
            while let Some(k) = at {
                for (name, m) in self.classes[k].members.iter() {
                    let wanted = is_special(&name.text()) && !name.is("__init__") || self.dyn_calls.iter().any(|(n, _)| n == name);
                    if wanted && matches!(m, Member::Method(_)) && !names.contains(name) && self.field(f, *name).is_none() {
                        names.push(*name);
                    }
                }
                at = self.classes[k].base;
            }
        }
        if names.is_empty() {
            self.line("Ok(None)");
            return Ok(());
        }
        self.line("if !kw.is_empty() { return Ok(None); }");
        self.line("let me = match self.me.borrow().upgrade() { Some(me) => me, None => return Ok(None) };");
        self.line("match name {");
        for name in names {
            let id = self.name_id(name);
            for (m, classes) in self.groups(f, name) {
                let (owner, u) = match m {
                    Some((owner, Member::Method(u))) => (owner, u),
                    _ => continue,
                };
                let def = self.units[u].def.clone();
                if !self.units[u].reached || !def.params.iter().all(|p| matches!(p.kind, ParamKind::Normal | ParamKind::PosOnly)) {
                    continue;
                }
                let mut test = format!("all.len() == {}", def.params.len());
                if self.is_multi(f) {
                    let shown: Vec<String> = classes.iter().map(|c| format!("{}", c)).collect();
                    test = format!("{} && matches!(self.class, {})", test, shown.join(" | "));
                }
                self.line(&format!("{} if {} => {{", id, test));
                let mut args = Vec::new();
                for i in 1..def.params.len() {
                    let ty = self.vars[self.units[u].params[i]].ty.clone();
                    if ty == Ty::Dyn || ty == Ty::Bot || is_single(&ty) {
                        args.push(reference(format!("(&all[{}])", i), Ty::Dyn));
                    } else {
                        args.push(quiet(self.q(&format!("<{}>::from_v(&all[{}])", self.rty(&ty), i)), ty));
                    }
                }
                let out = self.call_unit(u, Some(place("me".to_string(), Ty::Inst(owner))), &plain_args(args))?;
                let out = self.dynamic(&out)?;
                self.line(&format!("Ok(Some({}))", out));
                self.line("}");
            }
        }
        self.line("_ => Ok(None),");
        self.line("}");
        Ok(())
    }
}

impl Gen {
    // A type hint as a value
    pub fn hint(&mut self, e: &Expr) -> C<String> {
        if self.modules[self.units[self.fun.unit].module].hints {
            // `*args: *Ts` has the one item of `(*Ts,)`.
            if let Ex::Star(x) = &e.k {
                let v = self.expr(x)?;
                let v = self.dynamic(&v)?;
                return Ok(self.q(&format!("only_item(&{})", v)));
            }
            let v = self.expr(e)?;
            return self.dynamic(&v);
        }
        let text = if self.modules[self.units[self.fun.unit].module].hint_texts { written(e) } else { type_text(e) };
        Ok(format!("V::Str(Str::new({}))", quote(&text)))
    }
}

// A type hint as text
pub fn type_text(e: &Expr) -> String {
    match &e.k {
        // The variable of a type parameter has the name of that in the middle.
        Ex::Name(n) if n.text().starts_with("type%") => n.text().split('%').nth(1).unwrap_or("").to_string(),
        Ex::Str(s) => s.to_string(),
        Ex::Index(a, b) => format!("{}[{}]", type_text(a), type_text(b)),
        Ex::Tuple(items) => {
            let parts: Vec<String> = items.iter().map(|x| type_text(x)).collect();
            parts.join(", ")
        }
        Ex::Bin(a, op, b) => format!("{} {} {}", type_text(a), op, type_text(b)),
        Ex::None => "None".to_string(),
        _ => match crate::scope::dotted(e) {
            Some(t) => t,
            None => "object".to_string(),
        },
    }
}

// Whether all that the statements put in a variable are objects that they make with a plain call of a class
fn only_made(body: &Vec<Stmt>, name: Sym) -> bool {
    let mut found = false;
    made_in(body, name, &mut found) && found
}

fn made_in(body: &Vec<Stmt>, name: Sym, found: &mut bool) -> bool {
    let is = |t: &Expr| matches!(&t.k, Ex::Name(n) if *n == name);
    for s in body.iter() {
        let good = match &s.k {
            St::Assign(targets, value) => {
                if targets.iter().any(|t| is(t)) {
                    *found = true;
                    // Classes have names like this one.
                    matches!(&value.k, Ex::Call(f, _) if match &f.k {
                        Ex::Name(n) | Ex::Attr(_, n) => n.text().starts_with(|c: char| c.is_ascii_uppercase()),
                        _ => false,
                    })
                } else {
                    true
                }
            }
            St::If(_, a, b) | St::While(_, a, b) => made_in(a, name, found) && made_in(b, name, found),
            St::For(t, _, a, b, _) => !is(t) && made_in(a, name, found) && made_in(b, name, found),
            St::With(items, a, _) => !items.iter().any(|(_, t)| matches!(t, Some(t) if is(t))) && made_in(a, name, found),
            St::Try(a, handlers, b, c) => made_in(a, name, found) && handlers.iter().all(|h| made_in(&h.body, name, found))
                && made_in(b, name, found) && made_in(c, name, found),
            _ => true,
        };
        if !good {
            return false;
        }
    }
    true
}

// The names of what makes the objects that a variable holds
fn makers(body: &Vec<Stmt>, name: Sym, found: &mut Vec<Sym>) {
    for s in body.iter() {
        match &s.k {
            St::Assign(targets, value) if targets.iter().any(|t| matches!(&t.k, Ex::Name(n) if *n == name)) => {
                found.push(match &value.k {
                    Ex::Call(f, _) => match &f.k {
                        Ex::Name(n) => *n,
                        _ => sym(""),
                    },
                    _ => sym(""),
                });
            }
            St::If(_, a, b) | St::While(_, a, b) | St::For(_, _, a, b, _) => {
                makers(a, name, found);
                makers(b, name, found);
            }
            St::With(_, a, _) => makers(a, name, found),
            St::Try(a, handlers, b, c) => {
                makers(a, name, found);
                for h in handlers.iter() {
                    makers(&h.body, name, found);
                }
                makers(b, name, found);
                makers(c, name, found);
            }
            _ => {}
        }
    }
}
