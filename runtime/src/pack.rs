// The module struct: values as bytes in the layout of C.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

thread_local! {
    // Exceptions of the library that only the runtime raises
    static ERRORS: Cell<Option<&'static RefCell<Vec<(&'static str, Class)>>>> = const { Cell::new(None) };
    // The formats used last
    static FORMATS: Cell<Option<&'static RefCell<Vec<(Str, Rc<Format>)>>>> = const { Cell::new(None) };
}

// The exception class of a library module, such as "struct.error"
fn library_class(name: &'static str) -> R<Class> {
    let errors = match ERRORS.with(|e| e.get()) {
        Some(errors) => errors,
        None => {
            let errors: &'static RefCell<_> = Box::leak(Box::new(RefCell::new(Vec::new())));
            ERRORS.with(|e| e.set(Some(errors)));
            errors
        }
    };
    let known = errors.borrow().iter().find(|(own, _)| *own == name).map(|(_, class)| class.clone());
    if let Some(class) = known {
        return Ok(class);
    }
    let base = builtin_class(if name.starts_with("binascii") { k::VALUE_ERROR } else { k::EXCEPTION });
    let (module, short) = match name.split_once('.') {
        Some(parts) => parts,
        None => ("", name),
    };
    let class = build_class(&Str::new(short), vec![base], Names::new(), None)?;
    class.set(n::__module__, V::Str(Str::new(module)));
    errors.borrow_mut().push((name, class.clone()));
    Ok(class)
}

pub fn library_error(name: &'static str, text: &str) -> Exc {
    match library_class(name) {
        Ok(class) => raise_value(&new_exception(&class, &[V::Str(Str::new(text))])),
        Err(e) => e,
    }
}

pub fn library_error_class(name: &Str) -> R<V> {
    Ok(V::Class(library_class(match name.as_str() {
        "struct.error" => "struct.error",
        "zlib.error" => "zlib.error",
        "binascii.Error" => "binascii.Error",
        _ => return Err(undefined(name.as_str())),
    })?))
}

fn error(text: &str) -> Exc {
    library_error("struct.error", text)
}

// Runs `f` on the bytes of a value without a copy, if possible. `f` must not run code of the program.
pub fn with_bytes<T>(v: &V, f: impl FnOnce(&[u8]) -> R<T>) -> R<T> {
    match v {
        V::Bytes(b) => f(b),
        V::ByteArray(b) => f(&b.borrow()),
        _ => f(&bytes_of(v)?),
    }
}

struct Item {
    code: u8,
    at: usize,
    size: usize,
    // How often it comes; a string counts once.
    count: usize,
}

pub struct Format {
    size: usize,
    values: usize,
    big: bool,
    items: Vec<Item>,
}

pub(crate) fn sizes(code: u8, native: bool) -> Option<usize> {
    Some(match code {
        b'x' | b'c' | b'b' | b'B' | b'?' | b's' | b'p' => 1,
        b'h' | b'H' | b'e' => 2,
        b'i' | b'I' | b'f' => 4,
        b'l' | b'L' => if native { 8 } else { 4 },
        b'q' | b'Q' | b'd' => 8,
        b'n' | b'N' | b'P' if native => 8,
        _ => return None,
    })
}

