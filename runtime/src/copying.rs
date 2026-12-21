// copy.copy(), copy.deepcopy(), and what __reduce_ex__ gives for an object.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

thread_local! {
    // copyreg.dispatch_table, once the program uses that module
    static TABLE: Cell<Option<&'static V>> = const { Cell::new(None) };
}

pub fn copy_table(table: &V) {
    TABLE.with(|t| t.set(Some(Box::leak(Box::new(table.clone())))));
}

fn registered(class: &Class) -> R<Option<V>> {
    match TABLE.with(|t| t.get()) {
        Some(V::Dict(table)) => table.find(&V::Class(class.clone())),
        _ => Ok(None),
    }
}

// An object of the class of `v` without attributes, and with the value of a builtin type that can't change
fn blank(v: &V) -> R<V> {
    match v {
        V::Obj(o) => match o.blank() {
            Some(made) => Ok(made),
            None => Err(type_error(&format!("cannot copy '{}' object", type_name(v)))),
        },
        V::Inst(i) => {
            let class = i.class();
            let base = match i.base() {
                V::List(_) => V::List(List::new()),
                V::Set(_) => V::Set(Set::new()),
                V::Dict(d) => V::Dict(d.like()),
                V::ByteArray(b) => V::ByteArray(Rc::new(RefCell::new(b.borrow().clone()))),
                base => base,
            };
            Ok(V::Inst(Instance::new(&class, base)))
        }
        _ => Err(type_error(&format!("cannot copy '{}' object", type_name(v)))),
    }
}

// The attributes of an object: the third part of what __reduce_ex__ gives
fn state_of(v: &V) -> R<V> {
    if let Some(state) = call_special(v, n::__getstate__, &[])? {
        return Ok(state);
    }
    let names = getattr(v, n::__dict__)?;
    Ok(match names {
        V::Dict(d) if d.len() > 0 => V::Dict(d.plain_copy()),
        _ => V::None,
    })
}

fn set_state(v: &V, state: &V) -> R<()> {
    if matches!(state, V::None) || call_special(v, n::__setstate__, &[state.clone()])?.is_some() {
        return Ok(());
    }
    let parts = match state {
        V::Tuple(parts) if parts.len() == 2 => parts.to_vec(),
        _ => vec![state.clone()],
    };
    for part in parts.iter() {
        if let V::Dict(d) = plain(part) {
            for (name, x) in d.pairs() {
                let name = attr_name(&name)?;
                match v {
                    V::Inst(i) => i.set(name, x),
                    _ => setattr(v, name, &x)?,
                }
            }
        }
    }
    Ok(())
}

// The items of an object whose class comes from list or dict, as the last two parts of what __reduce_ex__ gives
fn items_of(v: &V) -> (V, V) {
    if let V::Inst(i) = v {
        match i.base() {
            V::List(l) => return (V::Iter(Iter::new(l.iter())), V::None),
            V::Dict(d) => {
                let pairs = d.pairs().iter().map(|(k, x)| tuple(vec![k.clone(), x.clone()])).collect();
                return (V::None, V::Iter(Iter::new(List::of(pairs).iter())));
            }
            _ => {}
        }
    }
    (V::None, V::None)
}

