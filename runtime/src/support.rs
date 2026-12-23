// What the code of compiled programs calls besides the operations of Python: variables that may have
// no value yet, arguments, patterns, and the classes and modules of the program as values.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// Variables

#[cold]
#[inline(never)]
fn unset(name: &str) -> Exc {
    match name.split_once('.') {
        Some((class, field)) => match class.strip_prefix("type ") {
            Some(class) => raise(k::ATTRIBUTE_ERROR, &format!("type object '{}' has no attribute '{}'", class, field)),
            None => no_attribute(class, field),
        },
        None => undefined(name),
    }
}

// The value of a global or a field. The name of a field has its class in front.
#[inline]
pub fn load<T: Clone>(v: &RefCell<Option<T>>, name: &str) -> R<T> {
    match &*v.borrow() {
        Some(v) => Ok(v.clone()),
        None => Err(unset(name)),
    }
}

#[inline]
pub fn seen<'a, T>(v: &'a Option<T>, name: &str) -> R<&'a T> {
    match v {
        Some(v) => Ok(v),
        None => Err(unset(name)),
    }
}

#[inline]
pub fn defined<T>(v: Option<T>, name: &str) -> R<T> {
    match v {
        Some(v) => Ok(v),
        None => Err(unset(name)),
    }
}

// A method with its object, where the compiler knows the type of the object
#[derive(Clone)]
pub struct Method<T> {
    pub object: T,
    pub name: u32,
}

impl<T: Value> Value for Method<T> {
    fn to_v(&self) -> V {
        match getattr(&self.object.to_v(), self.name) {
            Ok(v) => v,
            Err(_) => V::None,
        }
    }
    fn from_v(_v: &V) -> R<Method<T>> {
        Err(raise(k::SYSTEM_ERROR, "the compiled program expected a method"))
    }
    fn repr(&self, out: &mut String) -> R<()> {
        getattr(&self.object.to_v(), self.name)?.repr(out)
    }
    fn equal(&self, other: &Method<T>) -> R<bool> {
        Ok(self.name == other.name && self.object.equal(&other.object)?)
    }
    fn less(&self, _other: &Method<T>) -> R<bool> {
        Err(no_order("<", "method", "method"))
    }
    fn hash(&self) -> R<i64> {
        getattr(&self.object.to_v(), self.name)?.hash()
    }
    fn truth(&self) -> R<bool> {
        Ok(true)
    }
}

// The old value goes only once the new one is there: its `__del__` may look.
#[inline]
pub fn store<T>(to: &RefCell<Option<T>>, v: T) {
    let old = to.replace(Some(v));
    drop(old);
}

pub fn clear<T>(v: &RefCell<Option<T>>) {
    let old = v.replace(None);
    drop(old);
}

// A global that has its value before any function runs
#[inline]
pub fn known<T>(v: Option<T>, name: &str) -> T {
    match v {
        Some(v) => v,
        None => panic!("{} has no value yet", name),
    }
}

// Like `some` and `operand`, for a value that isn't kept anywhere
#[inline]
pub fn own_some<T>(v: Option<T>, name: &str) -> R<T> {
    match v {
        Some(v) => Ok(v),
        None => Err(no_attribute("NoneType", name)),
    }
}

#[inline]
pub fn own_operand<T>(v: Option<T>, what: &str) -> R<T> {
    match v {
        Some(v) => Ok(v),
        None => Err(type_error(&format!("unsupported operand for {}: 'NoneType'", what))),
    }
}

#[inline]
pub fn none_v(_v: ()) -> V {
    V::None
}

#[inline]
pub fn none_of<T>(_v: ()) -> Option<T> {
    None
}

// For code that never gives a value
pub fn never<T>(_v: V) -> T {
    panic!("a value came from code that has none")
}

pub fn no_value() -> Exc {
    raise(k::RUNTIME_ERROR, "a function ended without a value")
}

// Unpacking

#[cold]
pub fn wrong_count(want: usize, got: usize) -> Exc {
    value_error(&if got < want {
        format!("not enough values to unpack (expected {}, got {})", want, got)
    } else {
        format!("too many values to unpack (expected {}, got {})", want, got)
    })
}

// Arguments

