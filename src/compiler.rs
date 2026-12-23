// Turns a program into Rattle code.
//
// One walk over the program both finds the types and writes the code. It is repeated until no type
// grows any more, and then the code of the last walk is right.

use crate::ast::*;
use crate::names::NAME_TEXTS;
use crate::scope::{any_expr, Scan};
use crate::types::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub type C<T> = Result<T, String>;

// How the code of an expression gives its value
#[derive(Clone, Copy, PartialEq)]
pub enum How {
    // As a value of its own
    Own,
    // As a variable, which can be borrowed or copied
    Place,
    // As a reference
    Ref,
    // As a `RefCell<Option<T>>`, whose name for an error is in `Val::name`
    Held,
}

#[derive(Clone)]
pub struct Val {
    pub code: String,
    pub ty: Ty,
    pub how: How,
    // Whether it has no effect and runs no function of the program
    pub quiet: bool,
    pub name: String,
}

// The code of a dynamic tuple
pub fn tuple_with(items: &[String]) -> String {
    match items.len() {
        1 | 2 | 3 => format!("V::Tuple(Packed::from([{}]))", items.join(", ")),
        _ => format!("tuple(vec![{}])", items.join(", ")),
    }
}

pub fn own(code: String, ty: Ty) -> Val {
    Val { code, ty, how: How::Own, quiet: false, name: String::new() }
}

pub fn quiet(code: String, ty: Ty) -> Val {
    Val { code, ty, how: How::Own, quiet: true, name: String::new() }
}

pub fn place(code: String, ty: Ty) -> Val {
    Val { code, ty, how: How::Place, quiet: true, name: String::new() }
}

pub fn reference(code: String, ty: Ty) -> Val {
    Val { code, ty, how: How::Ref, quiet: true, name: String::new() }
}

pub fn none() -> Val {
    quiet("()".to_string(), Ty::None)
}

pub struct Loop {
    pub label: String,
    // Where `break` goes
    pub out: String,
    // How many `finally` blocks are around it
    pub finals: usize,
}

pub struct Final {
    pub id: usize,
    // Whether a return, break or continue passes through it
    pub used: [bool; 3],
}

// The function whose code is being written
pub struct Fun {
    pub unit: usize,
    // The label of the block that an error leaves, innermost last. An empty one stands for the function.
    pub errs: Vec<String>,
    pub loops: Vec<Loop>,
    pub finals: Vec<Final>,
    // The exceptions that are being handled
    pub handled: Vec<String>,
    // The globals that it reads once at its start
    pub once: Vec<usize>,
    // Whether the function runs a module
    pub starts: bool,
    // Names in the target of a comprehension that have no value yet
    pub later: Vec<Sym>,
    pub keeps_ret: bool,
    pub uses_g: bool,
    // The names of the class body that is open
    pub body: Vec<(usize, String)>,
    // Whether the block that was just written always leaves: what follows it never runs
    pub over: bool,
}

pub struct Gen {
    pub vars: Vec<Var>,
    pub units: Vec<Unit>,
    pub classes: Vec<ClassInfo>,
    pub modules: Vec<Module>,
    pub slots: Vec<Link>,
    pub unit_of: HashMap<usize, usize>,
    pub class_of: HashMap<usize, usize>,
    pub comp_vars: HashMap<usize, Vec<(Sym, usize)>>,
    pub inline: HashMap<usize, bool>,
    // The types of the containers that each expression makes
    pub sites: HashMap<(usize, usize), Slot>,
    pub scan: Scan,
    pub position: usize,
    pub line: usize,
    pub next_id: usize,
    pub next_temp: usize,
    pub scanned_module: usize,
    pub open_classes: Vec<usize>,
    pub plain_modules: Vec<usize>,
    pub dynamic_names: Vec<ClassKey>,
    // Classes without a common base whose objects meet in one place. They share a struct, as if they had a
    // base. `mixed` has the class that stands for all of one group; `united` tells that there is a new group.
    pub unions: Vec<Vec<ClassKey>>,
    pub mixed: HashMap<usize, usize>,
    pub united: bool,
    // The functions that have a second version for the types in their annotations: what is known about them
    // when all starts again, how often that happened, the second definitions, and the units of both
    pub typed_names: Vec<crate::typed::DefKey>,
    pub typed_rounds: usize,
    // The classes that arguments without an annotation are likely to be of, by function and place
    // Where key functions are that need a function of their own, though sort() mostly takes them apart: module and line
    pub whole_keys: Vec<(String, usize)>,
    // Classes of the library that the program turned out to use, and those that didn't count for a type because
    // nothing had read them so far
    pub live_classes: Vec<ClassKey>,
    pub thought_dead: std::cell::RefCell<Vec<usize>>,
    pub guesses: Vec<(crate::typed::DefKey, usize, ClassKey)>,
    // The functions that are values, but have calls that know more about their arguments
    pub known_calls: Vec<usize>,
    pub again: bool,
    // A class has to be dynamic, which the walk goes on after.
    pub starts_again: bool,
    pub many_vars: bool,
    pub copies: HashMap<usize, Rc<Def>>,
    pub typed_of: HashMap<usize, usize>,
    // The classes whose objects may have a field, by its name
    pub owners: HashMap<Sym, Vec<usize>>,
    // The methods of classes that aren't structs, with their module and class
    pub dyn_defs: Vec<(usize, Option<usize>, Sym)>,
    // The call that something waits for, and whether its code does that itself
    pub direct: Option<usize>,
    pub awaited: bool,
    // The modules that import datetime
    pub timed: Vec<usize>,
    // Whether the program may have complex numbers
    pub any_complex: bool,
    // Whether the program uses functions that look into the objects of dataclasses
    pub dataclass_tools: bool,
    pub added: Vec<(usize, usize)>,
    pub search: Vec<String>,
    // The folder of the standard library, and its modules
    pub library: String,
    pub library_names: Vec<String>,

    pub changed: bool,
    pub settled: bool,
    pub why: String,
    // Whether the option --why asks what makes the program slower, and what does
    pub explains: bool,
    pub reasons: Vec<String>,
    pub fun: Fun,
    pub out: String,
    pub order: Vec<usize>,
    // What the program does with values that it knows nothing about, by name
    pub dyn_gets: Vec<Sym>,
    pub dyn_sets: Vec<(Sym, Ty)>,
    // Those of them that go to another object than `self` in a method
    pub open_sets: Vec<Sym>,
    // The attributes that the program deletes from dynamic values. None stands for any name.
    pub dyn_dels: Vec<Option<Sym>>,
    pub dyn_calls: Vec<(Sym, Option<Vec<Ty>>)>,
    // Whether the next dynamic call goes to a method of super(), which no class with structs has
    pub above: bool,
    // The attributes that may be set on classes that only the runtime knows, and whether that is any attribute
    pub class_sets: Vec<Sym>,
    pub any_class_set: bool,
    pub any_attr: bool,
    // Whether the program writes attributes whose names only turn up when it runs
    pub any_set: bool,
    // The names that it gives to modules that don't have them
    pub module_sets: Vec<Sym>,
    // Whether it asks dynamic values for their class
    pub any_class: bool,
    // Whether the program may have slices as values: it says `slice`, or has a class with items
    pub has_slices: bool,
    // The module that a name is read from, for the error if it has no value
    pub asked_from: Option<String>,
    // The classes whose __getitem__ is given slices
    pub sliced: HashSet<usize>,
    // Whether the class that is asked for now is only compared
    pub only_compared: bool,
    // The fields that __init__ sets for certain, for each class
    pub sure_sets: HashMap<usize, Vec<Sym>>,
    pub names: Vec<Sym>,
    pub sigs: Vec<usize>,
    // Long texts, which are kept with the globals
    pub texts: Vec<String>,
    // Where a text is in `texts`, and what the code calls a name
    pub text_numbers: HashMap<String, usize>,
    name_codes: HashMap<Sym, String>,
    // Whether a comparison may give something else than a bool
    pub rich_compare: bool,
    // Whether sys.stdout may be an object of the program
    pub sets_stdout: bool,
    // Whether a class has a __format__ of its own
    pub has_format: bool,
    pub big_ints: bool,
    // Whether the program keeps track of the line that runs
    pub trace: bool,
    // Whether the program asks which exception is at hand
    pub asks_handled: bool,
    // Whether the program has weak references, which objects know then
    pub watched: bool,
    // The modules that weren't found
    pub missing: Vec<String>,
    // Those that the program asks for itself, not only the library
    pub not_found: Vec<String>,
    // Whether the program imports modules by names that it makes while it runs, how such names begin, the names of
    // modules that it has as text or that the user asked for, and the modules that may be started by name
    pub late: bool,
    // Whether the program runs Python that it only has as text, and the modules that its texts import
    pub runs_text: bool,
    pub text_names: Vec<String>,
    // The names that its texts read attributes of, which may be those of modules
    pub text_reads: std::collections::HashSet<Sym>,
    // The names in annotations that are texts, and whether they stand after a dot
    pub hint_names: HashMap<Sym, bool>,
    pub late_starts: Vec<String>,
    // Strings that look like names of modules, with the module that has each
    pub late_names: Vec<(String, usize)>,
    // The modules that import by a name that only the running program knows
    pub late_importers: Vec<usize>,
    pub late_seen: std::collections::HashSet<(String, usize)>,
    pub late_modules: Vec<usize>,
    // Whether anything asks which module is running
    pub asks_module: bool,
    // `ast`, for a program that also runs text: compile() of a syntax tree asks it for the text
    pub tree_module: Option<usize>,
}

pub fn fresh_fun(unit: usize) -> Fun {
    Fun {
        unit,
        errs: Vec::new(),
        loops: Vec::new(),
        over: false,
        finals: Vec::new(),
        handled: Vec::new(),
        once: Vec::new(),
        starts: false,
        later: Vec::new(),
        keeps_ret: false,
        uses_g: false,
        body: Vec::new(),
    }
}

// A Python name as a part of a Rust one
pub fn mangle(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else if c == '%' || c == '<' || c == '>' || c == '.' {
            out.push('_');
        } else {
            out.push_str(&format!("u{:x}", c as u32));
        }
    }
    out
}

// About how many fields a struct of globals has in a program that needs several, and from how many variables on it does
const FIELDS: usize = 250;
const MANY: usize = 1500;

// Writes the struct Globals, with a struct for each part that a field's name begins with. Returns the first values.
fn write_fields(fields: &[(String, String, String)], out: &mut String) -> String {
    let mut own = (String::new(), String::new());
    let mut i = 0;
    while i < fields.len() {
        let (name, ty, value) = &fields[i];
        i += 1;
        let Some(dot) = name.find('.') else {
            own.0.push_str(&format!("{}: {},\n", name, ty));
            own.1.push_str(&format!("{}: {},\n", name, value));
            continue;
        };
        let part = &name[..dot];
        if own.0.contains(&format!("{}: ", part)) {
            continue;
        }
        let title = part.to_uppercase();
        let (mut types, mut values) = (String::new(), String::new());
        for (name, ty, value) in fields.iter() {
            if name.len() > dot && &name[..dot] == part && name.as_bytes()[dot] == b'.' {
                types.push_str(&format!("{}: {},\n", &name[dot + 1..], ty));
                values.push_str(&format!("{}: {},\n", &name[dot + 1..], value));
            }
        }
        out.push_str(&format!("struct Part{} {{\n{}}}\n\nfn part_{}() -> Part{} {{\nPart{} {{\n{}}}\n}}\n\n", title, types, part, title, title, values));
        own.0.push_str(&format!("{}: Part{},\n", part, title));
        own.1.push_str(&format!("{}: part_{}(),\n", part, part));
    }
    out.push_str(&format!("struct Globals {{\n{}}}\n\n", own.0));
    own.1
}

pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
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
        } else if code < 32 || code == 127 || (code >= 0x80 && !c.is_alphanumeric()) {
            out.push_str(&format!("\\u{{{:x}}}", code));
        } else {
            out.push(c);
        }
    }
    out.push('"');
    out
}

pub fn float_literal(x: f64) -> String {
    if x != x {
        return "f64::NAN".to_string();
    }
    if x - x != 0.0 {
        return if x > 0.0 { "f64::INFINITY".to_string() } else { "f64::NEG_INFINITY".to_string() };
    }
    let text = if x.abs() >= 1e16 || (x != 0.0 && x.abs() < 1e-4) {
        format!("{:e}", x)
    } else if x == x.floor() {
        format!("{:.1}", x)
    } else {
        format!("{}", x)
    };
    let text = if text.contains('.') || !text.contains('e') { text } else { text.replace("e", ".0e") };
    if text.starts_with('-') { format!("({}f64)", text) } else { format!("{}f64", text) }
}

pub fn int_literal(i: i64) -> String {
    if i == i64::MIN {
        "i64::MIN".to_string()
    } else if i < 0 {
        format!("({}i64)", i)
    } else {
        format!("{}i64", i)
    }
}

// Stands for all dataclasses in Gen.dynamic_names.
pub fn all_dataclasses() -> (usize, Sym) {
    (usize::MAX, sym("dataclass"))
}

// The class and field that an error about a value names: a text, or the code of one if it starts with "label_"
pub fn shown_field(name: &str) -> String {
    if name.starts_with("label_") { name.to_string() } else { quote(name) }
}

impl Gen {
    pub fn new(search: Vec<String>, library: String, library_names: Vec<String>) -> Gen {
        Gen {
            vars: Vec::new(),
            units: Vec::new(),
            classes: Vec::new(),
            modules: Vec::new(),
            slots: Vec::new(),
            unit_of: HashMap::new(),
                        class_of: HashMap::new(),
            comp_vars: HashMap::new(),
            inline: HashMap::new(),
            sites: HashMap::new(),
            scan: Scan::new(0),
            position: 0,
            line: 0,
            next_id: 0,
            next_temp: 0,
            scanned_module: 0,
            open_classes: Vec::new(),
            plain_modules: Vec::new(),
            dynamic_names: Vec::new(),
            unions: Vec::new(),
            typed_names: Vec::new(),
            typed_rounds: 0,
            whole_keys: Vec::new(),
            live_classes: Vec::new(),
            thought_dead: std::cell::RefCell::new(Vec::new()),
            guesses: Vec::new(),
            known_calls: Vec::new(),
            again: false, starts_again: false, many_vars: false,
            copies: HashMap::new(),
            typed_of: HashMap::new(),
            mixed: HashMap::new(),
            united: false,
            owners: HashMap::new(),
            dyn_defs: Vec::new(),
            direct: None,
            awaited: false,
            timed: Vec::new(),
            any_complex: false,
            dataclass_tools: false,
            added: Vec::new(),
            search,
            library,
            library_names,
            changed: false,
            settled: false,
            why: String::new(),
            explains: false,
            reasons: Vec::new(),
            fun: fresh_fun(0),
            out: String::new(),
            order: Vec::new(),
            dyn_gets: Vec::new(),
            dyn_sets: Vec::new(),
            open_sets: Vec::new(),
            dyn_dels: Vec::new(),
            dyn_calls: Vec::new(),
            above: false,
            class_sets: Vec::new(),
            any_class_set: false,
            any_attr: false,
            any_set: false,
            module_sets: Vec::new(),
            any_class: false,
            has_slices: false,
            asked_from: None,
            sliced: HashSet::new(),
            only_compared: false,
            sure_sets: HashMap::new(),
            names: Vec::new(),
            sigs: Vec::new(),
            texts: Vec::new(),
            text_numbers: HashMap::new(),
            name_codes: HashMap::new(),
            rich_compare: false,
            sets_stdout: false,
            has_format: false,
            big_ints: false,
            trace: false,
            asks_handled: false,
            watched: false,
            missing: Vec::new(),
            not_found: Vec::new(),
            late: false,
            late_starts: Vec::new(),
            late_names: Vec::new(),
            late_importers: Vec::new(),
            late_seen: std::collections::HashSet::new(),
            runs_text: false,
            text_names: Vec::new(),
            text_reads: std::collections::HashSet::new(),
            hint_names: HashMap::new(),
            late_modules: Vec::new(),
            asks_module: false,
            tree_module: None,
        }
    }

    pub fn err<T>(&self, message: &str) -> C<T> {
        let unit = if self.fun.unit < self.units.len() { self.fun.unit } else { 0 };
        let file = if self.units.is_empty() { String::new() } else { self.modules[self.units[unit].module].file.clone() };
        Err(format!("{} line {}: {}", file, self.line, message))
    }

    // Types

    pub fn new_slot(&mut self, t: Ty) -> Slot {
        self.slots.push(Link::Is(t));
        self.slots.len() - 1
    }

    pub fn root(&self, s: Slot) -> Slot {
        let mut at = s;
        while let Link::To(next) = &self.slots[at] {
            at = *next;
        }
        at
    }

    pub fn slot(&self, s: Slot) -> Ty {
        match &self.slots[self.root(s)] {
            Link::Is(t) => t.clone(),
            Link::To(_) => Ty::Dyn,
        }
    }

    // The slot for the items of the container that an expression makes
    pub fn site(&mut self, id: usize, part: usize) -> Slot {
        if let Some(s) = self.sites.get(&(id, part)) {
            return *s;
        }
        let s = self.new_slot(Ty::Bot);
        self.sites.insert((id, part), s);
        s
    }

    pub fn change(&mut self, what: &str) {
        if !self.changed {
            self.changed = true;
            self.why = what.to_string();
        }
    }

    fn mentions(&self, t: &Ty, s: Slot, depth: usize) -> bool {
        if depth > 12 {
            return true;
        }
        match t {
            Ty::List(a) | Ty::Set(a) | Ty::Iter(a) | Ty::Row(a) | Ty::Frozen(a) => {
                self.root(*a) == s || self.mentions(&self.slot(*a), s, depth + 1)
            }
            Ty::Dict(a, b) => {
                self.root(*a) == s || self.root(*b) == s || self.mentions(&self.slot(*a), s, depth + 1)
                    || self.mentions(&self.slot(*b), s, depth + 1)
            }
            Ty::Tuple(items) => items.iter().any(|x| self.mentions(x, s, depth + 1)),
            Ty::Opt(x) | Ty::Method(x, _) => self.mentions(x, s, depth + 1),
            _ => false,
        }
    }

    // What a value of the type is kept as in a container, a field or a result. A function or class
    // there is a dynamic value.
    pub fn kept(&mut self, t: &Ty) -> Ty {
        let is_method = match t {
            Ty::Method(_, _) => true,
            Ty::Opt(x) => matches!(**x, Ty::Method(_, _)),
            _ => false,
        };
        if is_method || is_single(t) {
            self.escape(t);
            return Ty::Dyn;
        }
        t.clone()
    }

    pub fn flow_slot(&mut self, s: Slot, t: &Ty) {
        let s = self.root(s);
        let t = self.kept(t);
        let old = self.slot(s);
        if old == t || t == Ty::Bot || old == Ty::Dyn && !self.holds(&t) {
            return;
        }
        if self.mentions(&t, s, 0) {
            if old != Ty::Dyn {
                self.explain("a container may hold itself".to_string());
                self.slots[s] = Link::Is(Ty::Dyn);
                self.change("a type that holds itself");
                self.escape(&old);
            }
            self.escape(&t);
            return;
        }
        let new = self.join(&old, &t);
        // Joining may have joined this slot with another.
        let s = self.root(s);
        if !self.same_ty(&self.slot(s), &new) {
            let new = if self.mentions(&new, s, 0) { Ty::Dyn } else { new };
            if new == Ty::Dyn {
                self.explain_types("a container", &old, &t);
                self.slots[s] = Link::Is(Ty::Dyn);
                self.escape(&old);
                self.escape(&t);
            } else {
                self.slots[s] = Link::Is(new);
            }
            self.change("a slot");
        }
    }

    // Notes, for the option --why, what makes the program slower.
    pub fn explain(&mut self, text: String) {
        let m = &self.modules[self.units[self.fun.unit].module];
        if self.explains && !m.library {
            let text = format!("why: {}:{}: {}", m.file, self.line, text);
            if !self.reasons.contains(&text) {
                self.reasons.push(text);
            }
        }
    }

    pub fn explain_types(&mut self, what: &str, a: &Ty, b: &Ty) {
        let (a, b) = (self.py_name(a), self.py_name(b));
        // What only follows from something else that isn't known would hide the reasons.
        if a != b && a != "object" && b != "object" {
            self.explain(format!("{} may hold values of type {} and of type {}", what, a, b));
        }
    }

    // Whether a type has parts that change when it becomes a dynamic value
    fn holds(&self, t: &Ty) -> bool {
        !matches!(t, Ty::Bot | Ty::None | Ty::Bool | Ty::Int | Ty::Float | Ty::Num | Ty::Str | Ty::Dyn | Ty::Range)
    }

    pub fn unify(&mut self, a: Slot, b: Slot) {
        let (a, b) = (self.root(a), self.root(b));
        if a == b {
            return;
        }
        let (x, y) = (self.slot(a), self.slot(b));
        self.slots[b] = Link::To(a);
        self.change("two slots");
        let new = if self.mentions(&x, a, 0) || self.mentions(&y, a, 0) {
            self.slots[a] = Link::Is(Ty::Dyn);
            self.escape(&x);
            self.escape(&y);
            Ty::Dyn
        } else {
            self.join(&x, &y)
        };
        let a = self.root(a);
        self.slots[a] = Link::Is(new);
    }

    pub fn same_ty(&self, a: &Ty, b: &Ty) -> bool {
        match (a, b) {
            (Ty::List(x), Ty::List(y)) | (Ty::Set(x), Ty::Set(y)) | (Ty::Iter(x), Ty::Iter(y)) | (Ty::Row(x), Ty::Row(y))
            | (Ty::Frozen(x), Ty::Frozen(y)) => self.root(*x) == self.root(*y),
            (Ty::Dict(x, v), Ty::Dict(y, w)) => self.root(*x) == self.root(*y) && self.root(*v) == self.root(*w),
            (Ty::Tuple(x), Ty::Tuple(y)) => {
                x.len() == y.len() && x.iter().zip(y.iter()).all(|(x, y)| self.same_ty(x, y))
            }
            (Ty::Opt(x), Ty::Opt(y)) => self.same_ty(x, y),
            (Ty::Method(x, n), Ty::Method(y, m)) => n == m && self.same_ty(x, y),
            _ => a == b,
        }
    }

