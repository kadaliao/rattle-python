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
    plain_state(v)
}

// object.__getstate__()
pub fn plain_state(v: &V) -> R<V> {
    let mut slots: Vec<(u32, V)> = Vec::new();
    let names = slot_names(&class_of(v));
    for name in names.iter() {
        if let Some(x) = getattr_or(v, *name, None)? {
            slots.push((*name, x));
        }
    }
    let own = match getattr_or(v, n::__dict__, None)? {
        Some(V::Dict(d)) if d.len() > 0 => {
            let d = d.plain_copy();
            for name in names.iter() {
                let name = V::Str(name_text(*name));
                if d.find(&name)?.is_some() {
                    d.pop(&name)?;
                }
            }
            if d.len() > 0 { V::Dict(d) } else { V::None }
        }
        _ => V::None,
    };
    if slots.is_empty() {
        return Ok(own);
    }
    let all = Dict::new();
    for (name, x) in slots {
        all.set(V::Str(name_text(name)), x)?;
    }
    Ok(tuple(vec![own, V::Dict(all)]))
}

// The names in `__slots__` of a class and those above it
fn slot_names(class: &Class) -> Vec<u32> {
    let mut out = Vec::new();
    for c in class.mro().iter() {
        let own = match c.own(n::__slots__) {
            Some(V::Str(s)) => vec![V::Str(s)],
            Some(V::Tuple(t)) => t.to_vec(),
            Some(V::List(l)) => l.items(),
            Some(V::Dict(d)) => d.pairs().into_iter().map(|(k, _)| k).collect(),
            _ => continue,
        };
        for name in own.iter() {
            if let V::Str(s) = name {
                if s.is("__dict__") || s.is("__weakref__") {
                    continue;
                }
                let text = s.as_str();
                let class = c.name();
                let class = class.as_str().trim_start_matches('_');
                out.push(if text.starts_with("__") && !text.ends_with("__") && class != "" {
                    intern(&format!("_{}{}", class, text))
                } else {
                    intern(text)
                });
            }
        }
    }
    out
}