pub fn add_args(to: &mut Vec<V>, items: &V) -> R<()> {
    match each(items) {
        Ok(it) => {
            to.extend(gather(it)?);
            Ok(())
        }
        Err(e) => if e.is(k::TYPE_ERROR) {
            Err(type_error(&format!("Value after * must be an iterable, not {}", type_name(items))))
        } else {
            Err(e)
        },
    }
}

fn add_keyword(to: &mut Vec<Kw>, name: Str, v: V) -> R<()> {
    if to.iter().any(|(n, _)| n.same(&name)) {
        return Err(type_error(&format!("got multiple values for keyword argument '{}'", name.as_str())));
    }
    to.push((name, v));
    Ok(())
}

pub fn add_keywords(to: &mut Vec<Kw>, items: &V) -> R<()> {
    let keys = match plain(items) {
        V::Dict(d) => {
            for (key, v) in d.pairs() {
                match key {
                    V::Str(s) => add_keyword(to, s, v)?,
                    _ => return Err(type_error("keywords must be strings")),
                }
            }
            return Ok(());
        }
        _ => match getattr_or(items, n::keys, None)? {
            Some(f) => collect(&call(&f, &[], &[])?)?,
            None => return Err(type_error(&format!("argument after ** must be a mapping, not {}", type_name(items)))),
        },
    };
    for key in keys {
        let v = getitem(items, &key)?;
        match key {
            V::Str(s) => add_keyword(to, s, v)?,
            _ => return Err(type_error("keywords must be strings")),
        }
    }
    Ok(())
}

// The dict for `**kw`
pub fn keyword_dict(items: Vec<Kw>) -> R<V> {
    let out: Dict<V, V> = Dict::new();
    for (name, v) in items {
        out.set(V::Str(name), v)?;
    }
    Ok(V::Dict(out))
}

pub fn need_args(name: &str, args: &[V], kw: &[Kw], n: usize) -> R<()> {
    if !kw.is_empty() {
        return Err(type_error(&format!("{}() takes no keyword arguments", name)));
    }
    if args.len() != n {
        let shown = if n == 0 {
            "no arguments".to_string()
        } else if n == 1 {
            "exactly one argument".to_string()
        } else {
            format!("exactly {} arguments", n)
        };
        return Err(type_error(&format!("{}() takes {} ({} given)", name, shown, args.len())));
    }
    Ok(())
}

// What an argument is, if it has the type that its annotation names

#[inline]
pub fn text_in(v: &V) -> Option<&Str> {
    match v {
        V::Str(s) => Some(s),
        _ => None,
    }
}

#[inline]
pub fn int_in(v: &V) -> Option<i64> {
    match v {
        V::Int(i) => Some(*i),
        _ => None,
    }
}

#[inline]
pub fn float_in(v: &V) -> Option<f64> {
    match v {
        V::Float(x) => Some(*x),
        _ => None,
    }
}

#[inline]
pub fn object_in<T: Typed>(v: &V) -> Option<Rc<T>> {
    match v {
        V::Obj(o) => T::cast(o),
        _ => None,
    }
}

pub fn maybe_in<T: Value>(v: &V) -> Option<Option<T>> {
    match v {
        V::None => Some(None),
        V::Str(_) | V::Int(_) | V::Float(_) => match T::from_v(v) {
            Ok(x) => Some(Some(x)),
            Err(_) => None,
        },
        _ => None,
    }
}

// Containers

pub fn frozen(items: Vec<V>) -> R<V> {
    Ok(V::Frozen(Set::of(items)?))
}

// Calls the key of sorted(), min() and so on, which may be None.
#[inline]
pub fn call_key(f: &V, x: &V) -> R<V> {
    match f {
        V::None => Ok(x.clone()),
        _ => call(f, std::slice::from_ref(x), &[]),
    }
}

// dict(v)
pub fn dict_of(v: &V) -> R<Dict<V, V>> {
    let out: Dict<V, V> = Dict::new();
    update_dict(&out, &[v.clone()], &[])?;
    Ok(out)
}

// dict(pairs)
pub fn dict_of_pairs(items: Vec<V>) -> R<Dict<V, V>> {
    let out: Dict<V, V> = Dict::new();
    let mut at = 0;
    for x in items.iter() {
        let pair = match collect(x) {
            Ok(pair) => pair,
            Err(e) => return Err(if e.is(k::TYPE_ERROR) {
                type_error(&format!("cannot convert dictionary update sequence element #{} to a sequence", at))
            } else {
                e
            }),
        };
        if pair.len() != 2 {
            return Err(value_error(&format!("dictionary update sequence element #{} has length {}; 2 is required", at, pair.len())));
        }
        out.set(pair[0].clone(), pair[1].clone())?;
        at += 1;
    }
    Ok(out)
}

