
// Calls: of functions of the program, of builtin functions, and of methods of builtin types

use crate::ast::*;
use crate::compiler::*;
use crate::expr::literal_str;
use crate::modules::{native_class, native_name, NATIVES};
use crate::stmt::builtin_class_id;
use crate::types::*;

// The arguments of a call. Unless `odd`, all are plain values in order, followed by keywords.
#[derive(Clone)]
pub struct Args {
    pub pos: Vec<Val>,
    pub kw: Vec<(Sym, Val)>,
    // `*xs` and `**kw`: then `items` has all arguments in order.
    pub odd: bool,
    pub items: Vec<(ArgKind, Val)>,
    // Code that has to run first
    pub lets: String,
    // Whether all that is wanted is what the generator or coroutine gives in the end: `await f()`, `yield from f()`
    pub direct: bool,
}

pub fn plain_args(pos: Vec<Val>) -> Args {
    Args { pos, kw: Vec::new(), odd: false, items: Vec::new(), lets: String::new(), direct: false }
}

// Whether all the arguments are given by place, one by one
fn is_plain(args: &Args) -> bool {
    !args.odd && args.kw.is_empty()
}

const FUNCTIONS: &[&str] = &[
    "print", "len", "repr", "ascii", "isinstance", "issubclass", "min", "max", "sum", "any", "all", "sorted", "abs", "round", "pow",
    "divmod", "enumerate", "zip", "map", "filter", "reversed", "iter", "next", "getattr", "hasattr", "setattr", "delattr",
    "callable", "aiter", "anext", "id", "hash", "ord", "chr", "hex", "oct", "bin", "format", "dir", "vars", "input", "open", "exit", "breakpoint",
    "__import__",
];

// Builtin functions of one argument that need no more than its value
pub fn is_plain_builtin(name: &str) -> bool {
    matches!(name, "len" | "abs" | "int" | "float" | "str" | "repr" | "bool" | "ord" | "chr" | "hash" | "sum")
}

pub fn is_builtin(name: &str) -> bool {
    FUNCTIONS.iter().any(|f| *f == name) || matches!(name, "quit" | "globals" | "locals" | "exec" | "eval" | "compile")
}

// Builtin functions that run Python which the program only has as text
pub fn runs_text(name: &str) -> bool {
    matches!(name, "exec" | "eval" | "compile")
}

impl Gen {
    fn args(&mut self, args: &Vec<Arg>) -> C<Args> {
        let mut out = plain_args(Vec::new());
        let odd = args.iter().any(|a| matches!(a.kind, ArgKind::Star | ArgKind::DStar));
        let mut kinds = Vec::new();
        let mut vals = Vec::new();
        for a in args.iter() {
            vals.push(self.expr(&a.value)?);
        }
        // A keyword may have another place than its parameter, so what has effects or may fail runs first.
        // So it does if a value would be left out, as its type says all.
        let first = args.iter().any(|a| matches!(a.kind, ArgKind::Kw(_)))
            || vals.iter().any(|v| (is_single(&v.ty) || v.ty == Ty::Bot) && !is_idle(v));
        for (a, v) in args.iter().zip(vals.into_iter()) {
            let v = if odd || first && !(if args.len() > 1 { is_idle(&v) } else { v.quiet && v.ty != Ty::Bot }) {
                let mut lets = String::new();
                let v = if odd { self.settle(v, &mut lets) } else { self.settle_all(v, &mut lets) };
                out.lets.push_str(&lets);
                v
            } else {
                v
            };
            kinds.push((a.kind, v));
        }
        for (kind, v) in kinds {
            match (kind, &v.ty) {
                (ArgKind::Pos, _) => {
                    out.pos.push(v.clone());
                    out.items.push((kind, v));
                }
                (ArgKind::Star, Ty::Tuple(items)) if !out.odd => {
                    for (i, t) in items.iter().enumerate() {
                        let x = place(format!("{}.{}", v.code, i), t.clone());
                        out.pos.push(x.clone());
                        out.items.push((ArgKind::Pos, x));
                    }
                }
                (ArgKind::Kw(n), _) => {
                    out.kw.push((n, v.clone()));
                    out.items.push((kind, v));
                }
                _ => {
                    out.odd = true;
                    out.items.push((kind, v));
                }
            }
        }
        Ok(out)
    }

    fn wrapped(&self, args: &Args, v: Val) -> Val {
        if args.lets.is_empty() {
            return v;
        }
        let ty = v.ty.clone();
        let code = if is_single(&ty) { "()".to_string() } else { self.owned(&v) };
        own(self.wrap(&args.lets, &code), ty)
    }

    // The arguments as slices of dynamic values, after `first`
    pub fn dynamic_args(&mut self, first: Vec<String>, args: &Args) -> C<(String, String)> {
        if !args.odd {
            let mut parts = first;
            for v in args.pos.iter() {
                parts.push(self.dynamic(v)?);
            }
            let mut kw = Vec::new();
            for (n, v) in args.kw.iter() {
                kw.push(format!("(Str::new({}), {})", quote(&n.text()), self.dynamic(v)?));
            }
            return Ok((format!("&[{}]", parts.join(", ")), format!("&[{}]", kw.join(", "))));
        }
        let (t, k) = (self.temp("v"), self.temp("k"));
        let mut code = format!("let mut {}: Vec<V> = vec![{}]; ", t, first.join(", "));
        let mut kw = format!("let mut {}: Vec<Kw> = Vec::new(); ", k);
        for (kind, v) in args.items.iter() {
            let x = self.dynamic(v)?;
            match kind {
                ArgKind::Pos => code.push_str(&format!("{}.push({}); ", t, x)),
                ArgKind::Star => code.push_str(&format!("{}; ", self.q(&format!("add_args(&mut {}, &{})", t, x)))),
                ArgKind::Kw(n) => kw.push_str(&format!("{}.push((Str::new({}), {})); ", k, quote(&n.text()), x)),
                ArgKind::DStar => kw.push_str(&format!("{}; ", self.q(&format!("add_keywords(&mut {}, &{})", k, x)))),
            }
        }
        Ok((format!("&({{ {}{} }})", code, t), format!("&({{ {}{} }})", kw, k)))
    }

    // Whether the value is a dynamic one in a variable, so that a reference to it saves a copy
    fn is_shared(&self, v: &Val) -> bool {
        v.ty == Ty::Dyn && matches!(v.how, How::Place | How::Ref)
    }

    // Whether that holds for one of the arguments
    fn has_shared(&self, args: &Args) -> bool {
        args.pos.iter().any(|v| self.is_shared(v))
    }

    // Whether a class of the program has a method of that name
    fn is_method_name(&self, name: Sym) -> bool {
        self.classes.iter().any(|c| c.members.iter().any(|(n, m)| *n == name && matches!(m, Member::Method(_))))
    }

    // Calls of functions of the program

    // The code of the arguments for a unit's parameters, or None if they don't fit it.
    pub fn bind(&mut self, u: usize, args: &Args) -> C<Option<Vec<String>>> {
        if args.odd {
            return Ok(None);
        }
        let def = self.units[u].def.clone();
        let mut used = vec![false; args.kw.len()];
        let mut at = 0;
        let mut out = Vec::new();
        for (i, p) in def.params.iter().enumerate() {
            let v = self.units[u].params[i];
            let mut val = None;
            match p.kind {
                ParamKind::VarPos => {
                    let rest: Vec<Val> = if at < args.pos.len() { args.pos[at..].to_vec() } else { Vec::new() };
                    at = args.pos.len();
                    let mut parts = Vec::new();
                    for x in rest.iter() {
                        parts.push(self.dynamic(x)?);
                    }
                    val = Some(own(tuple_with(&parts), Ty::Dyn));
                }
                ParamKind::VarKw => {
                    let mut parts = Vec::new();
                    for (j, (n, x)) in args.kw.iter().enumerate() {
                        if !used[j] && !def.params.iter().any(|q| q.name == *n && matches!(q.kind, ParamKind::Normal | ParamKind::KwOnly)) {
                            used[j] = true;
                            parts.push(format!("(Str::new({}), {})", quote(&n.text()), self.dynamic(x)?));
                        }
                    }
                    val = Some(own(self.q(&format!("keyword_dict(vec![{}])", parts.join(", "))), Ty::Dyn));
                }
                ParamKind::Normal | ParamKind::PosOnly if at < args.pos.len() => {
                    val = Some(args.pos[at].clone());
                    at += 1;
                }
                _ => {}
            }
            if matches!(p.kind, ParamKind::Normal | ParamKind::KwOnly) {
                for (j, (n, x)) in args.kw.iter().enumerate() {
                    if *n == p.name {
                        if val.is_some() {
                            return Ok(None);
                        }
                        used[j] = true;
                        val = Some(x.clone());
                    }
                }
            }
            let val = match (val, &p.default, self.units[u].defaults[i]) {
                (Some(v), _, _) => v,
                (None, _, Some(d)) => self.read_var(d),
                (None, Some(d), None) => self.expr(d)?,
                (None, None, None) => return Ok(None),
            };
            self.flow_var(v, &val.ty);
            let ty = self.vars[v].ty.clone();
            if !is_single(&ty) {
                out.push(self.pass(&val, &ty)?);
            }
        }
        if at < args.pos.len() || used.iter().any(|x| !*x) {
            return Ok(None);
        }
        Ok(Some(out))
    }

    // The same for a call with *args or **kwargs. The arguments before those go to their parameters as
    // they are, and the runtime finds out where the others go. Also gives the code that has to run first.
    fn bind_odd(&mut self, u: usize, args: &Args) -> C<(String, Vec<String>)> {
        let def = self.units[u].def.clone();
        let mut plain = 0;
        while plain < args.items.len() && plain < def.params.len() && args.items[plain].0 == ArgKind::Pos
            && matches!(def.params[plain].kind, ParamKind::Normal | ParamKind::PosOnly)
        {
            plain += 1;
        }
        let mut out = Vec::new();
        for i in 0..plain {
            let v = self.units[u].params[i];
            let val = args.items[i].1.clone();
            self.flow_var(v, &val.ty);
            let ty = self.vars[v].ty.clone();
            if !is_single(&ty) {
                out.push(self.pass(&val, &ty)?);
            }
        }
        let rest = Args { items: args.items[plain..].to_vec(), ..args.clone() };
        let (a, k) = self.dynamic_args(vec!["V::None".to_string(); plain], &rest)?;
        let defaults = self.default_values(u)?;
        if !self.sigs.contains(&u) {
            self.sigs.push(u);
        }
        let t = self.temp("a");
        let code = self.q(&format!("bind_args(&SIG_{}, {}, &[{}], {}, {})", u, quote(&self.units[u].qual), defaults.join(", "), a, k));
        for i in plain..def.params.len() {
            let v = self.units[u].params[i];
            self.flow_var(v, &Ty::Dyn);
            out.push(format!("&{}[{}]", t, i));
        }
        Ok((format!("let {} = {}; ", t, code), out))
    }

    // A value as an argument for a parameter of the type
    fn pass(&mut self, val: &Val, ty: &Ty) -> C<String> {
        if is_copy(ty) {
            return self.convert(val, ty);
        }
        if self.rty(&val.ty) == self.rty(ty) && !is_single(&val.ty) && (val.ty == Ty::Dyn) == (*ty == Ty::Dyn) {
            return Ok(self.by_ref(val));
        }
        Ok(format!("&{}", self.convert(val, ty)?))
    }

    pub fn call_unit(&mut self, u: usize, me: Option<Val>, args: &Args) -> C<Val> {
        let mut all = args.clone();
        if let Some(me) = me {
            all.pos.insert(0, me.clone());
            all.items.insert(0, (ArgKind::Pos, me));
        }
        if let (Some(t), false) = (self.typed_of.get(&u).map(|t| *t), args.odd) {
            if let Some(out) = self.typed_call(u, t, &all)? {
                return Ok(self.wrapped(args, out));
            }
        }
        self.reach(u);
        if self.settled && self.units[u].as_value && !args.odd {
            self.note_known(u, &all);
        }
        let given = self.given_args(u)?;
        let direct = args.direct && self.is_direct(u);
        if args.odd {
            if args.items.iter().any(|(k, v)| matches!(k, ArgKind::Star | ArgKind::DStar) && self.is_open(v)) {
                return Ok(self.finish_call(u, "()".to_string()));
            }
            let (lets, codes) = self.bind_odd(u, &all)?;
            let out = if direct { self.direct_call(u, given, codes) } else {
                let code = self.unit_call(u, given, codes);
                self.finish_call(u, code)
            };
            let code = if is_single(&out.ty) { format!("({{ {}; }})", out.code) } else { self.owned(&out) };
            let out = own(self.wrap(&lets, &code), out.ty);
            return Ok(self.wrapped(args, out));
        }
        if let Some(codes) = self.bind(u, &all)? {
            let out = if direct { self.direct_call(u, given, codes) } else {
                let code = self.unit_call(u, given, codes);
                self.finish_call(u, code)
            };
            return Ok(self.wrapped(args, out));
        }
        self.free(u);
        let f = match self.units[u].class {
            // A method has no variable of its own in the class of a struct.
            Some(c) if self.classes[c].fixed => own(self.make_function(u)?, Ty::Dyn),
            _ => self.func_value(u)?,
        };
        let f = self.by_ref(&f);
        let (a, k) = self.dynamic_args(Vec::new(), &all)?;
        let out = own(self.q(&format!("call({}, {}, {})", f, a, k)), Ty::Dyn);
        if direct {
            let out = if self.units[u].def.is_async { self.await_val(out)? } else { self.give_all(out)? };
            self.awaited = true;
            return Ok(self.wrapped(args, out));
        }
        Ok(self.wrapped(args, out))
    }

