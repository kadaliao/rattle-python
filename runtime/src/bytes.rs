// The methods of bytes and bytearray.

use crate::*;
use std::cell::RefCell;
use std::rc::Rc;

fn is_blank(b: u8) -> bool {
    matches!(b, b' ' | 9..=13)
}

// An int for a method that takes a byte
pub fn byte_of(v: &V) -> R<u8> {
    let i = match v {
        V::Int(i) => *i,
        V::Big(_) => -1,
        _ => match index_of(v)? {
            Some(i) => i,
            None => return Err(type_error(&format!("'{}' object cannot be interpreted as an integer", type_name(v)))),
        },
    };
    if i < 0 || i > 255 { Err(value_error("byte must be in range(0, 256)")) } else { Ok(i as u8) }
}

// The items of an iterable of ints, or the bytes of a buffer
pub fn bytes_from(v: &V, kind: &str) -> R<Vec<u8>> {
    if is_buffer(v) {
        return bytes_of(v);
    }
    if let V::Str(_) = plain(v) {
        return Err(type_error("expected iterable of integers; got: 'str'"));
    }
    let mut out = Vec::new();
    let mut items = match each(v) {
        Ok(items) => items,
        Err(e) => return Err(if e.is(k::TYPE_ERROR) && kind != "" {
            type_error(&format!("{} {}", kind, type_name(v)))
        } else {
            e
        }),
    };
    while let Some(x) = items.step()? {
        out.push(byte_of(&x)?);
    }
    Ok(out)
}

pub fn is_buffer(v: &V) -> bool {
    match plain(v) {
        V::Bytes(_) | V::ByteArray(_) => true,
        V::Obj(o) => o.as_view().is_some() || o.as_array().is_some(),
        V::Inst(_) => has_special(v, n::__buffer__),
        _ => false,
    }
}

// The bytes of an argument, which has to be a buffer
fn buffer(v: &V) -> R<Rc<Vec<u8>>> {
    if !is_buffer(v) {
        return Err(type_error(&format!("a bytes-like object is required, not '{}'", type_name(v))));
    }
    held_bytes(&plain(v))
}

fn arg_or(args: &[V], i: usize, kw: &[Kw], name: &str) -> Option<V> {
    match args.get(i) {
        Some(v) => Some(v.clone()),
        None => keyword(kw, name),
    }
}

fn part(args: &[V], i: usize) -> R<Option<i64>> {
    match args.get(i) {
        None => Ok(None),
        Some(v) => slice_part(v),
    }
}

// The range that the arguments of find() and the like give, or None for one that nothing fits in
fn window(args: &[V], len: usize) -> R<Option<(usize, usize)>> {
    let place = |i: i64| if i < 0 { (i.saturating_add(len as i64)).max(0) } else { i };
    let a = match part(args, 1)? {
        Some(i) => place(i),
        None => 0,
    };
    let b = match part(args, 2)? {
        Some(i) => place(i).min(len as i64),
        None => len as i64,
    };
    Ok(if a > b { None } else { Some((a as usize, b as usize)) })
}

fn find_last(bytes: &[u8], want: &[u8]) -> Option<usize> {
    if want.len() > bytes.len() {
        return None;
    }
    let mut i = bytes.len() - want.len() + 1;
    while i > 0 {
        i -= 1;
        if &bytes[i..i + want.len()] == want {
            return Some(i);
        }
    }
    None
}

fn trim<'a>(bytes: &'a [u8], left: bool, right: bool, drop: &dyn Fn(u8) -> bool) -> &'a [u8] {
    let (mut a, mut b) = (0, bytes.len());
    while left && a < b && drop(bytes[a]) {
        a += 1;
    }
    while right && b > a && drop(bytes[b - 1]) {
        b -= 1;
    }
    &bytes[a..b]
}

fn split(bytes: &[u8], sep: Option<&[u8]>, most: i64) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut at = 0;
    let mut left = if most < 0 { i64::MAX } else { most };
    match sep {
        Some(sep) => {
            while left > 0 {
                match find_bytes(bytes, sep, at) {
                    Some(i) => {
                        out.push(bytes[at..i].to_vec());
                        at = i + sep.len();
                    }
                    None => break,
                }
                left -= 1;
            }
            out.push(bytes[at..].to_vec());
        }
        None => loop {
            while at < bytes.len() && is_blank(bytes[at]) {
                at += 1;
            }
            if at == bytes.len() {
                break;
            }
            if left == 0 {
                out.push(bytes[at..].to_vec());
                break;
            }
            let from = at;
            while at < bytes.len() && !is_blank(bytes[at]) {
                at += 1;
            }
            out.push(bytes[from..at].to_vec());
            left -= 1;
        },
    }
    out
}