    // The narrowest type that covers two. Containers that meet share their slots from then on, and what
    // becomes dynamic takes along all that it holds.
    pub fn join(&mut self, a: &Ty, b: &Ty) -> Ty {
        match (a, b) {
            (Ty::Bot, x) | (x, Ty::Bot) => x.clone(),
            (Ty::Dyn, x) | (x, Ty::Dyn) => {
                self.escape(x);
                Ty::Dyn
            }
            (Ty::None, Ty::None) => Ty::None,
            (Ty::None, Ty::Opt(_)) => b.clone(),
            (Ty::Opt(_), Ty::None) => a.clone(),
            (Ty::None, x) | (x, Ty::None) => {
                if is_single(x) {
                    self.escape(x);
                    return Ty::Dyn;
                }
                opt(x.clone())
            }
            (Ty::Opt(x), Ty::Opt(y)) => opt(self.join(x, y)),
            (Ty::Opt(x), y) | (y, Ty::Opt(x)) => opt(self.join(x, y)),
            (Ty::Int | Ty::Float | Ty::Num, Ty::Int | Ty::Float | Ty::Num) => if a == b { a.clone() } else { Ty::Num },
            (Ty::List(x), Ty::List(y)) | (Ty::Set(x), Ty::Set(y)) | (Ty::Iter(x), Ty::Iter(y)) | (Ty::Row(x), Ty::Row(y))
            | (Ty::Frozen(x), Ty::Frozen(y)) => {
                self.unify(*x, *y);
                a.clone()
            }
            (Ty::Dict(x, v), Ty::Dict(y, w)) => {
                self.unify(*x, *y);
                self.unify(*v, *w);
                a.clone()
            }
            (Ty::Tuple(x), Ty::Tuple(y)) if x.len() == y.len() => {
                let mut out = Vec::new();
                for (x, y) in x.iter().zip(y.iter()) {
                    out.push(self.join(x, y));
                }
                let new = tuple_of(out);
                // A tuple that gets another one like itself each time would never have a type.
                if tuple_depth(&new) > 8 {
                    self.escape(&new);
                    return Ty::Dyn;
                }
                new
            }
            (Ty::Inst(c), Ty::Inst(d)) if self.classes[*c].family == self.classes[*d].family => Ty::Inst(self.common(*c, *d)),
            (Ty::Inst(c), Ty::Inst(d)) if self.unite(*c, *d) => Ty::Dyn,
            (Ty::Method(x, n), Ty::Method(y, m)) if n == m && match (&**x, &**y) {
                (Ty::List(_), Ty::List(_)) | (Ty::Set(_), Ty::Set(_)) | (Ty::Dict(_, _), Ty::Dict(_, _)) | (Ty::Str, Ty::Str) => true,
                (Ty::Inst(c), Ty::Inst(d)) => self.classes[*c].family == self.classes[*d].family,
                _ => false,
            } => Ty::Method(Rc::new(self.join(x, y)), *n),
            _ => {
                if a == b {
                    return a.clone();
                }
                self.escape(a);
                self.escape(b);
                Ty::Dyn
            }
        }
    }

    // The class of a family as the next run finds it: the one at the top that the program has
    pub fn class_keys(&self, c: usize) -> Vec<ClassKey> {
        let f = self.classes[c].family;
        let tops = if self.classes[f].mixed { self.classes[f].below.clone() } else { vec![f] };
        tops.iter().map(|i| (self.classes[*i].module, self.classes[*i].name)).collect()
    }

    // Puts two families of classes together for the next run, unless that gets too large.
    fn unite(&mut self, c: usize, d: usize) -> bool {
        let (c, d) = (self.classes[c].family, self.classes[d].family);
        for f in [c, d] {
            if self.modules[self.classes[f].module].library {
                return false;
            }
        }
        let count = self.classes.iter().filter(|x| x.fixed && (x.family == c || x.family == d)).count();
        if count > 24 || self.classes[c].fields.len() + self.classes[d].fields.len() > 40 {
            return false;
        }
        let mut all = self.class_keys(c);
        all.extend(self.class_keys(d));
        let mut rest: Vec<Vec<ClassKey>> = Vec::new();
        for u in self.unions.iter() {
            if u.iter().any(|k| all.contains(k)) {
                for k in u.iter() {
                    if !all.contains(k) {
                        all.push(*k);
                    }
                }
            } else {
                rest.push(u.clone());
            }
        }
        if all.len() < 2 {
            return false;
        }
        rest.push(all);
        self.unions = rest;
        self.united = true;
        true
    }

    pub fn is_below(&self, c: usize, above: usize) -> bool {
        let mut at = Some(c);
        while let Some(x) = at {
            if x == above {
                return true;
            }
            at = self.classes[x].base;
        }
        false
    }

    fn common(&self, c: usize, d: usize) -> usize {
        let mut at = c;
        while !self.is_below(d, at) {
            match self.classes[at].base {
                Some(b) => at = b,
                None => return at,
            }
        }
        at
    }

    // Notes that values of the type become dynamic ones.
    pub fn escape(&mut self, t: &Ty) {
        match t {
            Ty::List(a) | Ty::Set(a) => self.make_dyn(*a),
            Ty::Dict(a, b) => {
                self.make_dyn(*a);
                self.make_dyn(*b);
            }
            Ty::Iter(a) | Ty::Row(a) | Ty::Frozen(a) => {
                let t = self.slot(*a);
                self.escape(&t);
            }
            Ty::Tuple(items) => {
                for x in items.iter() {
                    self.escape(x);
                }
            }
            Ty::Opt(x) => self.escape(x),
            Ty::Method(x, n) => {
                self.note_get(*n);
                self.escape(x);
            }
            Ty::Inst(c) => {
                let f = self.classes[*c].family;
                if !self.classes[f].escapes {
                    self.classes[f].escapes = true;
                    self.change("an object becomes dynamic");
                    // The runtime looks for these: print() for write, dict() for keys, and so on.
                    for name in ["write", "flush", "read", "keys", "items", "append", "clear", "copy", "send", "throw", "close"] {
                        if self.any_member(f, sym(name)) {
                            self.note_get(sym(name));
                        }
                    }
                }
            }
            Ty::Func(u) => self.free(*u),
            Ty::Class(c) => {
                if !self.classes[*c].as_value {
                    self.classes[*c].as_value = true;
                    self.change("a class becomes dynamic");
                }
                self.escape(&Ty::Inst(*c));
            }
            _ => {}
        }
    }

    fn make_dyn(&mut self, s: Slot) {
        let s = self.root(s);
        let old = self.slot(s);
        if old != Ty::Dyn {
            self.slots[s] = Link::Is(Ty::Dyn);
            self.change("a container becomes dynamic");
            self.escape(&old);
        }
    }

    // Notes that the program uses a function as a value, so that anything may call it.
    pub fn free(&mut self, u: usize) {
        if !self.units[u].as_value {
            self.units[u].as_value = true;
            self.change("a function becomes a value");
        }
        self.reach(u);
        for i in 0..self.units[u].params.len() {
            let v = self.units[u].params[i];
            self.flow_var(v, &Ty::Dyn);
        }
        let ret = self.units[u].ret.clone();
        self.escape(&ret);
    }

    pub fn reach(&mut self, u: usize) {
        if !self.units[u].reached {
            self.units[u].reached = true;
            self.order.push(u);
            let module = &self.modules[self.units[u].module];
            if module.library && module.name.as_str() == "dataclasses" && matches!(crate::private::shown(self.units[u].name).as_str(),
                "fields" | "is_dataclass" | "_is_dataclass_instance" | "asdict" | "astuple" | "replace") {
                self.dataclass_tools = true;
            }
            self.change("a new function");
        }
    }

    pub fn flow_var(&mut self, v: usize, t: &Ty) {
        let old = self.vars[v].ty.clone();
        if *t == Ty::Bot || old == *t && self.can_hold(v, t) {
            return;
        }
        let new = if self.can_hold(v, t) { self.join(&old, t) } else {
            self.escape(t);
            self.join(&old, &Ty::Dyn)
        };
        if !self.same_ty(&old, &new) {
            let name = self.vars[v].name.text();
            if new == Ty::Dyn {
                self.explain_types(&name, &old, t);
            }
            self.change(&name);
            self.vars[v].ty = new;
        }
    }

    // Whether a variable can stand for a function without keeping a value: then all that the function
    // takes from around it has to be in reach of the variable's own function.
    fn can_hold(&self, v: usize, t: &Ty) -> bool {
        match t {
            Ty::Func(u) => {
                let unit = self.vars[v].unit;
                // Whoever calls it needs what it takes from outside and the values of its defaults.
                self.units[*u].given.iter().all(|c| self.sees(unit, self.vars[*c].unit))
                    && self.units[*u].defaults.iter().all(|d| match d {
                        Some(c) => self.vars[*c].global || self.sees(unit, self.vars[*c].unit),
                        None => true,
                    })
            }
            _ => true,
        }
    }

    // Whether a unit is in another, or is that one
    pub fn sees(&self, unit: usize, outer: usize) -> bool {
        let mut at = Some(unit);
        while let Some(u) = at {
            if u == outer {
                return true;
            }
            at = self.units[u].parent;
        }
        false
    }

    pub fn class_name(&self, c: usize) -> String {
        let f = self.classes[c].family;
        format!("C{}_{}", f, mangle(&crate::private::shown(self.classes[f].name)))
    }

    // The Rust type for a Python type
    pub fn rty(&self, t: &Ty) -> String {
        match t {
            Ty::Bot | Ty::Dyn => "V".to_string(),
            Ty::None | Ty::Func(_) | Ty::Class(_) | Ty::Module(_) | Ty::Native(_) => "()".to_string(),
            Ty::Bool => "bool".to_string(),
            Ty::Int => "i64".to_string(),
            Ty::Float => "f64".to_string(),
            Ty::Num => "Num".to_string(),
            Ty::Str => "Str".to_string(),
            Ty::Range => "Range".to_string(),
            Ty::List(a) => format!("List<{}>", self.rty(&self.slot(*a))),
            Ty::Set(a) => format!("Set<{}>", self.rty(&self.slot(*a))),
            Ty::Row(a) => format!("Row<{}>", self.rty(&self.slot(*a))),
            Ty::Frozen(a) => format!("Frozen<{}>", self.rty(&self.slot(*a))),
            Ty::Dict(a, b) => format!("Dict<{}, {}>", self.rty(&self.slot(*a)), self.rty(&self.slot(*b))),
            Ty::Iter(a) => format!("Iter<{}>", self.rty(&self.slot(*a))),
            Ty::Tuple(items) => {
                let parts: Vec<String> = items.iter().map(|x| format!("{},", self.rty(x))).collect();
                format!("({})", parts.join(" "))
            }
            Ty::Inst(c) => format!("Rc<{}>", self.class_name(*c)),
            Ty::Opt(x) => format!("Option<{}>", self.rty(x)),
            Ty::Method(x, _) => format!("Method<{}>", self.rty(x)),
        }
    }

    // The name of a type in Python's messages
    pub fn py_name(&self, t: &Ty) -> String {
        match t {
            Ty::None => "NoneType".to_string(),
            Ty::Bool => "bool".to_string(),
            Ty::Int => "int".to_string(),
            Ty::Float => "float".to_string(),
            Ty::Str => "str".to_string(),
            Ty::Range => "range".to_string(),
            Ty::List(_) => "list".to_string(),
            Ty::Set(_) => "set".to_string(),
            Ty::Row(_) => "tuple".to_string(),
            Ty::Frozen(_) => "frozenset".to_string(),
            Ty::Dict(_, _) => "dict".to_string(),
            Ty::Iter(_) => "generator".to_string(),
            Ty::Tuple(_) => "tuple".to_string(),
            Ty::Inst(c) => crate::private::shown(self.classes[*c].name).to_string(),
            Ty::Func(_) | Ty::Native(_) => "function".to_string(),
            Ty::Class(_) => "type".to_string(),
            Ty::Module(_) => "module".to_string(),
            _ => "object".to_string(),
        }
    }

    // Values

    // Code that gives the value, or leaves the function or the `try` around it with the error
    pub fn q(&self, code: &str) -> String {
        match self.fun.errs.last() {
            Some(label) if !label.is_empty() => format!("t!('{}, {})", label, code),
            _ => format!("{}?", code),
        }
    }

    // Code that leaves with an error
    pub fn fail(&self, exc: &str) -> String {
        match self.fun.errs.last() {
            Some(label) if !label.is_empty() => format!("break '{} {}", label, exc),
            _ => format!("return Err({})", exc),
        }
    }

    pub fn g(&mut self) -> String {
        self.fun.uses_g = true;
        "g".to_string()
    }

