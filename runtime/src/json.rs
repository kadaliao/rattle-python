// JSON: what json.loads() and json.dumps() do.

use crate::*;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;

thread_local! {
    // json.JSONDecodeError
    static ERROR: Cell<Option<&'static V>> = const { Cell::new(None) };
    // Room that the last call used, for the next one
    static ROOM: Cell<Option<&'static RefCell<Room>>> = const { Cell::new(None) };
    static SPARE: Cell<Option<&'static RefCell<Vec<u8>>>> = const { Cell::new(None) };
}

pub fn json_error_class(class: &V) {
    ERROR.with(|e| e.set(Some(Box::leak(Box::new(class.clone())))));
}

// Eight bytes at a time

const ONES: u64 = 0x0101_0101_0101_0101;
const HIGH: u64 = 0x8080_8080_8080_8080;

#[inline]
fn word_at(bytes: &[u8], at: usize) -> Option<u64> {
    match bytes.get(at..) {
        Some(rest) => match rest.first_chunk::<8>() {
            Some(part) => Some(u64::from_le_bytes(*part)),
            None => None,
        },
        None => None,
    }
}

// The high bit of each byte that is a quote, a backslash or a control character. Those above the
// first one may be wrong.
#[inline]
fn stops(w: u64) -> u64 {
    let quote = (w ^ (ONES * 0x22)).wrapping_sub(ONES);
    let back = (w ^ (ONES * 0x5c)).wrapping_sub(ONES);
    (w.wrapping_sub(ONES * 0x20) | quote | back) & !w & HIGH
}

// Reading

// The functions that the program gives to loads(), V::None for those that it doesn't
struct Hooks {
    object: V,
    pairs: V,
    float: V,
    int: V,
    constant: V,
}

struct Reader<'a> {
    text: &'a str,
    bytes: &'a [u8],
    at: usize,
    strict: bool,
    hooks: Option<Hooks>,
    room: Room,
}

struct Room {
    // The items of the lists and dicts that aren't complete yet. The first one stays.
    items: Vec<V>,
    pairs: Vec<(V, V)>,
    scratch: String,
}

impl Room {
    fn take() -> Room {
        let empty = Room { items: Vec::new(), pairs: Vec::new(), scratch: String::new() };
        let mut room = match ROOM.with(|r| r.get()) {
            Some(spare) => spare.replace(empty),
            None => empty,
        };
        room.items.push(V::None);
        room
    }

    fn give_back(mut self) {
        if self.items.capacity() > 1 << 16 || self.pairs.capacity() > 1 << 16 || self.scratch.capacity() > 1 << 20 {
            return;
        }
        self.items.clear();
        self.pairs.clear();
        ROOM.with(|r| match r.get() {
            Some(spare) => {
                spare.replace(self);
            }
            None => r.set(Some(Box::leak(Box::new(RefCell::new(self))))),
        });
    }
}

const TENS: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

fn hex_digit(b: u8) -> u32 {
    match b {
        b'0'..=b'9' => (b - b'0') as u32,
        b'a'..=b'f' => (b - b'a') as u32 + 10,
        b'A'..=b'F' => (b - b'A') as u32 + 10,
        _ => 1 << 16,
    }
}

// The value of four hexadecimal digits
#[inline]
fn hex4(bytes: &[u8], at: usize) -> Option<u32> {
    let four = bytes.get(at..)?.first_chunk::<4>()?;
    let out = hex_digit(four[0]) << 12 | hex_digit(four[1]) << 8 | hex_digit(four[2]) << 4 | hex_digit(four[3]);
    if out < 1 << 16 { Some(out) } else { None }
}