fn rsplit(bytes: &[u8], sep: Option<&[u8]>, most: i64) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut end = bytes.len();
    let mut left = if most < 0 { i64::MAX } else { most };
    match sep {
        Some(sep) => {
            while left > 0 {
                match find_last(&bytes[..end], sep) {
                    Some(i) => {
                        out.push(bytes[i + sep.len()..end].to_vec());
                        end = i;
                    }
                    None => break,
                }
                left -= 1;
            }
            out.push(bytes[..end].to_vec());
        }
        None => loop {
            while end > 0 && is_blank(bytes[end - 1]) {
                end -= 1;
            }
            if end == 0 {
                break;
            }
            if left == 0 {
                out.push(bytes[..end].to_vec());
                break;
            }
            let to = end;
            while end > 0 && !is_blank(bytes[end - 1]) {
                end -= 1;
            }
            out.push(bytes[end..to].to_vec());
            left -= 1;
        },
    }
    out.reverse();
    out
}

fn split_lines(bytes: &[u8], keep: bool) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let mut end = at;
        while end < bytes.len() && bytes[end] != b'\n' && bytes[end] != b'\r' {
            end += 1;
        }
        let mut next = end;
        if end < bytes.len() {
            next = if bytes[end] == b'\r' && end + 1 < bytes.len() && bytes[end + 1] == b'\n' { end + 2 } else { end + 1 };
        }
        out.push(bytes[at..if keep { next } else { end }].to_vec());
        at = next;
    }
    out
}

fn replace(bytes: &[u8], old: &[u8], new: &[u8], count: i64) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut left = if count < 0 { i64::MAX } else { count };
    let mut at = 0;
    if old.is_empty() {
        while left > 0 {
            out.extend_from_slice(new);
            left -= 1;
            if at == bytes.len() {
                return out;
            }
            out.push(bytes[at]);
            at += 1;
        }
    } else {
        while left > 0 {
            match find_bytes(bytes, old, at) {
                Some(i) => {
                    out.extend_from_slice(&bytes[at..i]);
                    out.extend_from_slice(new);
                    at = i + old.len();
                }
                None => break,
            }
            left -= 1;
        }
    }
    out.extend_from_slice(&bytes[at..]);
    out
}

fn expand_tabs(bytes: &[u8], size: i64) -> Vec<u8> {
    let mut out = Vec::new();
    let mut column = 0;
    for b in bytes.iter() {
        if *b == b'\t' {
            if size > 0 {
                let more = size - column % size;
                column += more;
                let mut i = 0;
                while i < more {
                    out.push(b' ');
                    i += 1;
                }
            }
        } else {
            out.push(*b);
            column = if *b == b'\n' || *b == b'\r' { 0 } else { column + 1 };
        }
    }
    out
}

fn is_titled(bytes: &[u8]) -> bool {
    let (mut inside, mut any) = (false, false);
    for b in bytes.iter() {
        if b.is_ascii_uppercase() {
            if inside {
                return false;
            }
            (inside, any) = (true, true);
        } else if b.is_ascii_lowercase() {
            if !inside {
                return false;
            }
        } else {
            inside = false;
        }
    }
    any
}

// The methods that change a bytearray
fn change(me: &V, held: &Rc<RefCell<Vec<u8>>>, name: u32, args: &[V]) -> R<Option<V>> {
    match name {
        n::append => {
            let b = byte_of(at(args, 0)?)?;
            held.borrow_mut().push(b);
        }
        n::extend => {
            let more = bytes_from(at(args, 0)?, "can't extend bytearray with")?;
            held.borrow_mut().extend(more);
        }
        n::pop => {
            let i = match args.get(0) {
                Some(v) => to_index(v)?,
                None => -1,
            };
            let mut bytes = held.borrow_mut();
            if bytes.is_empty() {
                return Err(index_error("pop from empty bytearray"));
            }
            let i = place(i, bytes.len());
            if i >= bytes.len() {
                return Err(index_error("pop index out of range"));
            }
            return Ok(Some(V::Int(bytes.remove(i) as i64)));
        }
        n::remove => {
            let b = byte_of(at(args, 0)?)?;
            let mut bytes = held.borrow_mut();
            match bytes.iter().position(|x| *x == b) {
                Some(i) => {
                    bytes.remove(i);
                }
                None => return Err(value_error("value not found in bytearray")),
            }
        }
        n::clear => held.borrow_mut().clear(),
        n::reverse => held.borrow_mut().reverse(),
        n::insert => {
            let (i, b) = (to_index(at(args, 0)?)?, byte_of(at(args, 1)?)?);
            let mut bytes = held.borrow_mut();
            let i = clamp(Some(i), 0, bytes.len() as i64);
            bytes.insert(i as usize, b);
        }
        n::copy => return Ok(Some(like_bytes(me, held.borrow().clone()))),
        _ => return Ok(None),
    }
    Ok(Some(V::None))
}

