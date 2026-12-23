// The module array.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

const NAMES: [&str; 43] = [
    "__len__", "__getitem__", "__setitem__", "__delitem__", "__iter__", "__contains__", "__reversed__", "__repr__", "__add__",
    "__iadd__", "__mul__", "__rmul__", "__imul__", "__eq__", "__ne__", "__lt__", "__le__", "__gt__", "__ge__", "__copy__",
    "__deepcopy__", "append", "extend", "insert", "pop", "remove", "index", "count", "reverse", "clear", "tolist", "fromlist",
    "tobytes", "frombytes", "tofile", "fromfile", "byteswap", "buffer_info", "__reduce_ex__", "fromunicode", "tounicode", "typecode", "itemsize",
];

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Int,
    // Whole numbers up to 2 ** 64
    Wide,
    Float,
    // Characters, as their numbers
    Char,
}

pub struct Array {
    code: u8,
    kind: Kind,
    size: usize,
    // The least and the greatest value that fits, as far as an i64 can hold them
    range: (i64, i64),
    // The bits of an i64, u64 or f64
    items: RefCell<Vec<u64>>,
    me: RefCell<Weak<Array>>,
    watch: Watch,
    // How many memoryviews show it: it keeps its size as long as there are any
    views: Cell<i64>,
}

#[derive(Clone)]
struct ArrayItems {
    array: V,
    at: usize,
}

impl Steps for ArrayItems {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        if let Some(a) = array_of(&plain(&self.array)) {
            if let Some(bits) = a.items.borrow().get(self.at) {
                self.at += 1;
                return Ok(Some(a.shown(*bits)));
            }
        }
        // Items that come later don't start it again.
        self.array = V::None;
        Ok(None)
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
    fn jump(&mut self, state: i64) -> R<()> {
        self.at = std::cmp::max(state, 0) as usize;
        Ok(())
    }
    fn remake(&self) -> R<Option<V>> {
        if let V::None = self.array {
            return Ok(Some(tuple(vec![builtin("iter")?, tuple(vec![V::List(List::new())])])));
        }
        Ok(Some(tuple(vec![builtin("iter")?, tuple(vec![self.array.clone()]), V::Int(self.at as i64)])))
    }
}

// From the last to the first
#[derive(Clone)]
struct ArrayBack {
    array: V,
    left: usize,
}

impl Steps for ArrayBack {
    type Item = V;
    fn class_id() -> u32 {
        k::REVERSED
    }
    fn step(&mut self) -> R<Option<V>> {
        if self.left > 0 {
            self.left -= 1;
            if let Some(a) = array_of(&plain(&self.array)) {
                if let Some(bits) = a.items.borrow().get(self.left) {
                    return Ok(Some(a.shown(*bits)));
                }
            }
        }
        self.left = 0;
        self.array = V::None;
        Ok(None)
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
    fn jump(&mut self, state: i64) -> R<()> {
        let len = match array_of(&plain(&self.array)) {
            Some(a) => a.items.borrow().len(),
            None => 0,
        };
        self.left = if state < -1 { 0 } else if state >= len as i64 { len } else { (state + 1) as usize };
        Ok(())
    }
    fn remake(&self) -> R<Option<V>> {
        if let V::None = self.array {
            return Ok(Some(tuple(vec![V::Class(builtin_class(k::REVERSED)), tuple(vec![tuple(Vec::new())])])));
        }
        let class = V::Class(builtin_class(k::REVERSED));
        Ok(Some(tuple(vec![class, tuple(vec![self.array.clone()]), V::Int(self.left as i64 - 1)])))
    }
}

#[inline]
fn array_of(v: &V) -> Option<&Array> {
    match v {
        V::Obj(o) => o.as_array(),
        _ => None,
    }
}

fn less_or_greater(name: &str, negative: bool) -> String {
    format!("{} is {}", name, if negative { "less than minimum" } else { "greater than maximum" })
}

impl Array {
    fn new(code: u8, items: Vec<u64>) -> R<Array> {
        let (kind, size, range) = match code {
            b'b' => (Kind::Int, 1, (-128, 127)),
            b'B' => (Kind::Int, 1, (0, 255)),
            b'h' => (Kind::Int, 2, (-32768, 32767)),
            b'H' => (Kind::Int, 2, (0, 65535)),
            b'i' => (Kind::Int, 4, (i32::MIN as i64, i32::MAX as i64)),
            b'I' => (Kind::Int, 4, (0, u32::MAX as i64)),
            b'l' | b'q' => (Kind::Int, 8, (i64::MIN, i64::MAX)),
            b'L' | b'Q' => (Kind::Wide, 8, (0, i64::MAX)),
            b'u' | b'w' => (Kind::Char, 4, (0, 0x10ffff)),
            b'f' => (Kind::Float, 4, (0, 0)),
            b'd' => (Kind::Float, 8, (0, 0)),
            _ => return Err(value_error("bad typecode (must be b, B, u, w, h, H, i, I, l, L, q, Q, f or d)")),
        };
        Ok(Array { code, kind, size, range, items: RefCell::new(items), me: RefCell::new(Weak::new()), watch: Watch::new(), views: Cell::new(0) })
    }

