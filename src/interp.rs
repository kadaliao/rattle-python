// A tree-walking evaluator for the Python subset.

use crate::ast::*;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub type Env = Rc<RefCell<Scope>>;
pub type R<T> = Result<T, Value>;

pub struct Scope {
    pub vars: HashMap<String, Value>,
    pub parent: Option<Env>,
    pub globals: Vec<String>,
    pub nonlocals: Vec<String>,
    pub is_class: bool,
}

impl Scope {
    pub fn new(parent: Option<Env>) -> Scope {
        Scope { vars: HashMap::new(), parent, globals: Vec::new(), nonlocals: Vec::new(), is_class: false }
    }
}

pub struct Function {
    pub def: Rc<FuncDef>,
    pub closure: Env,
    pub defaults: Vec<Option<Value>>,
    pub owner: RefCell<Option<Rc<Class>>>,
}

pub struct Class {
    pub name: String,
    pub bases: Vec<Rc<Class>>,
    pub attrs: RefCell<HashMap<String, Value>>,
}

pub struct Instance {
    pub class: Rc<Class>,
    pub attrs: RefCell<HashMap<String, Value>>,
}

#[derive(Clone)]
pub enum Value {
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(Rc<String>),
    List(Rc<RefCell<Vec<Value>>>),
    Tuple(Rc<Vec<Value>>),
    Dict(Rc<RefCell<Vec<(Value, Value)>>>),
    Range(i64, i64, i64),
    Func(Rc<Function>),
    Builtin(Rc<String>),
    Bound(Rc<(Value, Value)>),
    Method(Rc<(Value, String)>),
    Class(Rc<Class>),
    Instance(Rc<Instance>),
    Super(Rc<(Rc<Class>, Value)>),
}

pub enum Flow {
    Next,
    Break,
    Continue,
    Return(Value),
}

fn sv(x: String) -> Value {
    Value::Str(Rc::new(x))
}

fn s(x: &str) -> Value {
    Value::Str(Rc::new(x.to_string()))
}

fn list(v: Vec<Value>) -> Value {
    Value::List(Rc::new(RefCell::new(v)))
}

fn tuple(v: Vec<Value>) -> Value {
    Value::Tuple(Rc::new(v))
}

fn one(v: Value) -> Vec<Value> {
    let mut a = Vec::new();
    a.push(v);
    a
}

fn type_name(v: &Value) -> String {
    let t = match v {
        Value::None => "NoneType",
        Value::Bool(_) => "bool",
        Value::Int(_) => "int",
        Value::Float(_) => "float",
        Value::Str(_) => "str",
        Value::List(_) => "list",
        Value::Tuple(_) => "tuple",
        Value::Dict(_) => "dict",
        Value::Range(_, _, _) => "range",
        Value::Func(_) => "function",
        Value::Builtin(_) => "builtin_function_or_method",
        Value::Bound(_) | Value::Method(_) => "method",
        Value::Class(_) => "type",
        Value::Super(_) => "super",
        Value::Instance(i) => return i.class.name.clone(),
    };
    t.to_string()
}

fn is_type_name(n: &str) -> bool {
    n == "int" || n == "float" || n == "str" || n == "bool" || n == "list" || n == "tuple" || n == "dict"
        || n == "range" || n == "NoneType" || n == "object" || n == "type"
}

fn num_of(v: &Value) -> Option<f64> {
    match v {
        Value::Int(i) => Some(*i as f64),
        Value::Float(f) => Some(*f),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    }
}

fn int_of(v: &Value) -> Option<i64> {
    match v {
        Value::Int(i) => Some(*i),
        Value::Bool(b) => Some(if *b { 1 } else { 0 }),
        _ => None,
    }
}

fn seq_eq(x: &Vec<Value>, y: &Vec<Value>) -> bool {
    if x.len() != y.len() {
        return false;
    }
    let mut i = 0;
    while i < x.len() {
        if !veq(&x[i], &y[i]) {
            return false;
        }
        i += 1;
    }
    true
}

// Structural equality that never runs user code.
fn veq(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => **x == **y,
        (Value::None, Value::None) => true,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::List(x), Value::List(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            let p = x.borrow();
            let q = y.borrow();
            seq_eq(&p, &q)
        }
        (Value::Tuple(x), Value::Tuple(y)) => seq_eq(x, y),
        (Value::Dict(x), Value::Dict(y)) => {
            if Rc::ptr_eq(x, y) {
                return true;
            }
            let p = x.borrow();
            let q = y.borrow();
            if p.len() != q.len() {
                return false;
            }
            for (k, v) in p.iter() {
                match dict_find(&q, k) {
                    Some(i) => {
                        if !veq(v, &q[i].1) {
                            return false;
                        }
                    }
                    None => return false,
                }
            }
            true
        }
        (Value::Instance(x), Value::Instance(y)) => Rc::ptr_eq(x, y),
        (Value::Class(x), Value::Class(y)) => Rc::ptr_eq(x, y),
        (Value::Func(x), Value::Func(y)) => Rc::ptr_eq(x, y),
        (Value::Builtin(x), Value::Builtin(y)) => **x == **y,
        (Value::Range(a1, b1, c1), Value::Range(a2, b2, c2)) => a1 == a2 && b1 == b2 && c1 == c2,
        _ => match (num_of(a), num_of(b)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        },
    }
}

fn is_same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::List(x), Value::List(y)) => Rc::ptr_eq(x, y),
        (Value::Dict(x), Value::Dict(y)) => Rc::ptr_eq(x, y),
        (Value::Tuple(x), Value::Tuple(y)) => Rc::ptr_eq(x, y),
        (Value::Int(x), Value::Int(y)) => x == y,
        (Value::Float(x), Value::Float(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::None, Value::None) => true,
        (Value::Str(_), Value::Str(_)) => veq(a, b),
        (Value::Instance(_), Value::Instance(_)) => veq(a, b),
        (Value::Class(_), Value::Class(_)) => veq(a, b),
        (Value::Func(_), Value::Func(_)) => veq(a, b),
        (Value::Builtin(_), Value::Builtin(_)) => veq(a, b),
        _ => false,
    }
}

fn dict_find(d: &Vec<(Value, Value)>, k: &Value) -> Option<usize> {
    let mut i = 0;
    while i < d.len() {
        if veq(&d[i].0, k) {
            return Some(i);
        }
        i += 1;
    }
    None
}

fn dict_set(d: &mut Vec<(Value, Value)>, k: Value, v: Value) {
    match dict_find(d, &k) {
        Some(i) => d[i].1 = v,
        None => d.push((k, v)),
    }
}

fn find_in_class(cls: &Rc<Class>, name: &str) -> Option<Value> {
    if let Some(v) = cls.attrs.borrow().get(name) {
        return Some(v.clone());
    }
    for b in cls.bases.iter() {
        if let Some(v) = find_in_class(b, name) {
            return Some(v);
        }
    }
    None
}

fn is_subclass(a: &Rc<Class>, b: &Rc<Class>) -> bool {
    if Rc::ptr_eq(a, b) {
        return true;
    }
    for x in a.bases.iter() {
        if is_subclass(x, b) {
            return true;
        }
    }
    false
}

fn inst_attr(inst: &Rc<Instance>, name: &str) -> Option<Value> {
    match inst.attrs.borrow().get(name) {
        Some(v) => Some(v.clone()),
        None => None,
    }
}

fn kwarg(kwargs: &Vec<(String, Value)>, name: &str) -> Option<Value> {
    for (k, v) in kwargs.iter() {
        if k.as_str() == name {
            return Some(v.clone());
        }
    }
    None
}

fn range_len(a: i64, b: i64, st: i64) -> i64 {
    if st > 0 {
        if b > a { (b - a + st - 1) / st } else { 0 }
    } else if a > b {
        (a - b - st - 1) / (-st)
    } else {
        0
    }
}

fn ipow(mut base: i64, mut exp: i64) -> Option<i64> {
    let mut acc: i64 = 1;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = acc.checked_mul(base)?;
        }
        exp >>= 1;
        if exp > 0 {
            base = base.checked_mul(base)?;
        }
    }
    Some(acc)
}

fn fixed(x: f64, p: usize) -> String {
    format!("{:.*}", p, x)
}

fn rep(c: char, n: usize) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < n {
        out.push(c);
        i += 1;
    }
    out
}

fn first_char(st: &str) -> char {
    match st.chars().next() {
        Some(c) => c,
        None => ' ',
    }
}

// The shortest digits that read back as `x`, in the form `1.5e-7`. Where two are equally near, the
// last digit is the even one, as in CPython.
fn shortest_digits(x: f64) -> String {
    let short = format!("{:e}", x);
    let digits = short.chars().take_while(|c| *c != 'e').filter(|c| c.is_ascii_digit()).count();
    if digits < 15 {
        return short;
    }
    let exact = format!("{:.*e}", digits - 1, x);
    match exact.parse::<f64>() {
        Ok(v) if v == x => exact,
        _ => short,
    }
}

pub fn fmt_float(f: f64) -> String {
    if f != f {
        return "nan".to_string();
    }
    if f == f64::INFINITY {
        return "inf".to_string();
    }
    if f == f64::NEG_INFINITY {
        return "-inf".to_string();
    }
    let a = if f < 0.0 { -f } else { f };
    if a != 0.0 && (a >= 1e16 || a < 1e-4) {
        let text = shortest_digits(f);
        let mut mant = String::new();
        let mut exp = String::new();
        let mut seen = false;
        for c in text.chars() {
            if c == 'e' {
                seen = true;
            } else if seen {
                exp.push(c);
            } else {
                mant.push(c);
            }
        }
        let neg = first_char(&exp) == '-';
        let digits: String = exp.chars().filter(|c| c.is_ascii_digit()).collect();
        let pad = if digits.len() < 2 { "0" } else { "" };
        return format!("{}e{}{}{}", mant, if neg { "-" } else { "+" }, pad, digits);
    }
    if f == f.floor() {
        return format!("{:.1}", f);
    }
    let text = format!("{}", f);
    let digits = text.chars().filter(|c| c.is_ascii_digit()).count();
    if digits < 15 {
        return text;
    }
    // Where two texts are equally near, the last digit is the even one, as in CPython.
    let places = text.chars().rev().take_while(|c| *c != '.').count();
    let exact = fixed(f, places);
    match exact.parse::<f64>() {
        Ok(v) if v == f => exact,
        _ => text,
    }
}

// Whether repr() writes a character as it is: the rest are controls, spaces and private ones.
fn is_printable(c: char) -> bool {
    let c = c as u32;
    if c < 0x7f {
        return c >= 32;
    }
    !(c <= 0xa0 || c == 0xad || (c >= 0x600 && c <= 0x605) || c == 0x61c || c == 0x6dd || c == 0x70f
        || c == 0x890 || c == 0x891 || c == 0x8e2 || c == 0x1680 || c == 0x180e || (c >= 0x2000 && c <= 0x200f)
        || (c >= 0x2028 && c <= 0x202f) || (c >= 0x205f && c <= 0x206f) || c == 0x3000 || (c >= 0xe000 && c <= 0xf8ff)
        || c == 0xfeff || (c >= 0xfff0 && c <= 0xfffb) || c == 0x110bd || c == 0x110cd || (c >= 0x13430 && c <= 0x1343f)
        || (c >= 0x1bca0 && c <= 0x1bca3) || (c >= 0x1d173 && c <= 0x1d17a) || (c >= 0xe0001 && c <= 0xe007f) || c >= 0xf0000)
}

fn escaped(c: char) -> String {
    let code = c as u32;
    if code < 0x100 {
        format!("\\x{:02x}", code)
    } else if code < 0x10000 {
        format!("\\u{:04x}", code)
    } else {
        format!("\\U{:08x}", code)
    }
}

fn str_repr(st: &str) -> String {
    let q = if st.contains("'") && !st.contains("\"") { '"' } else { '\'' };
    let mut out = String::new();
    out.push(q);
    for c in st.chars() {
        if c == '\\' {
            out.push_str("\\\\");
        } else if c == q {
            out.push('\\');
            out.push(c);
        } else if c == '\n' {
            out.push_str("\\n");
        } else if c == '\t' {
            out.push_str("\\t");
        } else if c == '\r' {
            out.push_str("\\r");
        } else if !is_printable(c) {
            out.push_str(&escaped(c));
        } else {
            out.push(c);
        }
    }
    out.push(q);
    out
}