impl<'a> Reader<'a> {
    fn new(text: &'a str, at: usize, hooks: Option<Hooks>, strict: bool) -> Reader<'a> {
        Reader { text, bytes: text.as_bytes(), at, strict, hooks, room: Room::take() }
    }

    #[cold]
    #[inline(never)]
    fn fail<T>(&self, what: &str, at: usize) -> R<T> {
        Err(decode_error(what, self.text, at))
    }

    // The next byte that isn't a space, or 0 at the end
    #[inline]
    fn next(&mut self) -> u8 {
        loop {
            match self.bytes.get(self.at) {
                Some(b' ' | b'\n' | b'\t' | b'\r') => self.at += 1,
                Some(b) => return *b,
                None => return 0,
            }
        }
    }

    // Goes past a word, if it is there.
    fn take(&mut self, word: &str) -> bool {
        let found = self.bytes[self.at..].starts_with(word.as_bytes());
        if found {
            self.at += word.len();
        }
        found
    }

    fn value(&mut self) -> R<V> {
        let b = match self.bytes.get(self.at) {
            Some(b) => *b,
            None => return self.fail("Expecting value", self.at),
        };
        match b {
            b'"' => Ok(V::Str(self.string()?)),
            b'{' => self.object(),
            b'[' => self.array(),
            b'0'..=b'9' => self.number(),
            b't' if self.take("true") => Ok(V::Bool(true)),
            b'f' if self.take("false") => Ok(V::Bool(false)),
            b'n' if self.take("null") => Ok(V::None),
            b'N' if self.take("NaN") => self.constant("NaN", f64::NAN),
            b'I' if self.take("Infinity") => self.constant("Infinity", f64::INFINITY),
            b'-' if self.take("-Infinity") => self.constant("-Infinity", f64::NEG_INFINITY),
            b'-' => self.number(),
            _ => self.fail("Expecting value", self.at),
        }
    }

    fn constant(&mut self, name: &str, x: f64) -> R<V> {
        if let Some(h) = &self.hooks {
            if !matches!(h.constant, V::None) {
                return call(&h.constant, &[V::Str(Str::new(name))], &[]);
            }
        }
        Ok(V::Float(x))
    }

    fn array(&mut self) -> R<V> {
        if is_deep() {
            return Err(raise(k::RECURSION_ERROR, "maximum recursion depth exceeded while decoding a JSON array from a unicode string"));
        }
        self.at += 1;
        if self.next() == b']' {
            self.at += 1;
            return Ok(V::List(List::new()));
        }
        let start = self.room.items.len();
        loop {
            let v = self.value()?;
            self.room.items.push(v);
            match self.next() {
                b',' => {
                    let comma = self.at;
                    self.at += 1;
                    if self.next() == b']' {
                        return self.fail("Illegal trailing comma before end of array", comma);
                    }
                }
                b']' => break,
                _ => return self.fail("Expecting ',' delimiter", self.at),
            }
        }
        self.at += 1;
        Ok(V::List(List::of(self.room.items.split_off(start))))
    }

    fn object(&mut self) -> R<V> {
        if is_deep() {
            return Err(raise(k::RECURSION_ERROR, "maximum recursion depth exceeded while decoding a JSON object from a unicode string"));
        }
        self.at += 1;
        let start = self.room.pairs.len();
        let mut b = self.next();
        if b != b'}' {
            loop {
                if b != b'"' {
                    return self.fail("Expecting property name enclosed in double quotes", self.at);
                }
                let key = self.string()?;
                if self.next() != b':' {
                    return self.fail("Expecting ':' delimiter", self.at);
                }
                self.at += 1;
                self.next();
                let v = self.value()?;
                self.room.pairs.push((V::Str(key), v));
                match self.next() {
                    b',' => {
                        let comma = self.at;
                        self.at += 1;
                        b = self.next();
                        if b == b'}' {
                            return self.fail("Illegal trailing comma before end of object", comma);
                        }
                    }
                    b'}' => break,
                    _ => return self.fail("Expecting ',' delimiter", self.at),
                }
            }
        }
        self.at += 1;
        if let Some(h) = &self.hooks {
            if !matches!(h.pairs, V::None) {
                let items = self.room.pairs.split_off(start).into_iter().map(|(k, v)| tuple(vec![k, v])).collect();
                return call(&h.pairs, &[V::List(List::of(items))], &[]);
            }
        }
        let made = V::Dict(Dict::of_last(&mut self.room.pairs, start)?);
        if let Some(h) = &self.hooks {
            if !matches!(h.object, V::None) {
                return call(&h.object, &[made], &[]);
            }
        }
        Ok(made)
    }

    fn string(&mut self) -> R<Str> {
        self.at += 1;
        let start = self.at;
        let end = self.plain_end(start);
        if let Some(b'"') = self.bytes.get(end) {
            self.at = end + 1;
            return Ok(Str::part(self.text, start, end));
        }
        self.escaped(start, end)
    }

    // Where the next quote, backslash or control character is, or the end of the text
    #[inline]
    fn plain_end(&self, start: usize) -> usize {
        let mut at = start;
        if let Some(b'\\') = self.bytes.get(at) {
            return at;
        }
        while let Some(w) = word_at(self.bytes, at) {
            let found = stops(w);
            if found != 0 {
                return at + found.trailing_zeros() as usize / 8;
            }
            at += 8;
        }
        while let Some(b) = self.bytes.get(at) {
            if *b < 0x20 || *b == b'"' || *b == b'\\' {
                break;
            }
            at += 1;
        }
        at
    }

    // The rest of a string that has more than plain characters. Those from `from` to `at` are plain.
    #[inline(never)]
    fn escaped(&mut self, start: usize, at: usize) -> R<Str> {
        let mut out = std::mem::replace(&mut self.room.scratch, String::new());
        out.clear();
        let mut from = start;
        let mut at = at;
        loop {
            if let Some(part) = self.text.get(from..at) {
                out.push_str(part);
            }
            match self.bytes.get(at) {
                Some(b'"') => break,
                Some(b'\\') => {}
                Some(b) => {
                    if self.strict {
                        return self.fail("Invalid control character at", at);
                    }
                    out.push(*b as char);
                    from = at + 1;
                    at = self.plain_end(from);
                    continue;
                }
                None => return self.fail("Unterminated string starting at", start - 1),
            }
            let c = match self.bytes.get(at + 1) {
                Some(b'"') => '"',
                Some(b'\\') => '\\',
                Some(b'/') => '/',
                Some(b'b') => '\u{8}',
                Some(b'f') => '\u{c}',
                Some(b'n') => '\n',
                Some(b'r') => '\r',
                Some(b't') => '\t',
                Some(b'u') => {
                    let (c, next) = self.unicode(at)?;
                    out.push(c);
                    from = next;
                    at = self.plain_end(from);
                    continue;
                }
                Some(_) => return self.fail("Invalid \\escape", at),
                None => return self.fail("Unterminated string starting at", start - 1),
            };
            out.push(c);
            from = at + 2;
            at = self.plain_end(from);
        }
        self.at = at + 1;
        let made = Str::new(&out);
        self.room.scratch = out;
        Ok(made)
    }

    // The character of the \uXXXX at a place, and the place after it. Text can't have half of a
    // surrogate pair.
    fn unicode(&self, at: usize) -> R<(char, usize)> {
        let code = match hex4(self.bytes, at + 2) {
            Some(code) => code,
            None => return self.fail("Invalid \\uXXXX escape", at + 1),
        };
        if let Some(c) = char::from_u32(code) {
            return Ok((c, at + 6));
        }
        if code < 0xdc00 && self.bytes.get(at + 6..at + 8) == Some(b"\\u") {
            match hex4(self.bytes, at + 8) {
                Some(low) if low >= 0xdc00 && low < 0xe000 => {
                    if let Some(c) = char::from_u32(0x10000 + ((code - 0xd800) << 10) + (low - 0xdc00)) {
                        return Ok((c, at + 12));
                    }
                }
                Some(_) => {}
                None => return self.fail("Invalid \\uXXXX escape", at + 7),
            }
        }
        self.fail("Unsupported lone surrogate in \\uXXXX escape", at + 1)
    }

    fn digits(&self, from: usize) -> usize {
        let mut at = from;
        while let Some(b'0'..=b'9') = self.bytes.get(at) {
            at += 1;
        }
        at
    }

    fn number(&mut self) -> R<V> {
        let start = self.at;
        let negative = self.bytes.get(start) == Some(&b'-');
        let first = if negative { start + 1 } else { start };
        // The digits as a whole number, as long as it has at most 18 of them
        let mut whole = 0u64;
        let mut at = first;
        while let Some(b) = self.bytes.get(at) {
            let d = b.wrapping_sub(b'0');
            if d > 9 || (at == first + 1 && whole == 0) {
                break;
            }
            whole = whole.wrapping_mul(10).wrapping_add(d as u64);
            at += 1;
        }
        if at == first {
            return self.fail("Expecting value", start);
        }
        let mut count = at - first;
        let mut power = 0i64;
        let mut is_float = false;
        if let Some(b'.') = self.bytes.get(at) {
            let end = self.digits(at + 1);
            if end > at + 1 {
                is_float = true;
                for b in self.bytes[at + 1..end].iter() {
                    whole = whole.wrapping_mul(10).wrapping_add((*b - b'0') as u64);
                }
                count += end - at - 1;
                power = -((end - at - 1) as i64);
                at = end;
            }
        }
        if let Some(b'e' | b'E') = self.bytes.get(at) {
            let sign = self.bytes.get(at + 1);
            let from = if let Some(b'+' | b'-') = sign { at + 2 } else { at + 1 };
            let end = self.digits(from);
            if end > from {
                is_float = true;
                let mut e = 0i64;
                for b in self.bytes[from..end].iter() {
                    e = if e < 100_000 { e * 10 + (*b - b'0') as i64 } else { e };
                }
                power += if let Some(b'-') = sign { -e } else { e };
                at = end;
            }
        }
        self.at = at;
        let text = match self.text.get(start..at) {
            Some(text) => text,
            None => "",
        };
        if let Some(h) = &self.hooks {
            let hook = if is_float { &h.float } else { &h.int };
            if !matches!(hook, V::None) {
                return call(hook, &[V::Str(Str::new(text))], &[]);
            }
        }
        if !is_float {
            if count <= 18 {
                return Ok(V::Int(if negative { -(whole as i64) } else { whole as i64 }));
            }
            return match Big::parse(&text[first - start..], 10) {
                Some(v) => Ok((if negative { v.neg() } else { v }).into_v()),
                None => self.fail("Expecting value", start),
            };
        }
        // Both numbers are exact, so their quotient or product is rounded only once.
        if count <= 18 && whole <= 1 << 53 && power >= -22 && power <= 22 {
            let x = if power < 0 { whole as f64 / TENS[(-power) as usize] } else { whole as f64 * TENS[power as usize] };
            return Ok(V::Float(if negative { -x } else { x }));
        }
        match text.parse::<f64>() {
            Ok(x) => Ok(V::Float(x)),
            Err(_) => self.fail("Expecting value", start),
        }
    }
}

fn count_chars(bytes: &[u8]) -> i64 {
    bytes.iter().filter(|b| **b & 0xc0 != 0x80).count() as i64
}

#[cold]
#[inline(never)]
fn decode_error(what: &str, text: &str, at: usize) -> Exc {
    let bytes = text.as_bytes();
    let before = if at < bytes.len() { &bytes[..at] } else { bytes };
    decode_error_at(what, text, count_chars(before))
}

fn decode_error_at(what: &str, text: &str, place: i64) -> Exc {
    match ERROR.with(|e| e.get()) {
        Some(class) => match call(class, &[V::Str(Str::new(what)), V::Str(Str::new(text)), V::Int(place)], &[]) {
            Ok(e) => raise_value(&e),
            Err(e) => e,
        },
        None => value_error(what),
    }
}

fn utf32(bytes: &[u8], big: bool) -> R<Str> {
    let mut out = String::new();
    for part in bytes.chunks(4) {
        let mut code = 0u32;
        let mut i = 0;
        while i < part.len() {
            code = (code << 8) | part[if big { i } else { part.len() - 1 - i }] as u32;
            i += 1;
        }
        match char::from_u32(code) {
            Some(c) if part.len() == 4 => out.push(c),
            _ => return Err(raise(k::UNICODE_DECODE_ERROR, "'utf-32' codec can't decode the bytes")),
        }
    }
    Ok(Str::from(out))
}

// The text of a document in bytes, whose first ones show the encoding
fn text_of(bytes: &[u8]) -> R<Str> {
    let at = |i: usize| match bytes.get(i) {
        Some(b) => *b != 0,
        None => false,
    };
    if bytes.starts_with(&[0, 0, 0xfe, 0xff]) {
        return utf32(&bytes[4..], true);
    }
    if bytes.starts_with(&[0xff, 0xfe, 0, 0]) {
        return utf32(&bytes[4..], false);
    }
    if bytes.starts_with(&[0xfe, 0xff]) || bytes.starts_with(&[0xff, 0xfe]) {
        return decode(bytes, "utf-16", "strict");
    }
    if bytes.len() >= 4 {
        if !at(0) {
            return if at(1) { decode(bytes, "utf-16-be", "strict") } else { utf32(bytes, true) };
        }
        if !at(1) {
            return if at(2) || at(3) { decode(bytes, "utf-16-le", "strict") } else { utf32(bytes, false) };
        }
    } else if bytes.len() == 2 && !(at(0) && at(1)) {
        return decode(bytes, if at(0) { "utf-16-le" } else { "utf-16-be" }, "strict");
    }
    decode(bytes, "utf-8-sig", "strict")
}

// The document that loads() gets as a str, bytes or bytearray
fn document(v: &V) -> R<Str> {
    match plain(v) {
        V::Str(s) => {
            if s.as_bytes().starts_with(&[0xef, 0xbb, 0xbf]) {
                return Err(decode_error("Unexpected UTF-8 BOM (decode using utf-8-sig)", s.as_str(), 0));
            }
            Ok(s)
        }
        V::Bytes(b) => text_of(&b),
        V::ByteArray(b) => text_of(&b.borrow()),
        _ => Err(type_error(&format!("the JSON object must be str, bytes or bytearray, not {}", type_name(v)))),
    }
}

fn whole_document(mut r: Reader<'_>) -> R<V> {
    r.next();
    let mut v = r.value();
    r.next();
    if v.is_ok() && r.at < r.bytes.len() {
        v = r.fail("Extra data", r.at);
    }
    r.room.give_back();
    v
}

pub fn json_loads(text: &V) -> R<V> {
    if let V::Str(s) = text {
        if !s.as_bytes().starts_with(&[0xef]) {
            return whole_document(Reader::new(s.as_str(), 0, None, true));
        }
    }
    let text = document(text)?;
    whole_document(Reader::new(text.as_str(), 0, None, true))
}

// The hooks are a tuple: object_hook, object_pairs_hook, parse_float, parse_int and parse_constant.
fn hooks_of(v: &V) -> R<Option<Hooks>> {
    let h = unpack(v, 5)?;
    if h.iter().all(|x| matches!(x, V::None)) {
        return Ok(None);
    }
    Ok(Some(Hooks { object: h[0].clone(), pairs: h[1].clone(), float: h[2].clone(), int: h[3].clone(), constant: h[4].clone() }))
}

pub fn json_loads_with(text: &V, hooks: &V, strict: bool) -> R<V> {
    let text = document(text)?;
    whole_document(Reader::new(text.as_str(), 0, hooks_of(hooks)?, strict))
}

// JSONDecoder.raw_decode(): the value that starts at a place, and the place after it
pub fn json_scan(text: &Str, from: i64, hooks: &V, strict: bool) -> R<V> {
    if from < 0 {
        return Err(value_error("idx cannot be negative"));
    }
    let start = match text.as_str().char_indices().nth(from as usize) {
        Some((at, _)) => at,
        None if from > text.len() => return Err(decode_error_at("Expecting value", text.as_str(), from)),
        None => text.as_bytes().len(),
    };
    let mut r = Reader::new(text.as_str(), start, hooks_of(hooks)?, strict);
    let v = r.value()?;
    Ok(tuple(vec![v, V::Int(from + count_chars(&r.bytes[start..r.at]))]))
}

// Writing

// How many containers `Writer::enter` searches one by one
const OUTER: usize = 16;

// How deep an indented text may go, since its size grows with the square of that
const INDENTED: usize = 10_000;

struct Writer<'a> {
    out: Vec<u8>,
    item: Str,
    key: Str,
    indent: Option<Str>,
    // Whether nothing of these is special
    usual: bool,
    level: usize,
    skip: bool,
    ascii: bool,
    circular: bool,
    allow_nan: bool,
    sort: bool,
    default: &'a V,
    // Whether lists and dicts are borrowed while they are written, so that no code of the program may run
    lent: bool,
    again: bool,
    // The containers around the value: the outer ones in a list, and the others in a set too
    open: Vec<usize>,
    deep: HashSet<usize>,
}