fn read_format(text: &[u8]) -> R<Format> {
    let too_long = || error("total struct size too long");
    let mut at = 1;
    let (big, native) = match text.first() {
        Some(b'<' | b'=') => (false, false),
        Some(b'>' | b'!') => (true, false),
        Some(b'@') => (false, true),
        _ => {
            at = 0;
            (false, true)
        }
    };
    let mut out = Format { size: 0, values: 0, big, items: Vec::new() };
    while let Some(b) = text.get(at) {
        at += 1;
        let mut code = *b;
        if matches!(code, b' ' | b'\t' | b'\n' | b'\r' | 11 | 12) {
            continue;
        }
        let mut count = 1usize;
        if code.is_ascii_digit() {
            count = (code - b'0') as usize;
            loop {
                match text.get(at) {
                    Some(d) if d.is_ascii_digit() => {
                        count = match count.checked_mul(10).and_then(|n| n.checked_add((*d - b'0') as usize)) {
                            Some(n) if n <= i64::MAX as usize => n,
                            _ => return Err(too_long()),
                        };
                        at += 1;
                    }
                    Some(c) => {
                        code = *c;
                        at += 1;
                        break;
                    }
                    None => return Err(error("repeat count given without format specifier")),
                }
            }
        }
        if code == 0 {
            return Err(error("embedded null character"));
        }
        let size = match sizes(code, native) {
            Some(size) => size,
            None => return Err(error("bad char in struct format")),
        };
        if native {
            out.size = match out.size.checked_add(size - 1) {
                Some(n) => n / size * size,
                None => return Err(too_long()),
            };
        }
        let start = out.size;
        out.size = match count.checked_mul(size).and_then(|n| n.checked_add(start)) {
            Some(n) if n <= i64::MAX as usize => n,
            _ => return Err(too_long()),
        };
        match code {
            b'x' => {}
            b's' | b'p' => {
                out.values += 1;
                out.items.push(Item { code, at: start, size: count, count: 1 });
            }
            _ if count > 0 => {
                out.values = out.values.saturating_add(count);
                out.items.push(Item { code, at: start, size, count });
            }
            _ => {}
        }
    }
    Ok(out)
}

fn format_of(format: &V) -> R<Rc<Format>> {
    let text = match plain(format) {
        V::Str(s) => s,
        b @ (V::Bytes(_) | V::ByteArray(_)) => decode(&bytes_of(&b)?, "latin-1", "strict")?,
        _ => return Err(type_error(&format!("Struct() argument 1 must be a str or bytes object, not {}", type_name(format)))),
    };
    let formats = match FORMATS.with(|f| f.get()) {
        Some(formats) => formats,
        None => {
            let made: &'static RefCell<Vec<(Str, Rc<Format>)>> = Box::leak(Box::new(RefCell::new(Vec::new())));
            FORMATS.with(|f| f.set(Some(made)));
            made
        }
    };
    for (known, f) in formats.borrow().iter() {
        if known.as_bytes() == text.as_bytes() {
            return Ok(f.clone());
        }
    }
    let made = Rc::new(read_format(&encode(&text, "ascii", "strict")?)?);
    let mut all = formats.borrow_mut();
    if all.len() >= 32 {
        all.clear();
    }
    all.push((text, made.clone()));
    Ok(made)
}

pub fn struct_size(format: &V) -> R<i64> {
    Ok(format_of(format)?.size as i64)
}

// Half floats

fn from_half(bits: u16) -> f64 {
    let sign = if bits & 0x8000 != 0 { -1.0 } else { 1.0 };
    let exp = (bits >> 10 & 31) as i64;
    let part = (bits & 1023) as f64;
    match exp {
        0 => sign * part * power_of_two(-24),
        31 => if part == 0.0 { sign * f64::INFINITY } else { f64::NAN },
        _ => sign * (1024.0 + part) * power_of_two(exp - 25),
    }
}

pub(crate) fn to_half(x: f64) -> Option<u16> {
    let sign = if x.is_sign_negative() { 0x8000 } else { 0 };
    if x.is_nan() {
        return Some(sign | 0x7e00);
    }
    if x.is_infinite() {
        return Some(sign | 0x7c00);
    }
    let size = x.abs();
    if size >= 65520.0 {
        return None;
    }
    // The exponent, but at least that of the smallest normal number
    let exp = (size.to_bits() >> 52) as i64 - 1023;
    let exp = if exp < -14 { -14 } else { exp };
    let scaled = size * power_of_two(10 - exp);
    let mut part = scaled.floor();
    let rest = scaled - part;
    if rest > 0.5 || rest == 0.5 && part as i64 & 1 == 1 {
        part += 1.0;
    }
    // A part of 1024 or more adds to the exponent.
    Some(sign | (((exp + 14) as u16) << 10) + part as u16)
}

// Reading