fn group_thousands(st: &str) -> String {
    let cs: Vec<char> = st.chars().collect();
    let mut start = 0;
    if !cs.is_empty() && (cs[0] == '-' || cs[0] == '+') {
        start = 1;
    }
    let mut end = start;
    while end < cs.len() && cs[end].is_ascii_digit() {
        end += 1;
    }
    let mut out = String::new();
    let mut i = 0;
    while i < cs.len() {
        if i > start && i < end && (end - i) % 3 == 0 {
            out.push(',');
        }
        out.push(cs[i]);
        i += 1;
    }
    out
}

fn strip_chars(st: &str, set: &Option<Vec<char>>, left: bool, right: bool) -> String {
    let cs: Vec<char> = st.chars().collect();
    let mut a = 0;
    let mut b = cs.len();
    if left {
        while a < b && strips(cs[a], set) {
            a += 1;
        }
    }
    if right {
        while b > a && strips(cs[b - 1], set) {
            b -= 1;
        }
    }
    let mut out = String::new();
    let mut i = a;
    while i < b {
        out.push(cs[i]);
        i += 1;
    }
    out
}

fn strips(c: char, set: &Option<Vec<char>>) -> bool {
    match set {
        Some(v) => v.contains(&c),
        None => c.is_whitespace(),
    }
}

fn round_half_even(x: f64) -> f64 {
    let d = x - x.trunc();
    if d == 0.5 || d == -0.5 {
        return (x / 2.0).round() * 2.0;
    }
    x.round()
}

fn slice_indices(len: i64, lo: Option<i64>, hi: Option<i64>, step: i64) -> Vec<usize> {
    let mut out = Vec::new();
    if step > 0 {
        let mut a = match lo {
            None => 0,
            Some(x) => if x < 0 { (x + len).max(0) } else { x.min(len) },
        };
        let e = match hi {
            None => len,
            Some(x) => if x < 0 { (x + len).max(0) } else { x.min(len) },
        };
        while a < e {
            out.push(a as usize);
            a += step;
        }
    } else if step < 0 {
        let mut a = match lo {
            None => len - 1,
            Some(x) => if x < 0 { (x + len).max(-1) } else { x.min(len - 1) },
        };
        let e = match hi {
            None => -1,
            Some(x) => if x < 0 { (x + len).max(-1) } else { x.min(len - 1) },
        };
        while a > e {
            out.push(a as usize);
            a += step;
        }
    }
    out
}

fn dunder_name(op: &str) -> &'static str {
    match op {
        "+" => "add",
        "-" => "sub",
        "*" => "mul",
        "/" => "truediv",
        "//" => "floordiv",
        "%" => "mod",
        "**" => "pow",
        "&" => "and",
        "|" => "or",
        "^" => "xor",
        "<<" => "lshift",
        _ => "rshift",
    }
}

pub struct Interp {
    globals: Env,
    builtins: HashMap<String, Value>,
    exc: HashMap<String, Rc<Class>>,
    depth: usize,
    cur_exc: Vec<Value>,
}

impl Interp {
    pub fn new() -> Interp {
        let globals = Rc::new(RefCell::new(Scope::new(None)));
        let mut it = Interp { globals, builtins: HashMap::new(), exc: HashMap::new(), depth: 0, cur_exc: Vec::new() };
        let names = [
            "print", "len", "range", "int", "float", "str", "bool", "abs", "min", "max", "sum", "list", "tuple",
            "dict", "sorted", "reversed", "enumerate", "zip", "map", "filter", "isinstance", "repr", "ord", "chr",
            "any", "all", "round", "divmod", "pow", "type", "hasattr", "getattr", "setattr", "callable", "hex",
            "bin", "object", "input",
        ];
        for n in names.iter() {
            it.builtins.insert(n.to_string(), Value::Builtin(Rc::new(n.to_string())));
        }
        it.add_exc("BaseException", "");
        it.add_exc("Exception", "BaseException");
        it.add_exc("ArithmeticError", "Exception");
        it.add_exc("ZeroDivisionError", "ArithmeticError");
        it.add_exc("OverflowError", "ArithmeticError");
        it.add_exc("LookupError", "Exception");
        it.add_exc("KeyError", "LookupError");
        it.add_exc("IndexError", "LookupError");
        it.add_exc("ValueError", "Exception");
        it.add_exc("TypeError", "Exception");
        it.add_exc("NameError", "Exception");
        it.add_exc("AttributeError", "Exception");
        it.add_exc("RuntimeError", "Exception");
        it.add_exc("RecursionError", "RuntimeError");
        it.add_exc("NotImplementedError", "RuntimeError");
        it.add_exc("AssertionError", "Exception");
        it.add_exc("StopIteration", "Exception");
        it.add_exc("ImportError", "Exception");
        it.add_exc("SyntaxError", "Exception");
        it
    }

    fn add_exc(&mut self, name: &str, base: &str) {
        let mut bases = Vec::new();
        if let Some(b) = self.exc.get(base) {
            bases.push(b.clone());
        }
        let c = Rc::new(Class { name: name.to_string(), bases, attrs: RefCell::new(HashMap::new()) });
        self.builtins.insert(name.to_string(), Value::Class(c.clone()));
        self.exc.insert(name.to_string(), c);
    }

    fn exc_class(&self, name: &str) -> Rc<Class> {
        match self.exc.get(name) {
            Some(c) => c.clone(),
            None => Rc::new(Class { name: name.to_string(), bases: Vec::new(), attrs: RefCell::new(HashMap::new()) }),
        }
    }

    fn err(&self, cls: &str, msg: &str) -> Value {
        self.err_val(cls, s(msg))
    }

    fn err_val(&self, cls: &str, arg: Value) -> Value {
        let mut attrs = HashMap::new();
        attrs.insert("args".to_string(), tuple(one(arg)));
        Value::Instance(Rc::new(Instance { class: self.exc_class(cls), attrs: RefCell::new(attrs) }))
    }

    // The last line of a traceback, such as `ValueError: bad input`.
    pub fn describe(&mut self, exc: &Value) -> String {
        let name = type_name(exc);
        let msg = match self.to_str(exc) {
            Ok(m) => m,
            Err(_) => String::new(),
        };
        if msg.is_empty() { name } else { format!("{}: {}", name, msg) }
    }

    pub fn run(&mut self, prog: &Vec<Stmt>) -> R<()> {
        let env = self.globals.clone();
        self.exec_block(prog, &env)?;
        Ok(())
    }

    fn lookup(&self, name: &str, env: &Env) -> Option<Value> {
        let is_global = env.borrow().globals.iter().any(|g| g.as_str() == name);
        let mut cur = if is_global { Some(self.globals.clone()) } else { Some(env.clone()) };
        while let Some(e) = cur {
            let next = {
                let sc = e.borrow();
                if let Some(v) = sc.vars.get(name) {
                    return Some(v.clone());
                }
                sc.parent.clone()
            };
            cur = next;
        }
        match self.builtins.get(name) {
            Some(v) => Some(v.clone()),
            None => None,
        }
    }

    fn set_var(&self, name: &str, v: Value, env: &Env) {
        let is_global = env.borrow().globals.iter().any(|g| g.as_str() == name);
        if is_global {
            self.globals.borrow_mut().vars.insert(name.to_string(), v);
            return;
        }
        let is_nonlocal = env.borrow().nonlocals.iter().any(|g| g.as_str() == name);
        if is_nonlocal {
            let mut cur = env.borrow().parent.clone();
            let mut found: Option<Env> = None;
            while let Some(e) = cur {
                if e.borrow().vars.contains_key(name) {
                    found = Some(e);
                    break;
                }
                let next = e.borrow().parent.clone();
                cur = next;
            }
            if let Some(e) = found {
                e.borrow_mut().vars.insert(name.to_string(), v);
                return;
            }
        }
        env.borrow_mut().vars.insert(name.to_string(), v);
    }

    fn exec_block(&mut self, body: &Vec<Stmt>, env: &Env) -> R<Flow> {
        for st in body.iter() {
            match self.exec(st, env)? {
                Flow::Next => {}
                other => return Ok(other),
            }
        }
        Ok(Flow::Next)
    }

    fn exec(&mut self, st: &Stmt, env: &Env) -> R<Flow> {
        match &st.kind {
            Kind::Expr(e) => {
                self.eval(e, env)?;
                Ok(Flow::Next)
            }
            Kind::Assign(targets, value) => {
                let v = self.eval(value, env)?;
                for t in targets.iter() {
                    self.assign(t, v.clone(), env)?;
                }
                Ok(Flow::Next)
            }
            Kind::Annotated(target, _, value) => {
                if let Some(value) = value {
                    let v = self.eval(value, env)?;
                    self.assign(target, v, env)?;
                }
                Ok(Flow::Next)
            }
            Kind::AugAssign(target, op, value) => {
                let cur = self.eval(target, env)?;
                let rhs = self.eval(value, env)?;
                if op.as_str() == "+" {
                    if let Value::List(l) = &cur {
                        let items = self.iterate(&rhs)?;
                        for x in items {
                            l.borrow_mut().push(x);
                        }
                        return Ok(Flow::Next);
                    }
                }
                let nv = self.binop(op, &cur, &rhs)?;
                self.assign(target, nv, env)?;
                Ok(Flow::Next)
            }
            Kind::If(cond, body, orelse) => {
                let c = self.eval(cond, env)?;
                if self.truthy(&c)? { self.exec_block(body, env) } else { self.exec_block(orelse, env) }
            }
            Kind::While(cond, body, orelse) => {
                loop {
                    let c = self.eval(cond, env)?;
                    if !self.truthy(&c)? {
                        break;
                    }
                    match self.exec_block(body, env)? {
                        Flow::Break => return Ok(Flow::Next),
                        Flow::Return(v) => return Ok(Flow::Return(v)),
                        _ => {}
                    }
                }
                self.exec_block(orelse, env)
            }
            Kind::For(target, iter, body, orelse) => {
                let it = self.eval(iter, env)?;
                if let Value::Range(a, b, step) = it {
                    let mut i = a;
                    while (step > 0 && i < b) || (step < 0 && i > b) {
                        self.assign(target, Value::Int(i), env)?;
                        match self.exec_block(body, env)? {
                            Flow::Break => return Ok(Flow::Next),
                            Flow::Return(v) => return Ok(Flow::Return(v)),
                            _ => {}
                        }
                        i += step;
                    }
                } else {
                    let items = self.iterate(&it)?;
                    for item in items {
                        self.assign(target, item, env)?;
                        match self.exec_block(body, env)? {
                            Flow::Break => return Ok(Flow::Next),
                            Flow::Return(v) => return Ok(Flow::Return(v)),
                            _ => {}
                        }
                    }
                }
                self.exec_block(orelse, env)
            }
            Kind::Def(def) => {
                let f = self.make_function(def, env)?;
                self.set_var(&def.name, f, env);
                Ok(Flow::Next)
            }
            Kind::Class(name, bases, body) => {
                let mut base_classes = Vec::new();
                for b in bases.iter() {
                    let v = self.eval(b, env)?;
                    match v {
                        Value::Class(c) => base_classes.push(c),
                        Value::Builtin(_) => {}
                        _ => return Err(self.err("TypeError", "bases must be classes")),
                    }
                }
                let mut sc = Scope::new(Some(env.clone()));
                sc.is_class = true;
                let cenv = Rc::new(RefCell::new(sc));
                self.exec_block(body, &cenv)?;
                let attrs = cenv.borrow().vars.clone();
                let cls = Rc::new(Class { name: name.clone(), bases: base_classes, attrs: RefCell::new(attrs) });
                for (_, v) in cls.attrs.borrow().iter() {
                    if let Value::Func(f) = v {
                        *f.owner.borrow_mut() = Some(cls.clone());
                    }
                }
                self.set_var(name, Value::Class(cls), env);
                Ok(Flow::Next)
            }
            Kind::Return(e) => {
                let v = match e {
                    Some(e) => self.eval(e, env)?,
                    None => Value::None,
                };
                Ok(Flow::Return(v))
            }
            Kind::Break => Ok(Flow::Break),
            Kind::Continue => Ok(Flow::Continue),
            Kind::Pass => Ok(Flow::Next),
            Kind::Global(names) => {
                for n in names.iter() {
                    env.borrow_mut().globals.push(n.clone());
                }
                Ok(Flow::Next)
            }
            Kind::Nonlocal(names) => {
                for n in names.iter() {
                    env.borrow_mut().nonlocals.push(n.clone());
                }
                Ok(Flow::Next)
            }
            Kind::Try(body, handlers, orelse, finally) => {
                let first = self.exec_block(body, env);
                let result = match first {
                    Err(exc) => {
                        let mut handled: Option<R<Flow>> = None;
                        for h in handlers.iter() {
                            let matches = match &h.typ {
                                None => true,
                                Some(e) => {
                                    let t = self.eval(e, env)?;
                                    self.isinstance(&exc, &t)
                                }
                            };
                            if matches {
                                if let Some(n) = &h.name {
                                    self.set_var(n, exc.clone(), env);
                                }
                                self.cur_exc.push(exc.clone());
                                let hr = self.exec_block(&h.body, env);
                                self.cur_exc.pop();
                                handled = Some(hr);
                                break;
                            }
                        }
                        match handled {
                            Some(x) => x,
                            None => Err(exc),
                        }
                    }
                    Ok(Flow::Next) => self.exec_block(orelse, env),
                    other => other,
                };
                match self.exec_block(finally, env)? {
                    Flow::Next => {}
                    other => return Ok(other),
                }
                result
            }
            Kind::Raise(e) => {
                let v = match e {
                    Some(e) => self.eval(e, env)?,
                    None => match self.cur_exc.last() {
                        Some(x) => x.clone(),
                        None => return Err(self.err("RuntimeError", "No active exception to reraise")),
                    },
                };
                match v {
                    Value::Class(c) => {
                        let inst = self.instantiate(&c, Vec::new(), Vec::new())?;
                        Err(inst)
                    }
                    Value::Instance(_) => Err(v),
                    _ => Err(self.err("TypeError", "exceptions must derive from BaseException")),
                }
            }
            Kind::Assert(cond, msg) => {
                let c = self.eval(cond, env)?;
                if self.truthy(&c)? {
                    return Ok(Flow::Next);
                }
                match msg {
                    Some(m) => {
                        let v = self.eval(m, env)?;
                        Err(self.err_val("AssertionError", v))
                    }
                    None => {
                        let c = self.exc_class("AssertionError");
                        Err(self.instantiate(&c, Vec::new(), Vec::new())?)
                    }
                }
            }
            Kind::Del(targets) => {
                for t in targets.iter() {
                    match t {
                        Expr::Name(n) => {
                            env.borrow_mut().vars.remove(n.as_str());
                        }
                        Expr::Index(obj, idx) => {
                            let o = self.eval(obj, env)?;
                            let i = self.eval(idx, env)?;
                            match &o {
                                Value::List(l) => {
                                    let len = l.borrow().len();
                                    let k = self.norm_index(&i, len, "list")?;
                                    l.borrow_mut().remove(k);
                                }
                                Value::Dict(d) => {
                                    let pos = dict_find(&d.borrow(), &i);
                                    match pos {
                                        Some(k) => {
                                            d.borrow_mut().remove(k);
                                        }
                                        None => return Err(self.err_val("KeyError", i.clone())),
                                    }
                                }
                                _ => return Err(self.err("TypeError", "object doesn't support item deletion")),
                            }
                        }
                        Expr::Attr(obj, name) => {
                            let o = self.eval(obj, env)?;
                            if let Value::Instance(inst) = &o {
                                inst.attrs.borrow_mut().remove(name.as_str());
                            }
                        }
                        _ => return Err(self.err("SyntaxError", "cannot delete this expression")),
                    }
                }
                Ok(Flow::Next)
            }
            Kind::Import(name) => {
                Err(self.err("ImportError", &format!("import is not supported by this interpreter: {}", name)))
            }
        }
    }