    pub fn temp(&mut self, name: &str) -> String {
        self.next_temp += 1;
        format!("{}{}", name, self.next_temp)
    }

    pub fn line(&mut self, code: &str) {
        self.out.push_str(code);
        self.out.push('\n');
    }

    // The code that `write` writes, in place of adding it to the function
    pub fn capture(&mut self, write: &mut dyn FnMut(&mut Gen) -> C<()>) -> C<String> {
        let old = std::mem::replace(&mut self.out, String::new());
        let done = write(self);
        let code = std::mem::replace(&mut self.out, old);
        done?;
        Ok(code)
    }

    // The value as one of its own
    pub fn owned(&self, v: &Val) -> String {
        match v.how {
            How::Own => v.code.clone(),
            How::Place => if is_copy(&v.ty) { v.code.clone() } else { format!("{}.clone()", v.code) },
            How::Ref => if is_copy(&v.ty) { format!("(*{})", v.code) } else { format!("{}.clone()", v.code) },
            How::Held => self.q(&format!("load(&{}, {})", v.code, shown_field(&v.name))),
        }
    }

    // Code after which the function ends. A variable that it reads once, to copy it, gives its value away instead.
    pub fn last_reads(&self, code: String) -> String {
        let in_try = matches!(self.fun.errs.last(), Some(label) if !label.is_empty());
        if in_try && !is_sure(&code) {
            // What handles the error may read the variable.
            return code;
        }
        let Some(names) = names_in(&code) else {
            return code;
        };
        let mut out = String::with_capacity(code.len());
        let mut done = 0;
        for (at, end) in names.iter() {
            let name = &code[*at..*end];
            let Some(rest) = code[*end..].strip_prefix(".clone()") else {
                continue;
            };
            if names.iter().filter(|(a, b)| &code[*a..*b] == name).count() == 1 && self.is_own_local(name) {
                out.push_str(&code[done..*end]);
                done = code.len() - rest.len();
            }
        }
        out.push_str(&code[done..]);
        out
    }

    // Whether that is what the code calls a variable of this function that holds its value itself
    fn is_own_local(&self, name: &str) -> bool {
        let Some((_, number)) = name.rsplit_once('_') else {
            return false;
        };
        let Ok(v) = number.parse::<usize>() else {
            return false;
        };
        if v >= self.vars.len() || self.var_code(v) != name {
            return false;
        }
        let var = &self.vars[v];
        !var.global && !var.flagged && var.unit == self.fun.unit && !self.in_cell(v) && !(var.param && var.sets == 1)
    }

    // A reference to the value
    pub fn by_ref(&self, v: &Val) -> String {
        match v.how {
            How::Own => match builtin_type_code(&v.code) {
                Some(id) => format!("builtin_type({})", id),
                None => format!("&{}", v.code),
            },
            How::Place => format!("&{}", v.code),
            How::Ref => v.code.clone(),
            How::Held => format!("&{}", self.owned(v)),
        }
    }

    // Something that methods can be called on
    pub fn recv(&self, v: &Val) -> String {
        match v.how {
            How::Held => self.owned(v),
            _ => v.code.clone(),
        }
    }

    // A reference that lasts only while nothing else of the program runs
    pub fn peek(&self, v: &Val) -> String {
        match v.how {
            How::Held => self.q(&format!("seen(&{}.borrow(), {})", v.code, shown_field(&v.name))),
            _ => self.recv(v),
        }
    }

    // The same as something that is a reference already
    pub fn peek_ref(&self, v: &Val) -> String {
        match v.how {
            How::Held => self.peek(v),
            _ => self.by_ref(v),
        }
    }

    // Whether the types aren't far enough to tell what the value is. What comes of it is as unknown then,
    // and a later pass knows more.
    pub fn is_open(&self, v: &Val) -> bool {
        !self.settled && v.ty == Ty::Bot
    }

    // The same for a value that something is asked of which None doesn't have: another value may still come.
    pub fn is_unset(&self, v: &Val) -> bool {
        !self.settled && matches!(v.ty, Ty::Bot | Ty::None)
    }

    // Ends the borrows that `peek` made right after the code, so that what follows may change the values.
    pub fn brief(&self, vals: &[&Val], code: String) -> String {
        if vals.iter().any(|v| v.how == How::Held) { format!("({{ let r = {}; r }})", code) } else { code }
    }

