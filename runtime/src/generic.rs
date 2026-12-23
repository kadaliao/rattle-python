// `list[int]` and `int | str`

use crate::*;
use std::rc::Rc;

pub struct Generic {
    // None for a union
    origin: Option<V>,
    args: Packed<V>,
    // Whether it is `*tuple[int]`
    starred: bool,
}

fn made(origin: Option<V>, args: Vec<V>) -> V {
    V::Obj(Rc::new(Generic { origin, args: Packed::of(args), starred: false }))
}

pub fn generic_alias(origin: &V, args: &V) -> V {
    made(Some(origin.clone()), match args {
        V::Tuple(items) => items.to_vec(),
        other => vec![other.clone()],
    })
}

// The parts of a union, or nothing for other values
fn union_args(v: &V) -> R<Option<Vec<V>>> {
    if let V::Obj(o) = v {
        if o.class().id() == k::UNION {
            return Ok(Some(collect(&getattr(v, intern("__args__"))?)?));
        }
    }
    Ok(None)
}

pub fn is_type_like(v: &V) -> bool {
    match v {
        V::Class(_) | V::None => true,
        V::Obj(o) => matches!(o.class().id(), k::UNION | k::GENERIC_ALIAS),
        _ => false,
    }
}

// `a | b | c`, without what comes twice
pub fn make_union(items: &V) -> R<V> {
    let mut out: Vec<V> = Vec::new();
    for v in collect(items)?.iter() {
        let parts = match union_args(v)? {
            Some(parts) => parts,
            None => vec![if let V::None = v { V::Class(builtin_class(k::NONE)) } else { v.clone() }],
        };
        for p in parts {
            let mut known = false;
            for x in out.iter() {
                if eq(x, &p)? {
                    known = true;
                }
            }
            if !known {
                out.push(p);
            }
        }
    }
    if out.len() == 1 {
        return Ok(out[0].clone());
    }
    Ok(made(None, out))
}

// How a type looks in these
fn type_text(v: &V) -> R<String> {
    Ok(match v {
        V::Ellipsis => "...".to_string(),
        V::Class(c) => {
            if c.id() == k::NONE {
                return Ok("None".to_string());
            }
            let module = c.module();
            if module.is("builtins") { c.qualname().as_str().to_string() } else { format!("{}.{}", module.as_str(), c.qualname().as_str()) }
        }
        V::List(_) => {
            let mut parts = Vec::new();
            for x in collect(v)?.iter() {
                parts.push(type_text(x)?);
            }
            format!("[{}]", parts.join(", "))
        }
        _ => repr(v)?.as_str().to_string(),
    })
}

fn is_parameter(v: &V) -> bool {
    match v {
        V::Inst(_) | V::Obj(_) => {
            let c = class_of(v);
            c.module().is("typing") && matches!(c.name().as_str(), "TypeVar" | "ParamSpec" | "TypeVarTuple")
        }
        _ => false,
    }
}

impl Generic {
    fn parameters(&self) -> R<Vec<V>> {
        let mut out: Vec<V> = Vec::new();
        for a in self.args.iter() {
            let found = if is_parameter(a) {
                vec![a.clone()]
            } else if matches!(a, V::Class(_)) {
                Vec::new()
            } else {
                match getattr_or(a, n::__parameters__, None)? {
                    Some(V::Tuple(items)) => items.to_vec(),
                    _ => Vec::new(),
                }
            };
            for p in found {
                if !out.iter().any(|x| same(x, &p)) {
                    out.push(p);
                }
            }
        }
        Ok(out)
    }