    fn make_function(&mut self, def: &Rc<FuncDef>, env: &Env) -> R<Value> {
        let mut defaults = Vec::new();
        for p in def.params.iter() {
            match &p.default {
                Some(e) => {
                    let v = self.eval(e, env)?;
                    defaults.push(Some(v));
                }
                None => defaults.push(None),
            }
        }
        // A class body is not an enclosing scope for its methods.
        let mut closure = env.clone();
        loop {
            let next = {
                let sc = closure.borrow();
                if sc.is_class { sc.parent.clone() } else { None }
            };
            match next {
                Some(p) => closure = p,
                None => break,
            }
        }
        Ok(Value::Func(Rc::new(Function { def: def.clone(), closure, defaults, owner: RefCell::new(None) })))
    }

    fn assign(&mut self, target: &Expr, value: Value, env: &Env) -> R<()> {
        match target {
            Expr::Name(n) => {
                self.set_var(n, value, env);
                Ok(())
            }
            Expr::Tuple(items) | Expr::List(items) => {
                let vals = self.iterate(&value)?;
                if vals.len() > items.len() {
                    return Err(self.err("ValueError", &format!("too many values to unpack (expected {})", items.len())));
                }
                if vals.len() < items.len() {
                    return Err(self.err(
                        "ValueError",
                        &format!("not enough values to unpack (expected {}, got {})", items.len(), vals.len()),
                    ));
                }
                let mut i = 0;
                for v in vals {
                    self.assign(&items[i], v, env)?;
                    i += 1;
                }
                Ok(())
            }
            Expr::Index(obj, idx) => {
                let o = self.eval(obj, env)?;
                let i = self.eval(idx, env)?;
                self.set_item(&o, i, value)
            }
            Expr::Attr(obj, name) => {
                let o = self.eval(obj, env)?;
                match &o {
                    Value::Instance(inst) => {
                        inst.attrs.borrow_mut().insert(name.clone(), value);
                        Ok(())
                    }
                    Value::Class(c) => {
                        c.attrs.borrow_mut().insert(name.clone(), value);
                        Ok(())
                    }
                    _ => Err(self.err(
                        "AttributeError",
                        &format!("'{}' object has no attribute '{}'", type_name(&o), name),
                    )),
                }
            }
            Expr::Slice(obj, lo, hi, _) => {
                let o = self.eval(obj, env)?;
                let lo_v = self.eval_opt(lo, env)?;
                let hi_v = self.eval_opt(hi, env)?;
                let items = self.iterate(&value)?;
                match &o {
                    Value::List(l) => {
                        let len = l.borrow().len() as i64;
                        let idx = slice_indices(len, lo_v, hi_v, 1);
                        let start = match lo_v {
                            None => 0,
                            Some(x) => if x < 0 { (x + len).max(0) } else { x.min(len) },
                        } as usize;
                        let old = l.borrow().clone();
                        let mut out = Vec::new();
                        let mut k = 0;
                        while k < start {
                            out.push(old[k].clone());
                            k += 1;
                        }
                        for x in items {
                            out.push(x);
                        }
                        k = start + idx.len();
                        while k < old.len() {
                            out.push(old[k].clone());
                            k += 1;
                        }
                        *l.borrow_mut() = out;
                        Ok(())
                    }
                    _ => Err(self.err("TypeError", "object does not support slice assignment")),
                }
            }
            _ => Err(self.err("SyntaxError", "cannot assign to this expression")),
        }
    }

    fn eval_opt(&mut self, e: &Option<Box<Expr>>, env: &Env) -> R<Option<i64>> {
        match e {
            None => Ok(None),
            Some(x) => {
                let v = self.eval(x, env)?;
                match v {
                    Value::None => Ok(None),
                    Value::Int(i) => Ok(Some(i)),
                    _ => Err(self.err("TypeError", "slice indices must be integers or None")),
                }
            }
        }
    }

    fn eval(&mut self, e: &Expr, env: &Env) -> R<Value> {
        match e {
            Expr::Int(v) => Ok(Value::Int(*v)),
            Expr::Float(v) => Ok(Value::Float(*v)),
            Expr::Str(st) => Ok(Value::Str(st.clone())),
            Expr::Bool(b) => Ok(Value::Bool(*b)),
            Expr::None => Ok(Value::None),
            Expr::Name(n) => match self.lookup(n, env) {
                Some(v) => Ok(v),
                None => Err(self.err("NameError", &format!("name '{}' is not defined", n))),
            },
            Expr::List(items) => {
                let mut out = Vec::new();
                for x in items.iter() {
                    out.push(self.eval(x, env)?);
                }
                Ok(list(out))
            }
            Expr::Tuple(items) => {
                let mut out = Vec::new();
                for x in items.iter() {
                    out.push(self.eval(x, env)?);
                }
                Ok(tuple(out))
            }
            Expr::Dict(pairs) => {
                let mut d = Vec::new();
                for (k, v) in pairs.iter() {
                    let kv = self.eval(k, env)?;
                    let vv = self.eval(v, env)?;
                    dict_set(&mut d, kv, vv);
                }
                Ok(Value::Dict(Rc::new(RefCell::new(d))))
            }
            Expr::FStr(parts) => {
                let mut out = String::new();
                for p in parts.iter() {
                    match p {
                        FPart::Lit(t) => out.push_str(t),
                        FPart::Expr(x, conv, spec) => {
                            let v = self.eval(x, env)?;
                            let text = if !spec.is_empty() {
                                self.format_value(&v, spec)?
                            } else if *conv == 'r' {
                                self.repr(&v)?
                            } else {
                                self.to_str(&v)?
                            };
                            out.push_str(&text);
                        }
                    }
                }
                Ok(sv(out))
            }
            Expr::BinOp(a, op, b) => {
                let x = self.eval(a, env)?;
                let y = self.eval(b, env)?;
                self.binop(op, &x, &y)
            }
            Expr::Unary(op, a) => {
                let x = self.eval(a, env)?;
                if op.as_str() == "+" {
                    return Ok(x);
                }
                if op.as_str() == "~" {
                    return match int_of(&x) {
                        Some(i) => Ok(Value::Int(!i)),
                        None => Err(self.err("TypeError", "bad operand type for unary ~")),
                    };
                }
                match &x {
                    Value::Int(i) => Ok(Value::Int(i.wrapping_neg())),
                    Value::Float(f) => Ok(Value::Float(-*f)),
                    Value::Bool(b) => Ok(Value::Int(if *b { -1 } else { 0 })),
                    Value::Instance(_) => match self.find_method(&x, "__neg__") {
                        Some(m) => self.call(&m, Vec::new(), Vec::new()),
                        None => Err(self.err("TypeError", "bad operand type for unary -")),
                    },
                    _ => Err(self.err("TypeError", &format!("bad operand type for unary -: '{}'", type_name(&x)))),
                }
            }
            Expr::Not(a) => {
                let x = self.eval(a, env)?;
                Ok(Value::Bool(!self.truthy(&x)?))
            }
            Expr::And(a, b) => {
                let x = self.eval(a, env)?;
                if !self.truthy(&x)? {
                    return Ok(x);
                }
                self.eval(b, env)
            }
            Expr::Or(a, b) => {
                let x = self.eval(a, env)?;
                if self.truthy(&x)? {
                    return Ok(x);
                }
                self.eval(b, env)
            }
            Expr::Compare(first, rest) => {
                let mut left = self.eval(first, env)?;
                for (op, rhs) in rest.iter() {
                    let right = self.eval(rhs, env)?;
                    if !self.compare(op, &left, &right)? {
                        return Ok(Value::Bool(false));
                    }
                    left = right;
                }
                Ok(Value::Bool(true))
            }
            Expr::IfExp(c, a, b) => {
                let cv = self.eval(c, env)?;
                if self.truthy(&cv)? { self.eval(a, env) } else { self.eval(b, env) }
            }
            Expr::Lambda(def) => self.make_function(def, env),
            Expr::Attr(obj, name) => {
                let o = self.eval(obj, env)?;
                self.get_attr(&o, name)
            }
            Expr::Index(obj, idx) => {
                let o = self.eval(obj, env)?;
                let i = self.eval(idx, env)?;
                self.get_item(&o, &i)
            }
            Expr::Slice(obj, lo, hi, step) => {
                let o = self.eval(obj, env)?;
                let lo_v = self.eval_opt(lo, env)?;
                let hi_v = self.eval_opt(hi, env)?;
                let st = match self.eval_opt(step, env)? {
                    Some(x) => x,
                    None => 1,
                };
                if st == 0 {
                    return Err(self.err("ValueError", "slice step cannot be zero"));
                }
                match &o {
                    Value::List(l) => {
                        let src = l.borrow();
                        let idx = slice_indices(src.len() as i64, lo_v, hi_v, st);
                        let mut out = Vec::new();
                        for i in idx {
                            out.push(src[i].clone());
                        }
                        Ok(list(out))
                    }
                    Value::Tuple(t) => {
                        let idx = slice_indices(t.len() as i64, lo_v, hi_v, st);
                        let mut out = Vec::new();
                        for i in idx {
                            out.push(t[i].clone());
                        }
                        Ok(tuple(out))
                    }
                    Value::Str(text) => {
                        let cs: Vec<char> = text.chars().collect();
                        let idx = slice_indices(cs.len() as i64, lo_v, hi_v, st);
                        let mut out = String::new();
                        for i in idx {
                            out.push(cs[i]);
                        }
                        Ok(sv(out))
                    }
                    _ => Err(self.err("TypeError", &format!("'{}' object is not subscriptable", type_name(&o)))),
                }
            }
            Expr::Call(f, args, kwargs) => self.eval_call(f, args, kwargs, env),
            Expr::ListComp(elt, comps) => {
                let cenv = Rc::new(RefCell::new(Scope::new(Some(env.clone()))));
                let mut out = Vec::new();
                let mut pairs = Vec::new();
                self.comp_run(elt, None, comps, 0, &cenv, &mut out, &mut pairs)?;
                Ok(list(out))
            }
            Expr::DictComp(k, v, comps) => {
                let cenv = Rc::new(RefCell::new(Scope::new(Some(env.clone()))));
                let mut out = Vec::new();
                let mut pairs = Vec::new();
                self.comp_run(k, Some(v), comps, 0, &cenv, &mut out, &mut pairs)?;
                let mut d = Vec::new();
                for (a, b) in pairs {
                    dict_set(&mut d, a, b);
                }
                Ok(Value::Dict(Rc::new(RefCell::new(d))))
            }
            Expr::Star(_) => Err(self.err("SyntaxError", "can't use starred expression here")),
        }
    }

