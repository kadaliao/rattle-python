// What functools, operator, heapq and bisect need from the runtime.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// lru_cache()

struct Cache {
    f: V,
    most: Option<i64>,
    typed: bool,
    known: Dict<V, V>,
    hits: Cell<i64>,
    misses: Cell<i64>,
}

fn cache_key(args: &[V], kw: &[Kw], typed: bool) -> V {
    if kw.is_empty() && args.len() == 1 && !typed {
        if let V::Int(_) | V::Str(_) = &args[0] {
            return args[0].clone();
        }
    }
    let mut items = args.to_vec();
    if !kw.is_empty() {
        items.push(V::Ellipsis);
        for (name, v) in kw.iter() {
            items.push(V::Str(name.clone()));
            items.push(v.clone());
        }
    }
    if typed {
        for v in args.iter() {
            items.push(V::Class(class_of(v)));
        }
        for (_, v) in kw.iter() {
            items.push(V::Class(class_of(v)));
        }
    }
    tuple(items)
}

impl Cache {
    fn call(&self, args: &[V], kw: &[Kw]) -> R<V> {
        if self.most == Some(0) {
            self.misses.set(self.misses.get() + 1);
            return call(&self.f, args, kw);
        }
        let key = cache_key(args, kw, self.typed);
        if let Some(v) = self.known.find(&key)? {
            self.hits.set(self.hits.get() + 1);
            if self.most.is_some() {
                self.known.move_to_end(&key, true)?;
            }
            return Ok(v);
        }
        self.misses.set(self.misses.get() + 1);
        let out = call(&self.f, args, kw)?;
        if let Some(most) = self.most {
            if !self.known.contains(&key)? && self.known.len() >= most {
                self.known.popitem(false)?;
            }
        }
        self.known.set(key, out.clone())?;
        Ok(out)
    }
}

// The function with its cache, one that gives (hits, misses, maxsize, size), and one that empties the cache
pub fn lru_make(f: &V, most: &V, typed: bool) -> R<V> {
    let most = match most {
        V::None => None,
        n => Some(std::cmp::max(to_index(n)?, 0)),
    };
    let cache = Rc::new(Cache { f: f.clone(), most, typed, known: Dict::new(), hits: Cell::new(0), misses: Cell::new(0) });
    let (one, two, three) = (cache.clone(), cache.clone(), cache);
    Ok(tuple(vec![
        native_method("lru_cache", Rc::new(move |args: &[V], kw: &[Kw]| -> R<V> {
            if is_deep() {
                return Err(too_deep());
            }
            one.call(args, kw)
        })),
        native("cache_info", Rc::new(move |_args: &[V], _kw: &[Kw]| -> R<V> {
            let most = match two.most {
                Some(n) => V::Int(n),
                None => V::None,
            };
            Ok(tuple(vec![V::Int(two.hits.get()), V::Int(two.misses.get()), most, V::Int(two.known.len())]))
        })),
        native("cache_clear", Rc::new(move |_args: &[V], _kw: &[Kw]| -> R<V> {
            three.hits.set(0);
            three.misses.set(0);
            three.known.clear();
            Ok(V::None)
        })),
    ]))
}

// itemgetter(*items)
pub fn get_items(items: &V) -> R<V> {
    let items = collect(items)?;
    let one = if items.len() == 1 { Some(items[0].clone()) } else { None };
    Ok(native("itemgetter", Rc::new(move |args: &[V], kw: &[Kw]| -> R<V> {
        need_args("itemgetter", args, kw, 1)?;
        if let Some(one) = &one {
            return getitem(&args[0], one);
        }
        let mut out = Vec::with_capacity(items.len());
        for x in items.iter() {
            out.push(getitem(&args[0], x)?);
        }
        Ok(tuple(out))
    })))
}

fn attr_path(v: &V) -> R<Vec<u32>> {
    match v {
        V::Str(s) => Ok(s.as_str().split('.').map(|part| intern(part)).collect()),
        _ => Err(type_error("attribute name must be a string")),
    }
}

fn walk(v: &V, path: &Vec<u32>) -> R<V> {
    let mut at = getattr(v, path[0])?;
    for name in path[1..].iter() {
        at = getattr(&at, *name)?;
    }
    Ok(at)
}

// attrgetter(*names)
pub fn get_attrs(names: &V) -> R<V> {
    let mut paths = Vec::new();
    for x in collect(names)? {
        paths.push(attr_path(&x)?);
    }
    Ok(native("attrgetter", Rc::new(move |args: &[V], kw: &[Kw]| -> R<V> {
        need_args("attrgetter", args, kw, 1)?;
        if paths.len() == 1 {
            return walk(&args[0], &paths[0]);
        }
        let mut out = Vec::with_capacity(paths.len());
        for path in paths.iter() {
            out.push(walk(&args[0], path)?);
        }
        Ok(tuple(out))
    })))
}