    // With the parameters replaced
    fn with(&self, key: &V) -> R<V> {
        let names = self.parameters()?;
        let given = match key {
            V::Tuple(items) => items.to_vec(),
            other => vec![other.clone()],
        };
        if names.is_empty() {
            return Err(type_error(&format!("{} is not a generic class", self.text()?)));
        }
        if given.len() != names.len() {
            return Err(type_error(&format!("Too {} arguments for {}; actual {}, expected {}",
                if given.len() > names.len() { "many" } else { "few" }, self.text()?, given.len(), names.len())));
        }
        let find = |p: &V| match names.iter().position(|x| same(x, p)) {
            Some(i) => given[i].clone(),
            None => p.clone(),
        };
        let mut args = Vec::new();
        for a in self.args.iter() {
            if is_parameter(a) {
                args.push(find(a));
                continue;
            }
            match if matches!(a, V::Class(_)) { None } else { getattr_or(a, n::__parameters__, None)? } {
                Some(V::Tuple(own)) if !own.is_empty() => args.push(getitem(a, &tuple(own.iter().map(|p| find(p)).collect()))?),
                _ => args.push(a.clone()),
            }
        }
        match &self.origin {
            Some(_) => Ok(made(self.origin.clone(), args)),
            None => make_union(&tuple(args)),
        }
    }

    fn text(&self) -> R<String> {
        Ok(format!("{}{}", if self.starred { "*" } else { "" }, self.plain_text()?))
    }

    fn plain_text(&self) -> R<String> {
        let mut parts = Vec::new();
        for a in self.args.iter() {
            parts.push(type_text(a)?);
        }
        Ok(match &self.origin {
            None => parts.join(" | "),
            Some(origin) => {
                let shown = type_text(origin)?;
                if let (true, Some((last, first))) = (shown == "collections.abc.Callable", parts.split_last()) {
                    if first.first().map(|x| x.as_str()) != Some("...") && !(first.len() == 1 && is_parameter(&self.args[0])) {
                        return Ok(format!("{}[[{}], {}]", shown, first.join(", "), last));
                    }
                }
                let inside = if parts.is_empty() { "()".to_string() } else { parts.join(", ") };
                format!("{}[{}]", shown, inside)
            }
        })
    }
}

impl Object for Generic {
    fn class(&self) -> Class {
        builtin_class(if self.origin.is_some() { k::GENERIC_ALIAS } else { k::UNION })
    }

    fn address(&self) -> usize {
        address(self)
    }

    fn get(&self, name: u32) -> R<Option<V>> {
        let text = name_text(name);
        match text.as_str() {
            "__origin__" => return Ok(Some(match &self.origin {
                Some(origin) => origin.clone(),
                None => V::Class(builtin_class(k::UNION)),
            })),
            "__args__" => return Ok(Some(V::Tuple(self.args.clone()))),
            "__parameters__" => return Ok(Some(tuple(self.parameters()?))),
            "__unpacked__" => return Ok(Some(V::Bool(self.starred))),
            "__typing_unpacked_tuple_args__" => return Ok(Some(if self.starred { V::Tuple(self.args.clone()) } else { V::None })),
            "__class__" | "__reduce__" | "__reduce_ex__" | "__copy__" | "__deepcopy__" => return Ok(None),
            _ => {}
        }
        match &self.origin {
            Some(origin) => {
                if text.is("__mro_entries__") {
                    let origin = origin.clone();
                    return Ok(Some(native("__mro_entries__", Rc::new(move |_args: &[V], _kw: &[Kw]| Ok(tuple(vec![origin.clone()]))))));
                }
                getattr_or(origin, name, None)
            }
            None => Ok(None),
        }
    }

    fn set(&self, name: u32, v: &V) -> R<bool> {
        match &self.origin {
            Some(origin) => {
                setattr(origin, name, v)?;
                Ok(true)
            }
            None => Ok(false),
        }
    }