const HEX: &[u8; 16] = b"0123456789abcdef";

// Marks the bytes that can't be written as they are, as `stops` does.
#[inline]
fn marked(w: u64, ascii: bool) -> u64 {
    if ascii { stops(w) | ((w ^ (ONES * 0x7f)).wrapping_sub(ONES) | w) & HIGH } else { stops(w) }
}

// Whether a string can't be written as it is
fn is_special(bytes: &[u8], ascii: bool) -> bool {
    let test = |w: u64| marked(w, ascii);
    let len = bytes.len();
    if len < 8 {
        return bytes.iter().any(|b| *b < 0x20 || *b == b'"' || *b == b'\\' || (ascii && *b > 0x7e));
    }
    let mut at = 0;
    while at + 8 < len {
        if let Some(w) = word_at(bytes, at) {
            if test(w) != 0 {
                return true;
            }
        }
        at += 8;
    }
    match word_at(bytes, len - 8) {
        Some(w) => test(w) != 0,
        None => true,
    }
}

fn push_unicode(out: &mut Vec<u8>, code: u32) {
    let hex = |by: u32| HEX[(code >> by) as usize & 15];
    out.extend_from_slice(&[b'\\', b'u', hex(12), hex(8), hex(4), hex(0)]);
}

#[inline(never)]
fn push_escaped(out: &mut Vec<u8>, s: &str, ascii: bool) {
    let bytes = s.as_bytes();
    let mut from = 0;
    for (at, c) in s.char_indices() {
        let code = c as u32;
        if code >= 0x20 && code != 0x22 && code != 0x5c && (code < 0x7f || !ascii) {
            continue;
        }
        out.extend_from_slice(&bytes[from..at]);
        from = at + c.len_utf8();
        match c {
            '"' => out.extend_from_slice(b"\\\""),
            '\\' => out.extend_from_slice(b"\\\\"),
            '\n' => out.extend_from_slice(b"\\n"),
            '\r' => out.extend_from_slice(b"\\r"),
            '\t' => out.extend_from_slice(b"\\t"),
            '\u{8}' => out.extend_from_slice(b"\\b"),
            '\u{c}' => out.extend_from_slice(b"\\f"),
            _ => {
                if code < 0x10000 {
                    push_unicode(out, code);
                } else {
                    push_unicode(out, 0xd800 + ((code - 0x10000) >> 10));
                    push_unicode(out, 0xdc00 + ((code - 0x10000) & 0x3ff));
                }
            }
        }
    }
    out.extend_from_slice(&bytes[from..]);
}