pub fn bytes_method(me: &V, name: u32, args: &[V], kw: &[Kw]) -> R<Option<V>> {
    if let V::ByteArray(held) = me {
        if let Some(out) = change(me, held, name, args)? {
            return Ok(Some(out));
        }
    }
    let held = held_bytes(me)?;
    let bytes: &Vec<u8> = &held;
    let made = |out: Vec<u8>| -> R<Option<V>> { Ok(Some(like_bytes(me, out))) };
    let parts = |out: Vec<Vec<u8>>| -> R<Option<V>> { Ok(Some(V::List(List::of(out.into_iter().map(|x| like_bytes(me, x)).collect())))) };
    let is = |b: bool| -> R<Option<V>> { Ok(Some(V::Bool(b))) };
    let all = |f: &dyn Fn(u8) -> bool| -> R<Option<V>> { Ok(Some(V::Bool(!bytes.is_empty() && bytes.iter().all(|b| f(*b))))) };
    match name {
        n::decode => {
            let encoding = match arg_or(args, 0, kw, "encoding") {
                Some(v) => named(&v, "decode", "encoding")?,
                None => Str::new("utf-8"),
            };
            let errors = match arg_or(args, 1, kw, "errors") {
                Some(v) => named(&v, "decode", "errors")?,
                None => Str::new("strict"),
            };
            Ok(Some(V::Str(decode(bytes, encoding.as_str(), errors.as_str())?)))
        }
        n::hex => {
            let sep = match arg_or(args, 0, kw, "sep") {
                Some(V::None) => return Err(type_error("sep must be str or bytes.")),
                Some(v) => v,
                None => V::None,
            };
            let every = match arg_or(args, 1, kw, "bytes_per_sep") {
                Some(v) => to_index(&v)?,
                None => 1,
            };
            Ok(Some(hex_text(bytes, &sep, every)?))
        }
        n::find | n::index | n::rfind | n::rindex | n::count => {
            let want = match at(args, 0)? {
                v if is_buffer(v) => buffer(v)?,
                v => match (v, index_of(v)) {
                    (V::Big(_), _) | (_, Ok(Some(_)) | Err(_)) => Rc::new(vec![byte_of(v)?]),
                    _ => return Err(type_error(&format!("argument should be integer or bytes-like object, not '{}'", type_name(v)))),
                },
            };
            let found = match window(args, bytes.len())? {
                Some((a, b)) if name == n::count => {
                    let (mut count, mut from) = (0, a);
                    while let Some(i) = find_bytes(&bytes[..b], &want, from) {
                        count += 1;
                        from = i + want.len().max(1);
                    }
                    return Ok(Some(V::Int(count)));
                }
                None if name == n::count => return Ok(Some(V::Int(0))),
                Some((a, b)) if name == n::rfind || name == n::rindex => find_last(&bytes[a..b], &want).map(|i| i + a),
                Some((a, b)) => find_bytes(&bytes[..b], &want, a),
                None => None,
            };
            match found {
                Some(i) => Ok(Some(V::Int(i as i64))),
                None if name == n::index || name == n::rindex => Err(value_error("subsection not found")),
                None => Ok(Some(V::Int(-1))),
            }
        }
        n::join => {
            let mut out = Vec::new();
            let mut i = 0;
            for x in collect(at(args, 0)?)? {
                if i > 0 {
                    out.extend_from_slice(bytes);
                }
                if !is_buffer(&x) {
                    return Err(type_error(&format!("sequence item {}: expected a bytes-like object, {} found", i, type_name(&x))));
                }
                out.extend_from_slice(&buffer(&x)?);
                i += 1;
            }
            made(out)
        }
        n::startswith | n::endswith => {
            let first = at(args, 0)?;
            let options = match plain(first) {
                V::Tuple(items) => items.to_vec(),
                _ if is_buffer(first) => vec![first.clone()],
                _ => return Err(type_error(&format!(
                    "{} first arg must be bytes or a tuple of bytes, not {}", name_text(name).as_str(), type_name(first)))),
            };
            let window = window(args, bytes.len())?;
            for v in options.iter() {
                let p = buffer(v)?;
                if let Some((a, b)) = window {
                    let window = &bytes[a..b];
                    if if name == n::startswith { window.starts_with(&p) } else { window.ends_with(&p) } {
                        return is(true);
                    }
                }
            }
            is(false)
        }
        n::isdigit => all(&|b| b.is_ascii_digit()),
        n::isalpha => all(&|b| b.is_ascii_alphabetic()),
        n::isalnum => all(&|b| b.is_ascii_alphanumeric()),
        n::isspace => all(&is_blank),
        n::isascii => is(bytes.is_ascii()),
        n::islower => is(bytes.iter().any(|b| b.is_ascii_lowercase()) && !bytes.iter().any(|b| b.is_ascii_uppercase())),
        n::isupper => is(bytes.iter().any(|b| b.is_ascii_uppercase()) && !bytes.iter().any(|b| b.is_ascii_lowercase())),
        n::istitle => is(is_titled(bytes)),
        n::upper => made(bytes.to_ascii_uppercase()),
        n::lower => made(bytes.to_ascii_lowercase()),
        n::swapcase => made(bytes.iter().map(|b| if b.is_ascii_lowercase() { b.to_ascii_uppercase() } else { b.to_ascii_lowercase() }).collect()),
        n::capitalize | n::title => {
            let mut inside = false;
            made(bytes.iter().map(|b| {
                let out = if inside { b.to_ascii_lowercase() } else { b.to_ascii_uppercase() };
                inside = name == n::capitalize || b.is_ascii_alphabetic();
                out
            }).collect())
        }
        n::strip | n::lstrip | n::rstrip => {
            let (left, right) = (name != n::rstrip, name != n::lstrip);
            made(match args.get(0) {
                None | Some(V::None) => trim(bytes, left, right, &is_blank),
                Some(v) => {
                    let drop = buffer(v)?;
                    trim(bytes, left, right, &|b| drop.contains(&b))
                }
            }.to_vec())
        }
        n::split | n::rsplit => {
            let sep = match arg_or(args, 0, kw, "sep") {
                None | Some(V::None) => None,
                Some(v) => Some(buffer(&v)?),
            };
            let most = match arg_or(args, 1, kw, "maxsplit") {
                Some(v) => to_index(&v)?,
                None => -1,
            };
            let sep = match &sep {
                Some(s) if s.is_empty() => return Err(value_error("empty separator")),
                Some(s) => Some(&s[..]),
                None => None,
            };
            parts(if name == n::split { split(bytes, sep, most) } else { rsplit(bytes, sep, most) })
        }
        n::splitlines => {
            let keep = match arg_or(args, 0, kw, "keepends") {
                Some(v) => truth(&v)?,
                None => false,
            };
            parts(split_lines(bytes, keep))
        }
        n::replace => {
            let (old, new) = (buffer(at(args, 0)?)?, buffer(at(args, 1)?)?);
            let count = match arg_or(args, 2, kw, "count") {
                Some(v) => to_index(&v)?,
                None => -1,
            };
            made(replace(bytes, &old, &new, count))
        }
        n::partition | n::rpartition => {
            let sep = buffer(at(args, 0)?)?;
            if sep.is_empty() {
                return Err(value_error("empty separator"));
            }
            let found = if name == n::partition { find_bytes(bytes, &sep, 0) } else { find_last(bytes, &sep) };
            let (a, b, c) = match found {
                Some(i) => (bytes[..i].to_vec(), sep.to_vec(), bytes[i + sep.len()..].to_vec()),
                None if name == n::partition => (bytes.clone(), Vec::new(), Vec::new()),
                None => (Vec::new(), Vec::new(), bytes.clone()),
            };
            Ok(Some(tuple(vec![like_bytes(me, a), like_bytes(me, b), like_bytes(me, c)])))
        }
        n::center | n::ljust | n::rjust => {
            let width = to_index(at(args, 0)?)?;
            let fill = match args.get(1) {
                None => b' ',
                Some(v) => match plain(v) {
                    V::Bytes(_) | V::ByteArray(_) if buffer(v)?.len() == 1 => buffer(v)?[0],
                    _ => return Err(type_error(&format!(
                        "{}() argument 2 must be a byte string of length 1, not {}", name_text(name).as_str(), type_name(v)))),
                },
            };
            let more = (width - bytes.len() as i64).max(0);
            let left = match name {
                n::ljust => 0,
                n::rjust => more,
                _ => more / 2 + (more & width & 1),
            };
            let mut out = vec![fill; left as usize];
            out.extend_from_slice(bytes);
            out.extend(vec![fill; (more - left) as usize]);
            made(out)
        }
        n::zfill => {
            let more = (to_index(at(args, 0)?)? - bytes.len() as i64).max(0) as usize;
            let sign = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
            let mut out = bytes[..sign].to_vec();
            out.extend(vec![b'0'; more]);
            out.extend_from_slice(&bytes[sign..]);
            made(out)
        }
        n::removeprefix => {
            let p = buffer(at(args, 0)?)?;
            made(bytes.strip_prefix(&p[..]).unwrap_or(bytes).to_vec())
        }
        n::removesuffix => {
            let p = buffer(at(args, 0)?)?;
            made(bytes.strip_suffix(&p[..]).unwrap_or(bytes).to_vec())
        }
        n::expandtabs => {
            let size = match arg_or(args, 0, kw, "tabsize") {
                Some(v) => to_index(&v)?,
                None => 8,
            };
            made(expand_tabs(bytes, size))
        }
        n::translate => {
            let table = match at(args, 0)? {
                V::None => None,
                v => Some(buffer(v)?),
            };
            let gone = match arg_or(args, 1, kw, "delete") {
                Some(v) => buffer(&v)?,
                None => Rc::new(Vec::new()),
            };
            match table {
                Some(t) if t.len() != 256 => Err(value_error("translation table must be 256 characters long")),
                Some(t) => made(bytes.iter().filter(|b| !gone.contains(b)).map(|b| t[*b as usize]).collect()),
                None => made(bytes.iter().filter(|b| !gone.contains(b)).copied().collect()),
            }
        }
        n::__getnewargs__ if matches!(me, V::Bytes(_)) => Ok(Some(tuple(vec![me.clone()]))),
        n::__bytes__ if matches!(me, V::Bytes(_)) => Ok(Some(me.clone())),
        n::__rmod__ => Ok(Some(V::NotImplemented)),
        _ => Ok(None),
    }
}