    // Whether the body of the unit may run as a part of the one at hand, which waits for it
    pub fn is_direct(&self, u: usize) -> bool {
        let (unit, own) = (&self.units[u], &self.units[self.fun.unit]);
        own.is_gen && own.kind != UnitKind::Gen && unit.is_gen && !unit.is_agen && unit.kind != UnitKind::Gen
            && unit.def.is_async == own.def.is_async
    }

    fn direct_call(&mut self, u: usize, given: Vec<String>, args: Vec<String>) -> Val {
        self.awaited = true;
        let from = self.fun.unit;
        if !self.units[u].direct {
            self.units[u].direct = true;
            self.change("a direct await");
        }
        if self.units[u].tidy && !self.units[from].tidy {
            self.units[from].tidy = true;
            self.change("a finally in a generator");
        }
        self.unify(self.units[from].yields, self.units[u].yields);
        let code = self.unit_call_as(u, given, args, true);
        let (kind, ty) = if self.units[u].def.is_async { ("coroutine", self.units[u].ret.clone()) } else { ("generator", Ty::Dyn) };
        own(self.q(&format!("ended({}.await, {})", code, quote(kind))), ty)
    }

    pub fn call_value(&mut self, f: Val, args: Vec<Val>) -> C<Val> {
        self.call_val(f, &plain_args(args))
    }

    pub fn call_val(&mut self, f: Val, args: &Args) -> C<Val> {
        let f = self.unwrap(f, "a call");
        match &f.ty {
            Ty::Func(u) => self.call_unit(*u, None, args),
            Ty::Class(c) => self.construct(*c, args),
            Ty::Native(i) => self.call_native(*i, args),
            Ty::Method(x, n) => {
                let object = Val { code: format!("{}.object", f.code), ty: (**x).clone(), how: How::Place, quiet: f.quiet, name: String::new() };
                self.method_val(object, *n, args)
            }
            Ty::Inst(c) if self.has_member(*c, sym("__call__")) => self.method_val(f.clone(), sym("__call__"), args),
            _ => {
                if self.is_open(&f) {
                    return Ok(f);
                }
                let is_dynamic = matches!(f.ty, Ty::Dyn | Ty::Bot);
                let mut lets = String::new();
                let f = if args.lets.is_empty() || !is_dynamic { f } else { self.settle(f, &mut lets) };
                let f = self.dynamic_ref(&f)?;
                let code = if is_plain(args) && self.has_shared(args) {
                    let mut parts = Vec::new();
                    for x in args.pos.iter() {
                        parts.push(self.dynamic_ref(x)?);
                    }
                    format!("call_refs({}, &[{}], &[])", f, parts.join(", "))
                } else {
                    let (a, k) = self.dynamic_args(Vec::new(), args)?;
                    format!("call({}, {}, {})", f, a, k)
                };
                let out = own(self.q(&code), Ty::Dyn);
                let out = self.wrapped(args, out);
                Ok(Val { code: self.wrap(&lets, &out.code), ..out })
            }
        }
    }

    // defaultdict(f), where the compiler knows what f gives
    fn default_dict(&mut self, e: &Expr, f: &Expr) -> C<Option<Val>> {
        let (s, w) = (self.site(e.id, 0), self.site(e.id, 1));
        let mut shown = "nameless()".to_string();
        self.fun.errs.push(String::new());
        let made = match &f.k {
            Ex::Name(n) if self.is_free(*n) => {
                let text = n.text().to_string();
                match (text.as_str(), builtin_class_id(&text)) {
                    ("list" | "set" | "dict" | "int" | "float" | "str" | "bool", Some(id)) => {
                        shown = format!("V::Class(builtin_class({}))", id);
                        Some(self.builtin_call(f, &text, &Vec::new())?)
                    }
                    _ => None,
                }
            }
            _ => {
                let v = self.expr(f)?;
                match &v.ty {
                    Ty::Func(u) if self.units[*u].given.is_empty() && self.units[*u].params.is_empty() => {
                        Some(self.call_val(v.clone(), &plain_args(Vec::new()))?)
                    }
                    Ty::Class(c) => {
                        let class = self.class_value(*c)?;
                        shown = self.dynamic(&class)?;
                        Some(self.call_val(v.clone(), &plain_args(Vec::new()))?)
                    }
                    _ => None,
                }
            }
        };
        let made = match made {
            Some(v) => {
                self.flow_slot(w, &v.ty);
                let ty = self.slot(w);
                Some(self.convert(&v, &ty)?)
            }
            None => None,
        };
        self.fun.errs.pop();
        let made = match made {
            Some(code) => code,
            None => return Ok(None),
        };
        let ty = Ty::Dict(s, w);
        let code = format!("({{ let d: {} = Dict::new(); d.set_default_factory(Some(Box::new(move || Ok({}))), {}); d }})",
            self.rty(&ty), made, shown);
        Ok(Some(own(code, ty)))
    }

    // Functions of the runtime, by the table in modules.rs

    pub fn call_native(&mut self, i: usize, args: &Args) -> C<Val> {
        if native_name(i) == "running_module" && !self.asks_module {
            self.asks_module = true;
            self.change("a question for the running module");
        }
        let (name, path, params, ret) = NATIVES[i];
        if let Some(id) = native_class(i) {
            let (a, k) = self.dynamic_args(Vec::new(), args)?;
            let out = own(self.q(&format!("construct_builtin({}, {}, {})", id, a, k)), Ty::Dyn);
            return Ok(self.wrapped(args, out));
        }
        let kinds: Vec<char> = params.chars().collect();
        if args.odd || !args.kw.is_empty() || args.pos.len() != kinds.len() {
            let f = self.native_value(i)?;
            let (a, k) = self.dynamic_args(Vec::new(), args)?;
            let out = own(self.q(&format!("call(&{}, {}, {})", f, a, k)), Ty::Dyn);
            return Ok(self.wrapped(args, out));
        }
        if let (true, Some(way)) = (self.is_wide(), name.strip_suffix("_float")) {
            if matches!(way, "floor" | "ceil" | "trunc") {
                let x = self.native_arg('f', &args.pos[0])?;
                return Ok(own(self.q(&format!("float_int_v(({}).{}())", x, way)), Ty::Dyn));
            }
        }
        let mut parts = Vec::new();
        if kinds.first() == Some(&'L') {
            return self.call_on_list(path, &kinds, ret, args);
        }
        for (kind, v) in kinds.iter().zip(args.pos.iter()) {
            parts.push(self.native_arg(*kind, v)?);
        }
        Ok(self.native_result(path, &parts, ret))
    }

    // A function that works on the items of a list as they are
    fn call_on_list(&mut self, path: &str, kinds: &Vec<char>, ret: &str, args: &Args) -> C<Val> {
        let list = args.pos[0].clone();
        if self.is_open(&list) {
            return Ok(list);
        }
        let mut item = Ty::Dyn;
        if let Ty::List(s) = &list.ty {
            if kinds.get(1) == Some(&'T') {
                self.flow_slot(*s, &args.pos[1].ty);
            }
            item = self.slot(*s);
        }
        let mut parts = vec![if let Ty::List(_) = &list.ty { self.by_ref(&list) } else { self.native_arg('L', &list)? }];
        for (kind, v) in kinds.iter().zip(args.pos.iter()).skip(1) {
            parts.push(if *kind == 'T' { self.convert(v, &item)? } else { self.native_arg(*kind, v)? });
        }
        if ret == "t" {
            return Ok(own(self.q(&format!("{}({})", path, parts.join(", "))), item));
        }
        Ok(self.native_result(path, &parts, ret))
    }

    fn native_arg(&mut self, kind: char, v: &Val) -> C<String> {
        Ok(match (kind, &v.ty) {
            ('f', Ty::Int | Ty::Float | Ty::Num) => self.convert(v, &Ty::Float)?,
            ('f', Ty::Bool) => format!("({} as i64 as f64)", self.owned(v)),
            ('f', _) => {
                let v = self.dynamic_ref(v)?;
                self.q(&format!("to_float({})", v))
            }
            ('i', Ty::Int | Ty::Bool) => self.convert(v, &Ty::Int)?,
            ('i', _) => {
                let v = self.dynamic_ref(v)?;
                self.q(&format!("to_index({})", v))
            }
            ('s', Ty::Str) => self.by_ref(v),
            ('s', _) => {
                let v = self.dynamic_ref(v)?;
                format!("&{}", self.q(&format!("Str::from_v({})", v)))
            }
            ('b', _) => self.truthy(v)?,
            // The items as floats
            ('F', _) => {
                let (steps, ty) = self.steps_of(v.clone())?;
                match ty {
                    Ty::Float => steps,
                    Ty::Int | Ty::Num | Ty::Bool => {
                        let x = self.native_arg('f', &quiet("x".to_string(), ty))?;
                        format!("map_steps({}, |x| Ok({}))", steps, x)
                    }
                    _ => {
                        self.fun.errs.push(String::new());
                        let x = self.native_arg('f', &quiet("x".to_string(), ty))?;
                        self.fun.errs.pop();
                        format!("map_steps({}, |x| Ok({}))", steps, x)
                    }
                }
            }
            ('L', _) => {
                let v = self.dynamic_ref(v)?;
                format!("&{}", self.q(&format!("list_in({})", v)))
            }
            ('g' | 'T', _) => {
                let v = self.dynamic(v)?;
                v
            }
            _ => self.dynamic_ref(v)?,
        })
    }

    // The code that calls a function of the runtime. A capital in `ret` says that it can't fail.
    fn native_result(&mut self, path: &str, parts: &Vec<String>, ret: &str) -> Val {
        if path == "weak_hold" && !self.watched {
            self.watched = true;
            self.change("weak references");
        }
        let code = format!("{}({})", path, parts.join(", "));
        let kind = ret.chars().next().unwrap_or('v');
        let code = if kind.is_ascii_uppercase() { code } else { self.q(&code) };
        let ty = match kind.to_ascii_lowercase() {
            'f' => Ty::Float,
            'i' => Ty::Int,
            's' => Ty::Str,
            'b' => Ty::Bool,
            'n' => Ty::None,
            _ => Ty::Dyn,
        };
        own(code, ty)
    }

    pub fn native_value(&mut self, i: usize) -> C<String> {
        let (name, path, params, ret) = NATIVES[i];
        if let Some(id) = native_class(i) {
            return Ok(format!("V::Class(builtin_class({}))", id));
        }
        let kinds: Vec<char> = params.chars().collect();
        self.fun.errs.push(String::new());
        let mut parts = Vec::new();
        for (at, kind) in kinds.iter().enumerate() {
            parts.push(self.native_arg(*kind, &place(format!("a[{}]", at), Ty::Dyn))?);
        }
        let out = self.native_result(path, &parts, ret);
        let out = self.convert(&out, &Ty::Dyn)?;
        self.fun.errs.pop();
        Ok(format!("native({}, Rc::new(move |a: &[V], kw: &[Kw]| -> R<V> {{ need_args({}, a, kw, {})?; Ok({}) }}))",
            quote(name), quote(name), kinds.len(), out))
    }

    // Calls

    pub fn call(&mut self, e: &Expr, f: &Expr, args: &Vec<Arg>) -> C<Val> {
        let direct = self.direct.take() == Some(e.id);
        if let Some((path, last)) = Gen::plain_import(f, args) {
            return self.import_value(&path, last);
        }
        match &f.k {
            Ex::Name(n) if self.body_var(*n).is_none() && self.is_free(*n) => {
                let text = n.text();
                if is_builtin(&text) || builtin_class_id(&text).is_some() {
                    return self.builtin_call(e, &text, args);
                }
            }
            Ex::Attr(obj, name) => {
                if name.is("__getattribute__") {
                    self.note_any_attr();
                }
                if name.is("update") && self.is_globals(obj) {
                    let object = self.open_module()?;
                    let mut code = String::new();
                    for a in args.iter() {
                        let v = self.expr(&a.value)?;
                        let v = self.dynamic_ref(&v)?;
                        code.push_str(&match a.kind {
                            ArgKind::Kw(n) => self.q(&format!("set_global(&{}, &V::Str(Str::new({})), {})", object, quote(&n.text()), v)),
                            _ => self.q(&format!("update_globals(&{}, {})", object, v)),
                        });
                        code.push_str("; ");
                    }
                    return Ok(quiet(format!("({{ {}V::None }})", code), Ty::Dyn));
                }
                if let Ex::Call(s, sargs) = &obj.k {
                    if crate::scope::is_name(s, "super") && self.is_free(sym("super")) {
                        if let Some(out) = self.super_call(sargs, *name, args, direct)? {
                            return Ok(out);
                        }
                    }
                }
                return self.method_call(e, obj, *name, args, direct);
            }
            _ => {}
        }
        let f = self.expr(f)?;
        if let Ty::Native(i) = &f.ty {
            if native_name(*i) == "defaultdict" && args.len() == 1 && args[0].kind == ArgKind::Pos {
                if let Some(out) = self.default_dict(e, &args[0].value)? {
                    return Ok(out);
                }
            }
        }
        let args = Args { direct, ..self.args(args)? };
        if args.lets.is_empty() || is_idle(&f) {
            return self.call_val(f, &args);
        }
        let mut lets = String::new();
        let f = self.settle_all(f, &mut lets);
        let out = self.call_val(f, &args)?;
        Ok(self.after(&lets, &out))
    }