#[inline]
fn whole(part: &[u8], big: bool) -> u64 {
    if let Some(p) = part.first_chunk::<8>() {
        return if big { u64::from_be_bytes(*p) } else { u64::from_le_bytes(*p) };
    }
    if let (Some(p), true) = (part.first_chunk::<4>(), part.len() == 4) {
        return if big { u32::from_be_bytes(*p) } else { u32::from_le_bytes(*p) } as u64;
    }
    if let (Some(p), true) = (part.first_chunk::<2>(), part.len() == 2) {
        return if big { u16::from_be_bytes(*p) } else { u16::from_le_bytes(*p) } as u64;
    }
    match part.first() {
        Some(b) => *b as u64,
        None => 0,
    }
}

#[inline]
pub(crate) fn read_item(code: u8, part: &[u8], big: bool) -> V {
    let bits = whole(part, big);
    match code {
        b'b' => V::Int(bits as i8 as i64),
        b'h' => V::Int(bits as i16 as i64),
        b'i' => V::Int(bits as i32 as i64),
        b'l' if part.len() == 4 => V::Int(bits as i32 as i64),
        b'l' | b'q' | b'n' => V::Int(bits as i64),
        b'B' | b'H' | b'I' => V::Int(bits as i64),
        b'f' => V::Float(f32::from_bits(bits as u32) as f64),
        b'd' => V::Float(f64::from_bits(bits)),
        b'e' => V::Float(from_half(bits as u16)),
        b'c' => V::Bytes(Rc::new(part.to_vec())),
        b'?' => V::Bool(bits != 0),
        b's' => V::Bytes(Rc::new(part.to_vec())),
        b'p' => {
            let len = bits_len(part);
            V::Bytes(Rc::new(match part.get(1..1 + len) {
                Some(text) => text.to_vec(),
                None => Vec::new(),
            }))
        }
        _ => if bits <= i64::MAX as u64 { V::Int(bits as i64) } else { Big::from_u64(bits, false).into_v() },
    }
}

// The length of a Pascal string, which its first byte tells
fn bits_len(part: &[u8]) -> usize {
    match part.first() {
        Some(b) if (*b as usize) < part.len() => *b as usize,
        Some(_) => part.len() - 1,
        None => 0,
    }
}

// The bytes must be as many as the format needs.
fn read_all(f: &Format, bytes: &[u8]) -> V {
    let read = |code: u8, at: usize, size: usize| match bytes.get(at..at + size) {
        Some(part) => read_item(code, part, f.big),
        None => V::None,
    };
    // Items without a count, or a single one with it, need no list first.
    if f.values == f.items.len() {
        return V::Tuple(f.items.iter().map(|item| read(item.code, item.at, item.size)).collect());
    }
    if let [item] = f.items.as_slice() {
        return V::Tuple((0..item.count).map(|i| read(item.code, item.at + i * item.size, item.size)).collect());
    }
    let mut out = Vec::with_capacity(f.values);
    for item in f.items.iter() {
        let mut at = item.at;
        for _ in 0..item.count {
            out.push(read(item.code, at, item.size));
            at += item.size;
        }
    }
    tuple(out)
}

pub fn struct_unpack(format: &V, data: &V) -> R<V> {
    let f = format_of(format)?;
    with_bytes(data, |bytes| {
        if bytes.len() != f.size {
            return Err(error(&format!("unpack requires a buffer of {} bytes", f.size)));
        }
        Ok(read_all(&f, bytes))
    })
}

// The place where `size` bytes start in a buffer of `len`
fn place(offset: i64, size: usize, len: usize, packs: bool) -> R<usize> {
    let from = if offset < 0 {
        if offset.saturating_add(size as i64) > 0 {
            return Err(error(&if packs {
                format!("no space to pack {} bytes at offset {}", size, offset)
            } else {
                format!("not enough data to unpack {} bytes at offset {}", size, offset)
            }));
        }
        let back = offset.unsigned_abs() as usize;
        if back > len {
            return Err(error(&format!("offset {} out of range for {}-byte buffer", offset, len)));
        }
        len - back
    } else {
        offset as usize
    };
    if from > len || len - from < size {
        let (who, what) = if packs { ("pack_into", "packing") } else { ("unpack_from", "unpacking") };
        return Err(error(&format!("{} requires a buffer of at least {} bytes for {} {} bytes at offset {} (actual buffer size is {})",
            who, size.saturating_add(from), what, size, from, len)));
    }
    Ok(from)
}