// The place of the first byte of a word that `stops` or the like marks, or 8
#[inline]
fn first_of(marks: u64) -> usize {
    marks.trailing_zeros() as usize / 8
}

// Whether a short string can't be written as it is
#[inline]
fn is_special_short(len: usize, bytes: &[u8; 22], ascii: bool) -> bool {
    let marks = |at: usize| match word_at(bytes, at) {
        Some(w) => marked(w, ascii),
        None => 0,
    };
    if len <= 8 {
        return first_of(marks(0)) < len;
    }
    if len <= 16 {
        return marks(0) != 0 || first_of(marks(8)) + 8 < len;
    }
    marks(0) != 0 || marks(8) != 0 || first_of(marks(14)) + 14 < len
}

fn push_text(out: &mut Vec<u8>, s: &Str, ascii: bool) {
    if let Str::Short(len, bytes) = s {
        let len = *len as usize;
        if len <= 22 && !is_special_short(len, bytes, ascii) {
            // Copying a fixed size is faster.
            let mut quoted = [b'"'; 24];
            quoted[1..23].copy_from_slice(bytes);
            quoted[len + 1] = b'"';
            let before = out.len();
            out.extend_from_slice(&quoted);
            out.truncate(before + len + 2);
            return;
        }
    }
    out.push(b'"');
    let bytes = s.as_bytes();
    if is_special(bytes, ascii) {
        push_escaped(out, s.as_str(), ascii);
    } else {
        out.extend_from_slice(bytes);
    }
    out.push(b'"');
}