    // Another array of the same type
    fn like(&self, items: Vec<u64>) -> V {
        Array {
            code: self.code, kind: self.kind, size: self.size, range: self.range, items: RefCell::new(items),
            me: RefCell::new(Weak::new()), watch: Watch::new(), views: Cell::new(0),
        }.give()
    }

    pub fn hold(&self, more: i64) {
        self.views.set(self.views.get().wrapping_add(more));
    }

    // Before a change of the size
    fn free(&self) -> R<()> {
        if self.views.get() > 0 {
            return Err(raise(k::BUFFER_ERROR, "cannot resize an array that is exporting buffers"));
        }
        Ok(())
    }

    // The code, the size and the number of the items, as a memoryview has them
    pub fn layout(&self) -> (u8, i64, i64) {
        (if self.kind == Kind::Char { b'w' } else { self.code }, self.size as i64, self.items.borrow().len() as i64)
    }

    fn packed(&self, bits: u64) -> [u8; 8] {
        (if self.code == b'f' { (f64::from_bits(bits) as f32).to_bits() as u64 } else { bits }).to_le_bytes()
    }

    fn unpacked(&self, bytes: [u8; 8]) -> u64 {
        let bits = u64::from_le_bytes(bytes);
        match self.code {
            b'b' => bits as i8 as i64 as u64,
            b'h' => bits as i16 as i64 as u64,
            b'i' => bits as i32 as i64 as u64,
            b'f' => (f32::from_bits(bits as u32) as f64).to_bits(),
            _ => bits,
        }
    }

    // Copies its bytes from a place on.
    pub fn load(&self, at: usize, out: &mut [u8]) {
        let items = self.items.borrow();
        let mut done = 0;
        while done < out.len() {
            let from = (at + done) % self.size;
            let count = std::cmp::min(self.size - from, out.len() - done);
            if let Some(bits) = items.get((at + done) / self.size) {
                out[done..done + count].copy_from_slice(&self.packed(*bits)[from..from + count]);
            }
            done += count;
        }
    }

    pub fn store(&self, at: usize, bytes: &[u8]) {
        let mut items = self.items.borrow_mut();
        let mut done = 0;
        while done < bytes.len() {
            let from = (at + done) % self.size;
            let count = std::cmp::min(self.size - from, bytes.len() - done);
            if let Some(bits) = items.get_mut((at + done) / self.size) {
                let mut whole = self.packed(*bits);
                whole[self.size..].fill(0);
                whole[from..from + count].copy_from_slice(&bytes[done..done + count]);
                *bits = self.unpacked(whole);
            }
            done += count;
        }
    }

    // As a value that weak references find
    fn give(self) -> V {
        let made = Rc::new(self);
        *made.me.borrow_mut() = Rc::downgrade(&made);
        V::Obj(made)
    }

    #[inline]
    fn shown(&self, bits: u64) -> V {
        match self.kind {
            Kind::Float => V::Float(f64::from_bits(bits)),
            Kind::Char | Kind::Wide => self.shown_slow(bits),
            _ => V::Int(bits as i64),
        }
    }

    #[inline(never)]
    fn shown_slow(&self, bits: u64) -> V {
        match self.kind {
            Kind::Char => V::Str(Str::of_char(char_of(bits as u32))),
            _ if bits > i64::MAX as u64 => Big::from_u64(bits, false).into_v(),
            _ => V::Int(bits as i64),
        }
    }

    // The bits that are kept for a value
    #[inline]
    fn kept(&self, v: &V) -> R<u64> {
        match v {
            V::Float(x) if self.kind == Kind::Float => Ok(self.float_bits(*x)),
            V::Int(i) if !matches!(self.kind, Kind::Float | Kind::Char) && *i >= self.range.0 && *i <= self.range.1 => Ok(*i as u64),
            _ => self.kept_slow(v),
        }
    }

    fn float_bits(&self, x: f64) -> u64 {
        if self.size == 4 { (x as f32 as f64).to_bits() } else { x.to_bits() }
    }