// object.__reduce_ex__
pub fn reduce_plain(v: &V) -> R<V> {
    let class = V::Class(class_of(v));
    let list = |items: Vec<V>| V::Iter(Iter::new(List::of(items).iter()));
    let whole = |i: i64| V::Int(i);
    match v {
        V::Range(r) => return Ok(tuple(vec![class, tuple(vec![whole(r.start), whole(r.stop), whole(r.step)])])),
        V::Slice(s) => return Ok(tuple(vec![class, tuple(vec![s.0.clone(), s.1.clone(), s.2.clone()])])),
        V::Dict(d) if d.kind() != k::DICT => {
            let args = match d.factory() {
                Some(f) => vec![f],
                None => Vec::new(),
            };
            let pairs = d.pairs().iter().map(|(k, x)| tuple(vec![k.clone(), x.clone()])).collect();
            return Ok(tuple(vec![class, tuple(args), V::None, V::None, list(pairs)]));
        }
        V::Deque(d) => {
            let args = match d.most {
                Some(most) => vec![tuple(Vec::new()), whole(most as i64)],
                None => Vec::new(),
            };
            return Ok(tuple(vec![class, tuple(args), V::None, list(d.items.borrow().iter().map(|x| x.clone()).collect())]));
        }
        V::Bytes(b) => return Ok(tuple(vec![class, tuple(vec![list(b.iter().map(|x| V::Int(*x as i64)).collect())])])),
        V::Complex(c) => return Ok(tuple(vec![class, tuple(vec![V::Float(c.0), V::Float(c.1)])])),
        V::Func(f) => return Ok(V::Str(f.qualname())),
        V::Bound(b) => return Ok(tuple(vec![builtin("getattr")?, tuple(vec![b.1.clone(), getattr(&b.0, n::__name__)?])])),
        _ => {}
    }
    if let V::Inst(i) = v {
        if i.class().is_builtin(k::BASE_EXCEPTION) {
            let args = i.get(n::args).unwrap_or(tuple(Vec::new()));
            let state = Dict::new();
            for (name, x) in i.items() {
                if name != n::args && !matches!(name, n::__cause__ | n::__context__ | n::__traceback__ | n::__suppress_context__) {
                    state.set(V::Str(name_text(name)), x)?;
                }
            }
            return Ok(tuple(vec![V::Class(i.class()), args, V::Dict(state)]));
        }
    }
    if !matches!(v, V::Inst(_) | V::Obj(_)) {
        return Err(type_error(&format!("cannot pickle '{}' object", type_name(v))));
    }
    let class = class_of(v);
    let mut args = vec![V::Class(class)];
    if let Some(more) = call_special(v, intern("__getnewargs__"), &[])? {
        args.extend(collect(&more)?);
    }
    let me = v.clone();
    // Calls __new__ if the class has one, and otherwise makes an object like the one at hand.
    let make = native("__newobj__", Rc::new(move |args: &[V], _kw: &[Kw]| match args.first() {
        Some(V::Class(c)) if c.special(n::__new__).is_some() => {
            let f = getattr(&args[0], n::__new__)?;
            call(&f, args, &[])
        }
        _ => blank(&me),
    }));
    let (list, dict) = items_of(v);
    Ok(tuple(vec![make, tuple(args), state_of(v)?, list, dict]))
}

fn reduce(v: &V) -> R<V> {
    if let Some(f) = registered(&class_of(v))? {
        return call(&f, &[v.clone()], &[]);
    }
    if let Some(out) = call_special(v, n::__reduce_ex__, &[V::Int(4)])? {
        return Ok(out);
    }
    if let Some(out) = call_special(v, n::__reduce__, &[])? {
        return Ok(out);
    }
    reduce_plain(v)
}

// Makes the object that __reduce_ex__ described, with copies of its parts if there is a memo.
fn rebuild(v: &V, how: &V, memo: Option<&Memo>) -> R<V> {
    let parts = match how {
        V::Str(_) => return Ok(v.clone()),
        V::Tuple(parts) if parts.len() >= 2 && parts.len() <= 6 => parts.clone(),
        _ => return Err(type_error("__reduce__ must return a string or tuple")),
    };
    let copied = |x: &V| -> R<V> {
        match memo {
            Some(memo) => memo.copy(x),
            None => Ok(x.clone()),
        }
    };
    let mut args = Vec::new();
    for x in collect(&parts[1])?.iter() {
        args.push(copied(x)?);
    }
    let made = call(&parts[0], &args, &[])?;
    if let Some(memo) = memo {
        memo.note(v, &made)?;
        // The parts live as long as their addresses are in the memo.
        memo.kept.borrow_mut().push(how.clone());
    }
    if let Some(state) = parts.get(2) {
        if !matches!(state, V::None) {
            set_state(&made, &copied(state)?)?;
        }
    }
    if let Some(items) = parts.get(3) {
        if !matches!(items, V::None) {
            let mut items = each(items)?;
            while let Some(x) = items.step()? {
                call_method(n::append, &[made.clone(), copied(&x)?], &[])?;
            }
        }
    }
    if let Some(items) = parts.get(4) {
        if !matches!(items, V::None) {
            let mut items = each(items)?;
            while let Some(pair) = items.step()? {
                let pair = collect(&pair)?;
                if pair.len() == 2 {
                    setitem(&made, &copied(&pair[0])?, &copied(&pair[1])?)?;
                }
            }
        }
    }
    Ok(made)
}

// copy.copy()
pub fn copy_shallow(v: &V) -> R<V> {
    match v {
        V::List(l) => return Ok(V::List(l.copy())),
        V::Dict(d) => return Ok(V::Dict(d.copy())),
        V::Set(s) => return Ok(V::Set(s.copy()?)),
        V::ByteArray(b) => return Ok(V::ByteArray(Rc::new(RefCell::new(b.borrow().clone())))),
        V::Deque(_) => return call_method(n::copy, &[v.clone()], &[]),
        V::Inst(_) | V::Obj(_) => {}
        V::Module(_) | V::Iter(_) | V::File(_) => return Err(type_error(&format!("cannot pickle '{}' object", type_name(v)))),
        _ => return Ok(v.clone()),
    }
    if let Some(out) = call_special(v, n::__copy__, &[])? {
        return Ok(out);
    }
    let how = reduce(v)?;
    rebuild(v, &how, None)
}