    fn comp_run(
        &mut self,
        elt: &Expr,
        val: Option<&Box<Expr>>,
        comps: &Vec<Comp>,
        i: usize,
        env: &Env,
        out: &mut Vec<Value>,
        pairs: &mut Vec<(Value, Value)>,
    ) -> R<()> {
        if i == comps.len() {
            let k = self.eval(elt, env)?;
            match val {
                Some(ve) => {
                    let v = self.eval(ve, env)?;
                    pairs.push((k, v));
                }
                None => out.push(k),
            }
            return Ok(());
        }
        let c = &comps[i];
        let it = self.eval(&c.iter, env)?;
        let items = self.iterate(&it)?;
        for item in items {
            self.assign(&c.target, item, env)?;
            let mut ok = true;
            for cond in c.ifs.iter() {
                let v = self.eval(cond, env)?;
                if !self.truthy(&v)? {
                    ok = false;
                    break;
                }
            }
            if ok {
                self.comp_run(elt, val, comps, i + 1, env, out, pairs)?;
            }
        }
        Ok(())
    }

    fn eval_call(&mut self, f: &Expr, args: &Vec<Expr>, kwargs: &Vec<(String, Expr)>, env: &Env) -> R<Value> {
        if let Expr::Name(n) = f {
            if n.as_str() == "super" && args.is_empty() {
                let cls = self.lookup("__class__", env);
                let me = self.lookup("__self__", env);
                if let Some(Value::Class(c)) = cls {
                    if let Some(m) = me {
                        return Ok(Value::Super(Rc::new((c, m))));
                    }
                }
                return Err(self.err("RuntimeError", "super(): no arguments"));
            }
        }
        let callee = self.eval(f, env)?;
        let mut av = Vec::new();
        for a in args.iter() {
            if let Expr::Star(inner) = a {
                let v = self.eval(inner, env)?;
                let items = self.iterate(&v)?;
                for x in items {
                    av.push(x);
                }
            } else {
                av.push(self.eval(a, env)?);
            }
        }
        let mut kv = Vec::new();
        for (k, e) in kwargs.iter() {
            let v = self.eval(e, env)?;
            if k.as_str() == "**" {
                if let Value::Dict(d) = &v {
                    for (dk, dv) in d.borrow().iter() {
                        if let Value::Str(name) = dk {
                            kv.push(((**name).clone(), dv.clone()));
                        }
                    }
                }
            } else {
                kv.push((k.clone(), v));
            }
        }
        self.call(&callee, av, kv)
    }

    pub fn call(&mut self, f: &Value, args: Vec<Value>, kwargs: Vec<(String, Value)>) -> R<Value> {
        match f {
            Value::Func(func) => self.call_function(func, args, kwargs),
            Value::Bound(b) => {
                let mut a = Vec::new();
                a.push(b.0.clone());
                for x in args {
                    a.push(x);
                }
                self.call(&b.1, a, kwargs)
            }
            Value::Builtin(name) => self.call_builtin(name.as_str(), args, kwargs),
            Value::Method(m) => self.call_method(&m.0, m.1.as_str(), args, kwargs),
            Value::Class(c) => self.instantiate(c, args, kwargs),
            Value::Instance(_) => match self.find_method(f, "__call__") {
                Some(m) => self.call(&m, args, kwargs),
                None => Err(self.err("TypeError", &format!("'{}' object is not callable", type_name(f)))),
            },
            _ => Err(self.err("TypeError", &format!("'{}' object is not callable", type_name(f)))),
        }
    }

    fn call_function(&mut self, f: &Rc<Function>, args: Vec<Value>, kwargs: Vec<(String, Value)>) -> R<Value> {
        if self.depth >= 1000 {
            return Err(self.err("RecursionError", "maximum recursion depth exceeded"));
        }
        let def = f.def.clone();
        let np = def.params.len();
        let mut slots: Vec<Option<Value>> = Vec::new();
        let mut j = 0;
        while j < np {
            slots.push(None);
            j += 1;
        }
        let mut extra: Vec<Value> = Vec::new();
        let mut i = 0;
        let given = args.len();
        for a in args {
            if i < np {
                slots[i] = Some(a);
            } else {
                extra.push(a);
            }
            i += 1;
        }
        let mut extra_kw: Vec<(Value, Value)> = Vec::new();
        for (k, v) in kwargs {
            let mut idx: Option<usize> = None;
            let mut j = 0;
            while j < np {
                if def.params[j].name == k {
                    idx = Some(j);
                    break;
                }
                j += 1;
            }
            match idx {
                Some(j) => {
                    if slots[j].is_some() {
                        return Err(self.err(
                            "TypeError",
                            &format!("{}() got multiple values for argument '{}'", def.name, k),
                        ));
                    }
                    slots[j] = Some(v);
                }
                None => {
                    if def.kwarg.is_none() {
                        return Err(self.err(
                            "TypeError",
                            &format!("{}() got an unexpected keyword argument '{}'", def.name, k),
                        ));
                    }
                    extra_kw.push((sv(k), v));
                }
            }
        }
        let mut scope = Scope::new(Some(f.closure.clone()));
        let mut first: Option<Value> = None;
        let mut j = 0;
        while j < np {
            let v = match slots[j].take() {
                Some(v) => v,
                None => match &f.defaults[j] {
                    Some(d) => d.clone(),
                    None => {
                        return Err(self.err(
                            "TypeError",
                            &format!(
                                "{}() missing 1 required positional argument: '{}'",
                                def.name, def.params[j].name
                            ),
                        ))
                    }
                },
            };
            if j == 0 {
                first = Some(v.clone());
            }
            scope.vars.insert(def.params[j].name.clone(), v);
            j += 1;
        }
        match &def.vararg {
            Some(name) => {
                scope.vars.insert(name.clone(), tuple(extra));
            }
            None => {
                if !extra.is_empty() {
                    return Err(self.err(
                        "TypeError",
                        &format!("{}() takes {} positional arguments but {} were given", def.name, np, given),
                    ));
                }
            }
        }
        if let Some(name) = &def.kwarg {
            scope.vars.insert(name.clone(), Value::Dict(Rc::new(RefCell::new(extra_kw))));
        }
        let owner = f.owner.borrow().clone();
        if let Some(cls) = owner {
            scope.vars.insert("__class__".to_string(), Value::Class(cls));
            if let Some(me) = first {
                scope.vars.insert("__self__".to_string(), me);
            }
        }
        let env = Rc::new(RefCell::new(scope));
        self.depth += 1;
        let r = self.exec_block(&def.body, &env);
        self.depth -= 1;
        match r? {
            Flow::Return(v) => Ok(v),
            _ => Ok(Value::None),
        }
    }

    fn is_exception_class(&self, cls: &Rc<Class>) -> bool {
        let base = self.exc_class("BaseException");
        is_subclass(cls, &base)
    }

    fn instantiate(&mut self, cls: &Rc<Class>, args: Vec<Value>, kwargs: Vec<(String, Value)>) -> R<Value> {
        let inst = Rc::new(Instance { class: cls.clone(), attrs: RefCell::new(HashMap::new()) });
        let obj = Value::Instance(inst.clone());
        let is_exc = self.is_exception_class(cls);
        if is_exc {
            inst.attrs.borrow_mut().insert("args".to_string(), tuple(args.clone()));
        }
        match find_in_class(cls, "__init__") {
            Some(init) => {
                let mut a = Vec::new();
                a.push(obj.clone());
                for x in args {
                    a.push(x);
                }
                self.call(&init, a, kwargs)?;
            }
            None => {
                if !is_exc && (!args.is_empty() || !kwargs.is_empty()) {
                    return Err(self.err("TypeError", &format!("{}() takes no arguments", cls.name)));
                }
            }
        }
        Ok(obj)
    }

    fn find_method(&self, obj: &Value, name: &str) -> Option<Value> {
        if let Value::Instance(inst) = obj {
            if let Some(v) = find_in_class(&inst.class, name) {
                if matches!(v, Value::Func(_)) {
                    return Some(Value::Bound(Rc::new((obj.clone(), v))));
                }
                return Some(v);
            }
        }
        None
    }

    fn get_attr(&mut self, obj: &Value, name: &str) -> R<Value> {
        match obj {
            Value::Instance(inst) => {
                if let Some(v) = inst_attr(inst, name) {
                    return Ok(v);
                }
                if let Some(m) = self.find_method(obj, name) {
                    return Ok(m);
                }
                if name == "__class__" {
                    return Ok(Value::Class(inst.class.clone()));
                }
                Err(self.err(
                    "AttributeError",
                    &format!("'{}' object has no attribute '{}'", inst.class.name, name),
                ))
            }
            Value::Class(c) => {
                if name == "__name__" {
                    return Ok(s(&c.name));
                }
                match find_in_class(c, name) {
                    Some(v) => Ok(v),
                    None => Err(self.err(
                        "AttributeError",
                        &format!("type object '{}' has no attribute '{}'", c.name, name),
                    )),
                }
            }
            Value::Super(sp) => {
                for b in sp.0.bases.iter() {
                    if let Some(v) = find_in_class(b, name) {
                        if matches!(v, Value::Func(_)) {
                            return Ok(Value::Bound(Rc::new((sp.1.clone(), v))));
                        }
                        return Ok(v);
                    }
                }
                if name == "__init__" {
                    return Ok(Value::Method(Rc::new((sp.1.clone(), "__exc_init__".to_string()))));
                }
                Err(self.err("AttributeError", &format!("'super' object has no attribute '{}'", name)))
            }
            Value::Builtin(n) => {
                if name == "__name__" {
                    return Ok(Value::Str(n.clone()));
                }
                Err(self.err("AttributeError", &format!("no attribute '{}'", name)))
            }
            Value::Func(f) => {
                if name == "__name__" {
                    return Ok(s(&f.def.name));
                }
                Err(self.err("AttributeError", &format!("'function' object has no attribute '{}'", name)))
            }
            Value::Str(_) | Value::List(_) | Value::Dict(_) | Value::Tuple(_) => {
                Ok(Value::Method(Rc::new((obj.clone(), name.to_string()))))
            }
            _ => Err(self.err(
                "AttributeError",
                &format!("'{}' object has no attribute '{}'", type_name(obj), name),
            )),
        }
    }

    fn norm_index(&self, idx: &Value, len: usize, what: &str) -> R<usize> {
        let i = match int_of(idx) {
            Some(i) => i,
            None => {
                return Err(self.err(
                    "TypeError",
                    &format!("{} indices must be integers, not {}", what, type_name(idx)),
                ))
            }
        };
        let n = len as i64;
        let j = if i < 0 { i + n } else { i };
        if j < 0 || j >= n {
            return Err(self.err("IndexError", &format!("{} index out of range", what)));
        }
        Ok(j as usize)
    }

    fn get_item(&mut self, o: &Value, idx: &Value) -> R<Value> {
        match o {
            Value::List(l) => {
                let src = l.borrow();
                let i = self.norm_index(idx, src.len(), "list")?;
                Ok(src[i].clone())
            }
            Value::Tuple(t) => {
                let i = self.norm_index(idx, t.len(), "tuple")?;
                Ok(t[i].clone())
            }
            Value::Str(text) => {
                let cs: Vec<char> = text.chars().collect();
                let i = self.norm_index(idx, cs.len(), "string")?;
                Ok(sv(cs[i].to_string()))
            }
            Value::Dict(d) => {
                let src = d.borrow();
                match dict_find(&src, idx) {
                    Some(i) => Ok(src[i].1.clone()),
                    None => Err(self.err_val("KeyError", idx.clone())),
                }
            }
            Value::Range(a, b, st) => {
                let n = range_len(*a, *b, *st) as usize;
                let i = self.norm_index(idx, n, "range object")?;
                Ok(Value::Int(*a + (i as i64) * *st))
            }
            Value::Instance(_) => match self.find_method(o, "__getitem__") {
                Some(m) => self.call(&m, one(idx.clone()), Vec::new()),
                None => Err(self.err("TypeError", &format!("'{}' object is not subscriptable", type_name(o)))),
            },
            _ => Err(self.err("TypeError", &format!("'{}' object is not subscriptable", type_name(o)))),
        }
    }

