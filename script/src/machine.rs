// Runs the instructions.

use crate::code::{Code, Here, I};
use rt::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

pub type Shared = Rc<RefCell<Option<V>>>;

// The names around all functions of a text
pub struct Env {
    pub globals: V,
    // What `__builtins__` of the globals has, if the program has put something else there
    pub builtins: Option<V>,
}

pub enum Step {
    Return(V),
    Yield(V),
    From(V),
    Await(V),
    Next(V),
}

pub enum Sent {
    Start,
    Value(V),
    // There is no next item.
    End,
    Fail(Exc),
}

pub struct Frame {
    code: Rc<Code>,
    env: Rc<Env>,
    // The names of a module or class; a function has none.
    names: Option<V>,
    at: usize,
    stack: Vec<V>,
    slots: Vec<Option<V>>,
    cells: Vec<Shared>,
    loops: Vec<Option<Each>>,
    // Where an exception goes, and how many are being handled there
    blocks: Vec<(u32, usize)>,
    caught: Vec<(Exc, Handling)>,
    calls: Vec<(Vec<V>, Vec<Kw>)>,
    // Where an `async for` goes at the end
    end: u32,
}

// Builtins that look at the names around the call

const OWN: [&str; 5] = ["globals", "locals", "exec", "eval", "compile"];

thread_local! {
    static MADE: Cell<Option<&'static Vec<V>>> = const { Cell::new(None) };
    static ALL: Cell<Option<&'static V>> = const { Cell::new(None) };
}

fn own_builtins() -> &'static Vec<V> {
    MADE.with(|slot| match slot.get() {
        Some(all) => all,
        None => {
            let all: &'static Vec<V> = Box::leak(Box::new(vec![
                native("globals", Rc::new(|_: &[V], _: &[Kw]| Err(raise(k::RUNTIME_ERROR, "globals() works only where it is called by its name")))),
                native("locals", Rc::new(|_: &[V], _: &[Kw]| Err(raise(k::RUNTIME_ERROR, "locals() works only where it is called by its name")))),
                native("exec", Rc::new(crate::b_exec)),
                native("eval", Rc::new(crate::b_eval)),
                native("compile", Rc::new(crate::b_compile)),
            ]));
            slot.set(Some(all));
            all
        }
    })
}

pub fn find_builtin(name: &str) -> R<V> {
    match OWN.iter().position(|n| *n == name) {
        Some(i) => Ok(own_builtins()[i].clone()),
        None => match name {
            "__debug__" => Ok(V::Bool(true)),
            "NotImplemented" => Ok(V::NotImplemented),
            "Ellipsis" => Ok(V::Ellipsis),
            "True" => Ok(V::Bool(true)),
            "False" => Ok(V::Bool(false)),
            _ => builtin(name),
        },
    }
}

// The dict that `exec` puts in the globals as `__builtins__`
pub fn all_builtins() -> R<V> {
    if let Some(all) = ALL.with(|slot| slot.get()) {
        return Ok(all.clone());
    }
    let out: Dict<V, V> = Dict::new();
    for (name, _) in FUNCTIONS.iter() {
        out.set(V::Str(Str::new(name)), builtin(name)?)?;
    }
    for (i, (name, _)) in BUILTIN_CLASSES.iter().enumerate() {
        if !name.contains(['_', '.']) && builtin_class(i as u32).module().is("builtins") {
            out.set(V::Str(Str::new(name)), V::Class(builtin_class(i as u32)))?;
        }
    }
    for name in OWN.iter().chain(["__debug__", "NotImplemented", "Ellipsis", "True", "False"].iter()) {
        out.set(V::Str(Str::new(name)), find_builtin(name)?)?;
    }
    out.set(V::Str(Str::new("None")), V::None)?;
    let all: &'static V = Box::leak(Box::new(V::Dict(out)));
    ALL.with(|slot| slot.set(Some(all)));
    Ok(all.clone())
}

impl Env {
    pub fn new(globals: V) -> R<Rc<Env>> {
        let mut builtins = None;
        if let V::Dict(d) = &globals {
            let name = V::Str(Str::new("__builtins__"));
            let all = all_builtins()?;
            match d.find(&name)? {
                Some(own) => if !same(&own, &all) {
                    builtins = Some(own);
                },
                None => d.set(name, all)?,
            }
        }
        Ok(Rc::new(Env { globals, builtins }))
    }

    fn find(&self, name: &V) -> R<Option<V>> {
        match &self.globals {
            V::Dict(d) => d.find(name),
            V::Module(_) => getattr_or(&self.globals, attr_name(name)?, None),
            other => lookup(other, name),
        }
    }

