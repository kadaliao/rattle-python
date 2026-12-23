// memoryview: shows the bytes of another object, which the two share, as items of some format.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

pub struct View {
    // What has the bytes: a bytes object, a bytearray or an array
    data: V,
    // What the program made it from
    obj: V,
    from: i64,
    shape: Vec<i64>,
    strides: Vec<i64>,
    format: String,
    code: u8,
    size: i64,
    readonly: bool,
    released: Cell<bool>,
    hash: Cell<i64>,
    me: RefCell<Weak<View>>,
    watch: Watch,
    // Whether a method is at work that calls the program, which may not let go of it meanwhile
    busy: Cell<bool>,
}

const WRONG_FORMAT: &str = "memoryview: destination format must be a native single character format prefixed with an optional '@'";

fn view_of(v: &V) -> Option<&View> {
    match v {
        V::Obj(o) => o.as_view(),
        _ => None,
    }
}

fn not_implemented(text: &str) -> Exc {
    raise(k::NOT_IMPLEMENTED_ERROR, text)
}

// The code of a format that casts know
fn format_code(format: &str) -> Option<u8> {
    match format.strip_prefix('@').unwrap_or(format).as_bytes() {
        [code] if b"cbB?hHiIlLqQnNfdeP".contains(code) => Some(*code),
        _ => None,
    }
}

fn of_bytes(data: V, obj: V, code: u8, size: i64, len: i64) -> V {
    let readonly = matches!(data, V::Bytes(_));
    View {
        data, obj, from: 0, shape: vec![len], strides: vec![size], format: (code as char).to_string(), code, size,
        readonly, released: Cell::new(false), hash: Cell::new(-1), me: RefCell::new(Weak::new()), watch: Watch::new(), busy: Cell::new(false),
    }.give()
}

// io.BytesIO.getbuffer()
pub fn file_view(file: &V, len: i64) -> V {
    of_bytes(file.clone(), file.clone(), b'B', 1, len)
}

pub fn view(v: &V) -> R<V> {
    if let Some(old) = view_of(v) {
        old.open()?;
        return Ok(old.like(old.from, old.shape.clone(), old.strides.clone()));
    }
    let base = plain(v);
    if let Some((code, size, len)) = as_items(&base) {
        return Ok(of_bytes(base, v.clone(), code, size, len));
    }
    if let V::Inst(_) | V::Obj(_) = v {
        if let Some(out) = call_special(v, n::__buffer__, &[V::Int(284)])? {
            return match view_of(&out) {
                Some(_) => view(&out),
                None => Err(type_error("__buffer__ returned non-memoryview object")),
            };
        }
    }
    Err(type_error(&format!("memoryview: a bytes-like object is required, not '{}'", type_name(v))))
}

// The code, the size and the number of the items of what has bytes
fn as_items(v: &V) -> Option<(u8, i64, i64)> {
    match v {
        V::Bytes(b) => Some((b'B', 1, b.len() as i64)),
        V::ByteArray(b) => Some((b'B', 1, b.borrow().len() as i64)),
        V::Obj(o) => o.as_array().map(|a| a.layout()),
        _ => None,
    }
}

// Puts bytes at the start of a bytearray, an array or a memoryview that may change.
pub fn fill_buffer(v: &V, bytes: &[u8]) -> R<()> {
    let whole = view(v)?;
    if let Some(to) = view_of(&whole) {
        if to.readonly {
            return Err(type_error("a read-write bytes-like object is required"));
        }
        to.store(to.from, bytes);
    }
    Ok(())
}

// How many bytes such an object has, or None if it may not change
pub fn buffer_size(v: &V) -> R<Option<i64>> {
    let whole = view(v)?;
    Ok(match view_of(&whole) {
        Some(to) if !to.readonly => Some(to.length()),
        _ => None,
    })
}