    // The first parameter of the method around, and the class of that method
    fn self_of_method(&mut self) -> Option<(Val, usize)> {
        let mut at = Some(self.fun.unit);
        while let Some(u) = at {
            if let Some(c) = self.units[u].class {
                return match self.units[u].params.first() {
                    Some(v) => {
                        let v = *v;
                        Some((self.read_var(v), c))
                    }
                    None => None,
                };
            }
            at = self.units[u].parent;
        }
        None
    }

    // super()
    pub fn super_value(&mut self, sargs: &Vec<Arg>) -> C<Val> {
        if sargs.len() == 2 {
            let (c, me) = (self.expr(&sargs[0].value)?, self.expr(&sargs[1].value)?);
            let (c, me) = (self.dynamic_ref(&c)?, self.dynamic_ref(&me)?);
            return Ok(own(self.q(&format!("super_of({}, {})", c, me)), Ty::Dyn));
        }
        if sargs.len() > 2 {
            return Ok(self.throw(&format!("type_error(\"super() expected at most 2 arguments, got {}\")", sargs.len())));
        }
        match self.self_of_method() {
            Some((me, c)) => {
                let class = self.class_value(c)?;
                let (mut class, me) = (self.dynamic_ref(&class)?, self.dynamic_ref(&me)?);
                // A method may run while its class is being made.
                let v = self.classes[c].value;
                if class.contains("defined(") && self.vars[v].global && self.is_static(v) {
                    let (g, code) = (self.g(), self.global_code(v));
                    class = self.q(&format!("class_around({}.{}.get())", g, code));
                }
                let class = class.replace(&format!(".get({:?})?", crate::private::shown(self.classes[c].name).as_str()), ".get_class()?");
                Ok(own(self.q(&format!("super_of({}, {})", class, me)), Ty::Dyn))
            }
            None => Ok(self.throw("raise(k::RUNTIME_ERROR, \"super(): no arguments\")")),
        }
    }

    // `super().name(...)` in a class whose objects are structs is a plain call.
    fn super_call(&mut self, sargs: &Vec<Arg>, name: Sym, args: &Vec<Arg>, direct: bool) -> C<Option<Val>> {
        let (me, c) = match self.self_of_method() {
            Some(found) => found,
            None => return Ok(None),
        };
        if !self.classes[c].fixed || !(sargs.is_empty() || sargs.len() == 2) {
            return Ok(None);
        }
        let args = Args { direct, ..self.args(args)? };
        let found = match self.classes[c].base {
            Some(b) => self.find_member(b, name),
            None => None,
        };
        match found {
            Some((_, Member::Method(u) | Member::ClassMethod(u))) => Ok(Some(self.call_unit(u, Some(me), &args)?)),
            Some((_, Member::Static(u))) => Ok(Some(self.call_unit(u, None, &args)?)),
            _ => {
                if name.is("__init__") {
                    return Ok(Some(self.wrapped(&args, none())));
                }
                Ok(None)
            }
        }
    }

    pub fn method_of(&mut self, v: Val, name: Sym, args: Vec<Val>) -> C<Val> {
        self.method_val(v, name, &plain_args(args))
    }

    fn method_call(&mut self, e: &Expr, obj: &Expr, name: Sym, args: &Vec<Arg>, direct: bool) -> C<Val> {
        let v = self.expr(obj)?;
        let v = self.unwrap(v, &format!(".{}", name.text()));
        if let Some(out) = self.special_method(e, &v, name, args)? {
            return Ok(out);
        }
        let args = Args { direct, ..self.args(args)? };
        let above = v.ty == Ty::Dyn && matches!(&obj.k, Ex::Call(f, _) if crate::scope::is_name(f, "super")) && self.is_free(sym("super"));
        if args.lets.is_empty() {
            self.above = above;
            let out = self.method_val(v, name, &args);
            self.above = false;
            return out;
        }
        let mut lets = String::new();
        let v = self.settle_all(v, &mut lets);
        self.above = above;
        let out = self.method_val(v, name, &args)?;
        Ok(if lets.is_empty() { out } else { own(self.wrap(&lets, &self.owned(&out)), out.ty.clone()) })
    }

    // Methods of builtin types that need to see the expressions of their arguments
    fn special_method(&mut self, e: &Expr, v: &Val, name: Sym, args: &Vec<Arg>) -> C<Option<Val>> {
        let text = name.text();
        let plain = args.iter().all(|a| a.kind == ArgKind::Pos);
        match (&v.ty, text.as_str()) {
            (Ty::Int, "bit_length") if args.is_empty() => {
                return Ok(Some(quiet(format!("(64 - {}.unsigned_abs().leading_zeros() as i64)", self.recv(v)), Ty::Int)));
            }
            (Ty::Int, "bit_count") if args.is_empty() => {
                return Ok(Some(quiet(format!("({}.unsigned_abs().count_ones() as i64)", self.recv(v)), Ty::Int)));
            }
            (Ty::Str, "join") if plain && args.len() == 1 => {
                let sep = v.clone();
                let out = self.temp("s");
                let mut is_str = true;
                let code = self.capture(&mut |g: &mut Gen| {
                    let label = g.temp("l");
                    let (out, sep) = (out.clone(), sep.clone());
                    g.each(&args[0].value, &label, &mut |g: &mut Gen, x: Val| {
                        if x.ty != Ty::Str && x.ty != Ty::Bot {
                            is_str = false;
                            return Ok(());
                        }
                        let sep = match literal_str(&sep) {
                            Some(text) => text.to_string(),
                            None => "sep.as_str()".to_string(),
                        };
                        if sep != "\"\"" {
                            g.line(&format!("if first {{ first = false; }} else {{ {}.push_str({}); }}", out, sep));
                        }
                        let show = g.show_into(&x, &out)?;
                        g.line(&show);
                        Ok(())
                    })
                })?;
                if is_str {
                    let sep = self.owned(v);
                    return Ok(Some(own(
                        format!("({{ let sep = {}; let mut first = true; let mut {} = String::new();\n{}Str::from({}) }})", sep, out, code, out),
                        Ty::Str)));
                }
                let (steps, ty) = if let Ex::Comp(_, _, _, _) | Ex::Name(_) | Ex::Attr(_, _) = &args[0].value.k {
                    let x = self.expr(&args[0].value)?;
                    if let Ty::List(s) = &x.ty {
                        if self.slot(*s) == Ty::Dyn {
                            return Ok(Some(own(self.q(&format!("join_list({}, {})", self.by_ref(v), self.by_ref(&x))), Ty::Str)));
                        }
                    }
                    self.steps_of(x)?
                } else {
                    self.steps(&args[0].value, false)?
                };
                self.escape(&ty);
                let sep = self.by_ref(v);
                let items = self.dynamic_vec(&steps, &ty)?;
                return Ok(Some(own(self.q(&format!("join({}, &{})", sep, items)), Ty::Str)));
            }
            (Ty::List(s), "sort") if !args.is_empty() => {
                let mut reverse = "false".to_string();
                let mut key = None;
                for a in args.iter() {
                    match a.kind {
                        ArgKind::Kw(n) if n.is("reverse") => {
                            let r = self.expr(&a.value)?;
                            reverse = self.truthy(&r)?;
                        }
                        ArgKind::Kw(n) if n.is("key") => key = Some(&a.value),
                        _ => return Ok(None),
                    }
                }
                let ty = self.slot(*s);
                let code = match key {
                    Some(k) if !matches!(k.k, Ex::None) => {
                        let f = self.key_function(k, &ty)?;
                        self.q(&format!("{}.sort_by({}, {})", self.recv(v), f, reverse))
                    }
                    _ => self.q(&format!("{}.sort({})", self.recv(v), reverse)),
                };
                return Ok(Some(own(code, Ty::None)));
            }
            (Ty::Dyn, "sort") if args.iter().any(|a| matches!(&a.value.k, Ex::Lambda(d) if self.inline.contains_key(&d.id))) => {
                let mut reverse = "false".to_string();
                let mut key = String::new();
                for a in args.iter() {
                    let is_key = matches!(a.kind, ArgKind::Kw(n) if n.is("key"));
                    if is_key && self.may_be_method(sym("sort")) {
                        // It may be an object with a sort() of its own.
                        return self.keep_whole(a.value.line);
                    }
                    if is_key {
                        key = self.key_function(&a.value, &Ty::Dyn)?;
                    } else {
                        let r = self.expr(&a.value)?;
                        reverse = self.truthy(&r)?;
                    }
                }
                let list = self.q(&format!("<List<V>>::from_v({})", self.by_ref(v)));
                return Ok(Some(own(self.q(&format!("{}.sort_by({}, {})", list, key, reverse)), Ty::None)));
            }
            (Ty::List(s), "extend") if plain && args.len() == 1 => {
                let more = self.expr(&args[0].value)?;
                if let Ty::List(t) = &more.ty {
                    self.unify(*s, *t);
                    return Ok(Some(own(format!("{}.extend({})", self.recv(v), self.by_ref(&more)), Ty::None)));
                }
                let (steps, ty) = if matches!(args[0].value.k, Ex::Call(_, _)) {
                    self.steps(&args[0].value, false)?
                } else {
                    self.steps_of(more)?
                };
                self.flow_slot(*s, &ty);
                let to = self.slot(*s);
                let x = self.cast("x".to_string(), &ty, &to)?;
                let label = self.temp("l");
                let step = self.q("it.step()");
                let code = format!("({{ let to = {}; let mut it = {}; '{}: loop {{ match {} {{ Some(x) => to.append({}), None => break '{} }} }} }})",
                    self.owned(v), steps, label, step, x, label);
                return Ok(Some(own(code, Ty::None)));
            }
            (Ty::Set(s), "update") if plain && args.len() == 1 => {
                let more = self.expr(&args[0].value)?;
                if let Ty::Set(t) = &more.ty {
                    self.unify(*s, *t);
                    return Ok(Some(own(self.q(&format!("{}.update({})", self.recv(v), self.by_ref(&more))), Ty::None)));
                }
                let (steps, ty) = self.steps_of(more)?;
                self.flow_slot(*s, &ty);
                let to = self.slot(*s);
                let x = self.cast("x".to_string(), &ty, &to)?;
                let label = self.temp("l");
                let step = self.q("it.step()");
                let add = self.q(&format!("to.add({})", x));
                let code = format!("({{ let to = {}; let mut it = {}; '{}: loop {{ match {} {{ Some(x) => {}, None => break '{} }} }} }})",
                    self.owned(v), steps, label, step, add, label);
                return Ok(Some(own(code, Ty::None)));
            }
            (Ty::Str, "format") => {
                if let Some(out) = self.format_call(v, args)? {
                    return Ok(Some(out));
                }
            }
            _ => {}
        }
        let _ = e;
        Ok(None)
    }

    // "...".format(...) with a literal text is written out as an f-string would be.
    fn format_call(&mut self, v: &Val, args: &Vec<Arg>) -> C<Option<Val>> {
        let text = match literal_str(v) {
            Some(text) if args.iter().all(|a| a.kind == ArgKind::Pos) => &text[1..text.len() - 1],
            _ => return Ok(None),
        };
        if text.contains('\\') || text.contains("{{") || text.contains("}}") {
            return Ok(None);
        }
        let mut lets = String::new();
        let mut vals = Vec::new();
        for a in args.iter() {
            let x = self.expr(&a.value)?;
            vals.push(self.settle(x, &mut lets));
        }
        let out = self.temp("s");
        let mut code = format!("({{ {}let mut {} = Builder::new(); ", lets, out);
        let mut rest = text;
        let mut next = 0;
        while let Some(open) = rest.find('{') {
            let close = match rest.find('}') {
                Some(c) if c > open => c,
                _ => return Ok(None),
            };
            if open > 0 {
                code.push_str(&format!("{}.push_str(\"{}\"); ", out, &rest[..open]));
            }
            let field = &rest[open + 1..close];
            let (name, spec) = match field.find(':') {
                Some(at) => (&field[..at], &field[at + 1..]),
                None => (field, ""),
            };
            if spec.contains('{') || name.contains('!') {
                return Ok(None);
            }
            let i = if name.is_empty() {
                next += 1;
                next - 1
            } else {
                match name.parse::<usize>() {
                    Ok(i) => i,
                    Err(_) => return Ok(None),
                }
            };
            if i >= vals.len() {
                return Ok(None);
            }
            let x = vals[i].clone();
            if spec.is_empty() {
                let show = self.plain_part(x, &out)?;
                code.push_str(&show);
                code.push(' ');
            } else {
                let made = self.format_val(&x, &format!("\"{}\"", spec))?;
                code.push_str(&format!("{}.add({}.as_bytes()); ", out, made));
            }
            rest = &rest[close + 1..];
        }
        if rest.contains('}') {
            return Ok(None);
        }
        if !rest.is_empty() {
            code.push_str(&format!("{}.push_str(\"{}\"); ", out, rest));
        }
        code.push_str(&format!("{}.end() }})", out));
        Ok(Some(own(code, Ty::Str)))
    }