fn set_state(v: &V, state: &V) -> R<()> {
    if let (V::Iter(it), V::Int(at)) = (v, state) {
        return it.0.jump(*at);
    }
    if let V::File(f) = v {
        f.method(n::__setstate__, &[state.clone()])?;
        return Ok(());
    }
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
                    V::Inst(i) if i.class().is_slotted() => set_checked(v, name, &x)?,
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
    match v {
        V::Ellipsis => return Ok(V::Str(Str::new("Ellipsis"))),
        V::NotImplemented => return Ok(V::Str(Str::new("NotImplemented"))),
        _ => {}
    }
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
            let state = match d.attrs() {
                Some(attrs) if attrs.len() > 0 => V::Dict(attrs),
                _ => V::None,
            };
            return Ok(tuple(vec![class, tuple(args), state, V::None, list(pairs)]));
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
        V::Iter(it) => if let Some(out) = it.0.remake()? {
            return Ok(out);
        },
        V::Bound(b) => return Ok(tuple(vec![builtin("getattr")?, tuple(vec![b.1.clone(), getattr(&b.0, n::__name__)?])])),
        _ => {}
    }
    if let V::Inst(i) = v {
        if let V::Dict(d) = i.base() {
            if d.kind() != k::DICT {
                let args = match d.factory() {
                    Some(f) => vec![f],
                    None => Vec::new(),
                };
                let pairs = d.pairs().iter().map(|(k, x)| tuple(vec![k.clone(), x.clone()])).collect();
                let state = call_method(n::__getstate__, &[v.clone()], &[])?;
                return Ok(tuple(vec![class, tuple(args), state, V::None, list(pairs)]));
            }
        }
        if i.class().is_builtin(k::BASE_EXCEPTION) {
            let args = i.get(n::args).unwrap_or(tuple(Vec::new()));
            let state = Dict::new();
            for (name, x) in i.items() {
                let is_own = is_exception_part(name) || name == n::obj && i.class().is_builtin(k::ATTRIBUTE_ERROR);
                if !is_own {
                    state.set(V::Str(name_text(name)), x)?;
                }
            }
            return Ok(tuple(vec![V::Class(i.class()), args, V::Dict(state)]));
        }
    }
    if let V::File(f) = v {
        if let Some(state) = f.state()? {
            let binary = f.is_binary();
            let make = native("__newobj__", Rc::new(move |args: &[V], _kw: &[Kw]| match args.first() {
                Some(V::Class(c)) if c.is_program() => new_object(c, &args[1..], &[]),
                _ => memory(&V::None, binary),
            }));
            return Ok(tuple(vec![make, tuple(vec![class]), state]));
        }
    }
    if !matches!(v, V::Inst(_) | V::Obj(_)) {
        return Err(type_error(&format!("cannot pickle '{}' object", type_name(v))));
    }
    let class = class_of(v);
    if let V::Inst(i) = v {
        // These builtin classes have a __reduce__ of their own.
        let items = match i.base() {
            V::Set(s) => Some(s.items()),
            V::Frozen(s) => Some(s.items()),
            _ => None,
        };
        if let Some(items) = items {
            return Ok(tuple(vec![V::Class(class), tuple(vec![V::List(List::of(items))]), state_of(v)?]));
        }
        if let V::Deque(d) = i.base() {
            let args = match d.most {
                Some(most) => vec![tuple(Vec::new()), V::Int(most as i64)],
                None => Vec::new(),
            };
            return Ok(tuple(vec![V::Class(class), tuple(args), state_of(v)?, V::List(List::of(d.list()))]));
        }
        if let V::ByteArray(b) = i.base() {
            let text: String = b.borrow().iter().map(|x| *x as char).collect();
            return Ok(tuple(vec![V::Class(class), tuple(vec![V::Str(Str::from(text)), V::Str(Str::new("latin-1"))]), state_of(v)?]));
        }
    }
    let mut args = vec![V::Class(class)];
    if let Some(more) = call_special(v, n::__getnewargs_ex__, &[])? {
        let (given, kw) = match &more {
            V::Tuple(parts) if parts.len() == 2 => (parts[0].clone(), parts[1].clone()),
            V::Tuple(parts) => return Err(raise(k::VALUE_ERROR, &format!("__getnewargs_ex__ should return a tuple of length 2, not {}", parts.len()))),
            other => return Err(type_error(&format!("__getnewargs_ex__ should return a tuple, not '{}'", type_name(other)))),
        };
        if !matches!(given, V::Tuple(_)) {
            return Err(type_error(&format!("first item of the tuple returned by __getnewargs_ex__ must be a tuple, not '{}'", type_name(&given))));
        }
        let named = match plain(&kw) {
            V::Dict(d) => d.len() > 0,
            _ => return Err(type_error(&format!("second item of the tuple returned by __getnewargs_ex__ must be a dict, not '{}'", type_name(&kw)))),
        };
        if named {
            let make = native("__newobj_ex__", Rc::new(|args: &[V], _kw: &[Kw]| {
                let mut kw = Vec::new();
                if let V::Dict(d) = plain(at(args, 2)?) {
                    for (name, x) in d.pairs() {
                        kw.push((text(&name)?, x));
                    }
                }
                let mut all = vec![at(args, 0)?.clone()];
                all.extend(collect(at(args, 1)?)?);
                call(&getattr(&args[0], n::__new__)?, &all, &kw)
            }));
            args.push(given);
            args.push(kw);
            let (list, dict) = items_of(v);
            return Ok(tuple(vec![make, tuple(args), state_of(v)?, list, dict]));
        }
        args.extend(collect(&given)?);
    } else if let Some(more) = call_special(v, n::__getnewargs__, &[])? {
        if !matches!(more, V::Tuple(_)) {
            return Err(type_error(&format!("__getnewargs__ should return a tuple, not '{}'", type_name(&more))));
        }
        args.extend(collect(&more)?);
    } else if let V::Inst(i) = v {
        // int.__getnewargs__() and the like
        match i.base() {
            V::Complex(c) => args.extend([V::Float(c.0), V::Float(c.1)]),
            base @ (V::Int(_) | V::Big(_) | V::Float(_) | V::Str(_) | V::Bytes(_) | V::Tuple(_)) => args.push(base),
            _ => {}
        }
    }
    let me = v.clone();
    // Calls __new__ if the class has one, and otherwise makes an object like the one at hand.
    let make = native("__newobj__", Rc::new(move |args: &[V], _kw: &[Kw]| match args.first() {
        Some(V::Class(c)) if c.special(n::__new__).is_some() => {
            let f = getattr(&args[0], n::__new__)?;
            call(&f, args, &[])
        }
        Some(V::Class(c)) if args.len() > 1 || c.is_program() && !c.same(&class_of(&me)) => new_object(c, &args[1..], &[]),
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
        V::Dict(d) => {
            let out = d.copy();
            if let (Some(own), Some(new)) = (d.attrs(), out.attrs()) {
                new.update(&own)?;
            }
            return Ok(V::Dict(out));
        }
        V::Set(s) => return Ok(V::Set(s.copy()?)),
        V::ByteArray(b) => return Ok(V::ByteArray(Rc::new(RefCell::new(b.borrow().clone())))),
        V::Deque(_) => return call_method(n::copy, &[v.clone()], &[]),
        V::Inst(_) | V::Obj(_) => {}
        V::Iter(_) | V::File(_) => return rebuild(v, &reduce_plain(v)?, None),
        V::Module(_) => return Err(type_error(&format!("cannot pickle '{}' object", type_name(v)))),
        _ => return Ok(v.clone()),
    }
    if let Some(out) = call_special(v, n::__copy__, &[])? {
        return Ok(out);
    }
    if let (V::Inst(_), V::Deque(_)) = (v, plain(v)) {
        return call_method(n::__copy__, &[v.clone()], &[]);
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
                if let (Some(own), Some(new)) = (d.attrs(), out.attrs()) {
                    for (name, x) in own.pairs() {
                        new.set(name, self.copy(&x)?)?;
                    }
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
            V::Iter(_) | V::File(_) => rebuild(v, &reduce_plain(v)?, Some(self)),
            V::Module(_) => Err(type_error(&format!("cannot pickle '{}' object", type_name(v)))),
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