    fn load(&self, name: &V) -> R<V> {
        if let Some(v) = self.find(name)? {
            return Ok(v);
        }
        let text = str_of(name)?;
        match &self.builtins {
            None => find_builtin(text.as_str()),
            Some(own) => {
                let found = match own {
                    V::Module(_) => getattr_or(own, attr_name(name)?, None)?,
                    _ => lookup(own, name)?,
                };
                match found {
                    Some(v) => Ok(v),
                    None => Err(undefined(text.as_str())),
                }
            }
        }
    }

    pub fn set(&self, name: &V, v: &V) -> R<()> {
        match &self.globals {
            V::Dict(d) => d.set(name.clone(), v.clone()),
            V::Module(_) => set_global(&self.globals, name, v),
            other => setitem(other, name, v),
        }
    }

    fn module_name(&self) -> R<V> {
        Ok(match self.find(&V::Str(Str::new("__name__")))? {
            Some(v) => v,
            None => V::Str(Str::new("builtins")),
        })
    }
}

// What a mapping has for a key, if anything
fn lookup(names: &V, name: &V) -> R<Option<V>> {
    if let V::Dict(d) = names {
        return d.find(name);
    }
    match getitem(names, name) {
        Ok(v) => Ok(Some(v)),
        Err(e) => if e.is(k::KEY_ERROR) { Ok(None) } else { Err(e) },
    }
}

fn free_unset(name: &str) -> Exc {
    raise(k::NAME_ERROR, &format!("cannot access free variable '{}' where it is not associated with a value in enclosing scope", name))
}

fn module_path(env: &Env, path: &str, dots: u32) -> R<String> {
    if dots == 0 {
        return Ok(path.to_string());
    }
    let mut base = match env.find(&V::Str(Str::new("__package__")))? {
        Some(V::Str(s)) => s.as_str().to_string(),
        _ => {
            let name = str_of(&env.module_name()?)?;
            match env.find(&V::Str(Str::new("__path__")))? {
                Some(_) => name.as_str().to_string(),
                None => name.as_str().rsplit_once('.').map(|(a, _)| a.to_string()).unwrap_or_default(),
            }
        }
    };
    if base.is_empty() {
        return Err(raise(k::IMPORT_ERROR, "attempted relative import with no known parent package"));
    }
    for _ in 1..dots {
        base = match base.rsplit_once('.') {
            Some((a, _)) => a.to_string(),
            None => return Err(raise(k::IMPORT_ERROR, "attempted relative import beyond top-level package")),
        };
    }
    Ok(if path.is_empty() { base } else { format!("{}.{}", base, path) })
}

// Calls a function: gives what it returns, or its generator or coroutine.
fn start(code: &Rc<Code>, given: &Vec<Shared>, env: &Rc<Env>, args: &[V]) -> R<V> {
    if is_deep() {
        return Err(too_deep());
    }
    let frame = Frame::new(code.clone(), env.clone(), given, None, args);
    if !code.is_generator && !code.is_async {
        let mut frame = frame;
        return frame.finish();
    }
    Ok(V::Iter(drive(frame, code)))
}

fn sent(r: R<V>) -> Sent {
    match r {
        Ok(v) => Sent::Value(v),
        Err(e) => Sent::Fail(e),
    }
}

fn drive(frame: Frame, code: &Rc<Code>) -> Iter<V> {
    let gives_items = code.is_generator && code.is_async;
    let co: Co<V> = Co::new();
    let channel = co.clone();
    let mut frame = frame;
    let body: Body = Box::pin(async move {
        let mut next = Sent::Start;
        loop {
            next = match frame.run(next)? {
                Step::Return(v) => return Ok(v),
                Step::Yield(v) => sent(if gives_items { co.give_item(v).await } else { co.give(v).await }),
                Step::From(v) => sent(give_from(&co, v).await),
                Step::Await(v) => sent(wait_for(&co, v).await),
                Step::Next(v) => match next_async(&co, &v).await {
                    Ok(Some(v)) => Sent::Value(v),
                    Ok(None) => Sent::End,
                    Err(e) => Sent::Fail(e),
                },
            };
        }
    });
    match (code.is_generator, code.is_async, code.tidy) {
        (true, true, _) => async_generator(&channel, body),
        (_, true, true) => tidy_coroutine(&channel, body),
        (_, true, false) => coroutine(&channel, body),
        (_, _, true) => tidy_generator(&channel, body),
        _ => generator(&channel, body),
    }
}