impl View {
    fn give(self) -> V {
        if let V::Obj(o) = &self.data {
            if let Some(a) = o.as_array() {
                a.hold(1);
            }
        }
        let made = Rc::new(self);
        *made.me.borrow_mut() = Rc::downgrade(&made);
        V::Obj(made)
    }

    fn like(&self, from: i64, shape: Vec<i64>, strides: Vec<i64>) -> V {
        self.other(from, shape, strides, self.format.clone(), self.code, self.size, self.readonly)
    }

    fn other(&self, from: i64, shape: Vec<i64>, strides: Vec<i64>, format: String, code: u8, size: i64, readonly: bool) -> V {
        View {
            data: self.data.clone(), obj: self.obj.clone(), from, shape, strides, format, code, size, readonly,
            released: Cell::new(false), hash: Cell::new(-1), me: RefCell::new(Weak::new()), watch: Watch::new(), busy: Cell::new(false),
        }.give()
    }

    fn open(&self) -> R<()> {
        if self.released.get() {
            return Err(value_error("operation forbidden on released memoryview object"));
        }
        Ok(())
    }

    fn release(&self) {
        if !self.released.get() {
            self.released.set(true);
            if let V::Obj(o) = &self.data {
                if let Some(a) = o.as_array() {
                    a.hold(-1);
                }
            }
        }
    }

    fn count(&self) -> i64 {
        self.shape.iter().fold(1i64, |all, n| all.wrapping_mul(*n))
    }

    fn length(&self) -> i64 {
        self.count().wrapping_mul(self.size)
    }

    // Whether the items follow each other, the last index first
    fn is_whole(&self) -> bool {
        self.follows(self.shape.len(), true)
    }

    fn follows(&self, dims: usize, last_first: bool) -> bool {
        if self.shape.contains(&0) {
            return true;
        }
        let mut step = self.size;
        for i in 0..dims {
            let at = if last_first { dims - 1 - i } else { i };
            if self.shape[at] > 1 && self.strides[at] != step {
                return false;
            }
            step = step.wrapping_mul(self.shape[at]);
        }
        true
    }

    fn load(&self, at: i64, out: &mut [u8]) {
        let at = at as usize;
        let copy = |all: &[u8], out: &mut [u8]| {
            // A bytearray may have become shorter.
            if let Some(part) = all.get(at..at.wrapping_add(out.len())) {
                out.copy_from_slice(part);
            }
        };
        match &self.data {
            V::Bytes(b) => copy(b, out),
            V::ByteArray(b) => copy(&b.borrow(), out),
            V::Obj(o) => if let Some(a) = o.as_array() {
                a.load(at, out);
            },
            V::File(f) => f.load(at, out),
            _ => {}
        }
    }

    fn store(&self, at: i64, bytes: &[u8]) {
        let at = at as usize;
        match &self.data {
            V::ByteArray(b) => if let Some(part) = b.borrow_mut().get_mut(at..at.wrapping_add(bytes.len())) {
                part.copy_from_slice(bytes);
            },
            V::Obj(o) => if let Some(a) = o.as_array() {
                a.store(at, bytes);
            },
            V::File(f) => f.store(at, bytes),
            _ => {}
        }
    }

    // Where each item is
    fn places(&self) -> Vec<i64> {
        let mut all = vec![self.from];
        for (n, step) in self.shape.iter().zip(self.strides.iter()) {
            let mut next = Vec::with_capacity(all.len().wrapping_mul(*n as usize));
            for at in all.iter() {
                let mut i = 0;
                while i < *n {
                    next.push(at.wrapping_add(i.wrapping_mul(*step)));
                    i += 1;
                }
            }
            all = next;
        }
        all
    }