pub fn struct_unpack_from(format: &V, data: &V, offset: i64) -> R<V> {
    let f = format_of(format)?;
    with_bytes(data, |bytes| {
        let from = place(offset, f.size, bytes.len(), false)?;
        Ok(read_all(&f, &bytes[from..from + f.size]))
    })
}

pub fn struct_unpack_all(format: &V, data: &V) -> R<V> {
    let f = format_of(format)?;
    if f.size == 0 {
        return Err(error("cannot iteratively unpack with a struct of length 0"));
    }
    with_bytes(data, |bytes| {
        if bytes.len() % f.size != 0 {
            return Err(error(&format!("iterative unpacking requires a buffer of a multiple of {} bytes", f.size)));
        }
        Ok(V::List(List::of(bytes.chunks(f.size).map(|part| read_all(&f, part)).collect())))
    })
}

// Writing

// The bits of an int that fits into `size` bytes
#[inline]
pub(crate) fn int_bits(v: &V, code: u8, size: usize) -> R<u64> {
    if let V::Int(i) = v {
        let fits = match code {
            b'b' => *i == *i as i8 as i64,
            b'B' => *i == *i as u8 as i64,
            b'h' => *i == *i as i16 as i64,
            b'H' => *i == *i as u16 as i64,
            b'i' => *i == *i as i32 as i64,
            b'I' => *i == *i as u32 as i64,
            b'q' | b'n' => true,
            b'Q' | b'N' => *i >= 0,
            _ => false,
        };
        if fits {
            return Ok(*i as u64);
        }
    }
    other_bits(v, code, size)
}

fn other_bits(v: &V, code: u8, size: usize) -> R<u64> {
    let v = match v {
        V::Int(_) | V::Bool(_) | V::Big(_) => pos_v(v)?,
        _ => match plain(v) {
            own @ (V::Int(_) | V::Big(_)) => own,
            _ => match call_special(v, n::__index__, &[])? {
                Some(i) => i,
                None => return Err(error("required argument is not an integer")),
            },
        },
    };
    let bits = size as u32 * 8;
    if code == b'P' {
        return match &v {
            V::Int(i) => Ok(*i as u64),
            V::Big(b) if !b.is_negative() && b.bit_length() <= 64 => Ok(low_bits(b)),
            _ => Err(error("int too large to convert")),
        };
    }
    let signed = matches!(code, b'b' | b'h' | b'i' | b'l' | b'q' | b'n');
    if let V::Int(i) = v {
        let fits = if signed {
            bits == 64 || i >> (bits - 1) == 0 || i >> (bits - 1) == -1
        } else {
            i >= 0 && (bits == 64 || i >> bits == 0)
        };
        if fits {
            return Ok(i as u64);
        }
    }
    if let (V::Big(b), false, 64) = (&v, signed, bits) {
        if !b.is_negative() && b.bit_length() <= 64 {
            return Ok(low_bits(b));
        }
    }
    let gone = 64 - bits;
    Err(error(&if signed {
        format!("'{}' format requires {} <= number <= {}", code as char, i64::MIN >> gone, i64::MAX >> gone)
    } else {
        format!("'{}' format requires 0 <= number <= {}", code as char, u64::MAX >> gone)
    }))
}

fn low_bits(b: &Big) -> u64 {
    match b.bytes(8).first_chunk::<8>() {
        Some(part) => u64::from_le_bytes(*part),
        None => 0,
    }
}

fn float_arg(v: &V) -> R<f64> {
    if let V::Float(x) = v {
        return Ok(*x);
    }
    match to_float(v) {
        Err(e) if e.is(k::TYPE_ERROR) || e.is(k::OVERFLOW_ERROR) => Err(error("required argument is not a float")),
        other => other,
    }
}

fn too_large(code: char) -> Exc {
    raise(k::OVERFLOW_ERROR, &format!("float too large to pack with {} format", code))
}

fn put_bits(out: &mut [u8], at: usize, bits: u64, size: usize, big: bool) {
    let bytes = if big { (bits << (64 - 8 * size as u32)).to_be_bytes() } else { bits.to_le_bytes() };
    if let (Some(to), Some(from)) = (out.get_mut(at..at + size), bytes.get(..size)) {
        to.copy_from_slice(from);
    }
}