    // All that steps give, as a vector of dynamic values
    fn dynamic_vec(&mut self, steps: &str, ty: &Ty) -> C<String> {
        let all = self.q(&format!("gather({})", steps));
        if *ty == Ty::Dyn || *ty == Ty::Bot {
            return Ok(all);
        }
        self.escape(ty);
        let x = self.cast("x".to_string(), ty, &Ty::Dyn)?;
        Ok(format!("{}.into_iter().map(|x| {}).collect::<Vec<V>>()", all, x))
    }

    // A closure for the key of sorted(), min(), max() or sort(), which gets a reference to an item
    fn key_function(&mut self, f: &Expr, item: &Ty) -> C<String> {
        let x = self.temp("x");
        let mut lets = String::new();
        let is_len = crate::scope::is_name(f, "len") && self.is_free(sym("len"));
        // Any other function is worked out once.
        let made = if is_len || matches!(f.k, Ex::Lambda(_)) { None } else {
            let v = self.expr(f)?;
            Some(if is_idle(&v) { v } else {
                let k = self.temp("k");
                lets = format!("let {} = {}; ", k, self.owned(&v));
                reference(format!("(&{})", k), v.ty.clone())
            })
        };
        self.fun.errs.push(String::new());
        let out = if let Ex::Lambda(def) = &f.k {
            if self.inline.contains_key(&def.id) && def.params.len() == 1 {
                let v = match self.comp_vars.get(&def.id) {
                    Some(own) => own[0],
                    None => return self.err("an unknown key function"),
                };
                let depth = self.scan.comps.len();
                self.scan.comps.push(v);
                self.flow_var(v.1, item);
                let code = self.capture(&mut |g: &mut Gen| {
                    g.declare_comp_vars(def.id);
                    g.set_comp_var(v.1, &reference(x.clone(), item.clone()))
                })?;
                let body = match &def.body[0].k {
                    St::Return(Some(e)) => self.expr(e)?,
                    _ => return self.err("a key function has to give a value"),
                };
                self.scan.comps.truncate(depth);
                let ty = self.kept(&body.ty);
                own(format!("({{ {} {} }})", code, self.convert(&body, &ty)?), ty)
            } else {
                let f = self.expr(f)?;
                self.call_value(f, vec![reference(x.clone(), item.clone())])?
            }
        } else if let Some(f) = made {
            let v = Val { quiet: true, ..reference(x.clone(), item.clone()) };
            if let Ty::Dyn | Ty::Opt(_) | Ty::None = &f.ty {
                let (f, v) = (self.dynamic_ref(&f)?, self.dynamic_ref(&v)?);
                own(self.q(&format!("call_key({}, {})", f, v)), Ty::Dyn)
            } else {
                self.call_value(f, vec![v])?
            }
        } else {
            self.call_builtin("len", vec![reference(x.clone(), item.clone())])?
        };
        self.fun.errs.pop();
        let ty = if out.ty == Ty::Bot { Ty::Dyn } else { self.kept(&out.ty) };
        let code = self.convert(&out, &ty)?;
        let code = format!("|{}: &{}| -> R<{}> {{ Ok({}) }}", x, self.rty(item), self.rty(&ty), code);
        Ok(if lets.is_empty() { code } else { format!("({{ {}move {} }})", lets, code) })
    }

    // Methods

    pub fn method_val(&mut self, v: Val, name: Sym, args: &Args) -> C<Val> {
        let v = self.unwrap(v, &format!(".{}", name.text()));
        if is_single(&v.ty) && !is_idle(&v) {
            let mut lets = String::new();
            let v = self.settle(v, &mut lets);
            let out = self.method_val(v, name, args)?;
            return Ok(self.after(&lets, &out));
        }
        let out = match &v.ty {
            Ty::Module(_) => {
                let f = self.get_attr(v.clone(), name)?;
                return self.call_val(f, args);
            }
            Ty::Class(c) => match self.find_member(*c, name) {
                Some((_, Member::Method(u) | Member::Static(u))) => return self.call_unit(u, None, args),
                Some((_, Member::ClassMethod(u))) => return self.call_unit(u, Some(quiet("()".to_string(), Ty::Class(*c))), args),
                Some((_, Member::Var(x))) => {
                    let f = self.read_class_var(x, *c, true);
                    return self.call_val(f, args);
                }
                _ => None,
            },
            Ty::Inst(_) => return self.inst_method(v, name, args),
            Ty::List(_) | Ty::Set(_) | Ty::Dict(_, _) | Ty::Str | Ty::Iter(_) | Ty::Row(_) | Ty::Frozen(_) if !args.odd => {
                let out = self.typed_method(&v, &name.text(), args)?;
                if out.is_none() {
                    if let Some(x) = args.pos.iter().find(|x| self.is_open(x)) {
                        return Ok(x.clone());
                    }
                }
                out.map(|out| self.wrapped(args, out))
            }
            _ => None,
        };
        if let Some(out) = out {
            return Ok(out);
        }
        self.dynamic_method(v, name, args)
    }

    pub fn dynamic_method(&mut self, v: Val, name: Sym, args: &Args) -> C<Val> {
        if self.is_unset(&v) {
            return Ok(Val { ty: Ty::Bot, ..v });
        }
        let library = self.modules[self.units[self.fun.unit].module].library;
        if name.is("__class__") && !library && !self.any_class {
            self.any_class = true;
            self.change("a call of the class of a dynamic value");
        }
        if std::mem::replace(&mut self.above, false) || library && name.is("__init__") {
        } else if args.odd || !args.kw.is_empty() {
            self.note_call(name, None);
        } else {
            let tys: Vec<Ty> = args.pos.iter().map(|x| x.ty.clone()).collect();
            self.note_call(name, Some(tys));
        }
        let id = self.name_id(name);
        let code = if is_plain(args) && (self.is_shared(&v) || self.has_shared(args)) && self.is_method_name(name) {
            // A method of the program takes references to its arguments, which need no copies then.
            let mut parts = vec![self.dynamic_ref(&v)?];
            for x in args.pos.iter() {
                parts.push(self.dynamic_ref(x)?);
            }
            format!("call_method_refs({}, &[{}])", id, parts.join(", "))
        } else {
            let me = self.dynamic(&v)?;
            let (a, k) = self.dynamic_args(vec![me], args)?;
            format!("call_method({}, {}, {})", id, a, k)
        };
        let out = own(self.q(&code), Ty::Dyn);
        Ok(self.wrapped(args, out))
    }

    // An argument as an int, `Some(int)` or None, for the bounds of a search
    fn bound_arg(&mut self, args: &Args, i: usize) -> C<Option<String>> {
        if i >= args.pos.len() {
            return Ok(Some("None".to_string()));
        }
        let v = &args.pos[i];
        Ok(match &v.ty {
            Ty::Int | Ty::Bool => Some(format!("Some({})", self.convert(v, &Ty::Int)?)),
            Ty::None => Some("None".to_string()),
            _ => None,
        })
    }

    // A method of a builtin type whose arguments have types that are known. None leaves it to the runtime.
    fn typed_method(&mut self, v: &Val, name: &str, args: &Args) -> C<Option<Val>> {
        Ok(match self.find_method(v, name, args)? {
            Some(out) => {
                let code = self.brief(&[v], out.code.clone());
                Some(Val { code, ..out })
            }
            None => None,
        })
    }