impl Str {
    // isdigit() and the like
    pub fn test(&self, name: &str) -> R<bool> {
        str_test(name, self)
    }
}

fn str_test(name: &str, s: &Str) -> R<bool> {
    if name == "isidentifier" {
        return Ok(s.isidentifier());
    }
    if s.is_empty() {
        return Ok(false);
    }
    Ok(match name {
        "isdigit" => s.all_are(|c| c.is_ascii_digit() || (c as u32 > 127 && c.is_numeric())),
        "isalpha" => s.all_are(|c| c.is_alphabetic()),
        "isalnum" => s.all_are(|c| c.is_alphanumeric()),
        _ => s.all_are(is_space),
    })
}

pub fn is_text(v: &V, text: &str) -> R<bool> {
    match v {
        V::Str(s) => Ok(s.is(text)),
        V::Inst(_) | V::Obj(_) => eq(v, &V::Str(Str::new(text))),
        _ => Ok(false),
    }
}

// Iterators

pub struct MapSteps<I, F> {
    items: I,
    change: F,
}

impl<U, I: Steps, F: Fn(I::Item) -> R<U>> Steps for MapSteps<I, F> {
    type Item = U;
    #[inline]
    fn step(&mut self) -> R<Option<U>> {
        match self.items.step()? {
            Some(x) => Ok(Some((self.change)(x)?)),
            None => Ok(None),
        }
    }
}

pub fn map_steps<U, I: Steps, F: Fn(I::Item) -> R<U>>(items: I, change: F) -> MapSteps<I, F> {
    MapSteps { items, change }
}

// The same items as values of another type
pub struct SameSteps<I, F> {
    items: I,
    change: F,
}

impl<U, I: Steps, F: Fn(I::Item) -> R<U>> Steps for SameSteps<I, F> {
    type Item = U;
    fn class_id() -> u32 {
        I::class_id()
    }
    #[inline]
    fn step(&mut self) -> R<Option<U>> {
        match self.items.step()? {
            Some(x) => Ok(Some((self.change)(x)?)),
            None => Ok(None),
        }
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        self.items.rest()
    }
    fn left(&self) -> R<Option<i64>> {
        self.items.left()
    }
    fn again(&self) -> R<Option<V>> {
        self.items.again()
    }
    fn jump(&mut self, state: i64) -> R<()> {
        self.items.jump(state)
    }
    fn remake(&self) -> R<Option<V>> {
        self.items.remake()
    }
}

pub fn same_steps<U, I: Steps, F: Fn(I::Item) -> R<U>>(items: I, change: F) -> SameSteps<I, F> {
    SameSteps { items, change }
}

pub struct NextSteps<F> {
    next: F,
}

impl<T, F: Fn() -> R<T>> Steps for NextSteps<F> {
    type Item = T;
    fn step(&mut self) -> R<Option<T>> {
        match (self.next)() {
            Ok(v) => Ok(Some(v)),
            Err(e) => if e.is(k::STOP_ITERATION) { Ok(None) } else { Err(e) },
        }
    }
}

// The items of an object with __next__
pub fn next_steps<T, F: Fn() -> R<T>>(next: F) -> NextSteps<F> {
    NextSteps { next }
}

// What a StopIteration carries
fn stop_value(e: &Exc) -> V {
    match e.value() {
        V::Inst(i) => match i.get(n::args) {
            Some(V::Tuple(args)) => match args.get(0) {
                Some(v) => v.clone(),
                None => V::None,
            },
            _ => V::None,
        },
        _ => V::None,
    }
}

// `yield from` of an object with __next__, which may have send() and throw() too
async fn give_object(co: &Co<V>, it: V) -> R<V> {
    let mut sent: R<V> = Ok(V::None);
    loop {
        let step = match sent {
            Ok(V::None) => call_method(n::__next__, &[it.clone()], &[]),
            Ok(v) => call_method(n::send, &[it.clone(), v], &[]),
            Err(e) => if e.is(k::GENERATOR_EXIT) {
                if let Some(close) = getattr_or(&it, n::close, None)? {
                    call(&close, &[], &[])?;
                }
                Err(e)
            } else {
                match getattr_or(&it, n::throw, None)? {
                    Some(throw) => call(&throw, &[e.value()], &[]),
                    None => Err(e),
                }
            },
        };
        match step {
            Ok(v) => sent = co.give(v).await,
            Err(e) => return if e.is(k::STOP_ITERATION) { Ok(stop_value(&e)) } else { Err(e) },
        }
    }
}