    // The value of a known type as another that covers it
    pub fn cast(&mut self, code: String, from: &Ty, to: &Ty) -> C<String> {
        if self.same_ty(from, to) || from == to {
            return Ok(code);
        }
        let out = match (from, to) {
            (Ty::Bot, Ty::Dyn) | (Ty::Dyn, Ty::Bot) => code,
            // Such code never gives a value.
            (Ty::Bot, _) => format!("never::<{}>({})", self.rty(to), code),
            (Ty::None, Ty::Dyn) => if code == "()" { "V::None".to_string() } else { format!("none_v({})", code) },
            (Ty::Bool, Ty::Dyn) => format!("V::Bool({})", code),
            (Ty::Int, Ty::Dyn) => format!("V::Int({})", code),
            (Ty::Float, Ty::Dyn) => format!("V::Float({})", code),
            (Ty::Str, Ty::Dyn) => format!("V::Str({})", code),
            (Ty::Dict(k, w), Ty::Dyn) => {
                self.escape(from);
                if self.slot(*k) == Ty::Dyn && self.slot(*w) == Ty::Dyn {
                    format!("V::Dict({})", code)
                } else {
                    format!("{}.into_v()", code)
                }
            }
            (Ty::List(k), Ty::Dyn) if self.slot(*k) == Ty::Dyn => format!("V::List({})", code),
            (Ty::Set(k), Ty::Dyn) if self.slot(*k) == Ty::Dyn => format!("V::Set({})", code),
            (Ty::Row(k), Ty::Dyn) if self.slot(*k) == Ty::Dyn => format!("V::Tuple({}.0)", code),
            (Ty::Frozen(k), Ty::Dyn) if self.slot(*k) == Ty::Dyn => format!("V::Frozen({}.0)", code),
            (Ty::Func(u), Ty::Dyn) => {
                self.free(*u);
                let v = self.func_value(*u)?;
                self.owned(&v)
            }
            (Ty::Class(c), Ty::Dyn) => {
                if self.may_be_patched(*c) {
                    return self.make_dynamic(*c);
                }
                self.escape(from);
                let v = self.class_value(*c)?;
                self.owned(&v)
            }
            (Ty::Method(x, n), Ty::Dyn) => {
                self.escape(from);
                let object = self.cast(format!("{}.object", code), x, &Ty::Dyn)?;
                let id = self.name_id(*n);
                self.q(&format!("getattr(&{}, {})", object, id))
            }
            (Ty::Module(m), Ty::Dyn) => self.module_value(*m)?,
            (Ty::Native(i), Ty::Dyn) => self.native_value(*i)?,
            (Ty::Tuple(items), Ty::Dyn) if self.has_dict(from) => {
                let t = self.temp("x");
                let mut parts = Vec::new();
                for (i, x) in items.iter().enumerate() {
                    parts.push(self.cast(format!("{}.{}", t, i), x, &Ty::Dyn)?);
                }
                format!("({{ let {} = {}; {} }})", t, code, tuple_with(&parts))
            }
            (Ty::Opt(x), Ty::Dyn) if self.has_dict(from) => {
                let t = self.temp("x");
                let inner = self.cast(t.clone(), x, &Ty::Dyn)?;
                format!("(match {} {{ Some({}) => {}, None => V::None }})", code, t, inner)
            }
            (Ty::Iter(k), Ty::Dyn) if self.has_dict(&self.slot(*k)) => {
                let item = self.slot(*k);
                self.escape(from);
                let x = self.temp("x");
                self.fun.errs.push(String::new());
                let inner = self.cast(x.clone(), &item, &Ty::Dyn);
                self.fun.errs.pop();
                format!("iter_by({}, move |{}| Ok({}))", code, x, inner?)
            }
            (_, Ty::Dyn) => {
                self.escape(from);
                format!("{}.into_v()", code)
            }
            (Ty::None, Ty::Opt(_)) => if code == "()" { "None".to_string() } else { format!("none_of({})", code) },
            (Ty::Opt(a), Ty::Opt(b)) => {
                let t = self.temp("x");
                let inner = self.cast(t.clone(), a, b)?;
                format!("(match {} {{ Some({}) => Some({}), None => None }})", code, t, inner)
            }
            (Ty::Dyn, Ty::Opt(_)) => self.q(&format!("<{}>::from_v(&{})", self.rty(to), code)),
            (_, Ty::Opt(b)) => format!("Some({})", self.cast(code, from, b)?),
            (Ty::Int, Ty::Num) => format!("Num::I({})", code),
            (Ty::Float, Ty::Num) => format!("Num::F({})", code),
            (Ty::Int, Ty::Float) => format!("({} as f64)", code),
            (Ty::Bool, Ty::Int) => format!("({} as i64)", code),
            (Ty::Num, Ty::Float) => format!("{}.float()", code),
            (Ty::Tuple(a), Ty::Tuple(b)) if a.len() == b.len() => {
                let t = self.temp("x");
                let mut parts = Vec::new();
                for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
                    parts.push(format!("{},", self.cast(format!("{}.{}", t, i), x, y)?));
                }
                format!("({{ let {} = {}; ({}) }})", t, code, parts.join(" "))
            }
            (Ty::Inst(_), Ty::Inst(_)) => code,
            (Ty::Dyn, _) => self.q(&format!("<{}>::from_v(&{})", self.rty(to), code)),
            (Ty::List(_), Ty::List(_)) | (Ty::Set(_), Ty::Set(_)) | (Ty::Dict(_, _), Ty::Dict(_, _)) | (Ty::Iter(_), Ty::Iter(_))
            | (Ty::Row(_), Ty::Row(_)) | (Ty::Frozen(_), Ty::Frozen(_)) | (Ty::Method(_, _), Ty::Method(_, _))
                if self.rty(from) == self.rty(to) => code,
            _ => {
                if !self.changed && self.settled {
                    return self.err(&format!("can't turn {} into {}", self.rty(from), self.rty(to)));
                }
                code
            }
        };
        Ok(out)
    }

    pub fn convert(&mut self, v: &Val, to: &Ty) -> C<String> {
        let code = self.owned(v);
        self.cast(code, &v.ty, to)
    }

    pub fn has_dict(&self, t: &Ty) -> bool {
        match t {
            Ty::Dict(_, _) => true,
            Ty::Tuple(items) => items.iter().any(|x| self.has_dict(x)),
            Ty::Opt(x) => self.has_dict(x),
            Ty::Method(_, _) => true,
            Ty::Row(a) => self.has_dict(&self.slot(*a)),
            _ => false,
        }
    }

    fn holds_dyn(&self, t: &Ty) -> bool {
        match t {
            Ty::Dyn => true,
            Ty::List(a) | Ty::Set(a) | Ty::Row(a) | Ty::Frozen(a) => self.holds_dyn(&self.slot(*a)),
            Ty::Dict(a, b) => self.slot(*a) == Ty::Dyn && self.slot(*b) == Ty::Dyn,
            Ty::Tuple(items) => items.iter().all(|x| !self.has_dict(x)) && items.iter().any(|x| self.holds_dyn(x)),
            Ty::Opt(x) => self.holds_dyn(x),
            _ => false,
        }
    }

    // The value as a dynamic one. What it holds has to be dynamic too, so that both stay the same object.
    pub fn dynamic(&mut self, v: &Val) -> C<String> {
        self.escape(&v.ty);
        match (&v.ty, v.how) {
            (Ty::Dyn | Ty::Bot, _) => Ok(self.owned(v)),
            (Ty::None | Ty::Bool | Ty::Int | Ty::Float | Ty::Str, _) => self.convert(v, &Ty::Dyn),
            // A dict stays the same object only where its type is known.
            (t, _) if self.has_dict(t) => self.convert(v, &Ty::Dyn),
            (t, How::Place | How::Ref) if !is_single(t) => Ok(format!("{}.to_v()", v.code)),
            _ => self.convert(v, &Ty::Dyn),
        }
    }

    pub fn dynamic_ref(&mut self, v: &Val) -> C<String> {
        if v.ty == Ty::Dyn || v.ty == Ty::Bot {
            return Ok(self.by_ref(v));
        }
        Ok(format!("&{}", self.dynamic(v)?))
    }

    // A dynamic copy, for what only looks at the value: printing or comparing it
    pub fn shown(&mut self, v: &Val) -> C<String> {
        match &v.ty {
            Ty::Dyn | Ty::Bot => Ok(self.by_ref(v)),
            t if is_single(t) => self.dynamic_ref(v),
            t => {
                self.look(&t.clone());
                match v.how {
                    How::Held | How::Own => Ok(format!("&{}.into_v()", self.owned(v))),
                    _ => Ok(format!("&{}.to_v()", v.code)),
                }
            }
        }
    }

    // Like `escape`, but the containers in the value are only copied.
    pub fn look(&mut self, t: &Ty) {
        match t {
            Ty::List(a) | Ty::Set(a) | Ty::Iter(a) | Ty::Row(a) | Ty::Frozen(a) => {
                let t = self.slot(*a);
                self.look(&t);
            }
            Ty::Dict(a, b) => {
                let (a, b) = (self.slot(*a), self.slot(*b));
                self.look(&a);
                self.look(&b);
            }
            Ty::Tuple(items) => {
                for x in items.iter() {
                    self.look(x);
                }
            }
            Ty::Opt(x) => self.look(x),
            t => self.escape(&t.clone()),
        }
    }

    // A value that may be None as one that isn't, for an attribute or an operator
    pub fn unwrap(&mut self, v: Val, what: &str) -> Val {
        let inner = match &v.ty {
            Ty::Opt(x) => (**x).clone(),
            _ => return v,
        };
        let how = if what.starts_with('.') { format!("some({{}}, {})", quote(&what[1..])) } else { format!("operand({{}}, {})", quote(what)) };
        if is_copy(&inner) {
            let code = format!("(*{})", self.q(&how.replace("{}", &self.by_ref(&v))));
            return Val { code, ty: inner, how: How::Own, quiet: v.quiet, name: String::new() };
        }
        match v.how {
            How::Place | How::Ref => {
                let code = self.q(&how.replace("{}", &self.by_ref(&v)));
                Val { code, ty: inner, how: How::Ref, quiet: v.quiet, name: String::new() }
            }
            _ => {
                // The value itself is a temporary, which the reference may not outlive.
                let code = self.q(&format!("own_{}", how.replace("{}", &self.owned(&v))));
                Val { code, ty: inner, how: How::Own, quiet: v.quiet, name: String::new() }
            }
        }
    }

    // Puts a value in a variable of its own, unless that changes nothing.
    // The same, where what follows may do without the value, which may fail.
    pub fn settle_all(&mut self, v: Val, lets: &mut String) -> Val {
        if v.ty == Ty::None {
            if !is_idle(&v) {
                lets.push_str(&format!("let _ = {}; ", v.code));
            }
            return none();
        }
        let v = self.settle(v, lets);
        if is_idle(&v) {
            return v;
        }
        let t = self.temp("a");
        lets.push_str(&format!("let {} = {}{}; ", t, if v.how == How::Place && !is_copy(&v.ty) { "&" } else { "" }, v.code));
        if v.how == How::Place && is_copy(&v.ty) { place(t, v.ty) } else { reference(t, v.ty) }
    }

    pub fn settle(&mut self, v: Val, lets: &mut String) -> Val {
        if is_single(&v.ty) {
            if !is_idle(&v) {
                lets.push_str(&format!("let _ = {}; ", v.code));
            }
            return Val { code: "()".to_string(), ty: v.ty, how: How::Own, quiet: true, name: String::new() };
        }
        if v.quiet && (v.how == How::Place || v.how == How::Ref) || is_plain_code(&v.code) && v.how == How::Own {
            return Val { quiet: true, ..v };
        }
        let t = self.temp("a");
        lets.push_str(&format!("let {}: {} = {}; ", t, self.rty(&v.ty), self.owned(&v)));
        place(t, v.ty)
    }

    // Works out `a` before `b`, wherever the code puts them, unless `b` does nothing that shows.
    pub fn first(&mut self, a: Val, b: &Val, lets: &mut String) -> Val {
        if b.quiet || is_plain_code(&a.code) { a } else { self.settle(a, lets) }
    }

    // A value that comes after what `lets` does
    pub fn after(&mut self, lets: &str, v: &Val) -> Val {
        if lets.is_empty() {
            return v.clone();
        }
        let code = if is_single(&v.ty) { v.code.clone() } else { self.owned(v) };
        own(self.wrap(lets, &code), v.ty.clone())
    }

    pub fn wrap(&self, lets: &str, code: &str) -> String {
        if lets.is_empty() { code.to_string() } else { format!("({{ {}{} }})", lets, code) }
    }

    // Variables

    pub fn var_code(&self, v: usize) -> String {
        format!("{}_{}", mangle(&self.vars[v].name.text()), v)
    }

    // Whether a variable is a field of Globals
    fn is_field(&self, v: usize) -> bool {
        let var = &self.vars[v];
        var.global && var.used && !is_single(&var.ty) && (var.wanted || !self.modules[self.units[var.unit].module].library)
    }

    // What a field of Globals is called after `g.`. A large program has several structs in place of one: the proof of
    // code that handles thousands of fields at once takes too much memory.
    pub fn global_code(&self, v: usize) -> String {
        format!("{}{}", self.part("v", v / 4), self.var_code(v))
    }

    // The same for a field that isn't a variable: whether a module `started`, its `module` object, a `text` or a
    // place to `give` an object
    // A field of the program's own: one of a variable ends with `_` and a number, which this doesn't.
    pub fn program_code(&self, kind: &str, i: usize) -> String {
        format!("{}{}{}", self.part(&kind[..1], i), kind, i)
    }

    fn part(&self, letter: &str, i: usize) -> String {
        if self.many_vars { format!("{}{}.", letter, i / FIELDS) } else { String::new() }
    }

    // Whether the unit that is written gets the variable from outside. Notes that it needs it.
    fn is_given(&mut self, v: usize) -> bool {
        let owner = self.vars[v].unit;
        if owner == self.fun.unit || self.vars[v].global {
            return false;
        }
        let mut at = Some(self.fun.unit);
        while let Some(u) = at {
            if u == owner {
                break;
            }
            if !self.units[u].needs.contains(&v) {
                self.units[u].needs.push(v);
            }
            at = self.units[u].parent;
        }
        true
    }

    // Whether a variable of a function lives in a cell that functions share
    pub fn in_cell(&self, v: usize) -> bool {
        self.vars[v].shared && !is_single(&self.vars[v].ty)
    }

    pub fn is_static(&self, v: usize) -> bool {
        let var = &self.vars[v];
        var.global && var.sets == 1 && !var.looped && !is_copy(&var.ty)
    }

    // A global that can't be read before it is set, and so needs no check
    pub fn is_bare(&self, v: usize) -> bool {
        let var = &self.vars[v];
        var.global && var.sure && !var.flagged && matches!(var.ty, Ty::Int | Ty::Float | Ty::Bool)
    }

    pub fn want(&mut self, v: usize) {
        self.vars[v].used = true;
        if !self.vars[v].wanted {
            self.vars[v].wanted = true;
            if self.modules[self.units[self.vars[v].unit].module].library {
                self.change("a name of the library");
            }
        }
    }

    pub fn read_var(&mut self, v: usize) -> Val {
        let ty = self.vars[v].ty.clone();
        self.want(v);
        if is_single(&ty) {
            return quiet("()".to_string(), ty);
        }
        let code = self.var_code(v);
        let name = self.shown_name(v);
        if self.vars[v].global {
            if let Some(text) = &self.vars[v].literal {
                let text = match &ty {
                    Ty::Int => match text.parse::<i64>() {
                        Ok(i) => Some(int_literal(i)),
                        Err(_) => None,
                    },
                    Ty::Float => match text.parse::<f64>() {
                        Ok(x) => Some(float_literal(x)),
                        Err(_) => None,
                    },
                    Ty::Bool => Some((if text.as_str() == "True" { "true" } else { "false" }).to_string()),
                    _ => None,
                };
                if let Some(text) = text {
                    return quiet(text, ty);
                }
            }
            let var = &self.vars[v];
            let is_module = self.units[self.fun.unit].kind == UnitKind::Module;
            // A module that the function itself runs has no values yet where the function begins.
            let late = self.fun.starts && self.units[var.unit].module != self.units[self.fun.unit].module;
            if !is_module && var.sure && !var.flagged && var.sets == 1 && !var.looped && (!late || self.fun.once.contains(&v)) {
                if !self.fun.once.contains(&v) {
                    self.fun.once.push(v);
                }
                self.g();
                return if is_copy(&ty) { place(code, ty) } else { reference(code, ty) };
            }
            let g = self.g();
            let field = format!("{}.{}", g, self.global_code(v));
            if self.is_bare(v) {
                return quiet(format!("{}.get()", field), ty);
            }
            if is_copy(&ty) {
                return quiet(self.q(&format!("defined({}.get(), {})", field, quote(&name))), ty);
            }
            if self.is_static(v) {
                return reference(self.q(&format!("defined({}.get(), {})", field, quote(&name))), ty);
            }
            return Val { code: field, ty, how: How::Held, quiet: true, name };
        }
        let given = self.is_given(v);
        if given && self.vars[v].name.text().contains("%value") && !self.vars[v].shared {
            // A function that uses itself as a value sees it only once it is made.
            self.vars[v].shared = true;
            self.change("a shared function value");
        }
        if self.in_cell(v) {
            return quiet(self.q(&format!("{}.get({})", code, quote(&name))), ty);
        }
        let in_gen = self.units[self.fun.unit].is_gen;
        if given {
            return if is_copy(&ty) || in_gen { place(code, ty) } else { reference(code, ty) };
        }
        let var = &self.vars[v];
        if var.flagged {
            let check = if self.units[self.fun.unit].kind == UnitKind::Module { "seen" } else { "bound" };
            let code = self.q(&format!("{}(&{}, {})", check, code, quote(&name)));
            return if is_copy(&ty) { quiet(format!("(*{})", code), ty) } else { reference(code, ty) };
        }
        if var.param && var.sets == 1 && !in_gen && !is_copy(&ty) {
            return reference(code, ty);
        }
        place(code, ty)
    }

    fn shown_name(&self, v: usize) -> String {
        let name = self.vars[v].name.text();
        if let Some(from) = &self.asked_from {
            return format!("{}{}", from, name);
        }
        match name.split('%').next() {
            Some(n) => n.to_string(),
            None => name.to_string(),
        }
    }

    // Gives a variable a new value.
    pub fn set_var(&mut self, v: usize, val: &Val) -> C<()> {
        self.flow_var(v, &val.ty);
        let ty = self.vars[v].ty.clone();
        self.want(v);
        if is_single(&ty) {
            if !val.quiet {
                self.line(&format!("let _ = {};", val.code));
            }
            return Ok(());
        }
        let value = self.convert(val, &ty)?;
        let code = self.var_code(v);
        if self.vars[v].global {
            let (g, code) = (self.g(), self.global_code(v));
            if self.is_bare(v) {
                self.line(&format!("{}.{}.set({});", g, code, value));
            } else if is_copy(&ty) {
                self.line(&format!("{}.{}.set(Some({}));", g, code, value));
            } else if self.is_static(v) {
                self.line(&format!("{}.{}.set(Some(Box::leak(Box::new({}))));", g, code, value));
            } else {
                self.line(&format!("store(&{}.{}, {});", g, code, value));
            }
            return Ok(());
        }
        let _ = self.is_given(v);
        if self.in_cell(v) {
            self.line(&format!("{}.set({});", code, value));
        } else if self.vars[v].flagged {
            self.line(&format!("{} = Some({});", code, value));
        } else {
            self.line(&format!("{} = {};", code, value));
        }
        Ok(())
    }

    // Declares a variable of a comprehension, for one round of its loop.
    pub fn set_comp_var(&mut self, v: usize, val: &Val) -> C<()> {
        if self.vars[v].shared || self.vars[v].global {
            return self.set_var(v, val);
        }
        self.flow_var(v, &val.ty);
        let ty = self.vars[v].ty.clone();
        self.vars[v].used = true;
        if is_single(&ty) {
            return Ok(());
        }
        let value = self.convert(val, &ty)?;
        let code = self.var_code(v);
        self.line(&format!("let mut {}: {} = {};", code, self.rty(&ty), value));
        Ok(())
    }

    // Declares the shared variables of a comprehension, which last for all its rounds.
    pub fn declare_comp_vars(&mut self, id: usize) {
        let own = match self.comp_vars.get(&id) {
            Some(own) => own.clone(),
            None => return,
        };
        for (_, v) in own {
            if self.in_cell(v) {
                let line = format!("let {}: Cellv<{}> = Cellv::new(None);", self.var_code(v), self.rty(&self.vars[v].ty));
                self.line(&line);
            }
        }
    }

    // Functions as values

    pub fn func_value(&mut self, u: usize) -> C<Val> {
        match self.units[u].value {
            Some(v) => Ok(self.read_var(v)),
            None => Ok(own(self.make_function(u)?, Ty::Dyn)),
        }
    }

    // How a parameter of the type is passed
    pub fn param_ty(&self, t: &Ty) -> String {
        if is_copy(t) { self.rty(t) } else { format!("&{}", self.rty(t)) }
    }

    // The variables around a unit that a call has to pass on
    pub fn given_args(&mut self, u: usize) -> C<Vec<String>> {
        let mut out = Vec::new();
        for v in self.units[u].given.clone() {
            if is_single(&self.vars[v].ty) {
                continue;
            }
            if self.in_cell(v) {
                let given = self.is_given(v);
                let code = self.var_code(v);
                out.push(if given && !self.units[self.fun.unit].is_gen { code } else { format!("&{}", code) });
            } else {
                let val = self.read_var(v);
                out.push(if is_copy(&val.ty) { self.owned(&val) } else { self.by_ref(&val) });
            }
        }
        Ok(out)
    }

    pub fn unit_name(&self, u: usize) -> String {
        format!("{}_{}", mangle(&crate::private::shown(self.units[u].name)).trim_start_matches('_'), u).replace("lambda_", "f")
    }

    // Calls a unit. `args` has the code of each parameter that isn't single.
    pub fn unit_call(&mut self, u: usize, given: Vec<String>, args: Vec<String>) -> String {
        if !self.units[u].made {
            self.units[u].made = true;
            self.change("a call");
        }
        self.unit_call_as(u, given, args, false)
    }

    pub fn unit_call_as(&mut self, u: usize, given: Vec<String>, args: Vec<String>, direct: bool) -> String {
        self.reach(u);
        let from = self.fun.unit;
        if !self.units[from].calls.contains(&u) {
            self.units[from].calls.push(u);
        }
        let mut all = Vec::new();
        if direct {
            all.push("&co".to_string());
        }
        if self.units[u].uses_g {
            all.push(self.g());
        }
        all.extend(given);
        all.extend(args);
        format!("{}_{}({})", if direct { "d" } else { "f" }, self.unit_name(u), all.join(", "))
    }

    // The type of what a call of the unit gives, and whether the call may fail
    pub fn unit_result(&self, u: usize) -> Ty {
        if self.units[u].is_gen { Ty::Iter(self.units[u].yields) } else { self.units[u].ret.clone() }
    }

    pub fn finish_call(&self, u: usize, code: String) -> Val {
        let ty = self.unit_result(u);
        if self.units[u].is_gen { own(code, ty) } else { own(self.q(&code), ty) }
    }

    pub fn make_function(&mut self, u: usize) -> C<String> {
        self.free(u);
        if !self.sigs.contains(&u) {
            self.sigs.push(u);
        }
        let mut lets = String::new();
        let mut given = Vec::new();
        for v in self.units[u].given.clone() {
            if is_single(&self.vars[v].ty) {
                continue;
            }
            let code = self.var_code(v);
            if self.in_cell(v) {
                let _ = self.is_given(v);
                lets.push_str(&format!("let {} = {}.clone(); ", code, code));
                given.push(format!("&{}", code));
            } else {
                let val = self.read_var(v);
                lets.push_str(&format!("let {} = {}; ", code, self.owned(&val)));
                given.push(if is_copy(&val.ty) { code } else { format!("&{}", code) });
            }
        }
        // The body of the function that is made is not in any `try` here.
        self.fun.errs.push(String::new());
        let mut args = Vec::new();
        for (i, v) in self.units[u].params.clone().iter().enumerate() {
            let ty = self.vars[*v].ty.clone();
            if is_single(&ty) {
                continue;
            }
            if ty == Ty::Dyn || ty == Ty::Bot {
                args.push(format!("a[{}]", i));
            } else {
                let code = self.q(&format!("<{}>::from_v(a[{}])", self.rty(&ty), i));
                args.push(if is_copy(&ty) { code } else { format!("&{}", code) });
            }
        }
        let result = if self.typed_of.contains_key(&u) {
            self.call_any(u)?
        } else {
            let call = self.unit_call(u, given, args);
            self.finish_call(u, call)
        };
        let result = self.convert(&result, &Ty::Dyn)?;
        self.fun.errs.pop();
        let def = self.units[u].def.clone();
        let defaults = self.default_values(u)?;
        let qual = self.units[u].qual.clone();
        let mut attrs = vec![format!("(n::__qualname__, V::Str(Str::new({})))", quote(&qual))];
        let module = self.shown_module(self.units[u].module);
        attrs.push(format!("(n::__module__, V::Str(Str::new({})))", quote(&module)));
        if let Some(text) = doc_of(&def.body) {
            attrs.push(format!("(n::__doc__, V::Str(Str::new({})))", quote(&text)));
        }
        if !def.types.is_empty() {
            let mut types = Vec::new();
            for x in def.types.iter() {
                let v = self.expr(x)?;
                types.push(self.dynamic(&v)?);
            }
            attrs.push(format!("(n::__type_params__, tuple(vec![{}]))", types.join(", ")));
        }
        let owner = &self.modules[self.units[u].module];
        if owner.hints || owner.hint_texts {
            let mut hints = Vec::new();
            for p in def.params.iter() {
                if let Some(typ) = &p.typ {
                    let hint = self.hint(typ)?;
                    hints.push(format!("({}, {})", quote(&p.name.text()), hint));
                }
            }
            if let Some(typ) = &def.returns {
                let hint = self.hint(typ)?;
                hints.push(format!("(\"return\", {})", hint));
            }
            if !hints.is_empty() {
                let code = self.q(&format!("hints_dict(&[{}])", hints.join(", ")));
                attrs.push(format!("(n::__annotations__, {})", code));
            }
        }
        Ok(format!(
            "({{ {}function(&SIG_{}, vec![{}], vec![{}], Rc::new(move |a: &[&V]| -> R<V> {{ Ok({}) }})) }})",
            lets, u, defaults.join(", "), attrs.join(", "), result))
    }

    // The defaults of a function's parameters as dynamic values
    pub fn default_values(&mut self, u: usize) -> C<Vec<String>> {
        let def = self.units[u].def.clone();
        let mut out = Vec::new();
        for (i, p) in def.params.iter().enumerate() {
            if let Some(d) = &p.default {
                let val = match self.units[u].defaults[i] {
                    Some(v) => self.read_var(v),
                    None => self.expr(d)?,
                };
                out.push(self.dynamic(&val)?);
            }
        }
        Ok(out)
    }

    // The number of a name that the running program looks up
    pub fn name_id(&mut self, name: Sym) -> String {
        if let Some(code) = self.name_codes.get(&name) {
            return code.clone();
        }
        let text = name.text();
        let code = if NAME_TEXTS.iter().any(|n| *n == text.as_str()) {
            format!("n::{}", text)
        } else {
            self.names.push(name);
            format!("N_{}", mangle(&text))
        };
        self.name_codes.insert(name, code.clone());
        code
    }

    // Units

    // Writes a unit as a Rust function.
    pub fn write_unit(&mut self, u: usize) -> C<String> {
        let def = self.units[u].def.clone();
        self.line = def.line;
        self.fun = fresh_fun(u);
        self.scan = self.fresh_scan(u);
        self.scan.comps = self.units[u].around.clone();
        self.out = String::new();
        let kind = self.units[u].kind;
        let is_gen = self.units[u].is_gen;
        let mut ends = false;
        if kind == UnitKind::Gen {
            self.write_genexp(u)?;
        } else {
            self.block(&def.body)?;
            ends = self.fun.over;
        }
        let body = std::mem::replace(&mut self.out, String::new());

        let mut head = String::new();
        for v in self.units[u].params.clone() {
            let ty = self.vars[v].ty.clone();
            if is_single(&ty) {
                continue;
            }
            let code = self.var_code(v);
            let owned = if is_copy(&ty) { code.clone() } else { format!("{}.clone()", code) };
            if self.in_cell(v) {
                head.push_str(&format!("let {}: Cellv<{}> = Cellv::new(Some({}));\n", code, self.rty(&ty), owned));
            } else if self.vars[v].flagged {
                head.push_str(&format!("let mut {}: Option<{}> = Some({});\n", code, self.rty(&ty), owned));
            } else if self.vars[v].sets > 1 || is_gen {
                head.push_str(&format!("let mut {}: {} = {};\n", code, self.rty(&ty), owned));
            }
        }
        let mut clones = String::new();
        if is_gen {
            for v in self.units[u].given.clone() {
                if !is_single(&self.vars[v].ty) && (self.in_cell(v) || !is_copy(&self.vars[v].ty)) {
                    clones.push_str(&format!("let {} = {}.clone();\n", self.var_code(v), self.var_code(v)));
                }
            }
        }
        let mut locals = String::new();
        for v in self.units[u].locals.clone() {
            let var = &self.vars[v];
            if var.param || var.global || !var.used || is_single(&var.ty) {
                continue;
            }
            let ty = self.rty(&var.ty);
            let code = self.var_code(v);
            if self.in_cell(v) {
                locals.push_str(&format!("let {}: Cellv<{}> = Cellv::new(None);\n", code, ty));
            } else if var.flagged {
                locals.push_str(&format!("let mut {}: Option<{}> = None;\n", code, ty));
            } else {
                locals.push_str(&format!("let mut {}: {};\n", code, ty));
            }
        }
        let mut once = String::new();
        for v in self.fun.once.clone() {
            let ty = self.vars[v].ty.clone();
            let code = self.var_code(v);
            let shown = if is_copy(&ty) { self.rty(&ty) } else { format!("&'static {}", self.rty(&ty)) };
            let read = if self.is_bare(v) {
                format!("g.{}.get()", self.global_code(v))
            } else {
                format!("known(g.{}.get(), {})", self.global_code(v), quote(&self.shown_name(v)))
            };
            once.push_str(&format!("let {}: {} = {};\n", code, shown, read));
        }
        if self.fun.uses_g && !self.units[u].uses_g {
            self.units[u].uses_g = true;
            self.change("a use of globals");
        }
        let mut params = Vec::new();
        if self.units[u].uses_g {
            params.push("g: G".to_string());
        }
        for v in self.units[u].given.clone() {
            let ty = self.vars[v].ty.clone();
            if is_single(&ty) {
                continue;
            }
            let shown = if self.in_cell(v) { format!("&Cellv<{}>", self.rty(&ty)) } else { self.param_ty(&ty) };
            params.push(format!("{}: {}", self.var_code(v), shown));
        }
        for v in self.units[u].params.clone() {
            let ty = self.vars[v].ty.clone();
            if !is_single(&ty) {
                params.push(format!("{}: {}", self.var_code(v), self.param_ty(&ty)));
            }
        }
        let name = format!("f_{}", self.unit_name(u));
        let falls = if kind == UnitKind::Gen { true } else { self.units[u].falls };
        if is_gen {
            let maker = if self.units[u].is_agen {
                let s = self.units[u].yields;
                self.flow_slot(s, &Ty::Dyn);
                "async_generator"
            } else if self.units[u].def.is_async { "coroutine" } else { "generator" };
            // Dropping it halfway runs what `finally` and `with` have to do.
            let tidy = crate::scope::any_stmt(&self.units[u].def.body, &|s| matches!(&s.k, St::Try(_, _, _, _) | St::With(_, _, _)));
            if tidy && !self.units[u].tidy {
                self.units[u].tidy = true;
                self.change("a finally in a generator");
            }
            let maker = if self.units[u].tidy && maker != "async_generator" { format!("tidy_{}", maker) } else { maker.to_string() };
            let item = self.rty(&self.slot(self.units[u].yields));
            let is_coro = self.units[u].def.is_async && !self.units[u].is_agen && kind != UnitKind::Gen;
            if is_coro && falls {
                self.flow_ret(u, &Ty::None);
            }
            let ret = if is_coro { self.units[u].ret.clone() } else { Ty::Dyn };
            let shown = self.rty(&ret);
            let keeps = if self.fun.keeps_ret { format!("let mut ret: Option<{}> = None;\n", shown) } else { String::new() };
            let end = if falls {
                format!("Ok({})\n", self.cast("()".to_string(), &Ty::None, &ret)?)
            } else if ends {
                String::new()
            } else {
                "Err(no_value())\n".to_string()
            };
            if self.units[u].direct || is_coro {
                let mut out = format!(
                    "fn d_{}(co: &Co<{}>{}{}) -> Pin<Box<dyn Future<Output = R<{}>>>> {{\n{}{}let co: Co<{}> = co.clone();\n\
                     Box::pin(async move {{\nif is_deep() {{ return Err(too_deep()); }}\n{}{}{}{}{}}})\n}}\n",
                    self.unit_name(u), item, if params.is_empty() { "" } else { ", " }, params.join(", "), shown, clones, head, item, once, locals,
                    keeps, body, end);
                if self.units[u].made {
                    let mut names = vec!["&co".to_string()];
                    for p in params.iter() {
                        names.push(p.split(':').next().unwrap_or("").to_string());
                    }
                    let mut run = format!("d_{}({})", self.unit_name(u), names.join(", "));
                    if ret != Ty::Dyn {
                        let v = self.cast("v".to_string(), &ret, &Ty::Dyn)?;
                        run = format!("{{ let body = {}; Box::pin(async move {{ let v = body.await?; Ok({}) }}) }}", run, v);
                    }
                    out.push_str(&format!("\nfn {}({}) -> Iter<{}> {{\nlet co: Co<{}> = Co::new();\n{}(&co, {})\n}}\n",
                        name, params.join(", "), item, item, maker, run));
                }
                return Ok(out);
            }
            return Ok(format!(
                "fn {}({}) -> Iter<{}> {{\n{}{}let co: Co<{}> = Co::new();\nlet channel = co.clone();\n\
                 {}(&channel, Box::pin(async move {{\n{}{}{}{}{}}}))\n}}\n",
                name, params.join(", "), item, clones, head, item, maker, once, locals, keeps, body, end));
        }
        if falls {
            self.flow_ret(u, &Ty::None);
        }
        let ret = self.units[u].ret.clone();
        let shown = self.rty(&ret);
        let keeps = if self.fun.keeps_ret { format!("let mut ret: Option<{}> = None;\n", shown) } else { String::new() };
        let end = if falls {
            format!("Ok({})\n", self.cast("()".to_string(), &Ty::None, &ret)?)
        } else if ends {
            String::new()
        } else {
            "Err(no_value())\n".to_string()
        };
        if self.units[u].recursive {
            head.insert_str(0, "if is_deep() { return Err(too_deep()); }\n");
        }
        let hint = if body.len() < 120 && kind != UnitKind::Module { "#[inline]\n" } else { "" };
        Ok(format!(
            "{}fn {}({}) -> R<{}> {{\n{}{}{}{}{}{}}}\n",
            hint, name, params.join(", "), shown, head, once, locals, keeps, body, end))
    }

    pub fn flow_ret(&mut self, u: usize, t: &Ty) {
        let t = self.kept(t);
        let old = self.units[u].ret.clone();
        let mut new = self.join(&old, &t);
        if self.units[u].as_value {
            self.escape(&new);
        }
        if new == Ty::Bot && self.settled {
            new = Ty::None;
        }
        if !self.same_ty(&old, &new) {
            self.units[u].ret = new;
            self.change("a result");
        }
    }

    // Programs

    // Walks the whole program once, and returns the code of its functions.
    fn walk(&mut self) -> C<Vec<String>> {
        let mut out = Vec::new();
        self.next_temp = 0;
        if !self.many_vars && (0..self.vars.len()).filter(|v| self.is_field(*v)).count() > MANY {
            self.many_vars = true;
            self.change("where the variables are");
        }
        let mut i = 0;
        let is_large = self.collects();
        while i < self.order.len() {
            let u = self.order[i];
            match self.write_unit(u) {
                Ok(code) => out.push(code),
                Err(e) if is_large && (self.starts_again || e == crate::classes::RESTART) => self.starts_again = true,
                Err(e) => return Err(e),
            }
            i += 1;
        }
        self.apply_dynamic()?;
        if self.starts_again {
            return Err(crate::classes::RESTART.to_string());
        }
        self.find_recursion();
        Ok(out)
    }

    // Finds the units whose calls may lead back to them.
    fn find_recursion(&mut self) {
        for i in 0..self.order.len() {
            let u = self.order[i];
            if self.units[u].recursive {
                continue;
            }
            // str() and repr() call these without a note in `calls`.
            if self.units[u].def.name.is("__repr__") || self.units[u].def.name.is("__str__") {
                self.units[u].recursive = true;
                self.change("a method that shows an object");
                continue;
            }
            let mut seen = vec![false; self.units.len()];
            let mut open = self.units[u].calls.clone();
            while let Some(v) = open.pop() {
                if v == u {
                    self.units[u].recursive = true;
                    self.change("a recursive function");
                    break;
                }
                if !seen[v] {
                    seen[v] = true;
                    open.extend(self.units[v].calls.iter());
                }
            }
        }
    }

    pub fn compile(&mut self, main: usize) -> C<String> {
        let unit = self.modules[main].unit;
        self.reach(unit);
        for m in self.late_modules.clone() {
            self.modules[m].used = true;
            self.modules[m].as_value = true;
            self.reach(self.modules[m].unit);
        }
        // These look for the tests in the program itself.
        if self.modules.iter().any(|m| m.library && matches!(m.name.as_str(), "unittest.main" | "doctest")) {
            self.modules[main].as_value = true;
        }
        let mut rounds = 0;
        let functions = loop {
            self.changed = false;
            if let Some(m) = self.tree_module.filter(|m| self.modules[*m].used && !self.late_modules.contains(m)) {
                self.late_modules.push(m);
                self.late_modules.sort();
                self.modules[m].as_value = true;
                self.change("syntax trees");
            }
            let functions = self.walk()?;
            let classes = self.write_classes()?;
            if self.dataclass_tools && !self.dynamic_names.contains(&all_dataclasses()) {
                self.dynamic_names.push(all_dataclasses());
                return Err(crate::classes::RESTART.to_string());
            }
            if self.united {
                return Err(crate::classes::RESTART.to_string());
            }
            self.check_dead()?;
            self.settle_needs(rounds > 60);
            rounds += 1;
            if !self.changed {
                if self.settled {
                    self.wish_typed()?;
                    break (functions, classes);
                }
                self.settle_types();
                continue;
            }
            if rounds > 400 {
                return self.err(&format!("the types don't settle: {}", self.why));
            }
        };
        let (functions, classes) = functions;
        self.write_program(unit, functions, classes)
    }

    // Starts again if a class counts after all: the types that were found without it may be wrong.
    fn check_dead(&mut self) -> C<()> {
        for c in self.thought_dead.borrow().clone() {
            if self.is_live(Some(c)) {
                let keys = self.class_keys(c);
                self.live_classes.extend(keys);
                self.again = true;
            }
        }
        if self.again { Err(crate::classes::RESTART.to_string()) } else { Ok(()) }
    }

    // Once `keep` is set, a function goes on to get a variable that it needed before, so that this ends.
    fn settle_needs(&mut self, keep: bool) {
        for u in 0..self.units.len() {
            let mut needs = std::mem::replace(&mut self.units[u].needs, Vec::new());
            if keep {
                for v in self.units[u].given.iter() {
                    if !needs.contains(v) {
                        needs.push(*v);
                    }
                }
            }
            needs.sort();
            if needs != self.units[u].given {
                self.units[u].given = needs;
                self.change("captured variables");
            }
        }
    }

    // What never got a value is dynamic, or None for a result.
    fn settle_types(&mut self) {
        self.settled = true;
        for s in 0..self.slots.len() {
            if let Link::Is(Ty::Bot) = &self.slots[s] {
                self.slots[s] = Link::Is(Ty::Dyn);
            }
        }
        for v in self.vars.iter_mut() {
            if v.ty == Ty::Bot {
                v.ty = Ty::Dyn;
            }
        }
        for u in self.units.iter_mut() {
            if u.ret == Ty::Bot {
                u.ret = Ty::None;
            }
        }
        for c in self.classes.iter_mut() {
            for f in c.fields.iter_mut() {
                if f.ty == Ty::Bot {
                    f.ty = Ty::Dyn;
                }
            }
        }
    }

    fn write_program(&mut self, main: usize, functions: Vec<String>, classes: String) -> C<String> {
        let mut out = String::new();
        out.push_str("// Compiled from ");
        out.push_str(&self.modules[0].file.clone());
        out.push_str(".\n\n#![allow(warnings)]\n\nuse rt::*;\nuse std::cell::{Cell, RefCell};\nuse std::rc::{Rc, Weak};\nuse std::future::Future;\nuse std::pin::Pin;\n\n");
        out.push_str("macro_rules! t {\n    ($l:lifetime, $e:expr) => {\n        match $e {\n            Ok(v) => v,\n            Err(e) => break $l e,\n        }\n    };\n}\n\n");
        // Names
        let texts: Vec<String> = self.names.iter().map(|n| quote(&n.text())).collect();
        out.push_str(&format!("static NAMES: [&str; {}] = [{}];\n", texts.len(), texts.join(", ")));
        for (i, n) in self.names.iter().enumerate() {
            out.push_str(&format!("const N_{}: u32 = NAME_COUNT as u32 + {};\n", mangle(&n.text()), i));
        }
        // Signatures
        for u in self.sigs.clone() {
            let def = self.units[u].def.clone();
            let mut params = Vec::new();
            let mut plain = true;
            for p in def.params.iter() {
                let kind = match p.kind {
                    ParamKind::PosOnly => '/',
                    ParamKind::Normal => ' ',
                    ParamKind::VarPos => '*',
                    ParamKind::KwOnly => 'k',
                    ParamKind::VarKw => '2',
                };
                plain = plain && (kind == '/' || kind == ' ');
                params.push(format!("({}, '{}', {})", quote(&p.name.text()), kind, p.default.is_some()));
            }
            let count = if plain { params.len() as i64 } else { -1 };
            let mut flags = 3;
            for p in def.params.iter() {
                flags |= match p.kind {
                    ParamKind::VarPos => 4,
                    ParamKind::VarKw => 8,
                    _ => 0,
                };
            }
            flags |= if self.units[u].is_agen { 512 } else if def.is_async { 128 } else if self.units[u].is_gen { 32 } else { 0 };
            if self.is_loose(u) {
                flags |= 1024;
            }
            let file = self.modules[self.units[u].module].file.clone();
            out.push_str(&format!(
                "static SIG_{}: Sig = Sig {{ name: {}, params: &[{}], plain: {}, flags: {}, file: {}, line: {} }};\n",
                u, quote(&crate::private::shown(self.units[u].name)), params.join(", "), count, flags, quote(&file), def.line));
        }
        // Globals
        // Each as its name, its type and its first value
        let mut fields: Vec<(String, String, String)> = Vec::new();
        for v in 0..self.vars.len() {
            if !self.is_field(v) {
                continue;
            }
            let var = &self.vars[v];
            let ty = self.rty(&var.ty);
            let (shown, value) = if self.is_bare(v) {
                let zero = match var.ty {
                    Ty::Int => "0",
                    Ty::Float => "0.0",
                    _ => "false",
                };
                (format!("Cell<{}>", ty), format!("Cell::new({})", zero))
            } else if is_copy(&var.ty) {
                (format!("Cell<Option<{}>>", ty), "Cell::new(None)".to_string())
            } else if self.is_static(v) {
                (format!("Cell<Option<&'static {}>>", ty), "Cell::new(None)".to_string())
            } else {
                (format!("RefCell<Option<{}>>", ty), "RefCell::new(None)".to_string())
            };
            fields.push((self.global_code(v), shown, value));
        }
        for m in 0..self.modules.len() {
            if self.modules[m].used {
                fields.push((self.program_code("started", m), "Cell<bool>".to_string(), "Cell::new(false)".to_string()));
            }
            if self.modules[m].as_value {
                fields.push((self.program_code("module", m), "RefCell<Option<V>>".to_string(), "RefCell::new(None)".to_string()));
            }
        }
        for (i, text) in self.texts.iter().enumerate() {
            fields.push((self.program_code("text", i), "Str".to_string(), format!("Str::new({})", quote(text))));
        }
        for c in 0..self.classes.len() {
            if self.classes[c].fixed && self.classes[c].family == c && self.classes[c].escapes && self.is_made(c) {
                fields.push((self.program_code("give", c), format!("RefCell<Option<Rc<{}>>>", self.class_name(c)), "RefCell::new(None)".to_string()));
            }
        }
        out.push_str("\ntype G = &'static Globals;\n\n");
        let values = write_fields(&fields, &mut out);
        out.push_str("thread_local! {\nstatic GLOBALS: Cell<Option<G>> = const { Cell::new(None) };\n}\n\n");
        out.push_str(&format!(
            "fn make_globals() -> G {{\nlet g: G = Box::leak(Box::new(Globals {{\n{}}}));\nGLOBALS.with(|all| all.set(Some(g)));\ng\n}}\n\n",
            values));
        out.push_str("fn globals() -> G {\nmatch GLOBALS.with(|all| all.get()) {\nSome(g) => g,\nNone => make_globals(),\n}\n}\n\n");
        out.push_str(&classes);
        for f in functions.iter() {
            out.push_str(f);
            out.push('\n');
        }
        let call = if self.units[main].uses_g { "g" } else { "" };
        let mut first = String::new();
        if self.has_finalizers() {
            // The objects that are still there at the end
            let mut lines = Vec::new();
            for v in 0..self.vars.len() {
                let var = &self.vars[v];
                if var.global && var.used && !self.modules[self.units[var.unit].module].library && self.holds_dyn(&var.ty) {
                    let code = self.global_code(v);
                    let value = if self.is_static(v) { format!("g.{}.get().cloned()", code) } else { format!("g.{}.borrow().clone()", code) };
                    lines.push(format!("if let Some(v) = {} {{ all.push(v.to_v()); }}\n", value));
                }
            }
            let mut calls = String::new();
            for (i, part) in lines.chunks(FIELDS).enumerate() {
                out.push_str(&format!("fn last_{}(g: G, all: &mut Vec<V>) {{\n{}}}\n\n", i, part.concat()));
                calls.push_str(&format!("last_{}(g, &mut all);\n", i));
            }
            first.push_str(&format!("at_end(Box::new(move || {{\nlet mut all: Vec<V> = Vec::new();\n{}all\n}}));\n", calls));
        }
        if !self.late_modules.is_empty() {
            let mut arms = String::new();
            for m in self.late_modules.clone() {
                let mut starts = String::new();
                for p in crate::modules::prefixes(&self.modules[m].name.clone()) {
                    if let Some(m) = self.module_named(&p).filter(|m| *m != 0) {
                        starts.push_str(&format!("if !g.{}.get() {{ start_{}(g)?; }} ", self.program_code("started", m), m));
                    }
                }
                arms.push_str(&format!("{} => {{ {}value_of_{}(g)? }}\n", quote(&self.modules[m].name), starts, m));
            }
            out.push_str(&format!("fn import_late(name: &str) -> R<Option<V>> {{\nlet g = globals();\nOk(Some(match name {{\n{}_ => return Ok(None),\n}}))\n}}\n\n", arms));
            first.push_str("set_importer(import_late);\n");
        }
        if self.modules[0].as_value {
            first.push_str("note_module(&value_of_0(g)?)?;\n");
        }
        out.push_str(&format!(
            "fn program() -> R<()> {{\nlet g = make_globals();\n{}f_{}({})?;\nOk(())\n}}\n\nfn main() {{\nstart(&NAMES, program);\n}}\n",
            first, self.unit_name(main), call));
        Ok(indent(&out))
    }
}