// methodcaller(name, *args, **kw)
pub fn get_method(name: &Str, args: &V, kw: &V) -> R<V> {
    let name = intern_str(name);
    let args = collect(args)?;
    let mut named = Vec::new();
    add_keywords(&mut named, kw)?;
    Ok(native("methodcaller", Rc::new(move |given: &[V], kw: &[Kw]| -> R<V> {
        need_args("methodcaller", given, kw, 1)?;
        call(&getattr(&given[0], name)?, &args, &named)
    })))
}

// functools.partial's call: the arguments of both, and the keywords of the later one win.
pub fn call_partial(f: &V, first: &V, named: &V, args: &V, kw: &V) -> R<V> {
    let mut all = match first {
        V::Tuple(items) => items.to_vec(),
        _ => collect(first)?,
    };
    add_args(&mut all, args)?;
    let mut keywords: Vec<Kw> = Vec::new();
    if let V::Dict(more) = kw {
        if !more.is_empty() {
            let merged = Dict::new();
            update_dict(&merged, &[named.clone()], &[])?;
            merged.update(more)?;
            add_keywords(&mut keywords, &V::Dict(merged))?;
            return call(f, &all, &keywords);
        }
    }
    if let V::Dict(d) = named {
        if !d.is_empty() {
            add_keywords(&mut keywords, named)?;
        }
    }
    call(f, &all, &keywords)
}

// A list, for the functions that work on one
pub fn list_in(v: &V) -> R<List<V>> {
    match plain(v) {
        V::List(l) => Ok(l),
        _ => Err(type_error(&format!("heap argument must be a list, not {}", type_name(v)))),
    }
}

// heapq: `l` is a list whose first item is the smallest.

fn sift_down<T: Value>(items: &mut Vec<T>, start: usize, at: usize) -> R<()> {
    let mut at = at;
    while at > start {
        let parent = (at - 1) / 2;
        if !items[at].less(&items[parent])? {
            break;
        }
        items.swap(at, parent);
        at = parent;
    }
    Ok(())
}

// Moves the smaller child up until the place is a leaf, and then the item back to where it belongs.
fn sift_up<T: Value>(items: &mut Vec<T>, start: usize) -> R<()> {
    let end = items.len();
    let mut at = start;
    let mut child = 2 * at + 1;
    while child < end {
        if child + 1 < end && !items[child].less(&items[child + 1])? {
            child += 1;
        }
        items.swap(at, child);
        at = child;
        child = 2 * at + 1;
    }
    sift_down(items, start, at)
}

// Comparing objects runs code of the program, which may look at the list: that then works on a copy.
fn on_items<T: Value, U, F: FnOnce(&mut Vec<T>) -> R<U>>(l: &List<T>, change: F) -> R<U> {
    if T::is_plain() {
        return change(&mut l.0.borrow_mut());
    }
    let mut items = l.0.borrow().clone();
    let out = change(&mut items);
    let old = l.0.replace(items);
    drop(old);
    out
}

pub fn heap_push<T: Value>(l: &List<T>, x: T) -> R<()> {
    on_items(l, |items: &mut Vec<T>| {
        items.push(x);
        let last = items.len() - 1;
        sift_down(items, 0, last)
    })
}

fn no_item() -> Exc {
    index_error("index out of range")
}

pub fn heap_pop<T: Value>(l: &List<T>) -> R<T> {
    on_items(l, |items: &mut Vec<T>| {
        let last = match items.pop() {
            Some(x) => x,
            None => return Err(no_item()),
        };
        if items.is_empty() {
            return Ok(last);
        }
        let out = std::mem::replace(&mut items[0], last);
        sift_up(items, 0)?;
        Ok(out)
    })
}

pub fn heap_make<T: Value>(l: &List<T>) -> R<()> {
    on_items(l, |items: &mut Vec<T>| {
        let mut i = items.len() / 2;
        while i > 0 {
            i -= 1;
            sift_up(items, i)?;
        }
        Ok(())
    })
}

pub fn heap_replace<T: Value>(l: &List<T>, x: T) -> R<T> {
    on_items(l, |items: &mut Vec<T>| {
        if items.is_empty() {
            return Err(no_item());
        }
        let out = std::mem::replace(&mut items[0], x);
        sift_up(items, 0)?;
        Ok(out)
    })
}

pub fn heap_push_pop<T: Value>(l: &List<T>, x: T) -> R<T> {
    on_items(l, |items: &mut Vec<T>| {
        if items.is_empty() || !items[0].less(&x)? {
            return Ok(x);
        }
        let out = std::mem::replace(&mut items[0], x);
        sift_up(items, 0)?;
        Ok(out)
    })
}

// bisect_left() and bisect_right() of a list
pub fn list_bisect<T: Value>(l: &List<T>, x: T, lo: i64, hi: &V, right: bool) -> R<i64> {
    if lo < 0 {
        return Err(value_error("lo must be non-negative"));
    }
    let mut lo = lo;
    let mut hi = match hi {
        V::None => l.len(),
        v => to_index(v)?,
    };
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let y = l.get(mid)?;
        let after = if right { !x.less(&y)? } else { y.less(&x)? };
        if after {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    Ok(lo)
}