    #[inline(never)]
    fn kept_slow(&self, v: &V) -> R<u64> {
        if self.kind == Kind::Float {
            return Ok(self.float_bits(to_float(v)?));
        }
        if self.kind == Kind::Char {
            return match plain(v) {
                V::Str(s) => match s.as_str().chars().next() {
                    Some(c) if s.len() == 1 => Ok(code_of(c) as u64),
                    _ => Err(type_error("array item must be unicode character")),
                },
                _ => Err(type_error("array item must be unicode character")),
            };
        }
        let v = match plain(v) {
            own @ (V::Int(_) | V::Big(_)) => own,
            V::Bool(b) => V::Int(b as i64),
            _ => match call_special(v, n::__index__, &[])? {
                Some(i) => i,
                None => return Err(type_error(&format!("'{}' object cannot be interpreted as an integer", type_name(v)))),
            },
        };
        match &v {
            V::Int(i) if *i >= self.range.0 && *i <= self.range.1 => Ok(*i as u64),
            V::Big(b) if self.kind == Kind::Wide && !b.is_negative() && b.bit_length() <= 64 => {
                match b.bytes(8).first_chunk::<8>() {
                    Some(part) => Ok(u64::from_le_bytes(*part)),
                    None => Ok(0),
                }
            }
            _ => Err(raise(k::OVERFLOW_ERROR, &self.too_large(&v))),
        }
    }

    fn too_large(&self, v: &V) -> String {
        let small = match v {
            V::Int(i) => Some(*i),
            _ => None,
        };
        let negative = match v {
            V::Int(i) => *i < 0,
            V::Big(b) => b.is_negative(),
            _ => false,
        };
        let fits = |bits: u32| match small {
            Some(i) => i >> (bits - 1) == 0 || i >> (bits - 1) == -1,
            None => false,
        };
        match (self.code, small) {
            (b'I' | b'L', _) if negative => "can't convert negative value to unsigned int".to_string(),
            (b'I', Some(_)) => "unsigned int is greater than maximum".to_string(),
            (b'I', None) if matches!(v, V::Big(b) if b.bit_length() <= 64) => "unsigned int is greater than maximum".to_string(),
            (b'I' | b'L', _) => "Python int too large to convert to C unsigned long".to_string(),
            (b'Q', _) if negative => "can't convert negative int to unsigned".to_string(),
            (b'q' | b'Q', _) => "int too big to convert".to_string(),
            (_, None) => "Python int too large to convert to C long".to_string(),
            (b'b', _) if fits(16) => less_or_greater("signed char", negative),
            (b'b' | b'h', _) => less_or_greater("signed short integer", negative),
            (b'B', _) => less_or_greater("unsigned byte integer", negative),
            (b'H', _) if fits(32) => less_or_greater("unsigned short", negative),
            _ => less_or_greater("signed integer", negative),
        }
    }

    #[inline]
    pub fn get_item(&self, i: i64) -> R<V> {
        let items = self.items.borrow();
        match items.get(place(i, items.len())) {
            Some(bits) => Ok(self.shown(*bits)),
            None => Err(index_error("array index out of range")),
        }
    }

    #[inline]
    pub fn set_item(&self, i: i64, v: &V) -> R<()> {
        let bits = self.kept(v);
        let mut items = self.items.borrow_mut();
        let at = place(i, items.len());
        match items.get_mut(at) {
            Some(slot) => {
                *slot = bits?;
                Ok(())
            }
            None => Err(index_error("array assignment index out of range")),
        }
    }

    fn index_arg(&self, key: &V) -> R<i64> {
        match to_index(key) {
            Err(e) if e.is(k::TYPE_ERROR) => Err(type_error("array indices must be integers")),
            other => other,
        }
    }

    fn get_slice(&self, s: &(V, V, V)) -> R<V> {
        let (a, b, step) = slice_parts(s)?;
        let items = self.items.borrow();
        let out = if step == 1 {
            let (a, b) = span(a, b, items.len());
            items[a..b].to_vec()
        } else {
            slice_places(items.len(), a, b, step)?.into_iter().map(|i| items[i]).collect()
        };
        Ok(self.like(out))
    }