// Whether the code is so simple that repeating it costs nothing
// Whether code can't fail
pub fn is_sure(code: &str) -> bool {
    !code.contains('?') && !code.contains("t!(")
}

// The number of the builtin class that code gives as a value
pub fn builtin_type_code(code: &str) -> Option<&str> {
    let id = code.strip_prefix("V::Class(builtin_class(")?.strip_suffix("))")?;
    if id.chars().all(|c| c.is_ascii_digit()) { Some(id) } else { None }
}

// Where the names in code are, outside of its strings, or None if it has a loop or a closure, which may run a
// part of it more than once
fn names_in(code: &str) -> Option<Vec<(usize, usize)>> {
    let bytes = code.as_bytes();
    let mut out = Vec::new();
    let mut before = b'(';
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\'' && i + 2 < bytes.len() && (bytes[i + 1] == b'\\' || bytes[i + 2] == b'\'') {
            // A character rather than a label
            i += if bytes[i + 1] == b'\\' { 3 } else { 2 };
            while i < bytes.len() && bytes[i] != b'\'' {
                i += 1;
            }
        } else if c == b'"' {
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                i += if bytes[i] == b'\\' { 2 } else { 1 };
            }
        } else if c == b'|' {
            if bytes.get(i + 1) != Some(&b'|') || matches!(before, b'(' | b',' | b'=' | b'{' | b';') {
                return None;
            }
            i += 1;
        } else if c.is_ascii_alphanumeric() || c == b'_' {
            let start = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if matches!(&code[start..i], "loop" | "while" | "for" | "async" | "move") {
                return None;
            }
            out.push((start, i));
            before = b'a';
            continue;
        }
        if !c.is_ascii_whitespace() {
            before = c;
        }
        i += 1;
    }
    Some(out)
}