// The copies that deepcopy() has made, by the address of the original
struct Memo {
    made: Dict<V, V>,
    kept: RefCell<Vec<V>>,
}

impl Memo {
    #[inline]
    fn key(v: &V) -> V {
        V::Int(identity(v) as i64)
    }

    fn known(&self, v: &V) -> R<Option<V>> {
        if self.made.len() == 0 { Ok(None) } else { self.made.find(&Memo::key(v)) }
    }

    fn note(&self, v: &V, copy: &V) -> R<()> {
        self.made.set(Memo::key(v), copy.clone())
    }

    fn copy(&self, v: &V) -> R<V> {
        match v {
            V::List(l) => {
                if let Some(made) = self.known(v)? {
                    return Ok(made);
                }
                let out = List::new();
                self.note(v, &V::List(out.clone()))?;
                let mut i = 0;
                while i < l.len() {
                    let x = self.copy(&l.get(i)?)?;
                    out.append(x);
                    i += 1;
                }
                Ok(V::List(out))
            }
            V::Dict(d) => {
                if let Some(made) = self.known(v)? {
                    return Ok(made);
                }
                let out = d.like();
                self.note(v, &V::Dict(out.clone()))?;
                for (key, x) in d.pairs() {
                    let key = self.copy(&key)?;
                    out.set(key, self.copy(&x)?)?;
                }
                Ok(V::Dict(out))
            }
            V::Tuple(items) => {
                if items.is_empty() {
                    return Ok(v.clone());
                }
                if let Some(made) = self.known(v)? {
                    return Ok(made);
                }
                let mut out = Vec::with_capacity(items.len());
                let mut changed = false;
                for x in items.iter() {
                    let copy = self.copy(x)?;
                    changed |= !same(x, &copy);
                    out.push(copy);
                }
                if !changed {
                    return Ok(v.clone());
                }
                // A tuple in itself has its copy by now.
                if let Some(made) = self.known(v)? {
                    return Ok(made);
                }
                let out = tuple(out);
                self.note(v, &out)?;
                Ok(out)
            }
            V::Set(s) => {
                if let Some(made) = self.known(v)? {
                    return Ok(made);
                }
                let out = Set::new();
                for x in s.items().iter() {
                    out.add(self.copy(x)?)?;
                }
                self.note(v, &V::Set(out.clone()))?;
                Ok(V::Set(out))
            }
            V::Frozen(s) => {
                let mut items = Vec::new();
                for x in s.items().iter() {
                    items.push(self.copy(x)?);
                }
                frozen(items)
            }
            V::ByteArray(_) => {
                if let Some(made) = self.known(v)? {
                    return Ok(made);
                }
                let out = copy_shallow(v)?;
                self.note(v, &out)?;
                Ok(out)
            }
            V::Deque(d) => {
                if let Some(made) = self.known(v)? {
                    return Ok(made);
                }
                let out = copy_shallow(v)?;
                call_method(n::clear, &[out.clone()], &[])?;
                self.note(v, &out)?;
                for x in d.list().iter() {
                    call_method(n::append, &[out.clone(), self.copy(x)?], &[])?;
                }
                Ok(out)
            }
            V::Bound(b) => Ok(V::Bound(Rc::new((b.0.clone(), self.copy(&b.1)?)))),
            V::Inst(_) | V::Obj(_) => {
                if let Some(made) = self.known(v)? {
                    return Ok(made);
                }
                if let Some(out) = call_special(v, n::__deepcopy__, &[V::Dict(self.made.clone())])? {
                    if !same(&out, v) {
                        self.note(v, &out)?;
                        self.kept.borrow_mut().push(v.clone());
                    }
                    return Ok(out);
                }
                let how = reduce(v)?;
                rebuild(v, &how, Some(self))
            }
            V::Module(_) | V::Iter(_) | V::File(_) => Err(type_error(&format!("cannot pickle '{}' object", type_name(v)))),
            _ => Ok(v.clone()),
        }
    }
}

// copy.deepcopy()
pub fn copy_deep(v: &V, memo: &V) -> R<V> {
    let made = match plain(memo) {
        V::Dict(d) => d,
        _ => Dict::new(),
    };
    let memo = Memo { made: made.clone(), kept: RefCell::new(Vec::new()) };
    let out = memo.copy(v)?;
    // A caller's memo keeps the parts alive too.
    let kept = memo.kept.replace(Vec::new());
    if !kept.is_empty() {
        let key = V::Int(identity(&V::Dict(made.clone())) as i64);
        match made.find(&key)? {
            Some(V::List(l)) => for x in kept {
                l.append(x);
            },
            _ => made.set(key, V::List(List::of(kept)))?,
        }
    }
    Ok(out)
}