    fn call(&self, name: u32, all: &[&V], kw: &[Kw]) -> R<Option<V>> {
        let args = if all.is_empty() { all } else { &all[1..] };
        Ok(Some(match (name, args) {
            (n::__call__, _) => match &self.origin {
                Some(origin) => {
                    let out = call_refs(origin, args, kw)?;
                    if let V::Inst(i) = &out {
                        i.set(intern("__orig_class__"), all[0].clone());
                    }
                    out
                }
                None => return Err(type_error("cannot create 'typing.Union' instances")),
            },
            (n::__getitem__, [key]) => self.with(key)?,
            // `*tuple[int]` in brackets
            (n::__iter__, []) if self.origin.is_some() => {
                let one = V::Obj(Rc::new(Generic { origin: self.origin.clone(), args: self.args.clone(), starred: true }));
                V::Iter(Iter::new(List::of(vec![one]).iter()))
            }
            (n::__repr__, []) => V::Str(Str::from(self.text()?)),
            (n::__eq__ | n::__ne__, [other]) => {
                let equal = match other {
                    V::Obj(o) if o.class().id() == self.class().id() => {
                        let theirs = collect(&getattr(other, intern("__args__"))?)?;
                        match &self.origin {
                            Some(origin) => eq(origin, &getattr(other, intern("__origin__"))?)?
                                && truth(&getattr(other, intern("__unpacked__"))?)? == self.starred && eq(&V::Tuple(self.args.clone()), &tuple(theirs))?,
                            None => {
                                let mut all = theirs.len() == self.args.len();
                                for x in self.args.iter() {
                                    let mut found = false;
                                    for y in theirs.iter() {
                                        found = found || eq(x, y)?;
                                    }
                                    all = all && found;
                                }
                                all
                            }
                        }
                    }
                    _ => return Ok(Some(V::NotImplemented)),
                };
                V::Bool(equal == (name == n::__eq__))
            }
            (n::__hash__, []) => {
                let mut out: i64 = 0;
                for a in self.args.iter() {
                    let h = hash_v(a)?;
                    out = if self.origin.is_some() { out.wrapping_mul(1000003) ^ h } else { out.wrapping_add(h) };
                }
                if let Some(origin) = &self.origin {
                    out = out.wrapping_mul(1000003) ^ hash_v(origin)?;
                }
                V::Int(if out == -1 { -2 } else { out })
            }
            (n::__or__, [other]) => {
                if !is_type_like(other) && !matches!(other, V::Inst(_) | V::Obj(_)) {
                    return Ok(Some(V::NotImplemented));
                }
                make_union(&pair(all[0].clone(), (*other).clone()))?
            }
            (n::__ror__, [other]) => {
                if !is_type_like(other) {
                    return Ok(Some(V::NotImplemented));
                }
                make_union(&pair((*other).clone(), all[0].clone()))?
            }
            (n::__instancecheck__ | n::__subclasscheck__, [v]) => {
                let what = if name == n::__instancecheck__ { "isinstance" } else { "issubclass" };
                if self.origin.is_some() {
                    return Err(type_error(&format!("{}() argument 2 cannot be a parameterized generic", what)));
                }
                if self.args.iter().any(|a| matches!(a, V::Obj(o) if o.class().id() == k::GENERIC_ALIAS)) {
                    return Err(type_error(&format!("{}() argument 2 cannot be a parameterized generic", what)));
                }
                for c in self.args.iter() {
                    if if name == n::__instancecheck__ { isinstance(v, c)? } else { issubclass(v, c)? } {
                        return Ok(Some(V::Bool(true)));
                    }
                }
                V::Bool(false)
            }
            (n::__reduce__ | n::__reduce_ex__, _) => {
                let args = V::Tuple(self.args.clone());
                match &self.origin {
                    Some(origin) => tuple(vec![V::Class(builtin_class(k::GENERIC_ALIAS)), tuple(vec![origin.clone(), args])]),
                    None => tuple(vec![native("make_union", Rc::new(|args: &[V], _kw: &[Kw]| make_union(&args[0]))), tuple(vec![args])]),
                }
            }
            _ => {
                if name_text(name).is("__mro_entries__") {
                    if let Some(origin) = &self.origin {
                        return Ok(Some(tuple(vec![origin.clone()])));
                    }
                }
                // A method of the class: `list[int].fromkeys(...)`
                match &self.origin {
                    Some(origin) if !name_text(name).as_str().starts_with("__") => call_refs(&getattr(origin, name)?, args, kw)?,
                    _ => return Ok(None),
                }
            }
        }))
    }

    fn give(&self) {}

    fn fields(&self) -> Vec<u32> {
        vec![intern("__origin__"), intern("__args__"), n::__parameters__]
    }

    // They never change, so a copy is the same.
    fn blank(&self) -> Option<V> {
        Some(made(self.origin.clone(), self.args.to_vec()))
    }
}