    fn set_item(&mut self, o: &Value, idx: Value, value: Value) -> R<()> {
        match o {
            Value::List(l) => {
                let len = l.borrow().len();
                let i = match self.norm_index(&idx, len, "list assignment") {
                    Ok(i) => i,
                    Err(e) => return Err(e),
                };
                l.borrow_mut()[i] = value;
                Ok(())
            }
            Value::Dict(d) => {
                dict_set(&mut d.borrow_mut(), idx, value);
                Ok(())
            }
            Value::Instance(_) => match self.find_method(o, "__setitem__") {
                Some(m) => {
                    let mut a = Vec::new();
                    a.push(idx);
                    a.push(value);
                    self.call(&m, a, Vec::new())?;
                    Ok(())
                }
                None => Err(self.err("TypeError", "object does not support item assignment")),
            },
            _ => Err(self.err(
                "TypeError",
                &format!("'{}' object does not support item assignment", type_name(o)),
            )),
        }
    }

    fn iterate(&mut self, v: &Value) -> R<Vec<Value>> {
        match v {
            Value::List(l) => Ok(l.borrow().clone()),
            Value::Tuple(t) => Ok((**t).clone()),
            Value::Str(text) => {
                let mut out = Vec::new();
                for c in text.chars() {
                    out.push(sv(c.to_string()));
                }
                Ok(out)
            }
            Value::Dict(d) => {
                let mut out = Vec::new();
                for (k, _) in d.borrow().iter() {
                    out.push(k.clone());
                }
                Ok(out)
            }
            Value::Range(a, b, st) => {
                let mut out = Vec::new();
                let mut i = *a;
                while (*st > 0 && i < *b) || (*st < 0 && i > *b) {
                    out.push(Value::Int(i));
                    i += *st;
                }
                Ok(out)
            }
            Value::Instance(_) => {
                let mut out = Vec::new();
                if let Some(m) = self.find_method(v, "__iter__") {
                    let it = self.call(&m, Vec::new(), Vec::new())?;
                    let stop = self.exc_class("StopIteration");
                    loop {
                        let next = match self.find_method(&it, "__next__") {
                            Some(n) => n,
                            None => return Err(self.err("TypeError", "iter() returned non-iterator")),
                        };
                        match self.call(&next, Vec::new(), Vec::new()) {
                            Ok(x) => out.push(x),
                            Err(e) => {
                                if self.isinstance(&e, &Value::Class(stop.clone())) {
                                    break;
                                }
                                return Err(e);
                            }
                        }
                    }
                    return Ok(out);
                }
                if let Some(m) = self.find_method(v, "__getitem__") {
                    let stop = self.exc_class("IndexError");
                    let mut i = 0;
                    loop {
                        match self.call(&m, one(Value::Int(i)), Vec::new()) {
                            Ok(x) => out.push(x),
                            Err(e) => {
                                if self.isinstance(&e, &Value::Class(stop.clone())) {
                                    break;
                                }
                                return Err(e);
                            }
                        }
                        i += 1;
                    }
                    return Ok(out);
                }
                Err(self.err("TypeError", &format!("'{}' object is not iterable", type_name(v))))
            }
            _ => Err(self.err("TypeError", &format!("'{}' object is not iterable", type_name(v)))),
        }
    }

    fn truthy(&mut self, v: &Value) -> R<bool> {
        match v {
            Value::None => Ok(false),
            Value::Bool(b) => Ok(*b),
            Value::Int(i) => Ok(*i != 0),
            Value::Float(f) => Ok(*f != 0.0),
            Value::Str(text) => Ok(!text.is_empty()),
            Value::List(l) => Ok(!l.borrow().is_empty()),
            Value::Tuple(t) => Ok(!t.is_empty()),
            Value::Dict(d) => Ok(!d.borrow().is_empty()),
            Value::Range(a, b, st) => Ok(range_len(*a, *b, *st) > 0),
            Value::Instance(_) => {
                if let Some(m) = self.find_method(v, "__bool__") {
                    let r = self.call(&m, Vec::new(), Vec::new())?;
                    return self.truthy(&r);
                }
                if let Some(m) = self.find_method(v, "__len__") {
                    let r = self.call(&m, Vec::new(), Vec::new())?;
                    return self.truthy(&r);
                }
                Ok(true)
            }
            _ => Ok(true),
        }
    }

    fn eq(&mut self, a: &Value, b: &Value) -> R<bool> {
        if let Value::Instance(_) = a {
            if let Some(m) = self.find_method(a, "__eq__") {
                let r = self.call(&m, one(b.clone()), Vec::new())?;
                return self.truthy(&r);
            }
        }
        Ok(veq(a, b))
    }

    fn cmp_values(&self, a: &Value, b: &Value, op: &str) -> R<i32> {
        match (a, b) {
            (Value::Int(x), Value::Int(y)) => Ok(if x < y { -1 } else if x > y { 1 } else { 0 }),
            (Value::Str(x), Value::Str(y)) => Ok(if **x < **y { -1 } else if **x > **y { 1 } else { 0 }),
            (Value::List(x), Value::List(y)) => {
                let p = x.borrow();
                let q = y.borrow();
                self.cmp_seq(&p, &q, op)
            }
            (Value::Tuple(x), Value::Tuple(y)) => self.cmp_seq(x, y, op),
            _ => match (num_of(a), num_of(b)) {
                (Some(x), Some(y)) => Ok(if x < y { -1 } else if x > y { 1 } else { 0 }),
                _ => Err(self.err(
                    "TypeError",
                    &format!(
                        "'{}' not supported between instances of '{}' and '{}'",
                        op,
                        type_name(a),
                        type_name(b)
                    ),
                )),
            },
        }
    }

    fn cmp_seq(&self, x: &Vec<Value>, y: &Vec<Value>, op: &str) -> R<i32> {
        let mut i = 0;
        while i < x.len() && i < y.len() {
            if !veq(&x[i], &y[i]) {
                return self.cmp_values(&x[i], &y[i], op);
            }
            i += 1;
        }
        Ok(if x.len() < y.len() { -1 } else if x.len() > y.len() { 1 } else { 0 })
    }

    fn compare(&mut self, op: &str, a: &Value, b: &Value) -> R<bool> {
        match op {
            "==" => self.eq(a, b),
            "!=" => Ok(!self.eq(a, b)?),
            "in" => self.contains(b, a),
            "not in" => Ok(!self.contains(b, a)?),
            "is" => Ok(is_same(a, b)),
            "is not" => Ok(!is_same(a, b)),
            _ => {
                if let Value::Instance(_) = a {
                    let name = match op {
                        "<" => "__lt__",
                        ">" => "__gt__",
                        "<=" => "__le__",
                        _ => "__ge__",
                    };
                    if let Some(m) = self.find_method(a, name) {
                        let r = self.call(&m, one(b.clone()), Vec::new())?;
                        return self.truthy(&r);
                    }
                }
                if let Value::Instance(_) = b {
                    let name = match op {
                        "<" => "__gt__",
                        ">" => "__lt__",
                        "<=" => "__ge__",
                        _ => "__le__",
                    };
                    if let Some(m) = self.find_method(b, name) {
                        let r = self.call(&m, one(a.clone()), Vec::new())?;
                        return self.truthy(&r);
                    }
                }
                let ord = self.cmp_values(a, b, op)?;
                Ok(match op {
                    "<" => ord < 0,
                    ">" => ord > 0,
                    "<=" => ord <= 0,
                    _ => ord >= 0,
                })
            }
        }
    }