// `yield from v`
pub async fn give_from(co: &Co<V>, v: V) -> R<V> {
    match iter(&v)? {
        V::Iter(it) => co.give_all(it).await,
        other => give_object(co, other).await,
    }
}

// `await v`
pub async fn wait_for(co: &Co<V>, v: V) -> R<V> {
    if let V::Iter(it) = v {
        if it.0.kind() == k::COROUTINE && it.0.stage() == Stage::Waits {
            return Err(raise(k::RUNTIME_ERROR, "coroutine is being awaited already"));
        }
        return co.give_all(it).await;
    }
    match call_special(&v, n::__await__, &[])? {
        Some(V::Iter(it)) => {
            if it.0.kind() == k::COROUTINE {
                return Err(type_error("__await__() returned a coroutine"));
            }
            co.give_all(it).await
        }
        Some(it) => {
            if class_of(&it).special(n::__next__).is_none() {
                return Err(type_error(&format!("__await__() returned non-iterator of type '{}'", type_name(&it))));
            }
            give_object(co, it).await
        }
        None => Err(type_error(&format!("object {} can't be used in 'await' expression", type_name(&v)))),
    }
}

pub fn is_awaitable(v: &V) -> bool {
    matches!(v, V::Iter(_)) || class_of(v).special(n::__await__).is_some()
}

// What `async with` awaits
pub fn awaitable(v: V, from: &str) -> R<V> {
    if is_awaitable(&v) {
        return Ok(v);
    }
    Err(type_error(&format!("'async with' received an object from {} that does not implement __await__: {}", from, type_name(&v))))
}

// The start of a `with`
pub fn enter_with(manager: &V, is_async: bool) -> R<V> {
    let (enter, exit) = if is_async { (n::__aenter__, n::__aexit__) } else { (n::__enter__, n::__exit__) };
    let out = match manager {
        V::Inst(_) | V::Obj(_) | V::Class(_) => {
            let class = class_of(manager);
            match (class.special(enter), class.special(exit)) {
                (None, _) if matches!(manager, V::Obj(_)) && hasattr(manager, enter)? || payload(manager).is_some_and(|base| hasattr(&base, enter).is_ok_and(|has| has)) => Some(call_method(enter, &[manager.clone()], &[])?),
                (None, _) => None,
                (Some(_), None) => {
                    return Err(type_error(&format!("'{}' object does not support the {}context manager protocol (missed {} method)",
                        type_name(manager), if is_async { "asynchronous " } else { "" }, name_text(exit).as_str())));
                }
                _ => call_special(manager, enter, &[])?,
            }
        }
        V::Int(_) | V::Big(_) | V::Str(_) | V::Float(_) | V::Bool(_) | V::None | V::List(_) | V::Dict(_) | V::Tuple(_) | V::Func(_) => None,
        _ if is_async => None,
        _ => Some(call_method(enter, &[manager.clone()], &[])?),
    };
    let out = match out {
        Some(out) => out,
        None => return Err(type_error(&format!("'{}' object does not support the {}context manager protocol", type_name(manager),
            if is_async { "asynchronous " } else { "" }))),
    };
    if is_async { awaitable(out, "__aenter__") } else { Ok(out) }
}

// Patterns

// The items of a sequence for `[a, b, *rest]`
pub fn match_items(v: &V, least: usize, star: bool) -> R<Option<Vec<V>>> {
    let items = match plain(v) {
        V::List(l) => l.0.borrow().clone(),
        V::Tuple(t) => t.to_vec(),
        V::Range(r) => gather(each(&V::Range(r))?)?,
        _ => return Ok(None),
    };
    Ok(if items.len() == least || star && items.len() > least { Some(items) } else { None })
}

pub fn match_dict(v: &V) -> Option<Dict<V, V>> {
    match plain(v) {
        V::Dict(d) => Some(d),
        _ => None,
    }
}

pub fn match_rest(d: &Dict<V, V>, keys: &[V]) -> R<V> {
    let out = d.copy();
    for key in keys.iter() {
        out.take(key)?;
    }
    Ok(V::Dict(out))
}