    pub fn bytes(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.length() as usize];
        if self.is_whole() {
            self.load(self.from, &mut out);
        } else {
            for (at, part) in self.places().iter().zip(out.chunks_mut(self.size as usize)) {
                self.load(*at, part);
            }
        }
        out
    }

    fn known(&self) -> R<()> {
        if format_code(&self.format).is_none() {
            return Err(not_implemented(&format!("memoryview: format {} not supported", self.format)));
        }
        Ok(())
    }

    fn read(&self, at: i64) -> R<V> {
        self.known()?;
        let mut part = [0u8; 8];
        let size = std::cmp::min(self.size as usize, 8);
        self.load(at, &mut part[..size]);
        Ok(read_item(self.code, &part[..size], false))
    }

    fn write(&self, at: i64, x: &V) -> R<()> {
        self.known()?;
        let wrong_type = || type_error(&format!("memoryview: invalid type for format '{}'", self.format));
        let wrong_value = || value_error(&format!("memoryview: invalid value for format '{}'", self.format));
        let bits = match self.code {
            b'c' => match plain(x) {
                V::Bytes(b) => match b.as_slice() {
                    [one] => *one as u64,
                    _ => return Err(wrong_value()),
                },
                _ => return Err(wrong_type()),
            },
            b'?' => truth(x)? as u64,
            b'f' | b'd' | b'e' => {
                let x = match to_float(x) {
                    Err(e) if e.is(k::TYPE_ERROR) => return Err(wrong_type()),
                    other => other?,
                };
                match self.code {
                    b'd' => x.to_bits(),
                    b'f' => {
                        if x.is_finite() && !(x as f32).is_finite() {
                            return Err(wrong_value());
                        }
                        (x as f32).to_bits() as u64
                    }
                    _ => match to_half(x) {
                        Some(bits) => bits as u64,
                        None => return Err(wrong_value()),
                    },
                }
            }
            code => {
                if !is_index(x) {
                    return Err(wrong_type());
                }
                match int_bits(x, code, self.size as usize) {
                    Ok(bits) => bits,
                    Err(_) => return Err(wrong_value()),
                }
            }
        };
        let size = std::cmp::min(self.size as usize, 8);
        self.store(at, &bits.to_le_bytes()[..size]);
        Ok(())
    }

    // Where the item with these indexes is
    fn place(&self, keys: &[V]) -> R<i64> {
        let mut at = self.from;
        for (d, key) in keys.iter().enumerate() {
            let i = to_index(key)?;
            let n = self.shape[d];
            let i = if i < 0 { i + n } else { i };
            if i < 0 || i >= n {
                return Err(index_error(&format!("index out of bounds on dimension {}", d + 1)));
            }
            at = at.wrapping_add(i.wrapping_mul(self.strides[d]));
        }
        Ok(at)
    }

    fn slice(&self, s: &(V, V, V)) -> R<V> {
        let (a, b, step) = slice_parts(s)?;
        let (from, count) = slice_span(self.shape[0] as usize, a, b, step)?;
        let (mut shape, mut strides) = (self.shape.clone(), self.strides.clone());
        shape[0] = count;
        strides[0] = self.strides[0].wrapping_mul(step);
        let at = if count > 0 { from.wrapping_mul(self.strides[0]) } else { 0 };
        Ok(self.like(self.from.wrapping_add(at), shape, strides))
    }

    // The place of the item that a key names, or None for a slice
    fn key_place(&self, key: &V) -> R<Option<i64>> {
        if self.shape.is_empty() {
            return match key {
                V::Tuple(parts) if parts.is_empty() => Ok(Some(self.from)),
                V::Ellipsis => Ok(None),
                _ => Err(type_error("invalid indexing of 0-dim memory")),
            };
        }
        match key {
            V::Slice(_) => Ok(None),
            V::Tuple(keys) => {
                if keys.iter().all(is_index) {
                    if keys.len() < self.shape.len() {
                        return Err(not_implemented("sub-views are not implemented"));
                    }
                    if keys.len() > self.shape.len() {
                        return Err(type_error(&format!("cannot index {}-dimension view with {}-element tuple", self.shape.len(), keys.len())));
                    }
                    return Ok(Some(self.place(keys)?));
                }
                if keys.iter().all(|x| matches!(x, V::Slice(_))) {
                    return Err(not_implemented("multi-dimensional slicing is not implemented"));
                }
                Err(type_error("memoryview: invalid slice key"))
            }
            _ if is_index(key) => {
                if self.shape.len() > 1 {
                    return Err(not_implemented("multi-dimensional sub-views are not implemented"));
                }
                Ok(Some(self.place(std::slice::from_ref(key))?))
            }
            _ => Err(type_error("memoryview: invalid slice key")),
        }
    }

    fn get_item(&self, me: &V, key: &V) -> R<V> {
        self.open()?;
        match (self.key_place(key)?, key) {
            (Some(at), _) => self.read(at),
            (None, V::Slice(s)) => self.slice(s),
            _ => Ok(me.clone()),
        }
    }

    fn set_item(&self, key: &V, x: &V) -> R<()> {
        self.open()?;
        if self.readonly {
            return Err(type_error("cannot modify read-only memory"));
        }
        match (self.key_place(key)?, key) {
            (Some(at), _) => self.write(at, x),
            (None, V::Slice(s)) => {
                if self.shape.len() > 1 {
                    return Err(not_implemented("memoryview slice assignments are currently restricted to ndim = 1"));
                }
                let (from, to) = (view(x)?, self.slice(s)?);
                if let (Some(from), Some(to)) = (view_of(&from), view_of(&to)) {
                    let short = |f: &str| f.strip_prefix('@').unwrap_or(f).to_string();
                    if from.shape != to.shape || short(&from.format) != short(&to.format) {
                        return Err(value_error("memoryview assignment: lvalue and rvalue have different structures"));
                    }
                    let bytes = from.bytes();
                    if to.is_whole() {
                        to.store(to.from, &bytes);
                    } else {
                        for (at, part) in to.places().iter().zip(bytes.chunks(to.size as usize)) {
                            to.store(*at, part);
                        }
                    }
                }
                Ok(())
            }
            _ => self.write(self.from, x),
        }
    }

    fn cast(&self, format: &V, shape: Option<&V>) -> R<V> {
        let format = match format {
            V::Str(s) => s.as_str().to_string(),
            _ => return Err(type_error(&format!("cast() argument 'format' must be str, not {}", type_name(format)))),
        };
        if !self.is_whole() {
            return Err(type_error("memoryview: casts are restricted to C-contiguous views"));
        }
        if (shape.is_some() || self.shape.len() != 1) && self.shape.contains(&0) {
            return Err(type_error("memoryview: cannot cast view with zeros in shape or strides"));
        }
        let given = match shape {
            None => None,
            Some(s) => match plain(s) {
                V::List(_) | V::Tuple(_) => Some(collect(s)?),
                _ => return Err(type_error("shape must be a list or a tuple")),
            },
        };
        if let Some(given) = &given {
            if given.len() > 64 {
                return Err(value_error("memoryview: number of dimensions must not exceed 64"));
            }
            if self.shape.len() != 1 && given.len() != 1 {
                return Err(type_error("memoryview: cast must be 1D -> ND or ND -> 1D"));
            }
        }
        let code = match format_code(&format) {
            Some(code) => code,
            None => return Err(value_error(WRONG_FORMAT)),
        };
        if format_code(&self.format).is_none() {
            return Err(value_error(&WRONG_FORMAT.replace("destination", "source")));
        }
        let one_byte = |code: u8| matches!(code, b'b' | b'B' | b'c');
        if !one_byte(self.code) && !one_byte(code) {
            return Err(type_error("memoryview: cannot cast between two non-byte formats"));
        }
        let size = match sizes(code, true) {
            Some(size) => size as i64,
            None => return Err(value_error(WRONG_FORMAT)),
        };
        let length = self.length();
        if length % size != 0 {
            return Err(type_error("memoryview: length is not a multiple of itemsize"));
        }
        let mut new = vec![length / size];
        if let Some(given) = given {
            new.clear();
            let mut all = size;
            for x in given.iter() {
                if !matches!(plain(x), V::Int(_) | V::Big(_) | V::Bool(_)) {
                    return Err(type_error("memoryview.cast(): elements of shape must be integers"));
                }
                let n = to_index(x)?;
                if n <= 0 {
                    return Err(value_error("memoryview.cast(): elements of shape must be integers > 0"));
                }
                all = match all.checked_mul(n) {
                    Some(all) => all,
                    None => return Err(value_error("memoryview.cast(): product(shape) > SSIZE_MAX")),
                };
                new.push(n);
            }
            if all != length {
                return Err(type_error("memoryview: product(shape) * itemsize != buffer size"));
            }
        }
        let mut strides = vec![size; new.len()];
        for d in (1..new.len()).rev() {
            strides[d - 1] = strides[d].wrapping_mul(new[d]);
        }
        Ok(self.other(self.from, new, strides, format, code, size, self.readonly))
    }

    fn nested(&self, d: usize, at: i64) -> R<V> {
        if d == self.shape.len() {
            return self.read(at);
        }
        let mut out = Vec::with_capacity(self.shape[d] as usize);
        let mut i = 0;
        while i < self.shape[d] {
            out.push(self.nested(d + 1, at.wrapping_add(i.wrapping_mul(self.strides[d])))?);
            i += 1;
        }
        Ok(V::List(List::of(out)))
    }

    fn equal(&self, me: &V, other: &V) -> R<V> {
        let made;
        let other = match view_of(other) {
            Some(w) => {
                if self.released.get() || w.released.get() {
                    return Ok(V::Bool(same(me, other)));
                }
                w
            }
            None => {
                if self.released.get() || !matches!(plain(other), V::Bytes(_) | V::ByteArray(_) | V::Obj(_)) || as_items(&plain(other)).is_none() {
                    return Ok(V::NotImplemented);
                }
                made = view(other)?;
                match view_of(&made) {
                    Some(w) => w,
                    None => return Ok(V::NotImplemented),
                }
            }
        };
        if self.shape != other.shape {
            return Ok(V::Bool(false));
        }
        if self.code == other.code && matches!(self.code, b'B' | b'b' | b'c' | b'h' | b'H' | b'i' | b'I' | b'l' | b'L' | b'q' | b'Q') {
            return Ok(V::Bool(self.bytes() == other.bytes()));
        }
        if self.known().is_err() || other.known().is_err() {
            return Ok(V::Bool(false));
        }
        for (a, b) in self.places().iter().zip(other.places().iter()) {
            if !eq(&self.read(*a)?, &other.read(*b)?)? {
                return Ok(V::Bool(false));
            }
        }
        Ok(V::Bool(true))
    }

    fn hashed(&self) -> R<V> {
        if self.hash.get() == -1 {
            self.open()?;
            if !self.readonly {
                return Err(value_error("cannot hash writable memoryview object"));
            }
            if !matches!(self.code, b'B' | b'b' | b'c') {
                return Err(value_error("memoryview: hashing is restricted to formats 'B', 'b' or 'c'"));
            }
            self.guard(|| hash_v(&self.obj))?;
            self.hash.set(hash_v(&V::Bytes(Rc::new(self.bytes())))?);
        }
        Ok(V::Int(self.hash.get()))
    }

    fn guard<T>(&self, work: impl FnOnce() -> R<T>) -> R<T> {
        self.busy.set(true);
        let out = work();
        self.busy.set(false);
        out
    }

    fn one_dim(&self) -> R<()> {
        if self.shape.is_empty() {
            return Err(type_error("invalid indexing of 0-dim memory"));
        }
        if self.shape.len() > 1 {
            return Err(not_implemented("multi-dimensional sub-views are not implemented"));
        }
        Ok(())
    }

    // The place of a value from `at` on
    fn find(&self, x: &V, at: i64) -> R<Option<i64>> {
        self.open()?;
        self.one_dim()?;
        let mut i = at;
        while i < self.shape[0] {
            if eq(&self.read(self.from.wrapping_add(i.wrapping_mul(self.strides[0])))?, x)? {
                return Ok(Some(i));
            }
            i += 1;
        }
        Ok(None)
    }
}