impl<'a> Writer<'a> {
    fn value(&mut self, v: &V) -> R<()> {
        match v {
            V::Str(s) => push_text(&mut self.out, s, self.ascii),
            V::Int(i) => push_int(&mut self.out, *i),
            V::None => self.out.extend_from_slice(b"null"),
            V::Bool(b) => self.out.extend_from_slice(if *b { b"true" } else { b"false" }),
            V::Float(x) => self.float(*x)?,
            V::Big(b) => self.out.extend_from_slice(b.text(10).as_bytes()),
            V::Dict(d) => return self.dict(v, d),
            V::List(l) => return self.list(v, l),
            V::Tuple(items) => return self.items(v, identity(v), items),
            _ => return self.other(v),
        }
        Ok(())
    }

    fn float(&mut self, x: f64) -> R<()> {
        if is_finite(x) {
            push_float(&mut self.out, x);
            return Ok(());
        }
        self.out.extend_from_slice(self.odd_float(x)?.as_bytes());
        Ok(())
    }

    fn odd_float(&self, x: f64) -> R<&'static str> {
        if !self.allow_nan {
            return Err(value_error(&format!("Out of range float values are not JSON compliant: {}", float_text(x))));
        }
        Ok(if x != x { "NaN" } else if x > 0.0 { "Infinity" } else { "-Infinity" })
    }

    // Goes into an object, unless that is inside itself.
    fn enter(&mut self, address: usize) -> R<()> {
        if is_deep() || (self.indent.is_some() && self.open.len() >= INDENTED) {
            return Err(raise(k::RECURSION_ERROR, "maximum recursion depth exceeded while encoding a JSON object"));
        }
        if self.circular {
            let outer = &self.open[..self.open.len().min(OUTER)];
            if outer.contains(&address) || (self.open.len() > OUTER && self.deep.contains(&address)) {
                return Err(value_error("Circular reference detected"));
            }
            if self.open.len() >= OUTER {
                self.deep.insert(address);
            }
        }
        self.open.push(address);
        Ok(())
    }

    fn leave(&mut self) {
        if let Some(address) = self.open.pop() {
            if self.open.len() >= OUTER {
                self.deep.remove(&address);
            }
        }
    }

    // Before code of the program runs. While something is borrowed, the writer has to start again.
    fn free(&mut self) -> R<()> {
        if self.lent {
            self.again = true;
            return Err(raise(k::SYSTEM_ERROR, "the writer starts again"));
        }
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn note(&self, e: Exc, v: &V, what: &str) -> Exc {
        if self.again {
            return e;
        }
        let note = format!("when serializing {} {}", type_name(v), what);
        match call_method(n::add_note, &[e.value(), V::Str(Str::from(note))], &[]) {
            Ok(_) => e,
            Err(other) => other,
        }
    }

    fn new_line(&mut self, level: usize) {
        if let Some(by) = &self.indent {
            self.out.push(b'\n');
            for _ in 0..level {
                self.out.extend_from_slice(by.as_bytes());
            }
        }
    }

    // What comes before an item
    #[inline]
    fn separate(&mut self, first: bool) {
        if !first {
            if self.usual {
                self.out.extend_from_slice(b", ");
                return;
            }
            self.out.extend_from_slice(self.item.as_bytes());
        }
        if self.indent.is_some() {
            self.new_line(self.level);
        }
    }

    fn list(&mut self, v: &V, l: &List<V>) -> R<()> {
        if self.lent {
            return self.items(v, l.address(), &l.0.borrow());
        }
        let items = l.0.borrow().clone();
        self.items(v, l.address(), &items)
    }

    fn items(&mut self, v: &V, address: usize, items: &[V]) -> R<()> {
        if items.is_empty() {
            self.out.extend_from_slice(b"[]");
            return Ok(());
        }
        self.enter(address)?;
        self.level += 1;
        self.out.push(b'[');
        let mut i = 0;
        for x in items.iter() {
            self.separate(i == 0);
            if let Err(e) = self.value(x) {
                return Err(self.note(e, v, &format!("item {}", i)));
            }
            i += 1;
        }
        self.level -= 1;
        self.new_line(self.level);
        self.out.push(b']');
        self.leave();
        Ok(())
    }

    fn dict(&mut self, v: &V, d: &Dict<V, V>) -> R<()> {
        if d.is_empty() {
            self.out.extend_from_slice(b"{}");
            return Ok(());
        }
        self.enter(d.address())?;
        self.level += 1;
        self.out.push(b'{');
        let mut first = true;
        if self.lent && !self.sort {
            d.each(|k, x| self.pair(v, k, x, &mut first))?;
        } else {
            self.pairs(v, d.pairs(), &mut first)?;
        }
        self.end_dict(first);
        Ok(())
    }

    fn end_dict(&mut self, first: bool) {
        self.level -= 1;
        if !first {
            self.new_line(self.level);
        }
        self.out.push(b'}');
        self.leave();
    }

    fn pairs(&mut self, v: &V, mut pairs: Vec<(V, V)>, first: &mut bool) -> R<()> {
        if self.sort {
            if pairs.iter().all(|(k, _)| matches!(k, V::Str(_))) {
                pairs.sort_by(|a, b| match (&a.0, &b.0) {
                    (V::Str(a), V::Str(b)) => str_order(a, b).cmp(&0),
                    _ => std::cmp::Ordering::Equal,
                });
            } else {
                self.free()?;
                pairs = merge_sort(pairs, false)?;
            }
        }
        for (k, x) in pairs.iter() {
            self.pair(v, k, x, first)?;
        }
        Ok(())
    }

    #[inline]
    fn pair(&mut self, v: &V, k: &V, x: &V, first: &mut bool) -> R<()> {
        if let V::Str(s) = k {
            self.separate(*first);
            push_text(&mut self.out, s, self.ascii);
        } else {
            let s = match self.key_text(k)? {
                Some(s) => s,
                None => return Ok(()),
            };
            self.separate(*first);
            push_text(&mut self.out, &s, self.ascii);
        }
        *first = false;
        if self.usual {
            self.out.extend_from_slice(b": ");
        } else {
            self.out.extend_from_slice(self.key.as_bytes());
        }
        match self.value(x) {
            Ok(()) => Ok(()),
            Err(e) => Err(self.bad_pair(e, v, k)),
        }
    }

    #[cold]
    #[inline(never)]
    fn bad_pair(&self, e: Exc, v: &V, k: &V) -> Exc {
        if self.again {
            return e;
        }
        match repr(k) {
            Ok(shown) => self.note(e, v, &format!("item {}", shown.as_str())),
            Err(other) => other,
        }
    }

    // A key that isn't a str as text, or None to skip it
    fn key_text(&mut self, k: &V) -> R<Option<Str>> {
        Ok(Some(match k {
            V::Str(s) => s.clone(),
            V::Int(i) => int_text(*i),
            V::Big(b) => Str::from(b.text(10)),
            V::Bool(b) => Str::new(if *b { "true" } else { "false" }),
            V::None => Str::new("null"),
            V::Float(x) => if is_finite(*x) { Str::from(float_text(*x)) } else { Str::new(self.odd_float(*x)?) },
            V::Inst(i) => {
                // Its repr() may be needed.
                self.free()?;
                return match i.base() {
                    base @ (V::Str(_) | V::Int(_) | V::Big(_) | V::Float(_)) => self.key_text(&base),
                    _ => self.bad_key(k),
                };
            }
            _ => return self.bad_key(k),
        }))
    }

    fn bad_key(&self, k: &V) -> R<Option<Str>> {
        if self.skip {
            return Ok(None);
        }
        Err(type_error(&format!("keys must be str, int, float, bool or None, not {}", type_name(k))))
    }

    // Objects of classes that come from builtin ones, and everything else
    fn other(&mut self, v: &V) -> R<()> {
        if let V::Inst(i) = v {
            match i.base() {
                base @ (V::Str(_) | V::Int(_) | V::Big(_) | V::Float(_)) => return self.value(&base),
                V::Tuple(items) => return self.items(v, identity(v), &items),
                V::List(l) => return self.list(v, &l),
                V::Dict(d) => {
                    if has_own(v, n::items) {
                        return self.own_items(v, &d);
                    }
                    return self.dict(v, &d);
                }
                _ => {}
            }
        }
        if let V::None = self.default {
            return Err(type_error(&format!("Object of type {} is not JSON serializable", type_name(v))));
        }
        self.enter(identity(v))?;
        let made = call(self.default, &[v.clone()], &[])?;
        if let Err(e) = self.value(&made) {
            return Err(self.note(e, v, "object"));
        }
        self.leave();
        Ok(())
    }

    // A dict whose class has its own items()
    fn own_items(&mut self, v: &V, d: &Dict<V, V>) -> R<()> {
        self.free()?;
        if !truth(v)? {
            self.out.extend_from_slice(b"{}");
            return Ok(());
        }
        self.enter(d.address())?;
        self.level += 1;
        self.out.push(b'{');
        let mut pairs = Vec::new();
        for pair in collect(&call_method(n::items, &[v.clone()], &[])?)? {
            match &pair {
                V::Tuple(p) if p.len() == 2 => pairs.push((p[0].clone(), p[1].clone())),
                _ => return Err(value_error("items must return 2-tuples")),
            }
        }
        let mut first = true;
        self.pairs(v, pairs, &mut first)?;
        self.end_dict(first);
        Ok(())
    }
}