    // Replaces a part, or deletes it if `more` is None.
    fn put_slice(&self, s: &(V, V, V), more: Option<Vec<u64>>) -> R<()> {
        let (a, b, step) = slice_parts(s)?;
        self.free()?;
        let mut items = self.items.borrow_mut();
        if step == 1 {
            let (a, b) = span(a, b, items.len());
            let more = more.unwrap_or(Vec::new());
            if more.len() == b - a {
                items[a..b].copy_from_slice(&more);
            } else {
                let tail = items.split_off(b);
                items.truncate(a);
                items.extend_from_slice(&more);
                items.extend_from_slice(&tail);
            }
            return Ok(());
        }
        let mut places = slice_places(items.len(), a, b, step)?;
        match more {
            // As in CPython, an empty array deletes the items.
            Some(more) if !more.is_empty() => {
                if more.len() != places.len() {
                    return Err(value_error(&format!(
                        "attempt to assign array of size {} to extended slice of size {}", more.len(), places.len())));
                }
                for (i, bits) in places.iter().zip(more) {
                    items[*i] = bits;
                }
            }
            _ => {
                places.sort_unstable();
                let mut gone = places.into_iter().peekable();
                let mut out = Vec::with_capacity(items.len());
                for (i, bits) in items.iter().enumerate() {
                    if gone.peek() == Some(&i) {
                        gone.next();
                    } else {
                        out.push(*bits);
                    }
                }
                *items = out;
            }
        }
        Ok(())
    }

    // Adds the items of any iterable.
    fn add_all(&self, from: &V) -> R<()> {
        self.free()?;
        if let Some(other) = array_of(&plain(from)) {
            if other.code == self.code {
                let more = other.items.borrow().clone();
                self.items.borrow_mut().extend_from_slice(&more);
                return Ok(());
            }
        }
        if let V::List(_) | V::Tuple(_) = from {
            for x in collect(from)? {
                let bits = self.kept(&x)?;
                self.items.borrow_mut().push(bits);
            }
            return Ok(());
        }
        let mut items = each(from)?;
        while let Some(x) = items.step()? {
            let bits = self.kept(&x)?;
            self.items.borrow_mut().push(bits);
        }
        Ok(())
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let items = self.items.borrow();
        let mut out = Vec::with_capacity(items.len().saturating_mul(self.size));
        for bits in items.iter() {
            out.extend_from_slice(&self.packed(*bits)[..self.size]);
        }
        out
    }

    fn add_bytes(&self, bytes: &[u8]) -> R<()> {
        if bytes.len() % self.size != 0 {
            return Err(value_error("bytes length not a multiple of item size"));
        }
        let mut items = self.items.borrow_mut();
        items.reserve(bytes.len() / self.size);
        for part in bytes.chunks(self.size) {
            let mut whole = [0u8; 8];
            whole[..part.len()].copy_from_slice(part);
            items.push(self.unpacked(whole));
        }
        Ok(())
    }

    // The characters as one string
    fn text(&self) -> Str {
        Str::from(self.items.borrow().iter().map(|bits| char_of(*bits as u32)).collect::<String>())
    }

    fn add_text(&self, s: &Str) {
        self.items.borrow_mut().extend(s.as_str().chars().map(|c| code_of(c) as u64));
    }

    fn list(&self) -> Vec<V> {
        self.items.borrow().iter().map(|bits| self.shown(*bits)).collect()
    }

    // The place of a value from `at` on
    fn find(&self, x: &V, at: usize, end: usize) -> R<Option<usize>> {
        let mut at = at;
        while at < end {
            let own = match self.items.borrow().get(at) {
                Some(bits) => self.shown(*bits),
                None => return Ok(None),
            };
            if eq(&own, x)? {
                return Ok(Some(at));
            }
            at += 1;
        }
        Ok(None)
    }

    fn times(&self, count: &V) -> R<Vec<u64>> {
        let count = match to_index(count) {
            Err(e) if e.is(k::TYPE_ERROR) => {
                return Err(type_error(&format!("can't multiply sequence by non-int of type '{}'", type_name(count))));
            }
            other => other?,
        };
        let items = self.items.borrow();
        let count = if count < 0 { 0 } else { count as usize };
        let mut out = Vec::new();
        if out.try_reserve_exact(items.len().saturating_mul(count)).is_err() {
            return Err(raise(k::MEMORY_ERROR, ""));
        }
        if let [one] = items.as_slice() {
            out.resize(count, *one);
            return Ok(out);
        }
        for _ in 0..if items.is_empty() { 0 } else { count } {
            out.extend_from_slice(&items);
        }
        Ok(out)
    }

    fn same_type(&self, other: &V, not_array: &str, other_kind: &str) -> R<Vec<u64>> {
        match array_of(&plain(other)) {
            Some(a) if a.code == self.code => Ok(a.items.borrow().clone()),
            Some(_) => Err(type_error(other_kind)),
            None => Err(type_error(&not_array.replace("{}", type_name(other).as_str()))),
        }
    }