// The parts of an object for `Class(a, b)`
pub fn match_args(v: &V, class: &V, count: usize) -> R<Option<Vec<V>>> {
    if !isinstance(v, class)? {
        return Ok(None);
    }
    let names = match getattr_or(class, n::__match_args__, None)? {
        Some(names) => collect(&names)?,
        None => {
            if count == 1 {
                if let V::Class(c) = class {
                    if !c.is_program() {
                        return Ok(Some(vec![v.clone()]));
                    }
                }
            }
            Vec::new()
        }
    };
    if count > names.len() {
        let shown = match class {
            V::Class(c) => c.name(),
            _ => Str::new("class"),
        };
        return Err(type_error(&format!("{}() accepts {} positional sub-patterns ({} given)", shown.as_str(), names.len(), count)));
    }
    let mut out = Vec::new();
    for name in names[..count].iter() {
        match getattr_or(v, attr_name(name)?, None)? {
            Some(x) => out.push(x),
            None => return Ok(None),
        }
    }
    Ok(Some(out))
}

// Exceptions

// What __exit__ gets
pub fn exc_parts(e: &Option<Exc>) -> (V, V, V) {
    match e {
        Some(e) => {
            let v = e.value();
            (V::Class(class_of(&v)), v, traceback())
        }
        None => (V::None, V::None, V::None),
    }
}

// Classes and modules

pub fn is_a(v: &V, class: u32) -> bool {
    builtin_is(class_id(v), class) || match v {
        V::Inst(_) | V::Obj(_) => class_of(v).is_builtin(class),
        _ => false,
    }
}

#[cold]
pub fn no_class_attribute(class: &str, name: &str) -> Exc {
    raise(k::ATTRIBUTE_ERROR, &format!("type object '{}' has no attribute '{}'", class, name))
}

#[cold]
pub fn no_setter(class: &str, name: &str) -> Exc {
    raise(k::ATTRIBUTE_ERROR, &format!("property '{}' of '{}' object has no setter", name, class))
}

// Gives a name of a class body its value.
pub fn set_in_body(ns: &V, name: &str, v: V) -> R<V> {
    let name = V::Str(Str::new(name));
    setitem(ns, &name, &v)?;
    match ns {
        V::Dict(_) => Ok(v),
        // What __prepare__ gave may keep something else.
        _ => getitem(ns, &name),
    }
}

pub fn only_item(v: &V) -> R<V> {
    let mut items = collect(v)?;
    match (items.pop(), items.len()) {
        (Some(item), 0) => Ok(item),
        (None, _) => Err(value_error("not enough values to unpack (expected 1, got 0)")),
        _ => Err(value_error("too many values to unpack (expected 1)")),
    }
}

pub fn hints_dict(hints: &[(&str, V)]) -> R<V> {
    let out: Dict<V, V> = Dict::new();
    for (name, hint) in hints.iter() {
        out.set(V::Str(Str::new(name)), hint.clone())?;
    }
    Ok(V::Dict(out))
}

pub fn set_hints(ns: &V, hints: &[(&str, V)]) -> R<()> {
    setitem(ns, &V::Str(Str::new("__annotations__")), &hints_dict(hints)?)
}

pub fn super_of(class: &V, v: &V) -> R<V> {
    match class {
        V::Class(c) => {
            let fits = is_instance(v, c) || matches!(v, V::Class(own) if own.is_a(c));
            if !fits {
                return Err(not_below(v, c));
            }
            Ok(V::Super(Rc::new((c.clone(), v.clone()))))
        }
        _ => Err(type_error(&format!("super() argument 1 must be a type, not {}", type_name(class)))),
    }
}

pub fn class_in(v: Option<&'static V>) -> Class {
    match v {
        Some(V::Class(c)) => c.clone(),
        _ => builtin_class(k::OBJECT),
    }
}

// The class of objects that are structs of the program
pub fn static_class(name: &str, module: &str, qualname: &str, bases: &[V], attrs: Vec<(u32, V)>, make: Option<Native>) -> R<V> {
    let mut above = Vec::new();
    for b in bases.iter() {
        if let V::Class(c) = b {
            above.push(c.clone());
        }
    }
    let class = build_class(&Str::new(name), above, Names::of(attrs), None)?;
    class.set(n::__module__, V::Str(Str::new(module)));
    class.set(n::__qualname__, V::Str(Str::new(qualname)));
    if let Some(make) = make {
        class.set_make(make);
    }
    note_class(&class)?;
    Ok(V::Class(class))
}