// Whether a class of the program defines a method that a builtin class has too
fn has_own(v: &V, name: u32) -> bool {
    match class_of(v).lookup(name) {
        Some(V::Func(f)) => !f.is_builtin(),
        Some(_) => true,
        None => false,
    }
}

fn separator(v: &V) -> R<Str> {
    match plain(v) {
        V::Str(s) => Ok(s),
        _ => Err(type_error(&format!("separators must be str, not {}", type_name(v)))),
    }
}

pub fn json_dumps(v: &V, skip: bool, ascii: bool, circular: bool, allow_nan: bool, sort: bool, indent: &V, separators: &V, default: &V) -> R<Str> {
    let indent = match plain(indent) {
        V::None => None,
        V::Str(s) => Some(s),
        n => Some(separator(&mul_v(&V::Str(Str::new(" ")), &n)?)?),
    };
    let (item, key) = match separators {
        V::None => (Str::new(if indent.is_some() { "," } else { ", " }), Str::new(": ")),
        _ => {
            let both = unpack(separators, 2)?;
            (separator(&both[0])?, separator(&both[1])?)
        }
    };
    let lent = matches!(default, V::None);
    let usual = indent.is_none() && item.is(", ") && key.is(": ");
    let out = SPARE.with(|s| match s.get() {
        Some(spare) => spare.replace(Vec::new()),
        None => Vec::new(),
    });
    let mut w = Writer {
        out, usual, item, key, indent, level: 0, skip, ascii, circular, allow_nan, sort, default, lent, again: false, open: Vec::new(), deep: HashSet::new(),
    };
    let mut done = w.value(v);
    if w.again {
        w.out.clear();
        w.open.clear();
        w.level = 0;
        w.lent = false;
        w.again = false;
        done = w.value(v);
    }
    let mut out = w.out;
    let made = match (done, std::str::from_utf8(&out)) {
        (Ok(()), Ok(text)) => Ok(Str::new(text)),
        (Err(e), _) => Err(e),
        _ => Err(value_error("the text isn't UTF-8")),
    };
    // Keeps the room for the next text, unless it is much.
    if out.capacity() <= 1 << 20 {
        out.clear();
        SPARE.with(|s| match s.get() {
            Some(spare) => {
                spare.replace(out);
            }
            None => s.set(Some(Box::leak(Box::new(RefCell::new(out))))),
        });
    }
    made
}

// json.encoder.encode_basestring_ascii() and encode_basestring()
pub fn json_quote(s: &Str, ascii: bool) -> Str {
    let mut out = Vec::new();
    push_text(&mut out, s, ascii);
    match String::from_utf8(out) {
        Ok(text) => Str::from(text),
        Err(_) => s.clone(),
    }
}