// Whether the program can go without working out a value
pub fn is_idle(v: &Val) -> bool {
    v.quiet && is_sure(&v.code)
}

// Whether code only looks at values, and calls nothing that the program may define
pub fn is_calm(code: &str) -> bool {
    let bytes = code.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] != b'(' {
            continue;
        }
        let mut from = i;
        while from > 0 && (bytes[from - 1].is_ascii_alphanumeric() || matches!(bytes[from - 1], b'_' | b'!')) {
            from -= 1;
        }
        if !matches!(&code[from..i], "" | "is_some" | "is_none" | "is_empty" | "get" | "borrow" | "len" | "matches!" | "seen" | "defined" | "Some" | "if"
            | "match" | "Int" | "Bool" | "Str" | "Float" | "same" | "new") {
            return false;
        }
    }
    true
}

// How many tuples are in each other
fn tuple_depth(t: &Ty) -> usize {
    match t {
        Ty::Tuple(items) => 1 + items.iter().map(|x| tuple_depth(x)).max().unwrap_or(0),
        Ty::Opt(x) => tuple_depth(x),
        _ => 0,
    }
}

pub fn is_plain_code(code: &str) -> bool {
    code == "()" || code.chars().all(|c| c.is_ascii_digit() || c == '.') && !code.is_empty() || code == "true" || code == "false"
        || code.ends_with("i64") && code[..code.len() - 3].chars().all(|c| c.is_ascii_digit())
        || code.ends_with("f64") && code[..code.len() - 3].chars().all(|c| c.is_ascii_digit() || c == '.')
}