    fn describe(&self, name: &str) -> R<String> {
        let mut out = format!("{}('{}'", name, self.code as char);
        if self.kind == Kind::Char && !self.items.borrow().is_empty() {
            out.push_str(", ");
            repr_v(&V::Str(self.text()), &mut out)?;
        } else if !self.items.borrow().is_empty() {
            out.push_str(", ");
            repr_v(&V::List(List::of(self.list())), &mut out)?;
        }
        out.push(')');
        Ok(out)
    }

    fn compare(&self, name: u32, other: &V) -> R<V> {
        let other = plain(other);
        let other = match array_of(&other) {
            Some(a) => a,
            None => return Ok(V::NotImplemented),
        };
        if let n::__eq__ | n::__ne__ = name {
            if self.kind == other.kind {
                let (a, b) = (self.items.borrow(), other.items.borrow());
                let same = if self.kind == Kind::Float {
                    a.len() == b.len() && a.iter().zip(b.iter()).all(|(x, y)| f64::from_bits(*x) == f64::from_bits(*y))
                } else {
                    *a == *b
                };
                return Ok(V::Bool(same == (name == n::__eq__)));
            }
        }
        let (a, b) = (V::List(List::of(self.list())), V::List(List::of(other.list())));
        rich(match name {
            n::__eq__ => "==",
            n::__ne__ => "!=",
            n::__lt__ => "<",
            n::__le__ => "<=",
            n::__gt__ => ">",
            _ => ">=",
        }, &a, &b)
    }
}

// The bounds of a slice with step 1
fn span(a: Option<i64>, b: Option<i64>, len: usize) -> (usize, usize) {
    let len = len as i64;
    let a = clamp(a, 0, len);
    let b = clamp(b, len, len);
    (a as usize, if b < a { a as usize } else { b as usize })
}

fn count_args(name: &str, args: &[&V], least: usize, most: usize) -> R<()> {
    if args.len() >= least && args.len() <= most {
        return Ok(());
    }
    Err(type_error(&if most == 0 {
        format!("array.{}() takes no arguments ({} given)", name, args.len())
    } else if least == 1 && most == 1 {
        format!("array.{}() takes exactly one argument ({} given)", name, args.len())
    } else if least == most {
        format!("{} expected {} arguments, got {}", name, least, args.len())
    } else if args.len() < least {
        format!("{} expected at least {} argument{}, got {}", name, least, if least == 1 { "" } else { "s" }, args.len())
    } else {
        format!("{} expected at most {} argument{}, got {}", name, most, if most == 1 { "" } else { "s" }, args.len())
    }))
}

impl Object for Array {
    fn class(&self) -> Class {
        match array_class() {
            V::Class(c) => c,
            _ => builtin_class(k::OBJECT),
        }
    }

    fn address(&self) -> usize {
        address(self)
    }

    fn weak(&self) -> Option<Up> {
        let me = self.me.borrow().clone();
        Some(Rc::new(move || match me.upgrade() {
            Some(a) => Some(V::Obj(a)),
            None => None,
        }))
    }

    fn watch(&self) -> Option<&Watch> {
        Some(&self.watch)
    }

    fn get(&self, name: u32) -> R<Option<V>> {
        Ok(match name_text(name).as_str() {
            "typecode" => Some(V::Str(Str::from((self.code as char).to_string()))),
            "itemsize" => Some(V::Int(self.size as i64)),
            _ => None,
        })
    }

    fn set(&self, name: u32, _v: &V) -> R<bool> {
        match name_text(name).as_str() {
            what @ ("typecode" | "itemsize") => {
                Err(raise(k::ATTRIBUTE_ERROR, &format!("attribute '{}' of 'array.array' objects is not writable", what)))
            }
            _ => Ok(false),
        }
    }

