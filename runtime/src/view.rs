// memoryview: an instance whose base is the bytes that it shows. A part of a bytearray writes its changes to the
// whole as well, but doesn't see those that others make after it was made.

use crate::*;
use std::rc::Rc;

const WHOLE: &str = "_whole";
const FROM: &str = "_from";
const STEP: &str = "_step";
const OBJ: &str = "obj";
const RELEASED: &str = "_released";

fn made(base: V, obj: V) -> Rc<Instance> {
    let out = Instance::new(&builtin_class(k::MEMORYVIEW), base);
    out.set(intern(OBJ), obj);
    out
}

pub fn view(v: &V) -> R<V> {
    if let V::Inst(i) = v {
        if i.class().is_builtin(k::MEMORYVIEW) {
            return Ok(V::Inst(made(open_base(i)?, i.get(intern(OBJ)).unwrap_or(V::None))));
        }
    }
    match plain(v) {
        base @ (V::Bytes(_) | V::ByteArray(_)) => Ok(V::Inst(made(base, v.clone()))),
        _ => Err(type_error(&format!("memoryview: a bytes-like object is required, not '{}'", type_name(v)))),
    }
}

fn open_base(i: &Rc<Instance>) -> R<V> {
    if i.get(intern(RELEASED)).is_some() {
        return Err(value_error("operation forbidden on released memoryview object"));
    }
    Ok(i.base())
}

fn size_of(base: &V) -> i64 {
    match base {
        V::Bytes(b) => b.len() as i64,
        V::ByteArray(b) => b.borrow().len() as i64,
        _ => 0,
    }
}

// Where a slice begins, its step and how many items it has
fn span(key: &V, len: i64) -> R<Option<(i64, i64, i64)>> {
    let V::Slice(_) = key else { return Ok(None) };
    match call_method(intern("indices"), &[key.clone(), V::Int(len)], &[])? {
        V::Tuple(parts) => match (&parts[0], &parts[1], &parts[2]) {
            (V::Int(a), V::Int(b), V::Int(step)) => {
                let (a, b, step) = (*a, *b, *step);
                let count = if step > 0 { if b > a { (b - a - 1) / step + 1 } else { 0 } } else if b < a { (a - b - 1) / step.wrapping_neg().max(1) + 1 } else { 0 };
                Ok(Some((a, step, count)))
            }
            _ => Ok(None),
        },
        _ => Ok(None),
    }
}

pub fn view_item(i: &Rc<Instance>, key: &V) -> R<V> {
    let base = open_base(i)?;
    let out = getitem(&base, key)?;
    let Some((from, step, _)) = span(key, size_of(&base))? else { return Ok(out) };
    let part = made(out, i.get(intern(OBJ)).unwrap_or(V::None));
    if let V::ByteArray(_) = base {
        part.set(intern(WHOLE), V::Inst(i.clone()));
        part.set(intern(FROM), V::Int(from));
        part.set(intern(STEP), V::Int(step));
    }
    Ok(V::Inst(part))
}

pub fn set_view_item(i: &Rc<Instance>, key: &V, x: &V) -> R<()> {
    let base = open_base(i)?;
    if !matches!(base, V::ByteArray(_)) {
        return Err(type_error("cannot modify read-only memory"));
    }
    let whole = match (i.get(intern(WHOLE)), i.get(intern(FROM)), i.get(intern(STEP))) {
        (Some(V::Inst(whole)), Some(V::Int(from)), Some(V::Int(step))) => Some((whole, from, step)),
        _ => None,
    };
    match span(key, size_of(&base))? {
        Some((at, step, count)) => {
            let bytes = bytes_of(x)?;
            if bytes.len() as i64 != count {
                return Err(value_error("memoryview assignment: lvalue and rvalue have different structures"));
            }
            setitem(&base, key, &V::Bytes(Rc::new(bytes.clone())))?;
            if let Some((whole, from, by)) = whole {
                if step == 1 && by == 1 {
                    let first = from + at;
                    return set_view_item(&whole, &slice_of(V::Int(first), V::Int(first + count), V::None), &V::Bytes(Rc::new(bytes)));
                }
                let mut place = at;
                for b in bytes.iter() {
                    set_view_item(&whole, &V::Int(add(from, mul(place, by)?)?), &V::Int(*b as i64))?;
                    place = add(place, step)?;
                }
            }
        }
        None => {
            setitem(&base, key, x)?;
            if let Some((whole, from, by)) = whole {
                let at = to_index(key)?;
                let at = if at < 0 { at + size_of(&base) } else { at };
                set_view_item(&whole, &V::Int(add(from, mul(at, by)?)?), x)?;
            }
        }
    }
    Ok(())
}

pub fn view_attr(i: &Rc<Instance>, name: &str) -> R<Option<V>> {
    let base = open_base(i)?;
    let len = size_of(&base);
    Ok(Some(match name {
        "nbytes" => V::Int(len),
        "itemsize" | "ndim" => V::Int(1),
        "format" => V::Str(Str::new("B")),
        "shape" => tuple(vec![V::Int(len)]),
        "strides" => tuple(vec![V::Int(1)]),
        "suboffsets" => tuple(Vec::new()),
        "readonly" => V::Bool(matches!(base, V::Bytes(_)) || i.get(intern("_readonly")).is_some()),
        "contiguous" | "c_contiguous" | "f_contiguous" => V::Bool(true),
        _ => return Ok(None),
    }))
}

pub fn view_method(i: &Rc<Instance>, name: &str, args: &[V]) -> R<Option<V>> {
    if name == "release" || name == "__exit__" {
        i.set(intern(RELEASED), V::Bool(true));
        return Ok(Some(V::None));
    }
    let base = open_base(i)?;
    Ok(Some(match name {
        "__enter__" => V::Inst(i.clone()),
        "__getitem__" => view_item(i, at(args, 0)?)?,
        "__setitem__" => {
            set_view_item(i, at(args, 0)?, at(args, 1)?)?;
            V::None
        }
        "tobytes" => V::Bytes(Rc::new(bytes_of(&base)?)),
        "tolist" => V::List(List::of(collect(&base)?)),
        "hex" => call_method(n::hex, &[vec![base], args.to_vec()].concat(), &[])?,
        "toreadonly" => V::Inst(made(V::Bytes(Rc::new(bytes_of(&base)?)), i.get(intern(OBJ)).unwrap_or(V::None))),
        "cast" => match args.get(0) {
            Some(V::Str(s)) if matches!(s.as_str(), "B" | "b" | "c" | "@B") => V::Inst(i.clone()),
            _ => return Err(raise(k::NOT_IMPLEMENTED_ERROR, "memoryview.cast() only knows bytes here")),
        },
        _ => return Ok(None),
    }))
}