pub fn doc_of(body: &Vec<Stmt>) -> Option<String> {
    match body.first() {
        Some(s) => match &s.k {
            St::Expr(e) => match &e.k {
                Ex::Str(text) => Some(text.to_string()),
                _ => None,
            },
            _ => None,
        },
        None => None,
    }
}

// Whether a statement neither calls nor raises anything
pub fn is_silent(s: &Stmt) -> bool {
    let plain = |e: &Expr| !any_expr(e, &|x| !matches!(x.k, Ex::Int(_) | Ex::Float(_) | Ex::Str(_) | Ex::Bytes(_) | Ex::Bool(_) | Ex::None
        | Ex::Name(_) | Ex::List(_) | Ex::Tuple(_) | Ex::Lambda(_)));
    match &s.k {
        St::Pass | St::Break | St::Continue | St::Global(_) | St::Nonlocal(_) | St::Return(None) => true,
        St::Expr(e) | St::Return(Some(e)) => plain(e),
        St::Assign(targets, v) => plain(v) && targets.iter().all(|t| matches!(t.k, Ex::Name(_))),
        _ => false,
    }
}

// Whether a statement of its own always leaves the block that it is in
pub fn ends_block(s: &Stmt) -> bool {
    matches!(s.k, St::Return(_) | St::Raise(_, _) | St::Break | St::Continue)
}

// Indents the code by its braces.
fn indent(code: &str) -> String {
    let mut out = String::new();
    let mut depth: i64 = 0;
    for line in code.split('\n') {
        let line = line.trim_start();
        let mut opened = 0;
        let mut lowest = 0;
        let mut text = false;
        let mut skip = false;
        for c in line.chars() {
            if skip {
                skip = false;
            } else if text {
                if c == '\\' {
                    skip = true;
                } else if c == '"' {
                    text = false;
                }
            } else if c == '"' {
                text = true;
            } else if c == '{' {
                opened += 1;
            } else if c == '}' {
                opened -= 1;
                if opened < lowest {
                    lowest = opened;
                }
            }
        }
        if !line.is_empty() {
            for _ in 0..(depth + lowest).max(0) {
                out.push_str("    ");
            }
            out.push_str(line);
        }
        out.push('\n');
        depth += opened;
    }
    while out.ends_with("\n\n") {
        out.pop();
    }
    out
}