impl Frame {
    pub fn new(code: Rc<Code>, env: Rc<Env>, given: &Vec<Shared>, names: Option<V>, args: &[V]) -> Frame {
        let mut slots: Vec<Option<V>> = Vec::with_capacity(code.slots);
        for v in args.iter() {
            slots.push(Some(v.clone()));
        }
        while slots.len() < code.slots {
            slots.push(None);
        }
        let mut cells: Vec<Shared> = Vec::with_capacity(code.cells.len());
        for _ in 0..code.own {
            cells.push(Rc::new(RefCell::new(None)));
        }
        cells.extend(given.iter().cloned());
        for (slot, cell) in code.moved.iter() {
            let v = slots[*slot as usize].take();
            *cells[*cell as usize].borrow_mut() = v;
        }
        let mut loops = Vec::new();
        for _ in 0..code.loops {
            loops.push(None);
        }
        Frame {
            code, env, names, at: 0, stack: Vec::new(), slots, cells, loops, blocks: Vec::new(), caught: Vec::new(), calls: Vec::new(), end: 0,
        }
    }

    // Runs code that can't stop before its end.
    pub fn finish(&mut self) -> R<V> {
        match self.run(Sent::Start)? {
            Step::Return(v) => Ok(v),
            _ => Err(raise(k::RUNTIME_ERROR, "a generator stopped where it can't")),
        }
    }

    pub fn run(&mut self, sent: Sent) -> R<Step> {
        match sent {
            Sent::Start => {}
            Sent::Value(v) => self.stack.push(v),
            Sent::End => self.at = self.code.labels[self.end as usize] as usize,
            Sent::Fail(e) => self.unwind(e)?,
        }
        let code = self.code.clone();
        loop {
            match self.steps(&code) {
                Ok(step) => return Ok(step),
                Err(e) => self.unwind(e)?,
            }
        }
    }

    fn unwind(&mut self, e: Exc) -> R<()> {
        match self.blocks.pop() {
            Some((label, count)) => {
                self.stack.clear();
                self.calls.clear();
                self.caught.truncate(count);
                let guard = handling(&e);
                self.caught.push((e, guard));
                self.at = self.code.labels[label as usize] as usize;
                Ok(())
            }
            None => Err(e),
        }
    }

    #[inline]
    fn pop(&mut self) -> V {
        match self.stack.pop() {
            Some(v) => v,
            None => V::None,
        }
    }

    fn top(&self) -> &V {
        &self.stack[self.stack.len() - 1]
    }

    fn pops(&mut self, count: u32) -> Vec<V> {
        let from = self.stack.len() - count as usize;
        self.stack.split_off(from)
    }

    fn steps(&mut self, code: &Code) -> R<Step> {
        loop {
            let i = code.ops[self.at];
            self.at += 1;
            match i {
                I::Const(c) => self.stack.push(code.consts[c as usize].clone()),
                I::Pop => {
                    self.pop();
                }
                I::Dup => {
                    let v = self.top().clone();
                    self.stack.push(v);
                }
                I::LoadSlot(s) => match &self.slots[s as usize] {
                    Some(v) => {
                        let v = v.clone();
                        self.stack.push(v);
                    }
                    None => {
                        let name = code.names[s as usize].as_str();
                        bound::<V>(&None, name)?;
                    }
                },
                I::StoreSlot(s) => {
                    let v = self.pop();
                    self.slots[s as usize] = Some(v);
                }
                I::LoadGlobal(c) => {
                    let v = self.env.load(&code.consts[c as usize])?;
                    self.stack.push(v);
                }
                I::Attr(n) => {
                    let v = self.pop();
                    self.stack.push(getattr(&v, n)?);
                }
                I::Item => {
                    let key = self.pop();
                    let v = self.pop();
                    self.stack.push(getitem(&v, &key)?);
                }
                I::Bin(op) => {
                    let b = self.pop();
                    let a = self.pop();
                    self.stack.push(binary(op, &a, &b)?);
                }
                I::InPlace(op) => {
                    let b = self.pop();
                    let mut a = self.pop();
                    in_place(op, &mut a, &b)?;
                    self.stack.push(a);
                }
                I::Rich(op) => {
                    let b = self.pop();
                    let a = self.pop();
                    self.stack.push(rich(op, &a, &b)?);
                }
                I::Jump(l) => self.at = code.labels[l as usize] as usize,
                I::IfFalse(l) => {
                    let v = self.pop();
                    if !truth(&v)? {
                        self.at = code.labels[l as usize] as usize;
                    }
                }
                I::IfTrue(l) => {
                    let v = self.pop();
                    if truth(&v)? {
                        self.at = code.labels[l as usize] as usize;
                    }
                }
                I::Step(place, l) => {
                    let next = match &mut self.loops[place as usize] {
                        Some(it) => it.step()?,
                        None => None,
                    };
                    match next {
                        Some(v) => self.stack.push(v),
                        None => {
                            self.loops[place as usize] = None;
                            self.at = code.labels[l as usize] as usize;
                        }
                    }
                }
                I::Call(count) => {
                    let args = self.pops(count);
                    let f = self.pop();
                    self.stack.push(call(&f, &args, &[])?);
                }
                I::CallMethod(n, count) => {
                    let args = self.pops(count + 1);
                    self.stack.push(call_method(n, &args, &[])?);
                }
                I::Return => return Ok(Step::Return(self.pop())),
                I::Yield => return Ok(Step::Yield(self.pop())),
                I::YieldFrom => return Ok(Step::From(self.pop())),
                I::Await => return Ok(Step::Await(self.pop())),
                I::AsyncStep(slot, l) => {
                    self.end = l;
                    return Ok(Step::Next(match &self.slots[slot as usize] {
                        Some(v) => v.clone(),
                        None => V::None,
                    }));
                }
                _ => self.other(i, code)?,
            }
        }
    }