    fn call(&self, name: u32, all: &[&V], kw: &[Kw]) -> R<Option<V>> {
        let (me, args) = match all.split_first() {
            Some((me, args)) => (*me, args),
            None => return Ok(None),
        };
        let none = || Ok(Some(V::None));
        match (name, args) {
            (n::__len__, []) => return Ok(Some(V::Int(self.items.borrow().len() as i64))),
            (n::__getitem__, [key]) => return Ok(Some(match key {
                V::Slice(s) => self.get_slice(s)?,
                _ => self.get_item(self.index_arg(key)?)?,
            })),
            (n::__setitem__, [key, x]) => {
                if let V::Slice(s) = key {
                    let more = self.same_type(x, "can only assign array (not \"{}\") to array slice",
                        "bad argument type for built-in operation")?;
                    self.put_slice(s, Some(more))?;
                } else {
                    self.set_item(self.index_arg(key)?, x)?;
                }
                return none();
            }
            (n::__delitem__, [key]) => {
                if let V::Slice(s) = key {
                    self.put_slice(s, None)?;
                    return none();
                }
                let i = self.index_arg(key)?;
                let mut items = self.items.borrow_mut();
                let at = place(i, items.len());
                if at >= items.len() {
                    return Err(index_error("array assignment index out of range"));
                }
                self.free()?;
                items.remove(at);
                return none();
            }
            (n::__iter__, []) => return Ok(Some(V::Iter(Iter::new(ArrayItems { array: me.clone(), at: 0 })))),
            (n::__reversed__, []) => {
                let left = self.items.borrow().len();
                return Ok(Some(V::Iter(Iter::new(ArrayBack { array: me.clone(), left }))));
            }
            (n::__contains__, [x]) => return Ok(Some(V::Bool(self.find(x, 0, usize::MAX)?.is_some()))),
            (n::__repr__, []) => return Ok(Some(V::Str(Str::from(self.describe(class_of(me).name().as_str())?)))),
            (n::__bytes__, []) => return Ok(Some(V::Bytes(Rc::new(self.to_bytes())))),
            (n::__eq__ | n::__ne__ | n::__lt__ | n::__le__ | n::__gt__ | n::__ge__, [other]) => {
                return Ok(Some(self.compare(name, other)?));
            }
            (n::__add__, [other]) => {
                let more = self.same_type(other, "can only append array (not \"{}\") to array", "bad argument type for built-in operation")?;
                let mut out = self.items.borrow().clone();
                out.extend_from_slice(&more);
                return Ok(Some(self.like(out)));
            }
            (n::__iadd__, [other]) => {
                let more = self.same_type(other, "can only extend array with array (not \"{}\")", "can only extend with array of same kind")?;
                self.free()?;
                self.items.borrow_mut().extend_from_slice(&more);
                return Ok(Some(me.clone()));
            }
            (n::__mul__ | n::__rmul__, [count]) => return Ok(Some(self.like(self.times(count)?))),
            (n::__imul__, [count]) => {
                self.free()?;
                let items = self.times(count)?;
                *self.items.borrow_mut() = items;
                return Ok(Some(me.clone()));
            }
            (n::append, [x]) => {
                let bits = self.kept(x)?;
                self.free()?;
                self.items.borrow_mut().push(bits);
                return none();
            }
            _ => {}
        }
        let text = name_text(name);
        let text = text.as_str();
        if !kw.is_empty() && NAMES.contains(&text) {
            return Err(type_error(&format!("array.array.{}() takes no keyword arguments", text)));
        }
        let first = args.get(0);
        Ok(Some(match (text, first) {
            ("append", _) => {
                count_args(text, args, 1, 1)?;
                V::None
            }
            ("extend", Some(from)) if args.len() == 1 => {
                if let Some(other) = array_of(&plain(from)) {
                    if other.code != self.code {
                        return Err(type_error("can only extend with array of same kind"));
                    }
                }
                self.add_all(from)?;
                V::None
            }
            ("insert", Some(i)) if args.len() == 2 => {
                let i = to_index(i)?;
                let bits = self.kept(&args[1])?;
                self.free()?;
                let mut items = self.items.borrow_mut();
                let at = clamp(Some(i), 0, items.len() as i64) as usize;
                items.insert(at, bits);
                V::None
            }
            ("pop", _) => {
                count_args(text, args, 0, 1)?;
                let i = match first {
                    Some(i) => to_index(i)?,
                    None => -1,
                };
                let mut items = self.items.borrow_mut();
                if items.is_empty() {
                    return Err(index_error("pop from empty array"));
                }
                let at = place(i, items.len());
                if at >= items.len() {
                    return Err(index_error("pop index out of range"));
                }
                self.free()?;
                self.shown(items.remove(at))
            }
            ("remove", Some(x)) if args.len() == 1 => match self.find(x, 0, usize::MAX)? {
                Some(at) => {
                    self.free()?;
                    let mut items = self.items.borrow_mut();
                    if at < items.len() {
                        items.remove(at);
                    }
                    V::None
                }
                None => return Err(value_error("array.remove(x): x not in array")),
            },
            ("index", Some(x)) if args.len() <= 3 => {
                let bound = |i: usize| match args.get(i) {
                    Some(v) => slice_part(v),
                    None => Ok(None),
                };
                let (a, b) = span(bound(1)?, bound(2)?, self.items.borrow().len());
                match self.find(x, a, b)? {
                    Some(at) => V::Int(at as i64),
                    None => return Err(value_error("array.index(x): x not in array")),
                }
            }
            ("count", Some(x)) if args.len() == 1 => {
                let (mut count, mut at) = (0, 0);
                while let Some(found) = self.find(x, at, usize::MAX)? {
                    count += 1;
                    at = found + 1;
                }
                V::Int(count)
            }
            ("tolist" | "reverse" | "clear" | "tobytes" | "byteswap" | "buffer_info" | "__copy__", _) => {
                count_args(text, args, 0, 0)?;
                match text {
                    "tolist" => V::List(List::of(self.list())),
                    "tobytes" => V::Bytes(Rc::new(self.to_bytes())),
                    "__copy__" => self.like(self.items.borrow().clone()),
                    "buffer_info" => {
                        let items = self.items.borrow();
                        pair(V::Int(address(self) as i64), V::Int(items.len() as i64))
                    }
                    "byteswap" => {
                        let mut bytes = self.to_bytes();
                        for part in bytes.chunks_mut(self.size) {
                            part.reverse();
                        }
                        self.items.borrow_mut().clear();
                        self.add_bytes(&bytes)?;
                        V::None
                    }
                    "clear" => {
                        self.free()?;
                        self.items.borrow_mut().clear();
                        V::None
                    }
                    _ => {
                        self.items.borrow_mut().reverse();
                        V::None
                    }
                }
            }
            ("__reduce_ex__", Some(protocol)) => {
                let code = self.code as char;
                let class = V::Class(class_of(me));
                let state = match me {
                    V::Inst(i) if !i.items().is_empty() => V::Dict(i.dict()),
                    _ => V::None,
                };
                if to_index(protocol)? < 3 {
                    let items = self.list();
                    let parts = pair(V::Str(Str::from(code.to_string())), V::List(List::of(items)));
                    return Ok(Some(tuple(vec![class, parts, state])));
                }
                let format = match (code, self.size) {
                    ('B', _) => 0,
                    ('u' | 'w', _) => 20,
                    ('b', _) => 1,
                    ('f', _) => 14,
                    ('d', _) => 16,
                    ('H' | 'I' | 'L' | 'Q', size) => if size == 2 { 2 } else if size == 4 { 6 } else { 10 },
                    (_, size) => if size == 2 { 4 } else if size == 4 { 8 } else { 12 },
                };
                let parts = tuple(vec![class, V::Str(Str::from(code.to_string())), V::Int(format), V::Bytes(Rc::new(self.to_bytes()))]);
                let make = REBUILD.with(|f| f.get()).cloned().unwrap_or(V::None);
                tuple(vec![make, parts, state])
            }
            ("__deepcopy__", Some(_)) => self.like(self.items.borrow().clone()),
            ("tounicode" | "fromunicode", _) if self.kind != Kind::Char => {
                return Err(value_error(&format!("{}() may only be called on unicode type arrays ('u' or 'w')", text)));
            }
            ("tounicode", None) => V::Str(self.text()),
            ("fromunicode", Some(V::Str(s))) if args.len() == 1 => {
                self.free()?;
                self.add_text(s);
                V::None
            }
            ("fromunicode", Some(other)) if args.len() == 1 => {
                return Err(type_error(&format!("fromunicode() argument must be str, not {}", type_name(other))));
            }
            ("frombytes", Some(data)) if args.len() == 1 => {
                let bytes = bytes_of(data)?;
                self.free()?;
                self.add_bytes(&bytes)?;
                V::None
            }
            ("fromlist", Some(from)) if args.len() == 1 => {
                if !matches!(plain(from), V::List(_)) {
                    return Err(type_error("arg must be list"));
                }
                let mut more = Vec::new();
                for x in collect(&plain(from))? {
                    more.push(self.kept(&x)?);
                }
                self.free()?;
                self.items.borrow_mut().extend_from_slice(&more);
                V::None
            }
            ("tofile", Some(file)) if args.len() == 1 => {
                call_method(n::write, &[(*file).clone(), V::Bytes(Rc::new(self.to_bytes()))], &[])?;
                V::None
            }
            ("fromfile", Some(file)) if args.len() == 2 => {
                let want = match to_index(&args[1])?.checked_mul(self.size as i64) {
                    Some(size) if size >= 0 => size,
                    _ => return Err(value_error("negative count")),
                };
                let bytes = bytes_of(&call_method(n::read, &[(*file).clone(), V::Int(want)], &[])?)?;
                self.add_bytes(&bytes[..bytes.len() / self.size * self.size])?;
                if (bytes.len() as i64) < want {
                    return Err(raise(k::EOF_ERROR, "read() didn't return enough bytes"));
                }
                V::None
            }
            ("insert" | "fromfile", _) => {
                count_args(text, args, 2, 2)?;
                V::None
            }
            ("index", _) => {
                count_args(text, args, 1, 3)?;
                V::None
            }
            ("extend" | "remove" | "count" | "frombytes" | "fromlist" | "tofile", _) => {
                count_args(text, args, 1, 1)?;
                V::None
            }
            _ => return Ok(None),
        }))
    }