// The text of an object whose class doesn't say what it looks like
pub fn object_text(class: &str, address: usize, out: &mut String) {
    out.push_str(&format!("<{} object at 0x{:x}>", class, address));
}

pub fn module_of(name: &str, names: Vec<u32>, live: Rc<dyn Fn(u32, Option<&V>) -> R<Option<V>>>) -> V {
    V::Module(Rc::new(Module {
        name: Str::new(name), attrs: RefCell::new(Names::of(vec![(n::__name__, V::Str(Str::new(name)))])), names, live: Some(live),
        dict: RefCell::new(None),
    }))
}

// Gives a module its __file__, and a package its __path__ as well.
pub fn module_file(v: &V, file: &str, package: bool) {
    if let V::Module(m) = v {
        let mut attrs = m.attrs.borrow_mut();
        drop(attrs.set(n::__file__, V::Str(Str::new(file))));
        if package {
            let folder = match file.rfind('/') {
                Some(at) => &file[..at],
                None => "",
            };
            drop(attrs.set(n::__path__, V::List(List::of(vec![V::Str(Str::new(folder))]))));
        }
    }
}

// globals()
pub fn names_dict(items: Vec<(&str, Option<V>)>) -> R<V> {
    let out: Dict<V, V> = Dict::new();
    for (name, v) in items {
        if let Some(v) = v {
            out.set(V::Str(Str::new(name)), v)?;
        }
    }
    Ok(V::Dict(out))
}

thread_local! {
    // The module whose code runs at the start of the program or for an import, in programs that ask for it
    static RUNNING: Cell<&'static str> = const { Cell::new("__main__") };
}

pub fn enter_module(name: &'static str) -> &'static str {
    RUNNING.with(|at| at.replace(name))
}

pub fn running_module() -> V {
    V::Str(Str::new(RUNNING.with(|at| at.get())))
}

// `from m import name` where the module works out the name
// The module with a name, which may have put another object in its place: `first` is what it was at the start.
pub fn module_now(name: &str, first: V) -> R<V> {
    if let V::Dict(all) = sys_modules() {
        if let Some(v) = all.find(&V::Str(Str::new(name)))? {
            return Ok(v);
        }
    }
    Ok(first)
}

pub fn from_module(m: &V, name: u32) -> R<V> {
    match getattr(m, name) {
        Err(e) if e.is(k::ATTRIBUTE_ERROR) => Err(raise(k::IMPORT_ERROR, &format!(
            "cannot import name '{}' from '{}'", name_text(name).as_str(), text(&getattr(m, n::__name__)?)?.as_str()))),
        other => other,
    }
}

// dir() of a module
pub fn sorted_names(names: &V) -> R<V> {
    let out = List::of(collect(names)?);
    out.sort(false)?;
    Ok(V::List(out))
}

// What the library modules in Python need

pub fn floor_float(x: f64) -> R<i64> {
    float_int(x.floor())
}

pub fn ceil_float(x: f64) -> R<i64> {
    float_int(x.ceil())
}

pub fn trunc_float(x: f64) -> R<i64> {
    float_int(x)
}

pub fn frexp_part(x: f64) -> f64 {
    frexp(x).0
}

pub fn frexp_exp(x: f64) -> i64 {
    frexp(x).1
}

pub fn isqrt_v(v: &V) -> R<V> {
    let big = big_of(v)?;
    if big.is_negative() {
        return Err(value_error("isqrt() argument must be nonnegative"));
    }
    Ok(big.isqrt().into_v())
}

pub fn random_state_v(which: i64) -> R<V> {
    let items = random_state(which)?;
    let out: Vec<V> = items.0.borrow().iter().map(|x| V::Int(*x)).collect();
    Ok(tuple(out))
}

pub fn random_restore_v(which: i64, state: &V) -> R<()> {
    let mut out = Vec::new();
    for x in collect(state)?.iter() {
        out.push(to_index(x)?);
    }
    random_restore(which, &List::of(out))
}

pub fn program_args() -> V {
    let mut out = Vec::new();
    for x in std::env::args() {
        out.push(V::Str(Str::new(&x)));
    }
    V::List(List::of(out))
}