    fn contains(&mut self, c: &Value, item: &Value) -> R<bool> {
        match c {
            Value::Str(text) => match item {
                Value::Str(t) => Ok(text.contains(t.as_str())),
                _ => Err(self.err("TypeError", "'in <string>' requires string as left operand")),
            },
            Value::Dict(d) => Ok(dict_find(&d.borrow(), item).is_some()),
            _ => {
                if let Some(m) = self.find_method(c, "__contains__") {
                    let r = self.call(&m, one(item.clone()), Vec::new())?;
                    return self.truthy(&r);
                }
                let items = self.iterate(c)?;
                for x in items.iter() {
                    if self.eq(x, item)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
        }
    }

    fn int_op(&self, op: &str, x: i64, y: i64) -> R<Value> {
        let r = match op {
            "+" => x.checked_add(y),
            "-" => x.checked_sub(y),
            "*" => x.checked_mul(y),
            "/" => {
                if y == 0 {
                    return Err(self.err("ZeroDivisionError", "division by zero"));
                }
                return Ok(Value::Float(x as f64 / y as f64));
            }
            "//" => {
                if y == 0 {
                    return Err(self.err("ZeroDivisionError", "integer division or modulo by zero"));
                }
                let q = x.wrapping_div(y);
                let rem = x.wrapping_rem(y);
                Some(if rem != 0 && ((rem < 0) != (y < 0)) { q - 1 } else { q })
            }
            "%" => {
                if y == 0 {
                    return Err(self.err("ZeroDivisionError", "integer modulo by zero"));
                }
                let rem = x.wrapping_rem(y);
                Some(if rem != 0 && ((rem < 0) != (y < 0)) { rem + y } else { rem })
            }
            "**" => {
                if y < 0 {
                    return Ok(Value::Float((x as f64).powf(y as f64)));
                }
                ipow(x, y)
            }
            "<<" => {
                if y < 0 || y >= 63 {
                    None
                } else {
                    Some(x << y)
                }
            }
            ">>" => Some(x >> (if y > 63 { 63 } else if y < 0 { 0 } else { y })),
            "&" => Some(x & y),
            "|" => Some(x | y),
            "^" => Some(x ^ y),
            _ => return Err(self.err("TypeError", &format!("unsupported operand type(s) for {}", op))),
        };
        match r {
            Some(v) => Ok(Value::Int(v)),
            None => Err(self.err("OverflowError", "integer overflow: this interpreter has 64-bit integers")),
        }
    }

    fn float_op(&self, op: &str, x: f64, y: f64) -> R<Value> {
        if y == 0.0 && (op == "/" || op == "//" || op == "%") {
            return Err(self.err("ZeroDivisionError", "float division by zero"));
        }
        let r = match op {
            "+" => x + y,
            "-" => x - y,
            "*" => x * y,
            "/" => x / y,
            "//" => {
                let rem = x % y;
                let mut div = (x - rem) / y;
                if rem != 0.0 && ((rem < 0.0) != (y < 0.0)) {
                    div -= 1.0;
                }
                let whole = div.floor();
                if div - whole > 0.5 { whole + 1.0 } else { whole }
            }
            "%" => {
                let rem = x % y;
                if rem != 0.0 && ((rem < 0.0) != (y < 0.0)) { rem + y } else { rem }
            }
            "**" => x.powf(y),
            _ => return Err(self.err("TypeError", &format!("unsupported operand type(s) for {}: 'float'", op))),
        };
        Ok(Value::Float(r))
    }

    fn repeat(&self, items: &Vec<Value>, n: i64) -> Vec<Value> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < n {
            for x in items.iter() {
                out.push(x.clone());
            }
            i += 1;
        }
        out
    }

    fn binop(&mut self, op: &str, a: &Value, b: &Value) -> R<Value> {
        match (a, b) {
            (Value::Int(x), Value::Int(y)) => return self.int_op(op, *x, *y),
            (Value::Str(x), Value::Str(y)) if op == "+" => {
                let mut r = String::new();
                r.push_str(x);
                r.push_str(y);
                return Ok(sv(r));
            }
            (Value::Str(x), Value::Int(n)) if op == "*" => {
                let mut r = String::new();
                let mut i = 0;
                while i < *n {
                    r.push_str(x);
                    i += 1;
                }
                return Ok(sv(r));
            }
            (Value::Int(_), Value::Str(_)) if op == "*" => return self.binop(op, b, a),
            (Value::List(x), Value::List(y)) if op == "+" => {
                let mut r = x.borrow().clone();
                for v in y.borrow().iter() {
                    r.push(v.clone());
                }
                return Ok(list(r));
            }
            (Value::Tuple(x), Value::Tuple(y)) if op == "+" => {
                let mut r = (**x).clone();
                for v in y.iter() {
                    r.push(v.clone());
                }
                return Ok(tuple(r));
            }
            (Value::List(x), Value::Int(n)) if op == "*" => {
                let src = x.borrow().clone();
                return Ok(list(self.repeat(&src, *n)));
            }
            (Value::Int(_), Value::List(_)) if op == "*" => return self.binop(op, b, a),
            (Value::Tuple(x), Value::Int(n)) if op == "*" => return Ok(tuple(self.repeat(x, *n))),
            (Value::Instance(_), _) => {
                let name = format!("__{}__", dunder_name(op));
                if let Some(m) = self.find_method(a, &name) {
                    return self.call(&m, one(b.clone()), Vec::new());
                }
            }
            _ => {}
        }
        if let Value::Instance(_) = b {
            let name = format!("__r{}__", dunder_name(op));
            if let Some(m) = self.find_method(b, &name) {
                return self.call(&m, one(a.clone()), Vec::new());
            }
        }
        if let (Some(i), Some(j)) = (int_of(a), int_of(b)) {
            return self.int_op(op, i, j);
        }
        if let (Some(x), Some(y)) = (num_of(a), num_of(b)) {
            return self.float_op(op, x, y);
        }
        Err(self.err(
            "TypeError",
            &format!("unsupported operand type(s) for {}: '{}' and '{}'", op, type_name(a), type_name(b)),
        ))
    }

    pub fn to_str(&mut self, v: &Value) -> R<String> {
        match v {
            Value::Str(text) => Ok((**text).clone()),
            Value::Instance(inst) => {
                if let Some(m) = self.find_method(v, "__str__") {
                    let r = self.call(&m, Vec::new(), Vec::new())?;
                    return self.to_str(&r);
                }
                if let Some(m) = self.find_method(v, "__repr__") {
                    let r = self.call(&m, Vec::new(), Vec::new())?;
                    return self.to_str(&r);
                }
                if self.is_exception_class(&inst.class) {
                    if let Some(Value::Tuple(t)) = inst_attr(inst, "args") {
                        if t.len() == 0 {
                            return Ok(String::new());
                        }
                        if t.len() == 1 {
                            let key = self.exc_class("KeyError");
                            if is_subclass(&inst.class, &key) {
                                return self.repr(&t[0]);
                            }
                            return self.to_str(&t[0]);
                        }
                        return self.repr(&Value::Tuple(t.clone()));
                    }
                    return Ok(String::new());
                }
                Ok(format!("<__main__.{} object>", inst.class.name))
            }
            _ => self.repr(v),
        }
    }

    fn join_repr(&mut self, items: &Vec<Value>, out: &mut String) -> R<()> {
        let mut first = true;
        for x in items.iter() {
            if !first {
                out.push_str(", ");
            }
            first = false;
            let t = self.repr(x)?;
            out.push_str(&t);
        }
        Ok(())
    }

    pub fn repr(&mut self, v: &Value) -> R<String> {
        match v {
            Value::None => Ok("None".to_string()),
            Value::Bool(b) => Ok(if *b { "True".to_string() } else { "False".to_string() }),
            Value::Int(i) => Ok(i.to_string()),
            Value::Float(f) => Ok(fmt_float(*f)),
            Value::Str(text) => Ok(str_repr(text)),
            Value::List(l) => {
                let items = l.borrow().clone();
                let mut out = String::from("[");
                self.join_repr(&items, &mut out)?;
                out.push(']');
                Ok(out)
            }
            Value::Tuple(t) => {
                let mut out = String::from("(");
                self.join_repr(t, &mut out)?;
                if t.len() == 1 {
                    out.push(',');
                }
                out.push(')');
                Ok(out)
            }
            Value::Dict(d) => {
                let items = d.borrow().clone();
                let mut out = String::from("{");
                let mut first = true;
                for (k, val) in items.iter() {
                    if !first {
                        out.push_str(", ");
                    }
                    first = false;
                    let ks = self.repr(k)?;
                    out.push_str(&ks);
                    out.push_str(": ");
                    let vs = self.repr(val)?;
                    out.push_str(&vs);
                }
                out.push('}');
                Ok(out)
            }
            Value::Range(a, b, st) => {
                Ok(if *st == 1 { format!("range({}, {})", a, b) } else { format!("range({}, {}, {})", a, b, st) })
            }
            Value::Func(f) => Ok(format!("<function {}>", f.def.name)),
            Value::Builtin(n) => Ok(if is_type_name(n) {
                format!("<class '{}'>", n)
            } else {
                format!("<built-in function {}>", n)
            }),
            Value::Bound(_) | Value::Method(_) => Ok("<bound method>".to_string()),
            Value::Class(c) => Ok(if self.is_exception_class(c) && self.exc.contains_key(c.name.as_str()) {
                format!("<class '{}'>", c.name)
            } else {
                format!("<class '__main__.{}'>", c.name)
            }),
            Value::Super(_) => Ok("<super>".to_string()),
            Value::Instance(inst) => {
                if let Some(m) = self.find_method(v, "__repr__") {
                    let r = self.call(&m, Vec::new(), Vec::new())?;
                    return self.to_str(&r);
                }
                if self.is_exception_class(&inst.class) {
                    let mut out = format!("{}(", inst.class.name);
                    if let Some(Value::Tuple(t)) = inst_attr(inst, "args") {
                        self.join_repr(&t, &mut out)?;
                    }
                    out.push(')');
                    return Ok(out);
                }
                Ok(format!("<__main__.{} object>", inst.class.name))
            }
        }
    }

    fn isinstance(&self, v: &Value, t: &Value) -> bool {
        match t {
            Value::Class(c) => match v {
                Value::Instance(i) => is_subclass(&i.class, c),
                _ => false,
            },
            Value::Builtin(n) => {
                let tn = type_name(v);
                if n.as_str() == "object" {
                    return true;
                }
                if n.as_str() == "int" && tn.as_str() == "bool" {
                    return true;
                }
                tn.as_str() == n.as_str()
            }
            Value::Tuple(ts) => {
                for x in ts.iter() {
                    if self.isinstance(v, x) {
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }

    fn format_value(&mut self, v: &Value, spec: &str) -> R<String> {
        let cs: Vec<char> = spec.chars().collect();
        let n = cs.len();
        let mut i = 0;
        let mut fill = ' ';
        let mut align = ' ';
        if n >= 2 && (cs[1] == '<' || cs[1] == '>' || cs[1] == '^') {
            fill = cs[0];
            align = cs[1];
            i = 2;
        } else if n >= 1 && (cs[0] == '<' || cs[0] == '>' || cs[0] == '^') {
            align = cs[0];
            i = 1;
        }
        let mut plus = false;
        if i < n && (cs[i] == '+' || cs[i] == '-') {
            plus = cs[i] == '+';
            i += 1;
        }
        let mut zero = false;
        if i < n && cs[i] == '0' {
            zero = true;
            i += 1;
        }
        let mut width = 0usize;
        while i < n && cs[i].is_ascii_digit() {
            width = width * 10 + (cs[i] as usize - '0' as usize);
            i += 1;
        }
        let mut comma = false;
        if i < n && cs[i] == ',' {
            comma = true;
            i += 1;
        }
        let mut prec: Option<usize> = None;
        if i < n && cs[i] == '.' {
            i += 1;
            let mut p = 0usize;
            while i < n && cs[i].is_ascii_digit() {
                p = p * 10 + (cs[i] as usize - '0' as usize);
                i += 1;
            }
            prec = Some(p);
        }
        let ty = if i < n { cs[i] } else { ' ' };
        let is_num = num_of(v).is_some();
        let mut body: String;
        if ty == 'f' || ty == 'F' || ty == '%' {
            let x = match num_of(v) {
                Some(x) => x,
                None => return Err(self.err("ValueError", "Unknown format code 'f' for this object")),
            };
            let p = match prec {
                Some(p) => p,
                None => 6,
            };
            body = if ty == '%' { format!("{}%", fixed(x * 100.0, p)) } else { fixed(x, p) };
        } else if ty == 'd' || ty == 'x' || ty == 'b' {
            let x = match int_of(v) {
                Some(x) => x,
                None => return Err(self.err("ValueError", "Unknown format code for this object")),
            };
            body = if ty == 'x' {
                format!("{:x}", x)
            } else if ty == 'b' {
                format!("{:b}", x)
            } else {
                x.to_string()
            };
        } else {
            body = self.to_str(v)?;
            if let Some(p) = prec {
                if !is_num {
                    body = body.chars().take(p).collect();
                }
            }
        }
        if comma {
            body = group_thousands(&body);
        }
        if plus && is_num && first_char(&body) != '-' {
            body = format!("+{}", body);
        }
        let len = body.chars().count();
        if len >= width {
            return Ok(body);
        }
        let pad = width - len;
        if zero && align == ' ' && is_num {
            let fc = first_char(&body);
            if fc == '-' || fc == '+' {
                let rest: String = body.chars().skip(1).collect();
                return Ok(format!("{}{}{}", fc, rep('0', pad), rest));
            }
            return Ok(format!("{}{}", rep('0', pad), body));
        }
        let al = if align == ' ' { if is_num { '>' } else { '<' } } else { align };
        let (l, r) = if al == '<' {
            (0, pad)
        } else if al == '>' {
            (pad, 0)
        } else {
            (pad / 2, pad - pad / 2)
        };
        Ok(format!("{}{}{}", rep(fill, l), body, rep(fill, r)))
    }

    // A stable merge sort, so that a comparison can run user code and fail.
    fn merge_sort(&mut self, idx: Vec<usize>, keys: &Vec<Value>, reverse: bool) -> R<Vec<usize>> {
        if idx.len() <= 1 {
            return Ok(idx);
        }
        let mid = idx.len() / 2;
        let mut left = Vec::new();
        let mut right = Vec::new();
        let mut k = 0;
        while k < idx.len() {
            if k < mid {
                left.push(idx[k]);
            } else {
                right.push(idx[k]);
            }
            k += 1;
        }
        let l = self.merge_sort(left, keys, reverse)?;
        let r = self.merge_sort(right, keys, reverse)?;
        let mut out = Vec::new();
        let mut i = 0;
        let mut j = 0;
        while i < l.len() && j < r.len() {
            let take_right = if reverse {
                self.compare("<", &keys[l[i]], &keys[r[j]])?
            } else {
                self.compare("<", &keys[r[j]], &keys[l[i]])?
            };
            if take_right {
                out.push(r[j]);
                j += 1;
            } else {
                out.push(l[i]);
                i += 1;
            }
        }
        while i < l.len() {
            out.push(l[i]);
            i += 1;
        }
        while j < r.len() {
            out.push(r[j]);
            j += 1;
        }
        Ok(out)
    }

    fn sort_values(&mut self, items: Vec<Value>, kwargs: &Vec<(String, Value)>) -> R<Vec<Value>> {
        let reverse = match kwarg(kwargs, "reverse") {
            Some(v) => self.truthy(&v)?,
            None => false,
        };
        let keys = match kwarg(kwargs, "key") {
            Some(Value::None) | None => items.clone(),
            Some(f) => {
                let mut ks = Vec::new();
                for x in items.iter() {
                    ks.push(self.call(&f, one(x.clone()), Vec::new())?);
                }
                ks
            }
        };
        let mut idx = Vec::new();
        let mut i = 0;
        while i < items.len() {
            idx.push(i);
            i += 1;
        }
        let order = self.merge_sort(idx, &keys, reverse)?;
        let mut out = Vec::new();
        for k in order {
            out.push(items[k].clone());
        }
        Ok(out)
    }

    fn arg(&self, args: &Vec<Value>, i: usize, fname: &str) -> R<Value> {
        if i < args.len() {
            Ok(args[i].clone())
        } else {
            Err(self.err("TypeError", &format!("{}() missing a required argument", fname)))
        }
    }

    fn call_builtin(&mut self, name: &str, args: Vec<Value>, kwargs: Vec<(String, Value)>) -> R<Value> {
        match name {
            "print" => {
                let sep = match kwarg(&kwargs, "sep") {
                    Some(Value::Str(t)) => (*t).clone(),
                    _ => " ".to_string(),
                };
                let end = match kwarg(&kwargs, "end") {
                    Some(Value::Str(t)) => (*t).clone(),
                    _ => "\n".to_string(),
                };
                let mut out = String::new();
                let mut first = true;
                for a in args.iter() {
                    if !first {
                        out.push_str(&sep);
                    }
                    first = false;
                    let t = self.to_str(a)?;
                    out.push_str(&t);
                }
                out.push_str(&end);
                print!("{}", out);
                Ok(Value::None)
            }
            "len" => {
                let a = self.arg(&args, 0, name)?;
                let n = match &a {
                    Value::Str(t) => t.chars().count(),
                    Value::List(l) => l.borrow().len(),
                    Value::Tuple(t) => t.len(),
                    Value::Dict(d) => d.borrow().len(),
                    Value::Range(x, y, st) => range_len(*x, *y, *st) as usize,
                    _ => {
                        if let Some(m) = self.find_method(&a, "__len__") {
                            return self.call(&m, Vec::new(), Vec::new());
                        }
                        return Err(self.err(
                            "TypeError",
                            &format!("object of type '{}' has no len()", type_name(&a)),
                        ));
                    }
                };
                Ok(Value::Int(n as i64))
            }
            "range" => {
                let mut nums = Vec::new();
                for a in args.iter() {
                    match int_of(a) {
                        Some(i) => nums.push(i),
                        None => return Err(self.err("TypeError", "range() arguments must be integers")),
                    }
                }
                if nums.len() == 1 {
                    Ok(Value::Range(0, nums[0], 1))
                } else if nums.len() == 2 {
                    Ok(Value::Range(nums[0], nums[1], 1))
                } else if nums.len() == 3 {
                    if nums[2] == 0 {
                        return Err(self.err("ValueError", "range() arg 3 must not be zero"));
                    }
                    Ok(Value::Range(nums[0], nums[1], nums[2]))
                } else {
                    Err(self.err("TypeError", "range expected 1 to 3 arguments"))
                }
            }
            "int" => {
                if args.is_empty() {
                    return Ok(Value::Int(0));
                }
                match &args[0] {
                    Value::Int(i) => Ok(Value::Int(*i)),
                    Value::Bool(b) => Ok(Value::Int(if *b { 1 } else { 0 })),
                    Value::Float(f) => Ok(Value::Int(f.trunc() as i64)),
                    Value::Str(t) => match t.trim().parse::<i64>() {
                        Ok(i) => Ok(Value::Int(i)),
                        Err(_) => Err(self.err(
                            "ValueError",
                            &format!("invalid literal for int() with base 10: {}", str_repr(t)),
                        )),
                    },
                    other => Err(self.err(
                        "TypeError",
                        &format!("int() argument must be a string or a number, not '{}'", type_name(other)),
                    )),
                }
            }
            "float" => {
                if args.is_empty() {
                    return Ok(Value::Float(0.0));
                }
                match &args[0] {
                    Value::Str(t) => match t.trim().parse::<f64>() {
                        Ok(f) => Ok(Value::Float(f)),
                        Err(_) => Err(self.err(
                            "ValueError",
                            &format!("could not convert string to float: {}", str_repr(t)),
                        )),
                    },
                    other => match num_of(other) {
                        Some(f) => Ok(Value::Float(f)),
                        None => Err(self.err("TypeError", "float() argument must be a string or a number")),
                    },
                }
            }
            "str" => {
                if args.is_empty() {
                    return Ok(s(""));
                }
                Ok(sv(self.to_str(&args[0])?))
            }
            "repr" => {
                let a = self.arg(&args, 0, name)?;
                Ok(sv(self.repr(&a)?))
            }
            "bool" => {
                if args.is_empty() {
                    return Ok(Value::Bool(false));
                }
                Ok(Value::Bool(self.truthy(&args[0])?))
            }
            "abs" => {
                let a = self.arg(&args, 0, name)?;
                match &a {
                    Value::Float(f) => Ok(Value::Float(if *f < 0.0 { -*f } else { *f })),
                    other => match int_of(other) {
                        Some(i) => Ok(Value::Int(i.wrapping_abs())),
                        None => Err(self.err("TypeError", "bad operand type for abs()")),
                    },
                }
            }
            "min" | "max" => {
                let items = if args.len() == 1 { self.iterate(&args[0])? } else { args.clone() };
                if items.is_empty() {
                    if let Some(d) = kwarg(&kwargs, "default") {
                        return Ok(d);
                    }
                    return Err(self.err("ValueError", &format!("{}() arg is an empty sequence", name)));
                }
                let keys = match kwarg(&kwargs, "key") {
                    Some(f) => {
                        let mut ks = Vec::new();
                        for x in items.iter() {
                            ks.push(self.call(&f, one(x.clone()), Vec::new())?);
                        }
                        ks
                    }
                    None => items.clone(),
                };
                let mut best = 0;
                let mut i = 1;
                while i < items.len() {
                    let better = if name == "min" {
                        self.compare("<", &keys[i], &keys[best])?
                    } else {
                        self.compare(">", &keys[i], &keys[best])?
                    };
                    if better {
                        best = i;
                    }
                    i += 1;
                }
                Ok(items[best].clone())
            }
            "sum" => {
                let a = self.arg(&args, 0, name)?;
                let items = self.iterate(&a)?;
                let mut acc = if args.len() > 1 { args[1].clone() } else { Value::Int(0) };
                for x in items.iter() {
                    acc = self.binop("+", &acc, x)?;
                }
                Ok(acc)
            }
            "list" => {
                if args.is_empty() {
                    return Ok(list(Vec::new()));
                }
                Ok(list(self.iterate(&args[0])?))
            }
            "tuple" => {
                if args.is_empty() {
                    return Ok(tuple(Vec::new()));
                }
                Ok(tuple(self.iterate(&args[0])?))
            }
            "dict" => {
                let mut d: Vec<(Value, Value)> = Vec::new();
                if !args.is_empty() {
                    match &args[0] {
                        Value::Dict(src) => {
                            for (k, v) in src.borrow().iter() {
                                d.push((k.clone(), v.clone()));
                            }
                        }
                        other => {
                            let items = self.iterate(other)?;
                            for it in items.iter() {
                                let pair = self.iterate(it)?;
                                if pair.len() != 2 {
                                    return Err(self.err("ValueError", "dictionary update sequence element has wrong length"));
                                }
                                dict_set(&mut d, pair[0].clone(), pair[1].clone());
                            }
                        }
                    }
                }
                for (k, v) in kwargs {
                    dict_set(&mut d, sv(k), v);
                }
                Ok(Value::Dict(Rc::new(RefCell::new(d))))
            }
            "sorted" => {
                let a = self.arg(&args, 0, name)?;
                let items = self.iterate(&a)?;
                Ok(list(self.sort_values(items, &kwargs)?))
            }
            "reversed" => {
                let a = self.arg(&args, 0, name)?;
                let mut items = self.iterate(&a)?;
                items.reverse();
                Ok(list(items))
            }
            "enumerate" => {
                let a = self.arg(&args, 0, name)?;
                let items = self.iterate(&a)?;
                let mut i = if args.len() > 1 {
                    match int_of(&args[1]) {
                        Some(x) => x,
                        None => 0,
                    }
                } else {
                    match kwarg(&kwargs, "start") {
                        Some(Value::Int(x)) => x,
                        _ => 0,
                    }
                };
                let mut out = Vec::new();
                for x in items {
                    let mut pair = Vec::new();
                    pair.push(Value::Int(i));
                    pair.push(x);
                    out.push(tuple(pair));
                    i += 1;
                }
                Ok(list(out))
            }
            "zip" => {
                let mut cols = Vec::new();
                for a in args.iter() {
                    cols.push(self.iterate(a)?);
                }
                let mut n = if cols.is_empty() { 0 } else { cols[0].len() };
                for c in cols.iter() {
                    if c.len() < n {
                        n = c.len();
                    }
                }
                let mut out = Vec::new();
                let mut i = 0;
                while i < n {
                    let mut row = Vec::new();
                    for c in cols.iter() {
                        row.push(c[i].clone());
                    }
                    out.push(tuple(row));
                    i += 1;
                }
                Ok(list(out))
            }
            "map" => {
                let f = self.arg(&args, 0, name)?;
                let mut cols = Vec::new();
                let mut k = 1;
                while k < args.len() {
                    cols.push(self.iterate(&args[k])?);
                    k += 1;
                }
                let mut n = if cols.is_empty() { 0 } else { cols[0].len() };
                for c in cols.iter() {
                    if c.len() < n {
                        n = c.len();
                    }
                }
                let mut out = Vec::new();
                let mut i = 0;
                while i < n {
                    let mut row = Vec::new();
                    for c in cols.iter() {
                        row.push(c[i].clone());
                    }
                    out.push(self.call(&f, row, Vec::new())?);
                    i += 1;
                }
                Ok(list(out))
            }
            "filter" => {
                let f = self.arg(&args, 0, name)?;
                let a = self.arg(&args, 1, name)?;
                let items = self.iterate(&a)?;
                let mut out = Vec::new();
                for x in items {
                    let keep = match &f {
                        Value::None => self.truthy(&x)?,
                        _ => {
                            let r = self.call(&f, one(x.clone()), Vec::new())?;
                            self.truthy(&r)?
                        }
                    };
                    if keep {
                        out.push(x);
                    }
                }
                Ok(list(out))
            }
            "isinstance" => {
                let a = self.arg(&args, 0, name)?;
                let t = self.arg(&args, 1, name)?;
                Ok(Value::Bool(self.isinstance(&a, &t)))
            }
            "ord" => {
                let a = self.arg(&args, 0, name)?;
                match &a {
                    Value::Str(t) if t.chars().count() == 1 => Ok(Value::Int(first_char(t) as i64)),
                    _ => Err(self.err("TypeError", "ord() expected a character")),
                }
            }
            "chr" => {
                let a = self.arg(&args, 0, name)?;
                match int_of(&a) {
                    Some(i) if i >= 0 => match char::from_u32(i as u32) {
                        Some(c) => Ok(sv(c.to_string())),
                        None => Err(self.err("ValueError", "chr() arg not in range")),
                    },
                    _ => Err(self.err("ValueError", "chr() arg not in range")),
                }
            }
            "any" | "all" => {
                let a = self.arg(&args, 0, name)?;
                let items = self.iterate(&a)?;
                let want = name == "any";
                for x in items.iter() {
                    if self.truthy(x)? == want {
                        return Ok(Value::Bool(want));
                    }
                }
                Ok(Value::Bool(!want))
            }
            "round" => {
                let a = self.arg(&args, 0, name)?;
                let digits = if args.len() > 1 { int_of(&args[1]) } else { None };
                match (&a, digits) {
                    (Value::Float(f), None) => Ok(Value::Int(round_half_even(*f) as i64)),
                    (Value::Float(f), Some(d)) => {
                        if d >= 0 {
                            // Round the exact decimal expansion, as CPython does.
                            return match fixed(*f, d as usize).parse::<f64>() {
                                Ok(r) => Ok(Value::Float(r)),
                                Err(_) => Ok(Value::Float(*f)),
                            };
                        }
                        let m = (10.0f64).powi(d as i32);
                        Ok(Value::Float(round_half_even(*f * m) / m))
                    }
                    _ => match int_of(&a) {
                        Some(i) => Ok(Value::Int(i)),
                        None => Err(self.err("TypeError", "type doesn't define __round__ method")),
                    },
                }
            }
            "divmod" => {
                let a = self.arg(&args, 0, name)?;
                let b = self.arg(&args, 1, name)?;
                let mut pair = Vec::new();
                pair.push(self.binop("//", &a, &b)?);
                pair.push(self.binop("%", &a, &b)?);
                Ok(tuple(pair))
            }
            "pow" => {
                let a = self.arg(&args, 0, name)?;
                let b = self.arg(&args, 1, name)?;
                self.binop("**", &a, &b)
            }
            "type" => {
                let a = self.arg(&args, 0, name)?;
                match &a {
                    Value::Instance(i) => Ok(Value::Class(i.class.clone())),
                    other => Ok(Value::Builtin(Rc::new(type_name(other)))),
                }
            }
            "hasattr" => {
                let a = self.arg(&args, 0, name)?;
                let n = self.arg(&args, 1, name)?;
                let key = self.to_str(&n)?;
                Ok(Value::Bool(self.get_attr(&a, &key).is_ok()))
            }
            "getattr" => {
                let a = self.arg(&args, 0, name)?;
                let n = self.arg(&args, 1, name)?;
                let key = self.to_str(&n)?;
                match self.get_attr(&a, &key) {
                    Ok(v) => Ok(v),
                    Err(e) => {
                        if args.len() > 2 {
                            Ok(args[2].clone())
                        } else {
                            Err(e)
                        }
                    }
                }
            }
            "setattr" => {
                let a = self.arg(&args, 0, name)?;
                let n = self.arg(&args, 1, name)?;
                let v = self.arg(&args, 2, name)?;
                let key = self.to_str(&n)?;
                if let Value::Instance(inst) = &a {
                    inst.attrs.borrow_mut().insert(key, v);
                }
                Ok(Value::None)
            }
            "callable" => {
                let a = self.arg(&args, 0, name)?;
                Ok(Value::Bool(matches!(
                    a,
                    Value::Func(_) | Value::Builtin(_) | Value::Bound(_) | Value::Method(_) | Value::Class(_)
                )))
            }
            "hex" | "bin" => {
                let a = self.arg(&args, 0, name)?;
                match int_of(&a) {
                    Some(i) => {
                        let m = i.wrapping_abs();
                        let digits = if name == "hex" { format!("0x{:x}", m) } else { format!("0b{:b}", m) };
                        Ok(sv(if i < 0 { format!("-{}", digits) } else { digits }))
                    }
                    None => Err(self.err("TypeError", "an integer is required")),
                }
            }
            "input" => Err(self.err("RuntimeError", "input() is not supported")),
            _ => Err(self.err("TypeError", &format!("'{}' cannot be called here", name))),
        }
    }

    fn call_method(&mut self, recv: &Value, name: &str, args: Vec<Value>, kwargs: Vec<(String, Value)>) -> R<Value> {
        match recv {
            Value::Str(text) => self.str_method(text, name, args),
            Value::List(l) => self.list_method(l, name, args, kwargs),
            Value::Dict(d) => self.dict_method(d, name, args),
            Value::Tuple(t) => {
                let a = self.arg(&args, 0, name)?;
                if name == "count" {
                    let mut n = 0;
                    for x in t.iter() {
                        if self.eq(x, &a)? {
                            n += 1;
                        }
                    }
                    return Ok(Value::Int(n));
                }
                if name == "index" {
                    let mut i = 0;
                    while i < t.len() {
                        if self.eq(&t[i], &a)? {
                            return Ok(Value::Int(i as i64));
                        }
                        i += 1;
                    }
                    return Err(self.err("ValueError", "tuple.index(x): x not in tuple"));
                }
                Err(self.err("AttributeError", &format!("'tuple' object has no attribute '{}'", name)))
            }
            Value::Instance(inst) if name == "__exc_init__" => {
                inst.attrs.borrow_mut().insert("args".to_string(), tuple(args));
                Ok(Value::None)
            }
            _ => Err(self.err(
                "AttributeError",
                &format!("'{}' object has no attribute '{}'", type_name(recv), name),
            )),
        }
    }

    fn str_arg(&self, args: &Vec<Value>, i: usize, name: &str) -> R<Rc<String>> {
        match args.get(i) {
            Some(Value::Str(t)) => Ok(t.clone()),
            _ => Err(self.err("TypeError", &format!("{}() expects a string argument", name))),
        }
    }

    fn str_method(&mut self, text: &Rc<String>, name: &str, args: Vec<Value>) -> R<Value> {
        let st: &str = text.as_str();
        match name {
            "upper" => Ok(sv(st.to_uppercase())),
            "lower" => Ok(sv(st.to_lowercase())),
            "strip" | "lstrip" | "rstrip" => {
                let set: Option<Vec<char>> = match args.get(0) {
                    Some(Value::Str(c)) => Some(c.chars().collect()),
                    _ => None,
                };
                Ok(sv(strip_chars(st, &set, name != "rstrip", name != "lstrip")))
            }
            "split" => {
                let mut out = Vec::new();
                match args.get(0) {
                    Some(Value::Str(sep)) => {
                        if sep.is_empty() {
                            return Err(self.err("ValueError", "empty separator"));
                        }
                        for part in st.split(sep.as_str()) {
                            out.push(s(part));
                        }
                    }
                    _ => {
                        for part in st.split_whitespace() {
                            out.push(s(part));
                        }
                    }
                }
                Ok(list(out))
            }
            "splitlines" => {
                let mut out = Vec::new();
                for part in st.lines() {
                    out.push(s(part));
                }
                Ok(list(out))
            }
            "join" => {
                let a = self.arg(&args, 0, name)?;
                let items = self.iterate(&a)?;
                let mut out = String::new();
                let mut first = true;
                for x in items.iter() {
                    if !first {
                        out.push_str(st);
                    }
                    first = false;
                    match x {
                        Value::Str(t) => out.push_str(t),
                        other => {
                            return Err(self.err(
                                "TypeError",
                                &format!("sequence item: expected str instance, {} found", type_name(other)),
                            ))
                        }
                    }
                }
                Ok(sv(out))
            }
            "replace" => {
                let a = self.str_arg(&args, 0, name)?;
                let b = self.str_arg(&args, 1, name)?;
                Ok(sv(st.replace(a.as_str(), b.as_str())))
            }
            "startswith" => {
                let a = self.str_arg(&args, 0, name)?;
                Ok(Value::Bool(st.starts_with(a.as_str())))
            }
            "endswith" => {
                let a = self.str_arg(&args, 0, name)?;
                Ok(Value::Bool(st.ends_with(a.as_str())))
            }
            "find" | "index" => {
                let a = self.str_arg(&args, 0, name)?;
                match st.find(a.as_str()) {
                    Some(bi) => Ok(Value::Int(st[..bi].chars().count() as i64)),
                    None => {
                        if name == "index" {
                            return Err(self.err("ValueError", "substring not found"));
                        }
                        Ok(Value::Int(-1))
                    }
                }
            }
            "count" => {
                let a = self.str_arg(&args, 0, name)?;
                if a.is_empty() {
                    return Ok(Value::Int(st.chars().count() as i64 + 1));
                }
                let mut n = 0;
                let mut rest = st;
                loop {
                    match rest.find(a.as_str()) {
                        Some(bi) => {
                            n += 1;
                            rest = &rest[bi + a.len()..];
                        }
                        None => break,
                    }
                }
                Ok(Value::Int(n))
            }
            "isdigit" => Ok(Value::Bool(!st.is_empty() && st.chars().all(|c| c.is_ascii_digit()))),
            "isalpha" => Ok(Value::Bool(!st.is_empty() && st.chars().all(|c| c.is_alphabetic()))),
            "isalnum" => Ok(Value::Bool(!st.is_empty() && st.chars().all(|c| c.is_alphanumeric()))),
            "isspace" => Ok(Value::Bool(!st.is_empty() && st.chars().all(|c| c.is_whitespace()))),
            "isupper" => Ok(Value::Bool(st.chars().any(|c| c.is_alphabetic()) && st.to_uppercase() == st)),
            "islower" => Ok(Value::Bool(st.chars().any(|c| c.is_alphabetic()) && st.to_lowercase() == st)),
            "capitalize" | "title" => {
                let mut out = String::new();
                let mut start = true;
                for c in st.chars() {
                    if start {
                        out.push_str(&c.to_uppercase().to_string());
                    } else {
                        out.push_str(&c.to_lowercase().to_string());
                    }
                    start = if name == "title" { !c.is_alphabetic() } else { false };
                }
                Ok(sv(out))
            }
            "zfill" | "rjust" | "ljust" | "center" => {
                let a = self.arg(&args, 0, name)?;
                let width = match int_of(&a) {
                    Some(w) if w > 0 => w as usize,
                    _ => 0,
                };
                let fill = match args.get(1) {
                    Some(Value::Str(f)) => first_char(f),
                    _ => if name == "zfill" { '0' } else { ' ' },
                };
                let len = st.chars().count();
                if len >= width {
                    return Ok(sv(st.to_string()));
                }
                let pad = width - len;
                Ok(sv(if name == "ljust" {
                    format!("{}{}", st, rep(fill, pad))
                } else if name == "center" {
                    format!("{}{}{}", rep(fill, pad / 2), st, rep(fill, pad - pad / 2))
                } else {
                    format!("{}{}", rep(fill, pad), st)
                }))
            }
            _ => Err(self.err("AttributeError", &format!("'str' object has no attribute '{}'", name))),
        }
    }

    fn list_method(
        &mut self,
        l: &Rc<RefCell<Vec<Value>>>,
        name: &str,
        args: Vec<Value>,
        kwargs: Vec<(String, Value)>,
    ) -> R<Value> {
        match name {
            "append" => {
                let a = self.arg(&args, 0, name)?;
                l.borrow_mut().push(a);
                Ok(Value::None)
            }
            "pop" => {
                let len = l.borrow().len();
                if len == 0 {
                    return Err(self.err("IndexError", "pop from empty list"));
                }
                let i = if args.is_empty() { len - 1 } else { self.norm_index(&args[0], len, "pop")? };
                Ok(l.borrow_mut().remove(i))
            }
            "extend" => {
                let a = self.arg(&args, 0, name)?;
                let items = self.iterate(&a)?;
                for x in items {
                    l.borrow_mut().push(x);
                }
                Ok(Value::None)
            }
            "insert" => {
                let a = self.arg(&args, 0, name)?;
                let v = self.arg(&args, 1, name)?;
                let len = l.borrow().len() as i64;
                let mut i = match int_of(&a) {
                    Some(i) => i,
                    None => 0,
                };
                if i < 0 {
                    i += len;
                }
                if i < 0 {
                    i = 0;
                }
                if i > len {
                    i = len;
                }
                l.borrow_mut().insert(i as usize, v);
                Ok(Value::None)
            }
            "sort" => {
                let items = l.borrow().clone();
                let sorted = self.sort_values(items, &kwargs)?;
                *l.borrow_mut() = sorted;
                Ok(Value::None)
            }
            "reverse" => {
                l.borrow_mut().reverse();
                Ok(Value::None)
            }
            "clear" => {
                l.borrow_mut().clear();
                Ok(Value::None)
            }
            "copy" => Ok(list(l.borrow().clone())),
            "index" | "count" | "remove" => {
                let a = self.arg(&args, 0, name)?;
                let items = l.borrow().clone();
                let mut n = 0;
                let mut i = 0;
                while i < items.len() {
                    if self.eq(&items[i], &a)? {
                        if name == "index" {
                            return Ok(Value::Int(i as i64));
                        }
                        if name == "remove" {
                            l.borrow_mut().remove(i);
                            return Ok(Value::None);
                        }
                        n += 1;
                    }
                    i += 1;
                }
                if name == "count" {
                    return Ok(Value::Int(n));
                }
                if name == "remove" {
                    return Err(self.err("ValueError", "list.remove(x): x not in list"));
                }
                let shown = self.repr(&a)?;
                Err(self.err("ValueError", &format!("{} is not in list", shown)))
            }
            _ => Err(self.err("AttributeError", &format!("'list' object has no attribute '{}'", name))),
        }
    }

    fn dict_method(&mut self, d: &Rc<RefCell<Vec<(Value, Value)>>>, name: &str, args: Vec<Value>) -> R<Value> {
        match name {
            "get" => {
                let k = self.arg(&args, 0, name)?;
                let src = d.borrow();
                match dict_find(&src, &k) {
                    Some(i) => Ok(src[i].1.clone()),
                    None => Ok(if args.len() > 1 { args[1].clone() } else { Value::None }),
                }
            }
            "keys" => {
                let mut out = Vec::new();
                for (k, _) in d.borrow().iter() {
                    out.push(k.clone());
                }
                Ok(list(out))
            }
            "values" => {
                let mut out = Vec::new();
                for (_, v) in d.borrow().iter() {
                    out.push(v.clone());
                }
                Ok(list(out))
            }
            "items" => {
                let mut out = Vec::new();
                for (k, v) in d.borrow().iter() {
                    let mut pair = Vec::new();
                    pair.push(k.clone());
                    pair.push(v.clone());
                    out.push(tuple(pair));
                }
                Ok(list(out))
            }
            "pop" => {
                let k = self.arg(&args, 0, name)?;
                let pos = dict_find(&d.borrow(), &k);
                match pos {
                    Some(i) => Ok(d.borrow_mut().remove(i).1),
                    None => {
                        if args.len() > 1 {
                            Ok(args[1].clone())
                        } else {
                            Err(self.err_val("KeyError", k))
                        }
                    }
                }
            }
            "setdefault" => {
                let k = self.arg(&args, 0, name)?;
                let default = if args.len() > 1 { args[1].clone() } else { Value::None };
                let pos = dict_find(&d.borrow(), &k);
                match pos {
                    Some(i) => Ok(d.borrow()[i].1.clone()),
                    None => {
                        d.borrow_mut().push((k, default.clone()));
                        Ok(default)
                    }
                }
            }
            "update" => {
                let a = self.arg(&args, 0, name)?;
                if let Value::Dict(src) = &a {
                    let items = src.borrow().clone();
                    for (k, v) in items {
                        dict_set(&mut d.borrow_mut(), k, v);
                    }
                }
                Ok(Value::None)
            }
            "clear" => {
                d.borrow_mut().clear();
                Ok(Value::None)
            }
            "copy" => Ok(Value::Dict(Rc::new(RefCell::new(d.borrow().clone())))),
            _ => Err(self.err("AttributeError", &format!("'dict' object has no attribute '{}'", name))),
        }
    }
}