// Whether a value may be an index
fn is_index(v: &V) -> bool {
    matches!(plain(v), V::Int(_) | V::Big(_) | V::Bool(_)) || has_special(v, n::__index__)
}

impl Drop for View {
    fn drop(&mut self) {
        self.release();
    }
}

#[derive(Clone)]
struct ViewItems {
    view: Rc<View>,
    at: i64,
}

impl Steps for ViewItems {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        let v = &self.view;
        v.open()?;
        if self.at >= v.shape[0] {
            return Ok(None);
        }
        let at = v.from.wrapping_add(self.at.wrapping_mul(v.strides[0]));
        self.at += 1;
        Ok(Some(v.read(at)?))
    }
}

impl Object for View {
    fn class(&self) -> Class {
        builtin_class(k::MEMORYVIEW)
    }

    fn address(&self) -> usize {
        address(self)
    }

    fn as_view(&self) -> Option<&View> {
        Some(self)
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
        let whole = |items: &Vec<i64>| tuple(items.iter().map(|n| V::Int(*n)).collect());
        let out = match name_text(name).as_str() {
            "obj" => self.obj.clone(),
            "nbytes" => V::Int(self.length()),
            "itemsize" => V::Int(self.size),
            "ndim" => V::Int(self.shape.len() as i64),
            "format" => V::Str(Str::from(self.format.clone())),
            "shape" => whole(&self.shape),
            "strides" => whole(&self.strides),
            "suboffsets" => tuple(Vec::new()),
            "readonly" => V::Bool(self.readonly),
            "c_contiguous" => V::Bool(self.is_whole()),
            "f_contiguous" => V::Bool(self.follows(self.shape.len(), false)),
            "contiguous" => V::Bool(self.is_whole() || self.follows(self.shape.len(), false)),
            _ => return Ok(None),
        };
        self.open()?;
        Ok(Some(out))
    }