    fn names(&self) -> &V {
        match &self.names {
            Some(names) => names,
            None => &self.env.globals,
        }
    }

    fn has_own_names(&self) -> bool {
        self.names.is_some()
    }

    fn other(&mut self, i: I, code: &Code) -> R<()> {
        match i {
            I::DeleteSlot(s) => if self.slots[s as usize].take().is_none() {
                bound::<V>(&None, code.names[s as usize].as_str())?;
            },
            I::LoadCell(c) => {
                let v = self.cells[c as usize].borrow().clone();
                match v {
                    Some(v) => self.stack.push(v),
                    None => return Err(self.no_cell(c, code)),
                }
            }
            I::StoreCell(c) => {
                let v = self.pop();
                *self.cells[c as usize].borrow_mut() = Some(v);
            }
            I::DeleteCell(c) => if self.cells[c as usize].replace(None).is_none() {
                return Err(self.no_cell(c, code));
            },
            I::LoadClassCell(n, c) => {
                if let Some(v) = lookup(self.names(), &code.consts[n as usize])? {
                    self.stack.push(v);
                    return Ok(());
                }
                let v = self.cells[c as usize].borrow().clone();
                match v {
                    Some(v) => self.stack.push(v),
                    None => return Err(self.no_cell(c, code)),
                }
            }
            I::LoadName(n) => {
                let name = &code.consts[n as usize];
                if self.has_own_names() {
                    if let Some(v) = lookup(self.names(), name)? {
                        self.stack.push(v);
                        return Ok(());
                    }
                }
                let v = self.env.load(name)?;
                self.stack.push(v);
            }
            I::StoreName(n) => {
                let v = self.pop();
                if self.has_own_names() {
                    setitem(self.names(), &code.consts[n as usize], &v)?;
                } else {
                    self.env.set(&code.consts[n as usize], &v)?;
                }
            }
            I::DeleteName(n) | I::DeleteGlobal(n) => {
                let name = &code.consts[n as usize];
                let names = if matches!(i, I::DeleteName(_)) { self.names() } else { &self.env.globals };
                let done = match names {
                    V::Module(_) => delattr(names, attr_name(name)?),
                    _ => delitem(names, name),
                };
                match done {
                    Err(e) if e.is(k::KEY_ERROR) || e.is(k::ATTRIBUTE_ERROR) => return Err(undefined(str_of(name)?.as_str())),
                    done => done?,
                }
            }
            I::StoreGlobal(n) => {
                let v = self.pop();
                self.env.set(&code.consts[n as usize], &v)?;
            }
            I::StoreAttr(n) => {
                let to = self.pop();
                let v = self.pop();
                setattr(&to, n, &v)?;
            }
            I::DeleteAttr(n) => {
                let of = self.pop();
                delattr(&of, n)?;
            }
            I::StoreItem => {
                let key = self.pop();
                let to = self.pop();
                let v = self.pop();
                setitem(&to, &key, &v)?;
            }
            I::DeleteItem => {
                let key = self.pop();
                let of = self.pop();
                delitem(&of, &key)?;
            }
            I::Slice => {
                let c = self.pop();
                let b = self.pop();
                let a = self.pop();
                self.stack.push(slice_of(a, b, c));
            }
            I::Neg | I::Pos | I::Invert | I::Not => {
                let v = self.pop();
                self.stack.push(match i {
                    I::Neg => neg_v(&v)?,
                    I::Pos => pos_v(&v)?,
                    I::Invert => invert_v(&v)?,
                    _ => V::Bool(!truth(&v)?),
                });
            }
            I::In | I::NotIn => {
                let of = self.pop();
                let v = self.pop();
                let found = contains(&of, &v)?;
                self.stack.push(V::Bool(found == matches!(i, I::In)));
            }
            I::Is | I::IsNot => {
                let b = self.pop();
                let a = self.pop();
                self.stack.push(V::Bool(same(&a, &b) == matches!(i, I::Is)));
            }
            I::FalseOr(l) | I::TrueOr(l) => {
                if truth(self.top())? == matches!(i, I::TrueOr(_)) {
                    self.at = code.labels[l as usize] as usize;
                } else {
                    self.pop();
                }
            }
            I::List(_) | I::Tuple(_) | I::Set(_) | I::Dict(_) | I::Append | I::Extend | I::AddItem | I::Merge | I::ListTuple | I::ListSet
                | I::Unpack(_) | I::UnpackStar(_, _) | I::Format(_, _) | I::Join(_) => self.display(i, code)?,
            I::Iter => {
                let v = self.pop();
                self.stack.push(iter(&v)?);
            }
            I::Each(place) => {
                let v = self.pop();
                self.loops[place as usize] = Some(each(&v)?);
            }
            I::EndEach(place) => self.loops[place as usize] = None,
            I::AsyncIter => {
                let v = self.pop();
                self.stack.push(async_iter(&v)?);
            }
            I::CallNames(_, _) | I::NewArgs | I::AddArg | I::AddArgs | I::AddKeyword(_) | I::AddKeywords | I::CallArgs | I::CallHere(_, _)
                | I::Super => self.calling(i, code)?,
            I::Func(n, defaults, hints) => {
                let hints = if hints { Some(self.pop()) } else { None };
                let defaults = self.pops(defaults);
                let (inner, given) = self.closure(n, code);
                let mut attrs = vec![
                    (n::__qualname__, V::Str(inner.qualname.clone())), (n::__module__, self.env.module_name()?), (n::__doc__, inner.doc.clone()),
                    (n::__globals__, self.env.globals.clone()),
                ];
                if let Some(hints) = hints {
                    attrs.push((n::__annotations__, hints));
                }
                let sig = inner.sig;
                let env = self.env.clone();
                let body: Rc<dyn Fn(&[V]) -> R<V>> = Rc::new(move |args: &[V]| start(&inner, &given, &env, args));
                self.stack.push(function(sig, defaults, attrs, body));
            }
            I::Class(n) => {
                let (inner, given) = self.closure(n, code);
                let (bases, kw) = self.calls.pop().unwrap_or_default();
                let module = str_of(&self.env.module_name()?)?;
                let ns = class_namespace(inner.sig.name, module.as_str(), inner.qualname.as_str(), &bases, &kw)?;
                let mut frame = Frame::new(inner.clone(), self.env.clone(), &given, Some(ns.clone()), &[]);
                frame.finish()?;
                let class = make_class(inner.sig.name, &bases, &ns, &kw)?;
                if inner.own > 0 {
                    *frame.cells[0].borrow_mut() = Some(class.clone());
                }
                if let V::Class(c) = &class {
                    note_class(c)?;
                }
                self.stack.push(class);
            }
            I::Comp(n) => {
                let (inner, given) = self.closure(n, code);
                let from = self.pop();
                self.stack.push(start(&inner, &given, &self.env, &[from])?);
            }
            I::Block(l) => self.blocks.push((l, self.caught.len())),
            I::EndBlock => {
                self.blocks.pop();
            }
            I::Caught => {
                let v = match self.caught.last() {
                    Some((e, _)) => e.value(),
                    None => V::None,
                };
                self.stack.push(v);
            }
            I::Matches => {
                let class = self.pop();
                let fits = match self.caught.last() {
                    Some((e, _)) => e.matches(&class)?,
                    None => false,
                };
                self.stack.push(V::Bool(fits));
            }
            I::EndCaught => {
                self.caught.pop();
            }
            I::RaiseAgain => return Err(match self.caught.pop() {
                Some((e, _)) => e,
                None => no_exception(),
            }),
            I::Raise => {
                let v = self.pop();
                return Err(raise_value(&v));
            }
            I::RaiseFrom => {
                let cause = self.pop();
                let v = self.pop();
                return Err(raise_from(&v, &cause));
            }
            I::RaiseLast => return Err(match current_exception() {
                V::None => no_exception(),
                v => raise_value(&v),
            }),
            I::Assert(has_message) => {
                let message = if has_message { Some(self.pop()) } else { None };
                return Err(assertion(message));
            }
            I::Enter(slot, is_async) => {
                let manager = self.manager(slot);
                let (enter, exit) = if is_async { (n::__aenter__, n::__aexit__) } else { (n::__enter__, n::__exit__) };
                let class = V::Class(class_of(&manager));
                let missing = getattr_or(&class, exit, None)?.is_none();
                let out = match &manager {
                    V::File(_) | V::Iter(_) => Some(call_method(enter, &[manager.clone()], &[])?),
                    _ if missing => None,
                    _ => call_special(&manager, enter, &[])?,
                };
                match out {
                    Some(v) => self.stack.push(v),
                    None => return Err(type_error(&format!(
                        "'{}' object does not support the {}context manager protocol", type_name(&manager), if is_async { "asynchronous " } else { "" }))),
                }
            }
            I::Exit(slot, is_async, is_caught) => {
                let manager = self.manager(slot);
                let e = if is_caught { self.caught.last().map(|(e, _)| e.clone()) } else { None };
                let (a, b, c) = exc_parts(&e);
                let exit = if is_async { n::__aexit__ } else { n::__exit__ };
                let out = match &manager {
                    V::File(_) | V::Iter(_) => Some(call_method(exit, &[manager.clone(), a, b, c], &[])?),
                    _ => call_special(&manager, exit, &[a, b, c])?,
                };
                match out {
                    Some(v) => self.stack.push(v),
                    None => return Err(no_attribute(&type_name(&manager), "__exit__")),
                }
            }
            I::Import(_) | I::ImportTop(_) | I::ImportFrom(_, _) | I::ImportName(_) | I::ImportAll => self.import(i, code)?,
            I::MatchItems(_, _, _, _) | I::MatchMap(_, _, _) | I::MatchRest(_) | I::MatchClass(_, _, _) | I::MatchAttr(_, _) => self.matching(i, code)?,
            I::Annotations => {
                let name = V::Str(Str::new("__annotations__"));
                let names = self.names();
                let is_there = match names {
                    V::Module(_) => getattr_or(names, n::__annotations__, None)?.is_some(),
                    _ => lookup(names, &name)?.is_some(),
                };
                if !is_there {
                    let none = V::Dict(Dict::new());
                    if self.has_own_names() {
                        setitem(self.names(), &name, &none)?;
                    } else {
                        self.env.set(&name, &none)?;
                    }
                }
            }
            I::Show => {
                let v = self.pop();
                if !matches!(v, V::None) {
                    let shown = V::Str(repr(&v)?);
                    call(&builtin("print")?, &[shown], &[])?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn manager(&self, slot: u32) -> V {
        match &self.slots[slot as usize] {
            Some(v) => v.clone(),
            None => V::None,
        }
    }

    fn no_cell(&self, c: u32, code: &Code) -> Exc {
        let name = code.cells[c as usize].as_str();
        if (c as usize) < code.own {
            match bound::<V>(&None, name) {
                Err(e) => return e,
                Ok(_) => {}
            }
        }
        free_unset(name)
    }

    fn closure(&self, n: u32, code: &Code) -> (Rc<Code>, Vec<Shared>) {
        let (inner, given) = &code.inner[n as usize];
        (inner.clone(), given.iter().map(|c| self.cells[*c as usize].clone()).collect())
    }

    fn display(&mut self, i: I, _code: &Code) -> R<()> {
        match i {
            I::List(count) => {
                let items = self.pops(count);
                self.stack.push(V::List(List::of(items)));
            }
            I::Tuple(count) => {
                let items = self.pops(count);
                self.stack.push(tuple(items));
            }
            I::Set(count) => {
                let items = self.pops(count);
                self.stack.push(V::Set(Set::of(items)?));
            }
            I::Dict(count) => {
                let items = self.pops(count * 2);
                let out: Dict<V, V> = Dict::new();
                for pair in items.chunks(2) {
                    out.set(pair[0].clone(), pair[1].clone())?;
                }
                self.stack.push(V::Dict(out));
            }
            I::Append => {
                let v = self.pop();
                if let V::List(l) = self.top() {
                    l.append(v);
                }
            }
            I::Extend => {
                let v = self.pop();
                let mut items = Vec::new();
                add_args(&mut items, &v)?;
                if let V::List(l) = self.top() {
                    for x in items {
                        l.append(x);
                    }
                }
            }
            I::AddItem => {
                let v = self.pop();
                let key = self.pop();
                if let V::Dict(d) = self.top() {
                    d.set(key, v)?;
                }
            }
            I::Merge => {
                let v = self.pop();
                if let V::Dict(d) = self.top() {
                    if getattr_or(&v, n::keys, None)?.is_none() {
                        return Err(type_error(&format!("'{}' object is not a mapping", type_name(&v))));
                    }
                    update_dict(d, &[v], &[])?;
                }
            }
            I::ListTuple => {
                let v = self.pop();
                self.stack.push(tuple(collect(&v)?));
            }
            I::ListSet => {
                let v = self.pop();
                self.stack.push(V::Set(Set::of(collect(&v)?)?));
            }
            I::Unpack(count) => {
                let v = self.pop();
                let items = unpack(&v, count as usize)?;
                for x in items.into_iter().rev() {
                    self.stack.push(x);
                }
            }
            I::UnpackStar(before, after) => {
                let v = self.pop();
                let (first, rest, last) = unpack_star(collect(&v)?, before as usize, after as usize)?;
                for x in last.into_iter().rev() {
                    self.stack.push(x);
                }
                self.stack.push(V::List(rest));
                for x in first.into_iter().rev() {
                    self.stack.push(x);
                }
            }
            I::Format(how, has_spec) => {
                let spec = if has_spec { str_of(&self.pop())? } else { Str::new("") };
                let v = self.pop();
                let v = if how == ' ' { v } else { convert(&v, how)? };
                self.stack.push(V::Str(format_v(&v, spec.as_str())?));
            }
            I::Join(count) => {
                let parts = self.pops(count);
                let mut out = String::new();
                for p in parts.iter() {
                    if let V::Str(s) = p {
                        out.push_str(s.as_str());
                    }
                }
                self.stack.push(V::Str(Str::from(out)));
            }
            _ => {}
        }
        Ok(())
    }

    fn calling(&mut self, i: I, code: &Code) -> R<()> {
        match i {
            I::CallNames(count, names) => {
                let mut args = self.pops(count);
                let f = self.pop();
                let mut kw: Vec<Kw> = Vec::new();
                if let V::Tuple(names) = &code.consts[names as usize] {
                    let given = args.split_off(args.len() - names.len());
                    for (name, v) in names.iter().zip(given) {
                        kw.push((str_of(name)?, v));
                    }
                }
                self.stack.push(call(&f, &args, &kw)?);
            }
            I::NewArgs => self.calls.push((Vec::new(), Vec::new())),
            I::AddArg | I::AddArgs | I::AddKeyword(_) | I::AddKeywords => {
                let v = self.pop();
                if let Some((args, kw)) = self.calls.last_mut() {
                    match i {
                        I::AddArg => args.push(v),
                        I::AddArgs => add_args(args, &v)?,
                        I::AddKeyword(n) => kw.push((str_of(&code.consts[n as usize])?, v)),
                        _ => add_keywords(kw, &v)?,
                    }
                }
            }
            I::CallArgs => {
                let (args, kw) = self.calls.pop().unwrap_or_default();
                let f = self.pop();
                self.stack.push(call(&f, &args, &kw)?);
            }
            I::Super => {
                let me = self.pop();
                let class = self.pop();
                let f = self.pop();
                let out = if same(&f, &builtin("super")?) { super_of(&class, &me)? } else { call(&f, &[], &[])? };
                self.stack.push(out);
            }
            I::CallHere(here, count) => {
                let args = self.pops(count);
                let f = self.pop();
                let own = match here {
                    Here::Globals => find_builtin("globals"),
                    Here::Locals => find_builtin("locals"),
                    Here::Vars => find_builtin("vars"),
                    Here::Dir => find_builtin("dir"),
                    Here::Exec => find_builtin("exec"),
                    Here::Eval => find_builtin("eval"),
                }?;
                let out = if !same(&f, &own) || matches!(here, Here::Vars | Here::Dir | Here::Globals | Here::Locals) && count > 0 {
                    call(&f, &args, &[])?
                } else {
                    match here {
                        Here::Globals => self.env.globals.clone(),
                        Here::Locals | Here::Vars => self.locals(code)?,
                        Here::Dir => sorted_names(&self.locals(code)?)?,
                        _ => {
                            let source = match args.first() {
                                Some(v) => v,
                                None => return call(&f, &args, &[]).map(|_| ()),
                            };
                            let globals = match args.get(1) {
                                None | Some(V::None) => self.env.globals.clone(),
                                Some(v) => v.clone(),
                            };
                            let locals = match (args.get(1), args.get(2)) {
                                (_, Some(v)) if !matches!(v, V::None) => v.clone(),
                                (None | Some(V::None), _) => self.locals(code)?,
                                (Some(v), _) => v.clone(),
                            };
                            crate::run_source(source, &globals, &locals, if here == Here::Exec { "exec" } else { "eval" })?
                        }
                    }
                };
                self.stack.push(out);
            }
            _ => {}
        }
        Ok(())
    }

    fn locals(&self, code: &Code) -> R<V> {
        if code.sig.name == "<module>" || self.names.is_some() {
            return Ok(self.names().clone());
        }
        let out: Dict<V, V> = Dict::new();
        for (name, v) in code.names.iter().zip(self.slots.iter()) {
            if let Some(v) = v {
                out.set(V::Str(name.clone()), v.clone())?;
            }
        }
        for (name, v) in code.cells.iter().zip(self.cells.iter()) {
            if let Some(v) = v.borrow().clone() {
                out.set(V::Str(name.clone()), v)?;
            }
        }
        Ok(V::Dict(out))
    }

    fn import(&mut self, i: I, code: &Code) -> R<()> {
        match i {
            I::Import(n) => self.stack.push(import_by_name(&code.consts[n as usize])?),
            I::ImportTop(n) => {
                let name = str_of(&code.consts[n as usize])?;
                let whole = import_by_name(&V::Str(name.clone()))?;
                self.stack.push(match name.as_str().split_once('.') {
                    Some((first, _)) => import_by_name(&V::Str(Str::new(first)))?,
                    None => whole,
                });
            }
            I::ImportFrom(n, dots) => {
                let path = str_of(&code.consts[n as usize])?;
                let path = module_path(&self.env, path.as_str(), dots)?;
                self.stack.push(import_by_name(&V::Str(Str::from(path)))?);
            }
            I::ImportName(n) => {
                let module = self.pop();
                let name = &code.consts[n as usize];
                let v = match getattr_or(&module, attr_name(name)?, None)? {
                    Some(v) => v,
                    None => {
                        // It may be a part of a package that nobody has imported yet.
                        let path = format!("{}.{}", str_of(&getattr(&module, n::__name__)?)?.as_str(), str_of(name)?.as_str());
                        match import_by_name(&V::Str(Str::from(path))) {
                            Ok(v) => v,
                            Err(e) => if e.is(k::MODULE_NOT_FOUND_ERROR) { from_module(&module, attr_name(name)?)? } else { return Err(e) },
                        }
                    }
                };
                self.stack.push(v);
            }
            _ => {
                let module = self.pop();
                let names = match getattr_or(&module, intern("__all__"), None)? {
                    Some(all) => collect(&all)?,
                    None => {
                        let mut out = Vec::new();
                        for n in collect(&call(&builtin("dir")?, &[module.clone()], &[])?)? {
                            if !str_of(&n)?.as_str().starts_with('_') {
                                out.push(n);
                            }
                        }
                        out
                    }
                };
                for n in names.iter() {
                    let v = from_module(&module, attr_name(n)?)?;
                    if self.has_own_names() {
                        setitem(self.names(), n, &v)?;
                    } else {
                        self.env.set(n, &v)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn matching(&mut self, i: I, code: &Code) -> R<()> {
        let mut found: Vec<V> = Vec::new();
        let (first, fail) = match i {
            I::MatchItems(first, shape, star, fail) => {
                let (before, after) = ((shape >> 16) as usize, (shape & 0xffff) as usize);
                let v = self.pop();
                match match_items(&v, before + after, star)? {
                    Some(items) => if star {
                        let (a, rest, b) = unpack_star(items, before, after)?;
                        found = a;
                        found.push(V::List(rest));
                        found.extend(b);
                    } else {
                        found = items;
                    },
                    None => {
                        self.at = code.labels[fail as usize] as usize;
                        return Ok(());
                    }
                }
                (first, None)
            }
            I::MatchMap(first, _, fail) => {
                let keys = collect(&self.pop())?;
                let v = self.pop();
                let mut out = Some(fail);
                if let Some(d) = match_dict(&v) {
                    out = None;
                    for key in keys.iter() {
                        match d.find(key)? {
                            Some(v) => found.push(v),
                            None => {
                                out = Some(fail);
                                break;
                            }
                        }
                    }
                }
                (first, out)
            }
            I::MatchRest(keys) => {
                let v = self.pop();
                let keys = collect(&self.manager(keys))?;
                let rest = match match_dict(&v) {
                    Some(d) => match_rest(&d, &keys)?,
                    None => V::None,
                };
                self.stack.push(rest);
                return Ok(());
            }
            I::MatchClass(first, count, fail) => {
                let class = self.pop();
                let v = self.pop();
                match match_args(&v, &class, count as usize)? {
                    Some(items) => {
                        found = items;
                        (first, None)
                    }
                    None => (first, Some(fail)),
                }
            }
            I::MatchAttr(name, fail) => {
                let v = self.pop();
                match getattr_or(&v, name, None)? {
                    Some(x) => self.stack.push(x),
                    None => self.at = code.labels[fail as usize] as usize,
                }
                return Ok(());
            }
            _ => return Ok(()),
        };
        match fail {
            Some(fail) => self.at = code.labels[fail as usize] as usize,
            None => for (i, v) in found.into_iter().enumerate() {
                self.slots[first as usize + i] = Some(v);
            },
        }
        Ok(())
    }
}