    fn give(&self) {}

    fn fields(&self) -> Vec<u32> {
        Vec::new()
    }

    fn as_array(&self) -> Option<&Array> {
        Some(self)
    }
}

fn make_array(args: &[V], kw: &[Kw]) -> R<V> {
    if !kw.is_empty() {
        return Err(type_error("array.array() takes no keyword arguments"));
    }
    let code = match args.get(0) {
        Some(V::Str(s)) => match s.as_bytes() {
            [code] => *code,
            _ if s.len() == 1 => 0,
            _ => return Err(type_error("array() argument 1 must be a unicode character, not str")),
        },
        Some(other) => {
            return Err(type_error(&format!("array() argument 1 must be a unicode character, not {}", type_name(other))));
        }
        None => return Err(type_error("array() takes at least 1 argument (0 given)")),
    };
    if args.len() > 2 {
        return Err(type_error(&format!("array() takes at most 2 arguments ({} given)", args.len())));
    }
    let out = Array::new(code, Vec::new())?;
    match args.get(1) {
        Some(V::Str(s)) if out.kind == Kind::Char => out.add_text(s),
        Some(V::Str(_)) => {
            return Err(type_error(&format!("cannot use a str to initialize an array with typecode '{}'", code as char)));
        }
        Some(data @ (V::Bytes(_) | V::ByteArray(_))) => out.add_bytes(&bytes_of(data)?)?,
        Some(items) => {
            if let Some(other) = array_of(&plain(items)) {
                if out.kind != Kind::Char && other.kind == Kind::Char {
                    return Err(type_error(&format!("cannot use a unicode array to initialize an array with typecode '{}'", code as char)));
                }
            }
            out.add_all(items)?
        }
        None => {}
    }
    Ok(out.give())
}

thread_local! {
    static CLASS: Cell<Option<&'static V>> = const { Cell::new(None) };
    // _array_reconstructor() of the module
    static REBUILD: Cell<Option<&'static V>> = const { Cell::new(None) };
}

pub fn array_rebuild(f: &V) {
    let kept: &'static V = Box::leak(Box::new(f.clone()));
    REBUILD.with(|slot| slot.set(Some(kept)));
}

// The class array.array
pub fn array_class() -> V {
    if let Some(class) = CLASS.with(|c| c.get()) {
        return class.clone();
    }
    let mut attrs = Vec::new();
    for text in NAMES[..41].iter() {
        let name = intern(text);
        attrs.push((name, native_method(text, Rc::new(move |all: &[V], kw: &[Kw]| {
            if let Some(V::Obj(o)) = all.get(0).map(plain) {
                if o.as_array().is_some() {
                    if let Some(out) = with_refs(all, |all| o.call(name, all, kw))? {
                        return Ok(out);
                    }
                }
            }
            Err(type_error(&format!("descriptor '{}' for 'array.array' objects doesn't apply", name_text(name).as_str())))
        }))));
    }
    // A class of the program that comes from it has an array as its base.
    attrs.push((n::__new__, V::Static(Rc::new(native("__new__", Rc::new(|all: &[V], kw: &[Kw]| match all.split_first() {
        Some((V::Class(c), args)) => {
            let own = matches!(array_class(), V::Class(array) if array.id() == c.id());
            let kw = if own || c.special(n::__init__).is_none() { kw } else { &[] };
            let made = make_array(args, kw)?;
            Ok(if own { made } else { V::Inst(Instance::new(c, made)) })
        }
        _ => Err(type_error("array.__new__(): not enough arguments")),
    }))))));
    attrs.push((n::__buffer__, native_method("__buffer__", Rc::new(|all: &[V], _: &[Kw]| view(at(all, 0)?)))));
    attrs.push((n::__class_getitem__, V::ClassMethod(Rc::new(native("__class_getitem__", Rc::new(|all: &[V], _: &[Kw]| {
        Ok(generic_alias(at(all, 0)?, at(all, 1)?))
    }))))));
    let class = match static_class("array", "array", "array", &[], attrs, Some(Rc::new(make_array))) {
        Ok(class) => class,
        Err(_) => return V::None,
    };
    CLASS.with(|c| c.set(Some(Box::leak(Box::new(class.clone())))));
    class
}