    fn set(&self, name: u32, _v: &V) -> R<bool> {
        let text = name_text(name);
        if self.fields().contains(&name) {
            return Err(raise(k::ATTRIBUTE_ERROR, &format!("attribute '{}' of 'memoryview' objects is not writable", text.as_str())));
        }
        Ok(false)
    }

    fn call(&self, name: u32, all: &[&V], kw: &[Kw]) -> R<Option<V>> {
        let (me, args) = match all.split_first() {
            Some((me, args)) => (*me, args),
            None => return Ok(None),
        };
        Ok(Some(match (name, args) {
            (n::__len__, []) => {
                self.open()?;
                match self.shape.first() {
                    Some(n) => V::Int(*n),
                    None => return Err(type_error("0-dim memory has no length")),
                }
            }
            (n::__getitem__, [key]) => self.get_item(me, key)?,
            (n::__setitem__, [key, x]) => {
                self.set_item(key, x)?;
                V::None
            }
            (n::__delitem__, [_]) => {
                self.open()?;
                return Err(type_error(if self.readonly { "cannot modify read-only memory" } else { "cannot delete memory" }));
            }
            (n::__iter__, []) => {
                self.open()?;
                self.one_dim()?;
                match self.me.borrow().upgrade() {
                    Some(view) => V::Iter(Iter::new(ViewItems { view, at: 0 })),
                    None => return Ok(None),
                }
            }
            (n::__reversed__, []) => {
                self.open()?;
                self.one_dim()?;
                iter(&self.slice(&(V::None, V::None, V::Int(-1)))?)?
            }
            (n::__contains__, [x]) => V::Bool(self.find(x, 0)?.is_some()),
            (n::__eq__, [other]) => self.equal(me, other)?,
            (n::__ne__, [other]) => match self.equal(me, other)? {
                V::Bool(b) => V::Bool(!b),
                other => other,
            },
            (n::__hash__, []) => self.hashed()?,
            (n::__repr__, []) => {
                V::Str(Str::from(format!("<{}memory at 0x{:x}>", if self.released.get() { "released " } else { "" }, address(self))))
            }
            (n::__bytes__, []) => {
                self.open()?;
                V::Bytes(Rc::new(self.bytes()))
            }
            (n::__enter__, []) => {
                self.open()?;
                me.clone()
            }
            (n::__exit__, _) | (n::release, []) => {
                if self.busy.get() {
                    return Err(raise(k::BUFFER_ERROR, "memoryview has 1 exported buffer"));
                }
                self.release();
                V::None
            }
            (n::__reduce__ | n::__reduce_ex__, _) => return Err(type_error("cannot pickle memoryview objects")),
            (n::tobytes, _) => {
                self.open()?;
                let order = match args.first() {
                    Some(order) => Some((*order).clone()),
                    None => keyword(kw, "order"),
                };
                match order {
                    None | Some(V::None) => {}
                    Some(V::Str(s)) => match s.as_str() {
                        "C" | "A" => {}
                        "F" => return Ok(Some(V::Bytes(Rc::new(self.first_index_first())))),
                        _ => return Err(value_error("order must be 'C', 'F' or 'A'")),
                    },
                    Some(other) => return Err(type_error(&format!("tobytes() argument 'order' must be str or None, not {}", type_name(&other)))),
                }
                V::Bytes(Rc::new(self.bytes()))
            }
            (n::tolist, []) => {
                self.open()?;
                self.nested(0, self.from)?
            }
            (n::hex, _) => {
                self.open()?;
                self.guard(|| call_method(n::hex, &[vec![V::Bytes(Rc::new(self.bytes()))], args.iter().map(|v| (*v).clone()).collect()].concat(), kw))?
            }
            (n::toreadonly, []) => {
                self.open()?;
                self.other(self.from, self.shape.clone(), self.strides.clone(), self.format.clone(), self.code, self.size, true)
            }
            (n::cast, _) => {
                self.open()?;
                let format = match args.first().map(|v| (*v).clone()).or(keyword(kw, "format")) {
                    Some(format) => format,
                    None => return Err(type_error("cast() missing required argument 'format' (pos 1)")),
                };
                let shape = args.get(1).map(|v| (*v).clone()).or(keyword(kw, "shape"));
                self.cast(&format, shape.as_ref())?
            }
            (n::count, [x]) => {
                let (mut count, mut at) = (0, 0);
                while let Some(found) = self.find(x, at)? {
                    count += 1;
                    at = found + 1;
                }
                V::Int(count)
            }
            (n::index, [x, ..]) => match self.find(x, 0)? {
                Some(i) => V::Int(i),
                None => return Err(value_error("memoryview.index(x): x not found")),
            },
            _ => return Ok(None),
        }))
    }

    fn give(&self) {}

    fn fields(&self) -> Vec<u32> {
        ["obj", "nbytes", "itemsize", "ndim", "format", "shape", "strides", "suboffsets", "readonly", "c_contiguous", "f_contiguous",
            "contiguous"].iter().map(|name| intern(name)).collect()
    }
}

impl View {
    // The bytes in the order of Fortran
    fn first_index_first(&self) -> Vec<u8> {
        let mut all = vec![self.from];
        for (n, step) in self.shape.iter().zip(self.strides.iter()).rev() {
            let mut next = Vec::new();
            for at in all.iter() {
                let mut i = 0;
                while i < *n {
                    next.push(at.wrapping_add(i.wrapping_mul(*step)));
                    i += 1;
                }
            }
            all = next;
        }
        let mut out = vec![0u8; self.length() as usize];
        for (at, part) in all.iter().zip(out.chunks_mut(self.size as usize)) {
            self.load(*at, part);
        }
        out
    }
}