    fn find_method(&mut self, v: &Val, name: &str, args: &Args) -> C<Option<Val>> {
        let n = args.pos.len();
        if !args.kw.is_empty() {
            return Ok(None);
        }
        let quiet_args = args.pos.iter().all(|a| a.quiet);
        let recv = if quiet_args { self.peek(v) } else { self.recv(v) };
        let ty = v.ty.clone();
        let is_int = |t: &Ty| matches!(t, Ty::Int | Ty::Bool);
        Ok(match &ty {
            Ty::List(s) => {
                let item = self.slot(*s);
                let plain = !self.runs_code(&item);
                match (name, n) {
                    ("append", 1) => {
                        self.flow_slot(*s, &args.pos[0].ty);
                        let item = self.slot(*s);
                        let x = self.convert(&args.pos[0], &item)?;
                        Some(own(format!("{}.append({})", recv, x), Ty::None))
                    }
                    ("pop", 0) => Some(own(self.q(&format!("{}.pop()", recv)), item)),
                    ("pop", 1) if is_int(&args.pos[0].ty) || args.pos[0].ty == Ty::Dyn => {
                        let i = match &args.pos[0].ty {
                            Ty::Dyn => self.q(&format!("to_index({})", self.by_ref(&args.pos[0]))),
                            _ => self.convert(&args.pos[0], &Ty::Int)?,
                        };
                        Some(own(self.q(&format!("{}.pop_at({})", recv, i)), item))
                    }
                    ("insert", 2) if is_int(&args.pos[0].ty) => {
                        self.flow_slot(*s, &args.pos[1].ty);
                        let item = self.slot(*s);
                        let i = self.convert(&args.pos[0], &Ty::Int)?;
                        let x = self.convert(&args.pos[1], &item)?;
                        Some(own(format!("{}.insert({}, {})", recv, i, x), Ty::None))
                    }
                    ("reverse", 0) => Some(own(format!("{}.reverse()", recv), Ty::None)),
                    ("clear", 0) => Some(own(format!("{}.clear()", recv), Ty::None)),
                    ("copy", 0) => Some(own(format!("{}.copy()", recv), ty.clone())),
                    ("sort", 0) => {
                        let recv = if plain { recv } else { self.recv(v) };
                        Some(own(self.q(&format!("{}.sort(false)", recv)), Ty::None))
                    }
                    ("index" | "count" | "remove", 1) if self.rty(&args.pos[0].ty) == self.rty(&item) => {
                        let x = self.by_ref(&args.pos[0]);
                        let recv = if plain { recv } else { self.recv(v) };
                        Some(match name {
                            "index" => own(self.q(&format!("{}.index({}, None, None)", recv, x)), Ty::Int),
                            "count" => own(self.q(&format!("{}.count({})", recv, x)), Ty::Int),
                            _ => own(self.q(&format!("{}.remove({})", recv, x)), Ty::None),
                        })
                    }
                    ("extend", 1) => {
                        if let Ty::List(t) = &args.pos[0].ty {
                            self.unify(*s, *t);
                            Some(own(format!("{}.extend({})", recv, self.by_ref(&args.pos[0])), Ty::None))
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            }
            Ty::Row(s) => {
                let item = self.slot(*s);
                match (name, n) {
                    ("index" | "count", 1) if self.rty(&item) == self.rty(&args.pos[0].ty) => {
                        let x = self.by_ref(&args.pos[0]);
                        Some(own(self.q(&format!("{}.{}({})", self.recv(v), name, x)), Ty::Int))
                    }
                    _ => None,
                }
            }
            Ty::Frozen(s) => {
                let (inner, other) = match args.pos.first() {
                    Some(x) => match &x.ty {
                        Ty::Set(t) => (Some(*t), self.by_ref(x)),
                        Ty::Frozen(t) => (Some(*t), format!("&{}.0", self.recv(x))),
                        _ => (None, String::new()),
                    },
                    None => (None, String::new()),
                };
                match (name, n, inner) {
                    ("copy", 0, _) => Some(own(self.owned(v), ty.clone())),
                    ("union" | "intersection" | "difference" | "symmetric_difference", 1, Some(t)) => {
                        self.unify(*s, t);
                        Some(own(format!("Frozen({})", self.q(&format!("{}.0.{}({})", self.recv(v), name, other))), ty.clone()))
                    }
                    ("issubset" | "isdisjoint", 1, Some(t)) => {
                        self.unify(*s, t);
                        let run = if name == "issubset" { "is_subset" } else { "is_disjoint" };
                        Some(own(self.q(&format!("{}.0.{}({})", self.recv(v), run, other)), Ty::Bool))
                    }
                    ("issuperset", 1, Some(t)) => {
                        self.unify(*s, t);
                        Some(own(self.q(&format!("({}).is_subset(&{}.0)", other, self.recv(v))), Ty::Bool))
                    }
                    ("isdisjoint" | "issuperset", 1, None) => self.set_test(name, format!("{}.0", self.recv(v)), &self.slot(*s), args)?,
                    _ => None,
                }
            }
            Ty::Set(s) => {
                let item = self.slot(*s);
                match (name, n) {
                    ("add", 1) => {
                        self.flow_slot(*s, &args.pos[0].ty);
                        let item = self.slot(*s);
                        let x = self.convert(&args.pos[0], &item)?;
                        Some(own(self.q(&format!("{}.add({})", self.recv(v), x)), Ty::None))
                    }
                    ("remove" | "discard", 1) => {
                        self.flow_slot(*s, &args.pos[0].ty);
                        let item = self.slot(*s);
                        let x = self.key_ref(&args.pos[0], &item)?;
                        let code = self.q(&format!("{}.{}({})", self.recv(v), name, x));
                        Some(own(if name == "discard" { format!("({{ let _ = {}; }})", code) } else { code }, Ty::None))
                    }
                    ("pop", 0) => Some(own(self.q(&format!("{}.pop()", self.recv(v))), item)),
                    ("clear", 0) => Some(own(format!("{}.clear()", self.recv(v)), Ty::None)),
                    ("copy", 0) => Some(own(self.q(&format!("{}.copy()", self.recv(v))), ty.clone())),
                    ("union" | "intersection" | "difference" | "symmetric_difference" | "issubset" | "issuperset" | "isdisjoint"
                        | "difference_update" | "intersection_update" | "symmetric_difference_update", 1) => {
                        if let Ty::Set(t) = &args.pos[0].ty {
                            self.unify(*s, *t);
                            let (a, b) = (self.recv(v), self.by_ref(&args.pos[0]));
                            Some(match name {
                                "issubset" => own(self.q(&format!("{}.is_subset({})", a, b)), Ty::Bool),
                                "issuperset" => own(self.q(&format!("{}.is_subset(&{})", self.recv(&args.pos[0]), a)), Ty::Bool),
                                "isdisjoint" => own(self.q(&format!("{}.is_disjoint({})", a, b)), Ty::Bool),
                                "symmetric_difference_update" => own(self.q(&format!("{}.symmetric_update({})", a, b)), Ty::None),
                                "difference_update" => own(format!("{}.take_over(&{})", a, self.q(&format!("{}.difference({})", a, b))), Ty::None),
                                "intersection_update" => own(format!("{}.take_over(&{})", a, self.q(&format!("{}.intersection({})", a, b))), Ty::None),
                                _ => own(self.q(&format!("{}.{}({})", a, name, b)), ty.clone()),
                            })
                        } else if name == "isdisjoint" || name == "issuperset" {
                            self.set_test(name, self.recv(v), &item, args)?
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            }
            Ty::Dict(k, w) => {
                match (name, n) {
                    ("get" | "pop" | "setdefault", 1 | 2) => {
                        self.flow_slot(*k, &args.pos[0].ty);
                        let kt = self.slot(*k);
                        let recv = if self.runs_code(&kt) { self.recv(v) } else { recv };
                        if name == "pop" && n == 1 {
                            let key = self.key_ref(&args.pos[0], &kt)?;
                            return Ok(Some(own(self.q(&format!("{}.pop({})", recv, key)), self.slot(*w))));
                        }
                        if name == "setdefault" {
                            let key = self.convert(&args.pos[0], &kt)?;
                            let default = if n == 2 { args.pos[1].clone() } else { none() };
                            self.flow_slot(*w, &default.ty);
                            let wt = self.slot(*w);
                            let default = self.convert(&default, &wt)?;
                            return Ok(Some(own(self.q(&format!("{}.set_default({}, {})", recv, key, default)), wt)));
                        }
                        let key = self.key_ref(&args.pos[0], &kt)?;
                        let wt = self.slot(*w);
                        if n == 1 || args.pos[1].ty == Ty::None {
                            let out = opt(wt.clone());
                            let find = self.q(&format!("{}.find({})", recv, key));
                            let code = match &wt {
                                Ty::Dyn | Ty::Bot => format!("{}.unwrap_or(V::None)", find),
                                Ty::Opt(_) => format!("{}.unwrap_or(None)", find),
                                Ty::None => format!("{}.unwrap_or(())", find),
                                _ => find,
                            };
                            if name == "pop" {
                                let gone = self.q(&format!("{}.take({})", recv, key));
                                let code = match &wt {
                                    Ty::Dyn | Ty::Bot => format!("{}.unwrap_or(V::None)", gone),
                                    Ty::Opt(_) => format!("{}.unwrap_or(None)", gone),
                                    Ty::None => format!("{}.unwrap_or(())", gone),
                                    _ => gone,
                                };
                                return Ok(Some(own(code, out)));
                            }
                            return Ok(Some(own(code, out)));
                        }
                        // The default may have a wider type than the values.
                        let default = args.pos[1].clone();
                        let out = self.kept_join(&wt, &default.ty);
                        let default = self.convert(&default, &out)?;
                        let find = self.q(&format!("{}.{}({})", recv, if name == "pop" { "take" } else { "find" }, key));
                        if self.same_ty(&wt, &out) {
                            return Ok(Some(own(format!("{}.unwrap_or({})", find, default), out)));
                        }
                        let x = self.cast("x".to_string(), &wt, &out)?;
                        Some(own(format!("(match {} {{ Some(x) => {}, None => {} }})", find, x, default), out))
                    }
                    ("clear", 0) => Some(own(format!("{}.clear()", recv), Ty::None)),
                    ("copy", 0) => Some(own(format!("{}.copy()", recv), ty.clone())),
                    ("popitem", 0) => Some(own(self.q(&format!("{}.popitem(true)", recv)), tuple_of(vec![self.slot(*k), self.slot(*w)]))),
                    ("update", 1) => {
                        if let Ty::Dict(a, b) = &args.pos[0].ty {
                            self.unify(*k, *a);
                            self.unify(*w, *b);
                            Some(own(self.q(&format!("{}.update({})", self.recv(v), self.by_ref(&args.pos[0]))), Ty::None))
                        } else {
                            None
                        }
                    }
                    _ => None,
                }
            }
            Ty::Str => self.str_method(&recv, name, args)?,
            Ty::Iter(_) => None,
            _ => None,
        })
    }

    fn str_method(&mut self, recv: &str, name: &str, args: &Args) -> C<Option<Val>> {
        let n = args.pos.len();
        let is_str = |i: usize| i < n && args.pos[i].ty == Ty::Str;
        let s = |g: &Gen, i: usize| g.by_ref(&args.pos[i]);
        Ok(match (name, n) {
            ("upper" | "lower" | "title" | "capitalize" | "swapcase" | "casefold", 0) => Some(quiet(format!("{}.{}()", recv, name), Ty::Str)),
            ("strip" | "lstrip" | "rstrip", 0 | 1) => {
                let set = if n == 0 || args.pos[0].ty == Ty::None { "None".to_string() } else if is_str(0) { format!("Some({})", s(self, 0)) } else {
                    return Ok(None);
                };
                Some(quiet(format!("{}.strip({}, {}, {})", recv, set, name != "rstrip", name != "lstrip"), Ty::Str))
            }
            ("startswith" | "endswith", 1 | 2 | 3) if is_str(0) => {
                let (a, b) = (self.bound_arg(args, 1)?, self.bound_arg(args, 2)?);
                match (a, b) {
                    (Some(a), Some(b)) => {
                        let f = if name == "startswith" { "starts" } else { "ends" };
                        Some(quiet(format!("{}.{}({}, {}, {})", recv, f, s(self, 0), a, b), Ty::Bool))
                    }
                    _ => None,
                }
            }
            ("find" | "rfind" | "index" | "rindex" | "count", 1 | 2 | 3) if is_str(0) => {
                let (a, b) = (self.bound_arg(args, 1)?, self.bound_arg(args, 2)?);
                match (a, b) {
                    (Some(a), Some(b)) => {
                        let code = format!("{}.{}({}, {}, {})", recv, name, s(self, 0), a, b);
                        Some(own(if name.ends_with("index") { self.q(&code) } else { code }, Ty::Int))
                    }
                    _ => None,
                }
            }
            ("replace", 2 | 3) if is_str(0) && is_str(1) => {
                let count = if n == 3 { self.convert(&args.pos[2], &Ty::Int)? } else { "-1i64".to_string() };
                Some(quiet(format!("{}.replace({}, {}, {})", recv, s(self, 0), s(self, 1), count), Ty::Str))
            }
            ("split" | "rsplit", 0 | 1 | 2) => {
                let sep = if n == 0 || args.pos[0].ty == Ty::None { "None".to_string() } else if is_str(0) { format!("Some({})", s(self, 0)) } else {
                    return Ok(None);
                };
                let max = if n == 2 { self.convert(&args.pos[1], &Ty::Int)? } else { "-1i64".to_string() };
                let code = self.q(&format!("{}.{}({}, {})", recv, name, sep, max));
                Some(self.str_list(code)?)
            }
            ("splitlines", 0) => {
                Some(self.str_list(format!("{}.splitlines(false)", recv))?)
            }
            ("partition" | "rpartition", 1) if is_str(0) => {
                let code = self.q(&format!("{}.partition({}, {})", recv, s(self, 0), name == "rpartition"));
                Some(own(code, tuple_of(vec![Ty::Str, Ty::Str, Ty::Str])))
            }
            ("removeprefix" | "removesuffix", 1) if is_str(0) => Some(quiet(format!("{}.{}({})", recv, name, s(self, 0)), Ty::Str)),
            ("isupper", 0) => Some(quiet(format!("{}.is_case(true)", recv), Ty::Bool)),
            ("islower", 0) => Some(quiet(format!("{}.is_case(false)", recv), Ty::Bool)),
            ("isdigit" | "isalpha" | "isalnum" | "isspace" | "isidentifier", 0) => {
                Some(own(self.q(&format!("{}.test({})", recv, quote(name))), Ty::Bool))
            }
            ("zfill", 1) if args.pos[0].ty == Ty::Int => Some(quiet(format!("{}.zfill({})", recv, self.owned(&args.pos[0])), Ty::Str)),
            ("ljust" | "rjust" | "center", 1 | 2) if args.pos[0].ty == Ty::Int && (n == 1 || is_str(1)) => {
                let fill = if n == 2 { format!("Some({})", s(self, 1)) } else { "None".to_string() };
                let align = match name {
                    "ljust" => '<',
                    "rjust" => '>',
                    _ => '^',
                };
                Some(own(self.q(&format!("{}.pad({}, {}, '{}')", recv, self.owned(&args.pos[0]), fill, align)), Ty::Str))
            }
            _ => None,
        })
    }

    // A new list of strings that the code gives. Its slot is the same for all of a line of the program.
    fn str_list(&mut self, code: String) -> C<Val> {
        let s = self.site(self.line + 1_000_000_000, 500 + self.fun.unit);
        self.flow_slot(s, &Ty::Str);
        let ty = self.slot(s);
        if ty == Ty::Str {
            return Ok(own(code, Ty::List(s)));
        }
        let x = self.cast("x".to_string(), &Ty::Str, &ty)?;
        Ok(own(format!("List::of({}.items().into_iter().map(|x| {}).collect())", code, x), Ty::List(s)))
    }

    // Builtin functions

    // set.isdisjoint() and set.issuperset() of something that isn't a set
    fn set_test(&mut self, name: &str, set: String, item: &Ty, args: &Args) -> C<Option<Val>> {
        if !matches!(args.pos[0].ty, Ty::List(_) | Ty::Str | Ty::Dict(_, _) | Ty::Row(_) | Ty::Range | Ty::Iter(_)) {
            return Ok(None);
        }
        let (steps, ty) = self.steps_of(args.pos[0].clone())?;
        if self.rty(&ty) != self.rty(item) {
            return Ok(None);
        }
        let run = if name == "isdisjoint" { "has_none" } else { "has_all" };
        Ok(Some(own(self.q(&format!("{}(&{}, {})", run, set, steps)), Ty::Bool)))
    }

    // tuple(x) or frozenset(x), where the compiler finds a type for the items
    fn fixed_items(&mut self, e: &Expr, from: &Expr, is_row: bool) -> C<Option<Val>> {
        let s = self.site(e.id, 0);
        let fits = |g: &Gen| {
            let t = g.slot(s);
            t != Ty::Dyn && !is_single(&t) && !g.has_dict(&t)
        };
        if !fits(self) {
            return Ok(None);
        }
        let ty = if is_row { Ty::Row(s) } else { Ty::Frozen(s) };
        let code = if let Ex::Comp(CompKind::Gen, _, _, _) = &from.k {
            let made = self.collect_comp(e, from, is_row)?;
            if is_row { format!("Row::of({}.into_items())", made.code) } else { format!("Frozen({})", made.code) }
        } else {
            let (steps, ty) = self.steps(from, false)?;
            self.flow_slot(s, &ty);
            let to = self.slot(s);
            let steps = self.steps_as(steps, &ty, &to)?;
            self.q(&format!("{}({})", if is_row { "to_row" } else { "to_frozen" }, steps))
        };
        // Without a type for the items the values are dynamic ones, which costs less.
        if !fits(self) { 
            self.change("the items of a tuple");
            return Ok(Some(Val { ty: Ty::Bot, ..quiet("V::None".to_string(), Ty::Bot) }));
        }
        Ok(Some(own(code, ty)))
    }

    pub fn call_builtin(&mut self, name: &str, args: Vec<Val>) -> C<Val> {
        let args = plain_args(args);
        if let Some(out) = self.typed_builtin(name, &args)? {
            return Ok(out);
        }
        self.dynamic_builtin(name, &args)
    }

    fn dynamic_builtin(&mut self, name: &str, args: &Args) -> C<Val> {
        if let Some(v) = args.pos.iter().find(|v| self.is_open(v)) {
            return Ok(v.clone());
        }
        let (a, k) = self.dynamic_args(Vec::new(), args)?;
        let name = if name == "quit" { "exit" } else { name };
        let code = match builtin_class_id(name) {
            Some(id) if !is_builtin(name) => format!("construct_builtin({}, {}, {})", id, a, k),
            _ => format!("b_{}({}, {})", name, a, k),
        };
        let out = own(self.q(&code), Ty::Dyn);
        Ok(self.wrapped(args, out))
    }

    fn typed_builtin(&mut self, name: &str, args: &Args) -> C<Option<Val>> {
        if args.odd || !args.kw.is_empty() {
            return Ok(None);
        }
        let n = args.pos.len();
        if n == 0 {
            return Ok(match name {
                "int" => Some(quiet("0i64".to_string(), Ty::Int)),
                "float" => Some(quiet("0.0f64".to_string(), Ty::Float)),
                "str" => Some(quiet("Str::new(\"\")".to_string(), Ty::Str)),
                "bool" => Some(quiet("false".to_string(), Ty::Bool)),
                _ => None,
            });
        }
        let v = args.pos[0].clone();
        let v = if matches!(name, "len" | "abs" | "ord" | "round" | "int" | "float") { self.unwrap(v, name) } else { v };
        let is_quiet = v.quiet;
        if self.is_open(&v) {
            let ty = match name {
                "len" | "ord" | "hash" | "id" => Ty::Int,
                "float" => Ty::Float,
                "str" | "repr" | "chr" | "ascii" | "hex" | "bin" | "oct" | "format" => Ty::Str,
                "bool" | "callable" | "isinstance" | "issubclass" | "hasattr" => Ty::Bool,
                _ => Ty::Bot,
            };
            return Ok(Some(Val { ty, ..v }));
        }
        let out = match (name, n) {
            ("len", 1) => match &v.ty {
                Ty::List(_) | Ty::Set(_) | Ty::Dict(_, _) | Ty::Str | Ty::Row(_) | Ty::Frozen(_) => {
                    return Ok(Some(Val { quiet: is_quiet, ..own(self.brief(&[&v], format!("{}.len()", self.peek(&v))), Ty::Int) }));
                }
                Ty::Range => return Ok(Some(own(format!("{}.len()", self.recv(&v)), Ty::Int))),
                Ty::Tuple(items) if is_idle(&v) => return Ok(Some(quiet(int_literal(items.len() as i64), Ty::Int))),
                Ty::Inst(c) if self.has_member(*c, sym("__len__")) => {
                    let out = self.method_of(v.clone(), sym("__len__"), Vec::new())?;
                    if out.ty == Ty::Int { Some(out) } else {
                        let out = self.dynamic_ref(&out)?;
                        Some(own(self.q(&format!("to_index({})", out)), Ty::Int))
                    }
                }
                _ => {
                    let v = self.dynamic_ref(&v)?;
                    Some(own(self.q(&format!("length({})", v)), Ty::Int))
                }
            },
            ("abs", 1) => match &v.ty {
                Ty::Int | Ty::Bool => {
                    let x = self.convert(&v, &Ty::Int)?;
                    Some(own(self.q(&format!("abs({})", x)), Ty::Int))
                }
                Ty::Float => Some(own(format!("{}.abs()", self.owned(&v)), Ty::Float)),
                Ty::Num => Some(own(self.q(&format!("num_abs({})", self.owned(&v))), Ty::Num)),
                Ty::Inst(c) if self.has_member(*c, sym("__abs__")) => return Ok(Some(self.method_of(v.clone(), sym("__abs__"), Vec::new())?)),
                _ => None,
            },
            ("int", 1) => match &v.ty {
                Ty::Int | Ty::Bool => Some(own(self.convert(&v, &Ty::Int)?, Ty::Int)),
                Ty::Float if !self.is_wide() => Some(own(self.q(&format!("float_int({})", self.owned(&v))), Ty::Int)),
                Ty::Num if !self.is_wide() => Some(own(self.q(&format!("float_int({}.float())", self.owned(&v))), Ty::Int)),
                Ty::Str if !self.is_wide() => Some(own(self.q(&format!("{}.to_int()", self.recv(&v))), Ty::Int)),
                _ => {
                    let v = self.dynamic_ref(&v)?;
                    Some(own(self.q(&format!("to_int_v({})", v)), Ty::Dyn))
                }
            },
            ("float", 1) => match &v.ty {
                Ty::Int | Ty::Float | Ty::Num => Some(own(self.convert(&v, &Ty::Float)?, Ty::Float)),
                Ty::Str => Some(own(self.q(&format!("{}.to_float()", self.recv(&v))), Ty::Float)),
                _ => {
                    let v = self.dynamic_ref(&v)?;
                    Some(own(self.q(&format!("to_float_v({})", v)), Ty::Float))
                }
            },
            ("str", 1) => Some(self.text_of(&v, false)?),
            ("repr", 1) => Some(self.text_of(&v, true)?),
            ("bool", 1) => Some(own(self.truthy(&v)?, Ty::Bool)),
            ("ord", 1) if v.ty == Ty::Str => Some(own(self.q(&format!("{}.ord()", self.recv(&v))), Ty::Int)),
            ("chr", 1) if v.ty == Ty::Int => Some(own(self.q(&format!("chr({})", self.owned(&v))), Ty::Str)),
            ("hash", 1) => match &v.ty {
                Ty::List(_) | Ty::Set(_) | Ty::Dict(_, _) | Ty::Bot | Ty::Dyn => None,
                t if is_single(t) => None,
                _ => Some(own(self.q(&format!("{}.hash()", self.recv(&v))), Ty::Int)),
            },
            ("round", 1) => match &v.ty {
                Ty::Float if !self.is_wide() => Some(own(self.q(&format!("round({})", self.owned(&v))), Ty::Int)),
                Ty::Int => Some(v.clone()),
                _ => None,
            },
            ("round", 2) if args.pos[1].ty == Ty::Int => match &v.ty {
                Ty::Float => Some(own(self.q(&format!("round_to({}, {})", self.owned(&v), self.owned(&args.pos[1]))), Ty::Float)),
                Ty::Int => Some(own(self.q(&format!("round_int({}, {})", self.owned(&v), self.owned(&args.pos[1]))), Ty::Int)),
                _ => None,
            },
            ("divmod", 2) => match (&v.ty, &args.pos[1].ty) {
                (Ty::Int, Ty::Int) => {
                    let code = self.q(&format!("divmod({}, {})", self.owned(&v), self.owned(&args.pos[1])));
                    Some(own(code, tuple_of(vec![Ty::Int, Ty::Int])))
                }
                (Ty::Float, Ty::Int | Ty::Float) | (Ty::Int, Ty::Float) => {
                    let (a, b) = (self.convert(&v, &Ty::Float)?, self.convert(&args.pos[1], &Ty::Float)?);
                    Some(own(self.q(&format!("float_divmod({}, {})", a, b)), tuple_of(vec![Ty::Float, Ty::Float])))
                }
                _ => None,
            },
            ("pow", 2) => return Ok(Some(self.binary("**", v, args.pos[1].clone())?)),
            ("pow", 3) if args.pos.iter().all(|a| a.ty == Ty::Int) => {
                let parts: Vec<String> = args.pos.iter().map(|a| self.owned(a)).collect();
                Some(own(self.q(&format!("power_modulo({})", parts.join(", "))), Ty::Int))
            }
            ("min" | "max", 2 | 3 | 4) => return self.best_of(name == "max", &args.pos),
            ("sum", 1) => {
                let item = match &v.ty {
                    Ty::List(s) | Ty::Set(s) | Ty::Iter(s) | Ty::Dict(s, _) | Ty::Row(s) | Ty::Frozen(s) => self.slot(*s),
                    Ty::Range => Ty::Int,
                    _ => return Ok(None),
                };
                let (name, from, ty) = match item {
                    Ty::Int if !self.is_wide() => ("sum_ints", "0i64", Ty::Int),
                    Ty::Float => ("sum_floats", "Num::I(0)", Ty::Num),
                    _ => return Ok(None),
                };
                let (steps, _) = self.steps_of(v)?;
                Some(own(self.q(&format!("{}({}, {})", name, steps, from)), ty))
            }
            ("isinstance", 2) => None,
            ("issubclass", 2) if args.kw.is_empty() => {
                let (v, class) = (self.dynamic_ref(&v)?, self.dynamic_ref(&args.pos[1])?);
                Some(own(self.q(&format!("issubclass({}, {})", v, class)), Ty::Bool))
            }
            ("id", 1) => {
                let v = self.dynamic_ref(&v)?;
                Some(own(format!("id({})", v), Ty::Int))
            }
            ("callable", 1) if is_single(&v.ty) => Some(quiet(format!("{}", !matches!(v.ty, Ty::Module(_))), Ty::Bool)),
            ("callable", 1) => {
                let v = self.dynamic(&v)?;
                Some(own(self.q(&format!("truth(&{})", self.q(&format!("b_callable(&[{}], &[])", v)))), Ty::Bool))
            }
            ("next", 1 | 2) => match &v.ty {
                Ty::Iter(s) => {
                    let ty = self.slot(*s);
                    if n == 1 {
                        Some(own(self.q(&format!("{}.take()", self.recv(&v))), ty))
                    } else {
                        let out = self.kept_join(&ty, &args.pos[1].ty);
                        let default = self.convert(&args.pos[1], &out)?;
                        let x = self.cast("x".to_string(), &ty, &out)?;
                        let step = self.q(&format!("{}.0.next()", self.recv(&v)));
                        Some(own(format!("(match {} {{ Some(x) => {}, None => {} }})", step, x, default), out))
                    }
                }
                Ty::Inst(c) if n == 1 && self.has_member(*c, sym("__next__")) => {
                    return Ok(Some(self.method_of(v.clone(), sym("__next__"), Vec::new())?));
                }
                _ => None,
            },
            ("hex" | "bin" | "oct" | "format" | "ascii" | "input", _) => {
                let (a, k) = self.dynamic_args(Vec::new(), args)?;
                let code = self.q(&format!("b_{}({}, {})", name, a, k));
                Some(own(self.q(&format!("Str::from_v(&{})", code)), Ty::Str))
            }
            ("hasattr", 2) => {
                if let (Ty::Module(m), Some(name)) = (&v.ty, crate::expr::literal_str(&args.pos[1])) {
                    if let Some(has) = self.module_has(*m, sym(&name[1..name.len() - 1])) {
                        return Ok(Some(quiet(has.to_string(), Ty::Bool)));
                    }
                }
                self.note_named_attr(&args.pos[1]);
                let name = crate::expr::literal_str(&args.pos[1]).map(|text| text[1..text.len() - 1].to_string());
                if let (Ty::Dyn, Some(name), true) = (&v.ty, name, is_plain(args)) {
                    if !name.contains('\\') {
                        let id = self.name_id(sym(&name));
                        return Ok(Some(own(self.q(&format!("hasattr({}, {})", self.by_ref(&v), id)), Ty::Bool)));
                    }
                }
                let (a, k) = self.dynamic_args(Vec::new(), args)?;
                Some(own(self.q(&format!("truth(&{})", self.q(&format!("b_hasattr({}, {})", a, k)))), Ty::Bool))
            }
            _ => None,
        };
        Ok(out.map(|out| Val { quiet: false, ..out }))
    }

    // min(a, b, ..) and max(a, b, ..)
    fn best_of(&mut self, largest: bool, vals: &Vec<Val>) -> C<Option<Val>> {
        let mut ty = Ty::Bot;
        for v in vals.iter() {
            if !is_number(&v.ty) && v.ty != Ty::Str {
                return Ok(None);
            }
            if !is_number(&v.ty) != !is_number(&vals[0].ty) {
                return Ok(None);
            }
            ty = if v.ty == Ty::Bool { self.join(&ty, &Ty::Int) } else { self.join(&ty, &v.ty) };
        }
        if vals.iter().any(|v| v.ty == Ty::Bool) {
            return Ok(None);
        }
        let mut lets = String::new();
        let first = self.convert(&vals[0], &ty)?;
        let t = self.temp("b");
        lets.push_str(&format!("let mut {}: {} = {}; ", t, self.rty(&ty), first));
        for v in vals[1..].iter() {
            let x = self.temp("b");
            let code = self.convert(v, &ty)?;
            lets.push_str(&format!("let {}: {} = {}; ", x, self.rty(&ty), code));
            let (a, b) = (place(x.clone(), ty.clone()), place(t.clone(), ty.clone()));
            let test = self.compare(if largest { ">" } else { "<" }, &a, &b)?;
            lets.push_str(&format!("if {} {{ {} = {}; }} ", test, t, x));
        }
        Ok(Some(own(format!("({{ {}{} }})", lets, t), ty)))
    }

    fn flag_arg(&mut self, args: &Vec<Arg>, name: &str) -> C<String> {
        for a in args.iter() {
            if matches!(a.kind, ArgKind::Kw(n) if n.is(name)) {
                let v = self.expr(&a.value)?;
                return self.truthy(&v);
            }
        }
        Ok("false".to_string())
    }

    fn builtin_call(&mut self, e: &Expr, name: &str, args: &Vec<Arg>) -> C<Val> {
        let plain = args.iter().all(|a| a.kind == ArgKind::Pos);
        let only = |names: &[&str]| args.iter().all(|a| match a.kind {
            ArgKind::Pos => true,
            ArgKind::Kw(n) => names.iter().any(|x| n.is(x)),
            _ => false,
        });
        let count = args.iter().filter(|a| a.kind == ArgKind::Pos).count();
        let key = args.iter().find(|a| matches!(a.kind, ArgKind::Kw(n) if n.is("key"))).map(|a| &a.value);
        let key = match key {
            Some(k) if matches!(k.k, Ex::None) => None,
            k => k,
        };
        match name {
            "print" => return self.print(args),
            "super" => return self.super_value(args),
            "isinstance" if plain && count == 2 => {
                let v = self.expr(&args[0].value)?;
                let code = self.is_instance(&v, &args[1].value)?;
                return Ok(own(code, Ty::Bool));
            }
            "type" if plain && count == 1 => {
                let v = self.expr(&args[0].value)?;
                return self.type_of(v);
            }
            // The class is from the module that calls it.
            "type" if plain && count == 3 && args.len() == 3 => {
                let module = self.shown_module(self.units[self.fun.unit].module);
                let mut parts = Vec::new();
                for a in args.iter() {
                    let v = self.expr(&a.value)?;
                    parts.push(self.dynamic_ref(&v)?);
                }
                return Ok(own(self.q(&format!("type_in({}, {:?})", parts.join(", "), module)), Ty::Dyn));
            }
            "range" if plain => {
                if let Some(code) = self.range(args)? {
                    return Ok(own(code, Ty::Range));
                }
            }
            "list" | "set" | "tuple" | "sorted" | "frozenset" if only(&["key", "reverse"]) && count == 1 => {
                if name == "list" && args.len() == 1 && matches!(args[0].value.k, Ex::Name(_) | Ex::Attr(_, _) | Ex::Index(_, _) | Ex::List(_)) {
                    let v = self.expr(&args[0].value)?;
                    if let Ty::List(_) = &v.ty {
                        return Ok(own(format!("{}.copy()", self.recv(&v)), self.fresh_list(e, &v.ty)));
                    }
                }
                if name == "list" || name == "set" {
                    if let Ex::Comp(CompKind::Gen, _, _, _) = &args[0].value.k {
                        return self.collect_comp(e, &args[0].value, name == "list");
                    }
                }
                if name == "tuple" || name == "frozenset" {
                    if let Some(v) = self.fixed_items(e, &args[0].value, name == "tuple")? {
                        return Ok(v);
                    }
                }
                let (steps, ty) = self.steps(&args[0].value, false)?;
                let s = self.site(e.id, 0);
                match name {
                    "list" => {
                        self.flow_slot(s, &ty);
                        let to = self.slot(s);
                        let steps = self.steps_as(steps, &ty, &to)?;
                        return Ok(own(self.q(&format!("to_list({})", steps)), Ty::List(s)));
                    }
                    "set" => {
                        self.flow_slot(s, &ty);
                        let to = self.slot(s);
                        let steps = self.steps_as(steps, &ty, &to)?;
                        return Ok(own(self.q(&format!("to_set({})", steps)), Ty::Set(s)));
                    }
                    "sorted" => {
                        self.flow_slot(s, &ty);
                        let to = self.slot(s);
                        let steps = self.steps_as(steps, &ty, &to)?;
                        let reverse = self.flag_arg(args, "reverse")?;
                        let code = match key {
                            Some(k) => {
                                let f = self.key_function(k, &to)?;
                                format!("sorted_by({}, {}, {})", steps, f, reverse)
                            }
                            None => format!("sorted({}, {})", steps, reverse),
                        };
                        return Ok(own(self.q(&code), Ty::List(s)));
                    }
                    _ => {
                        let items = self.dynamic_vec(&steps, &ty)?;
                        let code = if name == "tuple" { format!("tuple({})", items) } else { self.q(&format!("frozen({})", items)) };
                        return Ok(own(code, Ty::Dyn));
                    }
                }
            }
            "list" | "set" | "dict" if args.is_empty() => {
                let (s, w) = (self.site(e.id, 0), self.site(e.id, 1));
                let item = self.rty(&self.slot(s));
                return Ok(match name {
                    "list" => quiet(format!("List::<{}>::new()", item), Ty::List(s)),
                    "set" => quiet(format!("Set::<{}>::new()", item), Ty::Set(s)),
                    _ => quiet(format!("Dict::<{}, {}>::new()", item, self.rty(&self.slot(w))), Ty::Dict(s, w)),
                });
            }
            "dict" if plain && count == 1 => {
                let (s, w) = (self.site(e.id, 0), self.site(e.id, 1));
                if !matches!(args[0].value.k, Ex::Comp(_, _, _, _)) {
                    let v = self.expr(&args[0].value)?;
                    if let Ty::Dict(a, b) = &v.ty {
                        self.unify(s, *a);
                        self.unify(w, *b);
                        return Ok(own(format!("{}.plain_copy()", self.recv(&v)), Ty::Dict(s, w)));
                    }
                    if let Ty::Dyn | Ty::Inst(_) | Ty::Opt(_) = &v.ty {
                        self.flow_slot(s, &Ty::Dyn);
                        self.flow_slot(w, &Ty::Dyn);
                        let v = self.dynamic_ref(&v)?;
                        return Ok(own(self.q(&format!("dict_of({})", v)), Ty::Dict(s, w)));
                    }
                }
                let (steps, ty) = self.steps(&args[0].value, false)?;
                if let Ty::Tuple(parts) = &ty {
                    if parts.len() == 2 {
                        self.flow_slot(s, &parts[0]);
                        self.flow_slot(w, &parts[1]);
                        let to = tuple_of(vec![self.slot(s), self.slot(w)]);
                        let steps = self.steps_as(steps, &ty, &to)?;
                        return Ok(own(self.q(&format!("to_dict({})", steps)), Ty::Dict(s, w)));
                    }
                }
                if ty != Ty::Bot {
                    self.flow_slot(s, &Ty::Dyn);
                    self.flow_slot(w, &Ty::Dyn);
                }
                let items = self.dynamic_vec(&steps, &ty)?;
                return Ok(own(self.q(&format!("dict_of_pairs({})", items)), Ty::Dict(s, w)));
            }
            "dict" if args.iter().all(|a| matches!(a.kind, ArgKind::Kw(_))) => {
                let (s, w) = (self.site(e.id, 0), self.site(e.id, 1));
                self.flow_slot(s, &Ty::Str);
                let mut vals = Vec::new();
                for a in args.iter() {
                    let v = self.expr(&a.value)?;
                    self.flow_slot(w, &v.ty);
                    vals.push(v);
                }
                let (kt, wt) = (self.slot(s), self.slot(w));
                let mut parts = Vec::new();
                for (a, v) in args.iter().zip(vals.iter()) {
                    if let ArgKind::Kw(n) = a.kind {
                        let key = quiet(format!("Str::new({})", quote(&n.text())), Ty::Str);
                        parts.push(format!("({}, {})", self.convert(&key, &kt)?, self.convert(v, &wt)?));
                    }
                }
                return Ok(own(self.q(&format!("Dict::of(vec![{}])", parts.join(", "))), Ty::Dict(s, w)));
            }
            "sum" if only(&["start"]) && count >= 1 => return self.sum(e, args),
            "any" | "all" if plain && count == 1 => {
                let (out, done) = (self.temp("b"), self.temp("e"));
                let is_any = name == "any";
                let code = self.capture(&mut |g: &mut Gen| {
                    let label = g.temp("l");
                    let (out, done) = (out.clone(), done.clone());
                    g.each(&args[0].value, &label, &mut |g: &mut Gen, x: Val| {
                        let test = g.truthy(&x)?;
                        g.line(&format!("if {}{} {{ {} = {}; break '{}; }}", if is_any { "" } else { "!" }, test, out, is_any, done));
                        Ok(())
                    })
                })?;
                return Ok(own(format!("({{ let mut {}: bool = {};\n'{}: {{\n{}}}\n{} }})", out, !is_any, done, code, out), Ty::Bool));
            }
            "min" | "max" if count == 1 && only(&["key", "default"]) => {
                let (steps, ty) = self.steps(&args[0].value, false)?;
                let s = self.site(e.id, 0);
                self.flow_slot(s, &ty);
                let to = self.slot(s);
                let steps = self.steps_as(steps, &ty, &to)?;
                let largest = name == "max";
                let code = match key {
                    Some(k) => {
                        let f = self.key_function(k, &to)?;
                        format!("best_by({}, {}, {})", steps, f, largest)
                    }
                    None => format!("best({}, {})", steps, largest),
                };
                let found = self.q(&code);
                let default = args.iter().find(|a| matches!(a.kind, ArgKind::Kw(n) if n.is("default")));
                return Ok(match default {
                    Some(d) => {
                        let d = self.expr(&d.value)?;
                        let out = self.kept_join(&to, &d.ty);
                        let d = self.convert(&d, &out)?;
                        let x = self.cast("x".to_string(), &to, &out)?;
                        own(format!("(match {} {{ Some(x) => {}, None => {} }})", found, x, d), out)
                    }
                    None => own(self.q(&format!("some_best({}, {})", found, largest)), to),
                });
            }
            "min" | "max" if key.is_some() && only(&["key"]) => {
                let s = self.site(e.id, 0);
                let mut vals = Vec::new();
                for a in args.iter().filter(|a| a.kind == ArgKind::Pos) {
                    let v = self.expr(&a.value)?;
                    self.flow_slot(s, &v.ty);
                    vals.push(v);
                }
                let ty = self.slot(s);
                let mut parts = Vec::new();
                for v in vals.iter() {
                    parts.push(self.convert(v, &ty)?);
                }
                if let Some(k) = key {
                    let f = self.key_function(k, &ty)?;
                    let found = self.q(&format!("best_by(List::of(vec![{}]).iter(), {}, {})", parts.join(", "), f, name == "max"));
                    return Ok(own(self.q(&format!("some_best({}, {})", found, name == "max")), ty));
                }
            }
            "enumerate" | "zip" | "map" | "filter" if plain && count >= 1 => {
                let fits = match name {
                    "zip" => count == 2 || count == 3,
                    "map" if count == 2 => match &args[0].value.k {
                        Ex::Name(n) => self.is_free(*n) && is_plain_builtin(&n.text()),
                        _ => false,
                    },
                    "enumerate" => count == 1 || count == 2 && self.counts_plainly(&args[1])?,
                    _ => false,
                };
                if fits {
                    let (steps, ty) = self.steps(e, true)?;
                    let s = self.site(e.id, 0);
                    self.flow_slot(s, &ty);
                    let to = self.slot(s);
                    return Ok(own(self.boxed_steps(steps, &ty, &to)?, Ty::Iter(s)));
                }
            }
            "iter" if plain && count == 1 => {
                let v = self.expr(&args[0].value)?;
                if let Ty::Iter(_) = &v.ty {
                    return Ok(v);
                }
                if matches!(v.ty, Ty::List(_) | Ty::Set(_) | Ty::Dict(_, _) | Ty::Str | Ty::Range | Ty::Tuple(_) | Ty::Row(_) | Ty::Frozen(_)) {
                    let (steps, ty) = self.steps_of(v)?;
                    let s = self.site(e.id, 0);
                    self.flow_slot(s, &ty);
                    let to = self.slot(s);
                    return Ok(own(self.boxed_steps(steps, &ty, &to)?, Ty::Iter(s)));
                }
                if let Ty::Inst(c) = &v.ty {
                    if self.has_member(*c, sym("__iter__")) {
                        return self.method_of(v, sym("__iter__"), Vec::new());
                    }
                }
                return self.call_builtin("iter", vec![v]);
            }
            "getattr" | "setattr" if plain && count >= 2 => {
                let fixed = match &args[1].value.k {
                    Ex::Str(s) => Some(sym(s)),
                    _ => None,
                };
                if let Some(attr) = fixed {
                    let v = self.expr(&args[0].value)?;
                    if name == "getattr" && count == 2 {
                        return self.get_attr(v, attr);
                    }
                    if name == "setattr" {
                        let x = self.expr(&args[2].value)?;
                        if v.ty == Ty::Dyn {
                            self.note_class_set(&args[0].value, attr);
                        }
                        let code = self.capture(&mut |g: &mut Gen| g.set_attr(v.clone(), attr, x.clone()))?;
                        return Ok(own(format!("({{ {} }})", code), Ty::None));
                    }
                    self.note_get(attr);
                    if name == "getattr" && count == 3 && matches!(v.ty, Ty::Dyn) {
                        let mut lets = String::new();
                        let v = self.settle(v, &mut lets);
                        let default = self.expr(&args[2].value)?;
                        let default = self.dynamic_ref(&default)?;
                        let id = self.name_id(attr);
                        let code = self.q(&format!("getattr_else({}, {}, {})", self.by_ref(&v), id, default));
                        return Ok(own(self.wrap(&lets, &code), Ty::Dyn));
                    }
                } else if name == "setattr" {
                    let v = self.expr(&args[0].value)?;
                    if let Ty::Inst(c) = &v.ty {
                        return self.make_dynamic(*c);
                    }
                    // The objects of a class that isn't a struct can take it without a change elsewhere.
                    let known = matches!(&args[0].value.k, Ex::Name(n) if self.holds_made(*n));
                    if !self.is_open(&v) && !known {
                        self.note_any_set();
                        if self.may_be_class(&args[0].value) && !self.any_class_set {
                            self.any_class_set = true;
                            self.change("a write to a class");
                        }
                    }
                } else {
                    self.note_any_attr();
                }
            }
            "vars" | "dir" | "globals" | "locals" => {
                self.note_any_attr();
                if name == "dir" && args.is_empty() {
                    let code = self.locals_dict()?;
                    return Ok(own(self.q(&format!("sorted_names(&{})", code)), Ty::Dyn));
                }
                if name == "globals" || name == "locals" || name == "vars" && args.is_empty() {
                    let code = if name == "globals" { self.globals_dict()? } else { self.locals_dict()? };
                    return Ok(own(code, Ty::Dyn));
                }
            }
            "exec" | "eval" => {
                self.note_any_attr();
                // Without a dict of its own, the text sees and sets the names around the call.
                let given = args.iter().any(|a| !matches!(a.kind, ArgKind::Pos)) || args.len() > 1 && args[1..].iter().any(|a| !matches!(a.value.k, Ex::None));
                let own_names = matches!(args.get(1), Some(a) if a.kind == ArgKind::Pos && self.is_globals(&a.value));
                let mut kept: Vec<(ArgKind, Val)> = Vec::new();
                for (i, a) in args.iter().enumerate() {
                    let v = if i == 1 && own_names { quiet("V::None".to_string(), Ty::Dyn) } else { self.expr(&a.value)? };
                    kept.push((a.kind, v));
                }
                let mut all = plain_args(Vec::new());
                all.odd = true;
                all.items = kept;
                let (list, kw) = self.dynamic_args(Vec::new(), &all)?;
                // With locals of its own but no globals, it sees the names of the module.
                let module_only = given && !own_names && matches!(args.get(1), Some(a) if a.kind == ArgKind::Pos && matches!(a.value.k, Ex::None));
                let (globals, locals) = if module_only {
                    let module = self.open_module()?;
                    (module.clone(), module)
                } else if !given || own_names {
                    let module = self.open_module()?;
                    let is_module = self.units[self.fun.unit].kind == UnitKind::Module;
                    let locals = if is_module || own_names { module.clone() } else { self.locals_dict()? };
                    (module, locals)
                } else {
                    ("V::None".to_string(), "V::None".to_string())
                };
                return Ok(own(self.q(&format!("script::run_here({}, {}, {}, &{}, &{})", list, kw, quote(name), globals, locals)), Ty::Dyn));
            }
            "compile" => {
                self.note_any_attr();
                let args = self.args(args)?;
                let (list, kw) = self.dynamic_args(Vec::new(), &args)?;
                let out = own(self.q(&format!("script::b_compile({}, {})", list, kw)), Ty::Dyn);
                return Ok(self.wrapped(&args, out));
            }
            "delattr" => {
                self.note_any_attr();
                if let [obj, attr] = &args[..] {
                    let obj = self.expr(&obj.value)?;
                    self.note_deletion(&obj, match &attr.value.k {
                        Ex::Str(s) => Some(sym(s)),
                        _ => None,
                    })?;
                }
            }
            "object" if args.is_empty() => return Ok(own(self.q("construct_builtin(0, &[], &[])"), Ty::Dyn)),
            _ => {}
        }
        let args = self.args(args)?;
        if name == "next" && matches!(args.pos.first(), Some(v) if v.how == How::Own && v.ty != Ty::Bot) {
            // The iterator ends as soon as it gave the value, before anything happens to that.
            let out = match self.typed_builtin(name, &args)? {
                Some(out) => out,
                None => self.dynamic_builtin(name, &args)?,
            };
            if is_single(&out.ty) || out.ty == Ty::Bot {
                return Ok(self.wrapped(&args, out));
            }
            let n = self.temp("n");
            let code = format!("({{ let {}: {} = {}; {} }})", n, self.rty(&out.ty), self.owned(&out), n);
            return Ok(self.wrapped(&args, own(code, out.ty)));
        }
        if let Some(out) = self.typed_builtin(name, &args)? {
            return Ok(self.wrapped(&args, out));
        }
        self.dynamic_builtin(name, &args)
    }

    // The type of a list that is a copy: its items go on their own from here.
    fn fresh_list(&mut self, e: &Expr, from: &Ty) -> Ty {
        let s = self.site(e.id, 0);
        if let Ty::List(t) = from {
            let ty = self.slot(*t);
            self.flow_slot(s, &ty);
            if self.rty(&self.slot(s)) != self.rty(&self.slot(*t)) {
                self.unify(s, *t);
            }
        }
        Ty::List(s)
    }

    // list(x for ..) and set(x for ..)
    fn collect_comp(&mut self, e: &Expr, comp: &Expr, is_list: bool) -> C<Val> {
        let s = self.site(e.id, 0);
        let out = self.temp("c");
        let code = self.capture(&mut |g: &mut Gen| {
            let label = g.temp("l");
            let out = out.clone();
            g.each(comp, &label, &mut |g: &mut Gen, x: Val| {
                g.flow_slot(s, &x.ty);
                let ty = g.slot(s);
                let x = g.convert(&x, &ty)?;
                if is_list {
                    g.line(&format!("{}.push({});", out, x));
                } else {
                    let run = g.q(&format!("{}.add({})", out, x));
                    g.line(&format!("{};", run));
                }
                Ok(())
            })
        })?;
        let item = self.rty(&self.slot(s));
        Ok(if is_list {
            own(format!("({{ let mut {}: Vec<{}> = Vec::new();\n{}List::of({}) }})", out, item, code, out), Ty::List(s))
        } else {
            own(format!("({{ let {}: Set<{}> = Set::new();\n{}{} }})", out, item, code, out), Ty::Set(s))
        })
    }

    fn steps_as(&mut self, steps: String, from: &Ty, to: &Ty) -> C<String> {
        if self.rty(from) == self.rty(to) {
            return Ok(steps);
        }
        let x = self.cast("x".to_string(), from, to)?;
        Ok(format!("same_steps({}, |x| Ok({}))", steps, x))
    }

    fn sum(&mut self, e: &Expr, args: &Vec<Arg>) -> C<Val> {
        let start = match args.get(1) {
            Some(a) => self.expr(&a.value)?,
            None => quiet("0i64".to_string(), Ty::Int),
        };
        // The type of the total grows with that of the items.
        let s = self.site(e.id, 0);
        let start_ty = if start.ty == Ty::Bool { Ty::Int } else { start.ty.clone() };
        self.flow_slot(s, &start_ty);
        let total = self.slot(s);
        let floats = self.site(e.id, 1);
        let is_float = self.slot(floats) == Ty::Float && matches!(total, Ty::Int | Ty::Num | Ty::Float);
        // Numbers and values of any type need the correction for floats too.
        let is_any = !is_float && matches!(total, Ty::Dyn | Ty::Num | Ty::Float);
        let out = self.temp("n");
        let start_is_int = start.ty == Ty::Int;
        let start_is_zero = !start_is_int || start.code == "0i64";
        let code = self.capture(&mut |g: &mut Gen| {
            let label = g.temp("l");
            let (out, total) = (out.clone(), total.clone());
            g.each(&args[0].value, &label, &mut |g: &mut Gen, x: Val| {
                if x.ty == Ty::Bot {
                    return Ok(());
                }
                let ty = if x.ty == Ty::Bool { Ty::Int } else { x.ty.clone() };
                if ty == Ty::Float {
                    g.flow_slot(floats, &Ty::Float);
                    if is_float {
                        let x = g.owned(&x);
                        g.line(&if start_is_zero { format!("{}.add({}); {}_some = true;", out, x, out) } else {
                            format!("if {}_some {{ {}.add({}); }} else {{ {}.begin({}); {}_some = true; }}", out, out, x, out, x, out)
                        });
                        return Ok(());
                    }
                } else {
                    let old = g.slot(floats);
                    if old != Ty::Bot || ty != Ty::Int {
                        g.flow_slot(floats, &Ty::Dyn);
                    }
                }
                if is_any {
                    let new = match (&total, &ty) {
                        (Ty::Num | Ty::Float, Ty::Int | Ty::Num | Ty::Float) => Ty::Num,
                        _ => Ty::Dyn,
                    };
                    let x = g.dynamic_ref(&x)?;
                    let code = g.q(&format!("{}.add({})", out, x));
                    g.line(&format!("{};", code));
                    g.flow_slot(s, &new);
                    return Ok(());
                }
                let new = g.binary("+", place(out.clone(), total.clone()), x)?;
                g.flow_slot(s, &new.ty);
                let to = g.slot(s);
                let new = g.convert(&new, &to)?;
                g.line(&format!("{} = {};", out, new));
                Ok(())
            })
        })?;
        if is_float {
            let from = self.convert(&start, &Ty::Float)?;
            let head = format!("let mut {} = FloatSum::new({}); let mut {}_some = false;\n", out, from, out);
            if start_is_int && !matches!(args[0].value.k, Ex::List(_)) {
                // Without items the sum is the int 0.
                return Ok(own(format!("({{ {}{}if {}_some {{ Num::F({}.value()) }} else {{ Num::I({}) }} }})",
                    head, code, out, out, self.owned(&start)), Ty::Num));
            }
            return Ok(own(format!("({{ {}{}{}.value() }})", head, code, out), Ty::Float));
        }
        if is_any {
            let from = self.dynamic(&start)?;
            let head = self.q(&format!("Sum::new({})", from));
            let v = format!("({{ let mut {} = {};\n{}{}.value() }})", out, head, code, out);
            let v = self.convert(&own(v, Ty::Dyn), &total)?;
            return Ok(own(v, total));
        }
        let first = self.convert(&start, &total)?;
        Ok(own(format!("({{ let mut {}: {} = {};\n{}{} }})", out, self.rty(&total), first, code, out), total))
    }

    fn print(&mut self, args: &Vec<Arg>) -> C<Val> {
        let mut sep = "\" \"".to_string();
        let mut end = "\"\\n\"".to_string();
        let mut simple = !self.sets_stdout;
        let mut flush = "false".to_string();
        for a in args.iter() {
            match a.kind {
                ArgKind::Pos => {}
                ArgKind::Kw(n) if n.is("sep") || n.is("end") => match &a.value.k {
                    Ex::Str(s) => if n.is("sep") { sep = quote(s) } else { end = quote(s) },
                    _ => simple = false,
                },
                ArgKind::Kw(n) if n.is("flush") => {
                    let v = self.expr(&a.value)?;
                    flush = self.truthy(&v)?;
                }
                _ => simple = false,
            }
        }
        if !simple {
            let args = self.args(args)?;
            return self.dynamic_builtin("print", &args).map(|v| own(format!("({{ let _ = {}; }})", v.code), Ty::None));
        }
        let out = self.temp("s");
        let mut code = format!("({{ let mut {} = String::new(); ", out);
        // Python works out all arguments before it shows any.
        let mut vals = Vec::new();
        for a in args.iter().filter(|a| a.kind == ArgKind::Pos) {
            vals.push(self.expr(&a.value)?);
        }
        if vals.iter().skip(1).any(|v| !is_idle(v)) {
            let mut lets = String::new();
            let mut settled = Vec::new();
            for v in vals {
                settled.push(self.settle_all(v, &mut lets));
            }
            vals = settled;
            code.push_str(&lets);
        }
        let mut first = true;
        for v in vals.iter() {
            if !first && sep != "\"\"" {
                code.push_str(&format!("{}.push_str({}); ", out, sep));
            }
            first = false;
            let show = self.show_into(v, &out)?;
            code.push_str(&show);
            code.push(' ');
        }
        if end != "\"\"" {
            code.push_str(&format!("{}.push_str({}); ", out, end));
        }
        code.push_str(&self.q(&format!("print_text(&{})", out)));
        code.push_str("; ");
        if flush != "false" {
            code.push_str(&format!("if {} {{ flush_output(); }} ", flush));
        }
        code.push_str("})");
        Ok(own(code, Ty::None))
    }
}