fn put_text(out: &mut [u8], at: usize, text: &[u8]) {
    if let Some(to) = out.get_mut(at..at + text.len()) {
        to.copy_from_slice(text);
    }
}

fn write_all(f: &Format, values: &[V], who: &str) -> R<Vec<u8>> {
    if values.len() != f.values {
        return Err(error(&format!("{} expected {} items for packing (got {})", who, f.values, values.len())));
    }
    let mut out = Vec::new();
    if out.try_reserve_exact(f.size).is_err() {
        return Err(raise(k::MEMORY_ERROR, ""));
    }
    out.resize(f.size, 0u8);
    let mut next = 0;
    for item in f.items.iter() {
        let mut at = item.at;
        for v in values[next..next + item.count].iter() {
            match item.code {
                b's' | b'p' => {
                    let text = match plain(v) {
                        V::Bytes(b) => b.to_vec(),
                        V::ByteArray(b) => b.borrow().clone(),
                        _ => return Err(error(&format!("argument for '{}' must be a bytes object", item.code as char))),
                    };
                    let room = if item.code == b's' { item.size } else { item.size.saturating_sub(1) };
                    let len = if text.len() < room { text.len() } else { room };
                    if item.code == b's' {
                        put_text(&mut out, at, &text[..len]);
                    } else if item.size > 0 {
                        put_text(&mut out, at + 1, &text[..len]);
                        out[at] = if len > 255 { 255 } else { len as u8 };
                    }
                }
                b'c' => match v {
                    V::Bytes(b) if b.len() == 1 => out[at] = b[0],
                    _ => return Err(error("char format requires a bytes object of length 1")),
                },
                b'?' => out[at] = truth(v)? as u8,
                b'd' => put_bits(&mut out, at, float_arg(v)?.to_bits(), 8, f.big),
                b'f' => {
                    let x = float_arg(v)?;
                    let short = x as f32;
                    if short.is_infinite() && x.is_finite() {
                        return Err(too_large('f'));
                    }
                    put_bits(&mut out, at, short.to_bits() as u64, 4, f.big);
                }
                b'e' => match to_half(float_arg(v)?) {
                    Some(bits) => put_bits(&mut out, at, bits as u64, 2, f.big),
                    None => return Err(too_large('e')),
                },
                code => put_bits(&mut out, at, int_bits(v, code, item.size)?, item.size, f.big),
            }
            at += item.size;
        }
        next += item.count;
    }
    Ok(out)
}

fn values_of(values: &V) -> R<Rc<[V]>> {
    match values {
        V::Tuple(items) => Ok(items.clone()),
        _ => Ok(Rc::from(collect(values)?)),
    }
}

pub fn struct_pack(format: &V, values: &V) -> R<V> {
    let f = format_of(format)?;
    Ok(V::Bytes(Rc::new(write_all(&f, &values_of(values)?, "pack")?)))
}

pub fn struct_pack_into(format: &V, buffer: &V, offset: i64, values: &V) -> R<()> {
    let f = format_of(format)?;
    let values = values_of(values)?;
    if values.len() != f.values {
        return Err(error(&format!("pack_into expected {} items for packing (got {})", f.values, values.len())));
    }
    let to = match plain(buffer) {
        V::ByteArray(b) => b,
        V::Obj(_) => {
            // An array or a memoryview takes all of its bytes again.
            let len = match buffer_size(buffer)? {
                Some(len) => len as usize,
                None => return Err(type_error("argument must be read-write bytes-like object, not memoryview")),
            };
            let from = place(offset, f.size, len, true)?;
            let bytes = write_all(&f, &values, "pack_into")?;
            let mut all = bytes_of(buffer)?;
            put_text(&mut all, from, &bytes);
            return fill_buffer(buffer, &all);
        }
        _ => return Err(type_error(&format!("argument must be read-write bytes-like object, not {}", type_name(buffer)))),
    };
    let len = to.borrow().len();
    place(offset, f.size, len, true)?;
    let bytes = write_all(&f, &values, "pack_into")?;
    // Reading the values may have changed the buffer.
    let mut to = to.borrow_mut();
    let from = place(offset, f.size, to.len(), true)?;
    put_text(&mut to, from, &bytes);
    Ok(())
}