// The name of an encoding, or how to treat errors
fn named(v: &V, method: &str, what: &str) -> R<Str> {
    match plain(v) {
        V::Str(s) => Ok(s),
        _ => Err(type_error(&format!("{}() argument '{}' must be str, not {}", method, what, type_name(v)))),
    }
}

// bytes.maketrans()
pub fn byte_table(args: &[V]) -> R<V> {
    let (from, to) = (buffer(at(args, 0)?)?, buffer(at(args, 1)?)?);
    if from.len() != to.len() {
        return Err(value_error("maketrans arguments must have same length"));
    }
    let mut out: Vec<u8> = (0..=255).collect();
    for (a, b) in from.iter().zip(to.iter()) {
        out[*a as usize] = *b;
    }
    Ok(V::Bytes(Rc::new(out)))
}

// bytes.fromhex()
pub fn from_hex(v: &V) -> R<Vec<u8>> {
    let V::Str(text) = plain(v) else {
        return Err(type_error(&format!("fromhex() argument must be str, not {}", type_name(v))));
    };
    let mut out = Vec::new();
    let mut high = None;
    let mut i = 0;
    for c in text.as_str().chars() {
        match (c.to_digit(16), high) {
            (Some(d), None) => high = Some(d),
            (Some(d), Some(h)) => {
                out.push((h * 16 + d) as u8);
                high = None;
            }
            (None, None) if c.is_ascii() && is_blank(c as u8) => {}
            _ => return Err(value_error(&format!("non-hexadecimal number found in fromhex() arg at position {}", i))),
        }
        i += 1;
    }
    if high.is_some() {
        return Err(value_error(&format!("non-hexadecimal number found in fromhex() arg at position {}", i)));
    }
    Ok(out)
}
