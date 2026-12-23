// Strings. A short string is kept in place, and a longer one is shared.

use crate::*;
use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

pub struct Text {
    chars: String,
    ascii: bool,
    // Made when somebody asks for a place in a text that is not ASCII
    marks: RefCell<Option<Box<Marks>>>,
}

struct Marks {
    // How many characters the text has, and where every 64th of them starts
    len: usize,
    places: Vec<usize>,
}

const MARK: usize = 64;

impl Text {
    fn new(chars: String, ascii: bool) -> Text {
        Text { chars, ascii, marks: RefCell::new(None) }
    }

    fn with_marks<T>(&self, f: impl FnOnce(&Marks) -> T) -> T {
        if let Some(marks) = &*self.marks.borrow() {
            return f(marks);
        }
        let mut places = Vec::with_capacity(self.chars.len() / MARK + 1);
        let mut len = 0;
        for (at, _) in self.chars.char_indices() {
            if len % MARK == 0 {
                places.push(at);
            }
            len += 1;
        }
        if places.is_empty() {
            places.push(0);
        }
        let marks = Box::new(Marks { len, places });
        let out = f(&marks);
        *self.marks.borrow_mut() = Some(marks);
        out
    }
}

#[derive(Clone)]
pub enum Str {
    Short(u8, [u8; SHORT]),
    Long(Rc<Text>),
}

const SHORT: usize = 22;

// Text that is put together from ASCII or other UTF-8 parts, and that needs no memory of its own while it is short
pub struct Builder {
    bytes: [u8; SHORT],
    len: usize,
    long: Vec<u8>,
}

impl Builder {
    #[inline]
    pub fn new() -> Builder {
        Builder { bytes: [0; SHORT], len: 0, long: Vec::new() }
    }

    #[inline]
    pub fn add(&mut self, part: &[u8]) {
        let end = self.len + part.len();
        if end > SHORT {
            return self.add_long(part);
        }
        self.bytes[self.len..end].copy_from_slice(part);
        self.len = end;
    }

    // From the first part on that doesn't fit, `len` is over the limit.
    #[inline(never)]
    fn add_long(&mut self, part: &[u8]) {
        if self.len <= SHORT {
            self.long.reserve(2 * SHORT + part.len());
            self.long.extend_from_slice(&self.bytes[..self.len]);
            self.len = SHORT + 1;
        }
        self.long.extend_from_slice(part);
    }

    // With room for that many bytes
    pub fn sized(size: usize) -> Builder {
        match size <= SHORT {
            true => Builder::new(),
            false => Builder { bytes: [0; SHORT], len: SHORT + 1, long: Vec::with_capacity(size) },
        }
    }

    #[inline]
    pub fn push_str(&mut self, part: &str) {
        self.add(part.as_bytes());
    }

    // str(v)
    pub fn show(&mut self, v: &V) -> R<()> {
        match v {
            V::Str(s) => self.add(s.as_bytes()),
            V::Int(i) => self.add(int_text(*i).as_bytes()),
            _ => {
                let mut text = String::new();
                show_v(v, &mut text)?;
                self.add(text.as_bytes());
            }
        }
        Ok(())
    }

    // The same for a value of a known type
    pub fn show_typed<T: Value>(&mut self, v: &T) -> R<()> {
        let mut text = String::new();
        v.show(&mut text)?;
        self.add(text.as_bytes());
        Ok(())
    }

    pub fn fill(&mut self, c: char, count: usize) {
        let mut code = [0; 4];
        let part = c.encode_utf8(&mut code).as_bytes();
        for _ in 0..count {
            self.add(part);
        }
    }

    #[inline]
    pub fn end(self) -> Str {
        if self.len <= SHORT {
            return Str::Short(self.len as u8, self.bytes);
        }
        match String::from_utf8(self.long) {
            Ok(s) => Str::from(s),
            Err(_) => Str::new(""),
        }
    }
}

pub fn first_char(s: &str) -> char {
    match s.chars().next() {
        Some(c) => c,
        None => ' ',
    }
}

pub fn is_space(c: char) -> bool {
    c.is_whitespace() || (c >= '\u{1c}' && c <= '\u{1f}')
}

// The digits of an int, which always fit in a short string.
pub fn int_text(v: i64) -> Str {
    let mut digits = [0u8; SHORT];
    let mut n = 0;
    let mut rest = v.unsigned_abs();
    loop {
        digits[n] = b'0' + (rest % 10) as u8;
        n += 1;
        rest /= 10;
        if rest == 0 || n + 1 >= SHORT {
            break;
        }
    }
    let mut out = [0u8; SHORT];
    let mut at = 0;
    if v < 0 {
        out[0] = b'-';
        at = 1;
    }
    while n > 0 && at < SHORT {
        n -= 1;
        out[at] = digits[n];
        at += 1;
    }
    Str::Short(at as u8, out)
}

impl Str {
    pub fn new(s: &str) -> Str {
        match Str::short(s.as_bytes()) {
            Some(short) => short,
            None => Str::Long(Rc::new(Text::new(s.to_string(), s.is_ascii()))),
        }
    }

    pub fn from(chars: String) -> Str {
        match Str::short(chars.as_bytes()) {
            Some(short) => short,
            None => {
                let ascii = chars.is_ascii();
                Str::Long(Rc::new(Text::new(chars, ascii)))
            }
        }
    }

    #[inline]
    fn short(bytes: &[u8]) -> Option<Str> {
        if bytes.len() > SHORT {
            return None;
        }
        let mut out = [0u8; SHORT];
        let mut i = 0;
        while i < bytes.len() {
            out[i] = bytes[i];
            i += 1;
        }
        Some(Str::Short(bytes.len() as u8, out))
    }

    // A part of a longer text. For a short one, bytes after it may come along, which don't count.
    #[inline]
    pub fn part(text: &str, from: usize, to: usize) -> Str {
        if from <= to && to - from <= SHORT {
            if let Some(rest) = text.as_bytes().get(from..) {
                if let Some(bytes) = rest.first_chunk::<SHORT>() {
                    return Str::Short((to - from) as u8, *bytes);
                }
            }
        }
        match text.get(from..to) {
            Some(part) => Str::new(part),
            None => Str::new(""),
        }
    }

    #[inline]
    pub fn of_byte(b: u8) -> Str {
        let mut out = [0u8; SHORT];
        out[0] = b;
        Str::Short(1, out)
    }

    #[inline]
    pub fn of_char(c: char) -> Str {
        if (c as u32) < 128 {
            return Str::of_byte(c as u8);
        }
        let mut chars = String::new();
        chars.push(c);
        Str::from(chars)
    }

    #[inline]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Str::Short(n, bytes) => &bytes[..*n as usize],
            Str::Long(text) => text.chars.as_bytes(),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Str::Short(_, _) => match std::str::from_utf8(self.as_bytes()) {
                Ok(s) => s,
                Err(_) => "",
            },
            Str::Long(text) => text.chars.as_str(),
        }
    }

    pub fn is_ascii(&self) -> bool {
        match self {
            Str::Short(_, _) => self.as_bytes().iter().all(|b| *b < 128),
            Str::Long(text) => text.ascii,
        }
    }

    #[inline]
    pub fn is(&self, other: &str) -> bool {
        self.as_bytes() == other.as_bytes()
    }

    #[inline]
    pub fn same(&self, other: &Str) -> bool {
        match (self, other) {
            (Str::Short(n, a), Str::Short(m, b)) => {
                if n != m {
                    return false;
                }
                // What is after the text doesn't count.
                let n = *n as usize;
                if n <= 8 {
                    return n == 0 || (eight(a, 0) ^ eight(b, 0)) << (64 - 8 * n) == 0;
                }
                eight(a, 0) == eight(b, 0) && eight(a, n - 8) == eight(b, n - 8) && (n <= 16 || eight(a, 8) == eight(b, 8))
            }
            _ => self.as_bytes() == other.as_bytes(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.as_bytes().is_empty()
    }

    pub fn len(&self) -> i64 {
        if self.is_ascii() {
            return self.as_bytes().len() as i64;
        }
        match self {
            Str::Long(text) => text.with_marks(|m| m.len as i64),
            _ => self.as_str().chars().count() as i64,
        }
    }

    pub fn get(&self, i: i64) -> R<Str> {
        if self.is_ascii() {
            let bytes = self.as_bytes();
            return match bytes.get(place(i, bytes.len())) {
                Some(b) => Ok(Str::of_byte(*b)),
                None => Err(raise(k::INDEX_ERROR, "string index out of range")),
            };
        }
        let i = if i < 0 { i + self.len() } else { i };
        let found = if i < 0 { None } else {
            match self.as_str().get(self.byte_at(i)..self.as_bytes().len()) {
                Some(rest) => rest.chars().next(),
                None => None,
            }
        };
        match found {
            Some(c) => Ok(Str::of_char(c)),
            None => Err(raise(k::INDEX_ERROR, "string index out of range")),
        }
    }

    pub fn slice(&self, from: Option<i64>, to: Option<i64>, step: i64) -> R<Str> {
        if step == 1 {
            let len = self.len();
            let a = clamp(from, 0, len);
            let b = clamp(to, len, len);
            if a >= b {
                return Ok(Str::new(""));
            }
            let (a, b) = if self.is_ascii() { (a as usize, b as usize) } else { (self.byte_at(a), self.byte_at(b)) };
            return Ok(match self.as_str().get(a..b) {
                Some(part) => Str::new(part),
                None => Str::new(""),
            });
        }
        let chars: Vec<char> = self.as_str().chars().collect();
        let mut out = String::new();
        for i in slice_places(chars.len(), from, to, step)? {
            out.push(chars[i]);
        }
        Ok(Str::from(out))
    }

    pub fn add(&self, other: &str) -> Str {
        let (a, b) = (self.as_bytes(), other.as_bytes());
        if a.len() + b.len() <= SHORT {
            let mut out = [0u8; SHORT];
            let mut i = 0;
            while i < a.len() {
                out[i] = a[i];
                i += 1;
            }
            let mut j = 0;
            while j < b.len() {
                out[i + j] = b[j];
                j += 1;
            }
            return Str::Short((i + j) as u8, out);
        }
        let mut out = String::with_capacity(a.len() + b.len());
        out.push_str(self.as_str());
        out.push_str(other);
        let ascii = self.is_ascii() && other.is_ascii();
        Str::Long(Rc::new(Text::new(out, ascii)))
    }

    // `+=`, which writes in place when nothing else has the string
    pub fn push(&mut self, other: &str) {
        if let Str::Long(text) = self {
            if let Some(text) = Rc::get_mut(text) {
                text.chars.push_str(other);
                text.ascii = text.ascii && other.is_ascii();
                *text.marks.borrow_mut() = None;
                return;
            }
        }
        let next = self.add(other);
        *self = next;
    }

    pub fn repeat(&self, n: i64) -> R<Str> {
        if n > 0 && self.as_bytes().len() as i128 * n as i128 > 1 << 36 {
            return Err(raise(k::MEMORY_ERROR, ""));
        }
        let mut out = String::new();
        let mut i = 0;
        while i < n {
            out.push_str(self.as_str());
            i += 1;
        }
        Ok(Str::from(out))
    }

    pub fn contains(&self, part: &Str) -> bool {
        self.as_str().contains(part.as_str())
    }

    pub fn iter(&self) -> Chars {
        Chars { text: self.clone(), at: 0 }
    }

    pub fn upper(&self) -> Str {
        Str::from(self.as_str().to_uppercase())
    }

    pub fn lower(&self) -> Str {
        Str::from(self.as_str().to_lowercase())
    }

    pub fn casefold(&self) -> Str {
        if self.is_ascii() {
            return self.lower();
        }
        let mut out = String::new();
        for c in self.as_str().chars() {
            match c {
                // Without a capital that it stands for, or folded to the capital
                'ı' | '\u{13a0}'..='\u{13f5}' => out.push(c),
                '\u{13f8}'..='\u{13fd}' | '\u{ab70}'..='\u{abbf}' => out.extend(c.to_uppercase()),
                _ => for low in c.to_lowercase() {
                    for up in low.to_uppercase() {
                        out.extend(up.to_lowercase());
                    }
                },
            }
        }
        Str::from(out)
    }

    pub fn swapcase(&self) -> Str {
        let mut out = String::new();
        for (i, c) in self.as_str().char_indices() {
            if c.is_uppercase() {
                lower_into(self.as_str(), i, c, &mut out);
            } else if c.is_lowercase() {
                out.extend(c.to_uppercase());
            } else {
                out.push(c);
            }
        }
        Str::from(out)
    }

    pub fn capitalize(&self) -> Str {
        let mut out = String::new();
        for (i, c) in self.as_str().char_indices() {
            if i == 0 {
                title_into(c, &mut out);
            } else {
                lower_into(self.as_str(), i, c, &mut out);
            }
        }
        Str::from(out)
    }

    pub fn title(&self) -> Str {
        let mut out = String::new();
        let mut inside = false;
        for (i, c) in self.as_str().char_indices() {
            if inside {
                lower_into(self.as_str(), i, c, &mut out);
            } else {
                title_into(c, &mut out);
            }
            inside = is_cased(c);
        }
        Str::from(out)
    }

    // The part that the optional start and end of find() and the like leave, with its start in bytes
    fn window(&self, from: Option<i64>, to: Option<i64>) -> Option<(usize, &str)> {
        let text = self.as_str();
        if from.is_none() && to.is_none() {
            return Some((0, text));
        }
        let len = self.len();
        let a = clamp(from, 0, i64::MAX);
        let b = clamp(to, len, len);
        let a = if let Some(i) = from { if i < 0 { clamp(from, 0, len) } else { a } } else { 0 };
        if a > len || a > b {
            return None;
        }
        let (a, b) = if self.is_ascii() { (a as usize, b as usize) } else { (self.byte_at(a), self.byte_at(b)) };
        match text.get(a..b) {
            Some(part) => Some((a, part)),
            None => None,
        }
    }

    // Where a character starts, or the end for one past the last
    fn byte_at(&self, at: i64) -> usize {
        let mut at = at as usize;
        let mut n = 0;
        if let Str::Long(text) = self {
            n = text.with_marks(|m| match m.places.get(at / MARK) {
                Some(place) if at < m.len => {
                    let i = at / MARK;
                    at %= MARK;
                    let (bytes, chars) = match m.places.get(i + 1) {
                        Some(next) => (*next - *place, MARK),
                        None => (text.chars.len() - *place, m.len - i * MARK),
                    };
                    if bytes == chars {
                        // Only ASCII from here to the next mark
                        let n = *place + at;
                        at = 0;
                        return n;
                    }
                    *place
                }
                _ => {
                    at = 0;
                    text.chars.len()
                }
            });
        }
        let rest = match self.as_str().get(n..self.as_bytes().len()) {
            Some(rest) => rest,
            None => "",
        };
        for c in rest.chars().take(at) {
            n += c.len_utf8();
        }
        n
    }

    // How many characters come before a byte
    fn char_at(&self, at: usize) -> i64 {
        if self.is_ascii() {
            return at as i64;
        }
        let (known, from) = match self {
            Str::Long(text) => text.with_marks(|m| {
                let i = m.places.partition_point(|p| *p <= at).max(1) - 1;
                (i * MARK, m.places[i])
            }),
            _ => (0, 0),
        };
        match self.as_str().get(from..at) {
            Some(before) => (known + before.chars().count()) as i64,
            None => 0,
        }
    }

    pub fn starts(&self, part: &Str, from: Option<i64>, to: Option<i64>) -> bool {
        match self.window(from, to) {
            Some((_, text)) => text.starts_with(part.as_str()),
            None => false,
        }
    }

    pub fn ends(&self, part: &Str, from: Option<i64>, to: Option<i64>) -> bool {
        match self.window(from, to) {
            Some((_, text)) => text.ends_with(part.as_str()),
            None => false,
        }
    }

    pub fn find(&self, part: &Str, from: Option<i64>, to: Option<i64>) -> i64 {
        match self.window(from, to) {
            Some((start, text)) => match text.find(part.as_str()) {
                Some(at) => self.char_at(start + at),
                None => -1,
            },
            None => -1,
        }
    }

    pub fn rfind(&self, part: &Str, from: Option<i64>, to: Option<i64>) -> i64 {
        match self.window(from, to) {
            Some((start, text)) => match text.rfind(part.as_str()) {
                Some(at) => self.char_at(start + at),
                None => -1,
            },
            None => -1,
        }
    }

    pub fn index(&self, part: &Str, from: Option<i64>, to: Option<i64>) -> R<i64> {
        found(self.find(part, from, to))
    }

    pub fn rindex(&self, part: &Str, from: Option<i64>, to: Option<i64>) -> R<i64> {
        found(self.rfind(part, from, to))
    }

    pub fn count(&self, part: &Str, from: Option<i64>, to: Option<i64>) -> i64 {
        match self.window(from, to) {
            Some((_, text)) => {
                if part.is_empty() {
                    return text.chars().count() as i64 + 1;
                }
                text.matches(part.as_str()).count() as i64
            }
            None => 0,
        }
    }

    pub fn replace(&self, old: &Str, new: &Str, count: i64) -> Str {
        if count < 0 {
            return Str::from(self.as_str().replace(old.as_str(), new.as_str()));
        }
        Str::from(self.as_str().replacen(old.as_str(), new.as_str(), count as usize))
    }

    pub fn strip(&self, set: Option<&Str>, left: bool, right: bool) -> Str {
        let text = self.as_str();
        let drops = |c: char| match set {
            Some(set) => set.as_str().chars().any(|x| x == c),
            None => is_space(c),
        };
        let mut a = 0;
        let mut b = text.len();
        if left {
            for c in text.chars() {
                if !drops(c) {
                    break;
                }
                a += c.len_utf8();
            }
        }
        if right && a < b {
            for c in text.chars().rev() {
                if !drops(c) || b <= a {
                    break;
                }
                b -= c.len_utf8();
            }
        }
        if a == 0 && b == text.len() {
            return self.clone();
        }
        match text.get(a..b) {
            Some(part) => Str::new(part),
            None => Str::new(""),
        }
    }

    pub fn split(&self, sep: Option<&Str>, max: i64) -> R<List<Str>> {
        let max = if max < 0 { i64::MAX } else { max };
        let mut out = Vec::new();
        let text = self.as_str();
        match sep {
            Some(sep) => {
                if sep.is_empty() {
                    return Err(value_error("empty separator"));
                }
                if max == i64::MAX {
                    for part in text.split(sep.as_str()) {
                        out.push(Str::new(part));
                    }
                } else {
                    for part in text.splitn(max as usize + 1, sep.as_str()) {
                        out.push(Str::new(part));
                    }
                }
            }
            None => {
                let mut rest = text;
                loop {
                    rest = rest.trim_start_matches(is_space);
                    if rest.is_empty() {
                        break;
                    }
                    if out.len() as i64 >= max {
                        out.push(Str::new(rest));
                        break;
                    }
                    let end = match rest.find(is_space) {
                        Some(at) => at,
                        None => rest.len(),
                    };
                    match (rest.get(0..end), rest.get(end..rest.len())) {
                        (Some(part), Some(more)) => {
                            out.push(Str::new(part));
                            rest = more;
                        }
                        _ => break,
                    }
                }
            }
        }
        Ok(List::of(out))
    }

    pub fn rsplit(&self, sep: Option<&Str>, max: i64) -> R<List<Str>> {
        if max < 0 {
            return self.split(sep, max);
        }
        let mut out = Vec::new();
        let text = self.as_str();
        match sep {
            Some(sep) => {
                if sep.is_empty() {
                    return Err(value_error("empty separator"));
                }
                for part in text.rsplitn(max as usize + 1, sep.as_str()) {
                    out.push(Str::new(part));
                }
            }
            None => {
                let mut rest = text;
                loop {
                    rest = rest.trim_end_matches(is_space);
                    if rest.is_empty() {
                        break;
                    }
                    if out.len() as i64 >= max {
                        out.push(Str::new(rest));
                        break;
                    }
                    let start = match rest.char_indices().rev().find(|(_, c)| is_space(*c)) {
                        Some((at, c)) => at + c.len_utf8(),
                        None => 0,
                    };
                    match (rest.get(start..rest.len()), rest.get(0..start)) {
                        (Some(part), Some(more)) => {
                            out.push(Str::new(part));
                            rest = more;
                        }
                        _ => break,
                    }
                }
            }
        }
        out.reverse();
        Ok(List::of(out))
    }

    pub fn splitlines(&self, keep: bool) -> List<Str> {
        let mut out = Vec::new();
        let mut line = String::new();
        let mut chars = self.as_str().chars().peekable();
        while let Some(c) = chars.next() {
            let ends = matches!(c, '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}');
            if !ends {
                line.push(c);
                continue;
            }
            if keep {
                line.push(c);
            }
            if c == '\r' && chars.peek() == Some(&'\n') {
                chars.next();
                if keep {
                    line.push('\n');
                }
            }
            out.push(Str::new(&line));
            line.clear();
        }
        if !line.is_empty() {
            out.push(Str::from(line));
        }
        List::of(out)
    }

    pub fn partition(&self, sep: &Str, last: bool) -> R<(Str, Str, Str)> {
        if sep.is_empty() {
            return Err(value_error("empty separator"));
        }
        let text = self.as_str();
        let at = if last { text.rfind(sep.as_str()) } else { text.find(sep.as_str()) };
        if let Some(at) = at {
            if let (Some(a), Some(b)) = (text.get(0..at), text.get(at + sep.as_bytes().len()..text.len())) {
                return Ok((Str::new(a), sep.clone(), Str::new(b)));
            }
        }
        let none = Str::new("");
        Ok(if last { (none.clone(), none, self.clone()) } else { (self.clone(), none.clone(), none) })
    }

    pub fn removeprefix(&self, part: &Str) -> Str {
        match self.as_str().strip_prefix(part.as_str()) {
            Some(rest) => Str::new(rest),
            None => self.clone(),
        }
    }

    pub fn removesuffix(&self, part: &Str) -> Str {
        match self.as_str().strip_suffix(part.as_str()) {
            Some(rest) => Str::new(rest),
            None => self.clone(),
        }
    }

    pub fn expandtabs(&self, size: i64) -> Str {
        let mut out = String::new();
        let mut column = 0;
        for c in self.as_str().chars() {
            if c == '\t' {
                if size > 0 {
                    let n = size - column % size;
                    fill_with(&mut out, ' ', n);
                    column += n;
                }
            } else {
                out.push(c);
                column = if c == '\n' || c == '\r' { 0 } else { column + 1 };
            }
        }
        Str::from(out)
    }

    // isdigit() and the like
    pub fn all_are(&self, class: fn(char) -> bool) -> bool {
        !self.is_empty() && self.as_str().chars().all(|c| class(c))
    }

    pub fn is_case(&self, upper: bool) -> bool {
        let mut cased = false;
        for c in self.as_str().chars() {
            if c.is_uppercase() || c.is_lowercase() {
                if c.is_uppercase() != upper {
                    return false;
                }
                cased = true;
            }
        }
        cased
    }

    pub fn istitle(&self) -> bool {
        let mut any = false;
        let mut inside = false;
        for c in self.as_str().chars() {
            if c.is_uppercase() || is_title(c) {
                if inside {
                    return false;
                }
                inside = true;
                any = true;
            } else if c.is_lowercase() {
                if !inside {
                    return false;
                }
                any = true;
            } else {
                inside = false;
            }
        }
        any
    }

    pub fn isidentifier(&self) -> bool {
        let mut first = true;
        for c in self.as_str().chars() {
            if !(c == '_' || c.is_alphabetic() || (!first && crate::marks::in_name(c))) {
                return false;
            }
            first = false;
        }
        !first
    }

    // ljust(), rjust() and center(); `align` is `<`, `>` or `^`.
    pub fn pad(&self, width: i64, fill: Option<&Str>, align: char) -> R<Str> {
        let fill = match fill {
            Some(s) => {
                if s.len() != 1 {
                    return Err(type_error("The fill character must be exactly one character long"));
                }
                first_char(s.as_str())
            }
            None => ' ',
        };
        let len = self.len();
        if width <= len {
            return Ok(self.clone());
        }
        let room = width - len;
        let left = if align == '<' {
            0
        } else if align == '>' {
            room
        } else {
            room / 2 + (room & width & 1)
        };
        let mut out = String::new();
        fill_with(&mut out, fill, left);
        out.push_str(self.as_str());
        fill_with(&mut out, fill, room - left);
        Ok(Str::from(out))
    }

    pub fn zfill(&self, width: i64) -> Str {
        let room = width - self.len();
        let mut out = String::new();
        let mut rest = self.as_str().chars();
        let sign = first_char(self.as_str());
        if room > 0 && (sign == '-' || sign == '+') {
            out.push(sign);
            rest.next();
        }
        fill_with(&mut out, '0', room);
        for c in rest {
            out.push(c);
        }
        Str::from(out)
    }

    pub fn join(&self, parts: &Vec<Str>) -> Str {
        if parts.len() == 1 {
            return parts[0].clone();
        }
        let mut size = 0;
        for p in parts.iter() {
            size += p.as_bytes().len() + self.as_bytes().len();
        }
        let mut out = String::with_capacity(size);
        let mut first = true;
        for p in parts.iter() {
            if !first {
                out.push_str(self.as_str());
            }
            first = false;
            out.push_str(p.as_str());
        }
        Str::from(out)
    }

    pub fn to_int(&self) -> R<i64> {
        match parse_int(self, 10)? {
            V::Int(i) => Ok(i),
            _ => Err(too_big()),
        }
    }

    pub fn to_float(&self) -> R<f64> {
        let text = self.strip(None, true, true);
        let plain = text.as_str().replace('_', "");
        let good = !plain.is_empty()
            && plain.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
            || matches!(plain.to_lowercase().trim_start_matches(|c| c == '+' || c == '-'), "inf" | "infinity" | "nan");
        if good {
            if let Ok(v) = plain.parse::<f64>() {
                return Ok(v);
            }
        }
        Err(value_error(&format!("could not convert string to float: {}", repr(self)?.as_str())))
    }

    pub fn ord(&self) -> R<i64> {
        let mut chars = self.as_str().chars();
        if let Some(c) = chars.next() {
            if chars.next().is_none() {
                return Ok(code_of(c) as i64);
            }
        }
        Err(type_error(&format!("ord() expected a character, but string of length {} found", self.len())))
    }
}

fn found(at: i64) -> R<i64> {
    if at < 0 { Err(value_error("substring not found")) } else { Ok(at) }
}

// int(text, base)
pub fn parse_int(text: &Str, base: i64) -> R<V> {
    let bad = |text: &Str| -> R<V> {
        Err(value_error(&format!("invalid literal for int() with base {}: {}", base, repr(text)?.as_str())))
    };
    let whole = text.strip(None, true, true);
    let mut rest = whole.as_str();
    let mut negative = false;
    if let Some(r) = rest.strip_prefix('-') {
        negative = true;
        rest = r;
    } else if let Some(r) = rest.strip_prefix('+') {
        rest = r;
    }
    let mut radix = base;
    let mut prefixed = false;
    for (mark, value) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if base == value || base == 0 {
            if let Some(r) = rest.strip_prefix(mark) {
                rest = r;
                radix = value;
                prefixed = true;
                break;
            }
        }
    }
    if radix == 0 {
        radix = 10;
    }
    if radix < 2 || radix > 36 {
        return Err(value_error("int() base must be >= 2 and <= 36, or 0"));
    }
    let mut digits = String::new();
    let mut last = if prefixed { 'x' } else { '_' };
    for c in rest.chars() {
        if c == '_' {
            if last == '_' {
                return bad(text);
            }
        } else {
            digits.push(c);
        }
        last = c;
    }
    if last == '_' || digits.is_empty() {
        return bad(text);
    }
    if digits.len() <= 12 {
        let mut out = 0i64;
        for c in digits.chars() {
            match c.to_digit(radix as u32) {
                Some(d) => out = out * radix + d as i64,
                None => return bad(text),
            }
        }
        return Ok(V::Int(if negative { -out } else { out }));
    }
    match Big::parse(&digits, radix as u32) {
        Some(v) => Ok((if negative { v.neg() } else { v }).into_v()),
        None => bad(text),
    }
}

pub fn chr(code: i64) -> R<Str> {
    if code < 0 || code > 0x10ffff {
        return Err(value_error("chr() arg not in range(0x110000)"));
    }
    Ok(Str::of_char(char_of(code as u32)))
}

impl fmt::Display for Str {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

// Whether repr() writes a character as it is: the rest are controls, spaces and private ones.
pub fn is_printable(c: char) -> bool {
    let c = c as u32;
    if c < 0x7f {
        return c >= 32;
    }
    !(c <= 0xa0 || c == 0xad || (c >= 0x600 && c <= 0x605) || c == 0x61c || c == 0x6dd || c == 0x70f
        || c == 0x890 || c == 0x891 || c == 0x8e2 || c == 0x1680 || c == 0x180e || (c >= 0x2000 && c <= 0x200f)
        || (c >= 0x2028 && c <= 0x202f) || (c >= 0x205f && c <= 0x206f) || c == 0x3000 || (c >= 0xe000 && c <= 0xf8ff)
        || c == 0xfeff || (c >= 0xfff0 && c <= 0xfffb) || c == 0x110bd || c == 0x110cd || (c >= 0x13430 && c <= 0x1343f)
        || (c >= 0x1bca0 && c <= 0x1bca3) || (c >= 0x1d173 && c <= 0x1d17a) || (c >= 0xe0001 && c <= 0xe007f) || c >= 0xf0000)
}

// Text holds halves of surrogate pairs, U+D800 to U+DFFF, as the last 2048 characters there are: Rust has no others for them.
const HALVES: u32 = 0x10f800;

pub fn code_of(c: char) -> u32 {
    let code = c as u32;
    if code < HALVES { code } else { code - HALVES + 0xd800 }
}

// The character with a number that is less than 0x110000
pub fn char_of(code: u32) -> char {
    match char::from_u32(code) {
        Some(c) => c,
        None => match char::from_u32(code.wrapping_sub(0xd800).wrapping_add(HALVES)) {
            Some(c) => c,
            None => '\u{fffd}',
        },
    }
}

pub fn is_half(c: char) -> bool {
    c as u32 >= HALVES
}

pub fn has_halves(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.contains(&0xf4) && text.chars().any(is_half)
}

pub fn escaped(c: char) -> String {
    let code = code_of(c);
    if code < 0x100 {
        format!("\\x{:02x}", code)
    } else if code < 0x10000 {
        format!("\\u{:04x}", code)
    } else {
        format!("\\U{:08x}", code)
    }
}

pub fn write_repr(s: &str, ascii: bool, out: &mut String) {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    out.push(quote);
    for c in s.chars() {
        if c == '\\' {
            out.push_str("\\\\");
        } else if c == quote {
            out.push('\\');
            out.push(c);
        } else if c == '\n' {
            out.push_str("\\n");
        } else if c == '\t' {
            out.push_str("\\t");
        } else if c == '\r' {
            out.push_str("\\r");
        } else if !is_printable(c) || (ascii && (c as u32) > 126) {
            out.push_str(&escaped(c));
        } else {
            out.push(c);
        }
    }
    out.push(quote);
}

// ascii()
pub fn escape_text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if (c as u32) < 128 {
            out.push(c);
        } else {
            out.push_str(&escaped(c));
        }
    }
    out
}

impl Value for Str {
    fn to_v(&self) -> V {
        V::Str(self.clone())
    }
    #[inline]
    fn into_v(self) -> V {
        V::Str(self)
    }
    fn from_v(v: &V) -> R<Str> {
        match v {
            V::Str(s) => Ok(s.clone()),
            _ => Err(raise(k::SYSTEM_ERROR, &format!("the compiled program expected a str, not {}", type_name(v)))),
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        write_repr(self.as_str(), false, out);
        Ok(())
    }
    fn show(&self, out: &mut String) -> R<()> {
        out.push_str(self.as_str());
        Ok(())
    }
    #[inline]
    fn equal(&self, other: &Str) -> R<bool> {
        Ok(self.as_bytes() == other.as_bytes())
    }
    fn less(&self, other: &Str) -> R<bool> {
        Ok(str_order(self, other) < 0)
    }
    fn hash(&self) -> R<i64> {
        let h = hash_bytes(self.as_bytes()) as i64;
        Ok(if h == -1 { -2 } else { h })
    }
    // The same as that of an object whose __hash__ gives hash() of the str
    #[inline]
    fn slot_hash(&self) -> R<u64> {
        Ok(crate::value::mix(self.hash()? as u64))
    }
    fn truth(&self) -> R<bool> {
        Ok(!self.is_empty())
    }
    fn is_plain() -> bool {
        true
    }
}

pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let len = bytes.len();
    let mut h = 0xcbf2_9ce4_8422_2325 ^ len as u64;
    if len < 8 {
        let mut last = 0;
        let mut shift = 0;
        for b in bytes.iter() {
            last |= (*b as u64) << shift;
            shift += 8;
        }
        return mix(mix(h ^ last));
    }
    let mut at = 0;
    while at + 8 < len {
        h = mix(h ^ eight(bytes, at));
        at += 8;
    }
    // The last eight bytes, some of which may have been in the round before
    mix(mix(h ^ eight(bytes, len - 8)))
}

#[inline]
fn eight(bytes: &[u8], at: usize) -> u64 {
    match bytes[at..].first_chunk::<8>() {
        Some(part) => u64::from_le_bytes(*part),
        None => 0,
    }
}

// Below, at or above zero
pub fn str_order(a: &Str, b: &Str) -> i64 {
    bytes_order(a.as_bytes(), b.as_bytes())
}

pub fn bytes_order(a: &[u8], b: &[u8]) -> i64 {
    let mut i = 0;
    while i < a.len() && i < b.len() {
        if a[i] != b[i] {
            return if a[i] < b[i] { -1 } else { 1 };
        }
        i += 1;
    }
    a.len() as i64 - b.len() as i64
}

pub fn write_bytes_repr(bytes: &[u8], out: &mut String) {
    let quote = if bytes.contains(&b'\'') && !bytes.contains(&b'"') { b'"' } else { b'\'' };
    out.push('b');
    out.push(quote as char);
    for b in bytes.iter() {
        let b = *b;
        if b == b'\\' || b == quote {
            out.push('\\');
            out.push(b as char);
        } else if b == b'\n' {
            out.push_str("\\n");
        } else if b == b'\t' {
            out.push_str("\\t");
        } else if b == b'\r' {
            out.push_str("\\r");
        } else if b < 32 || b > 126 {
            out.push_str(&format!("\\x{:02x}", b));
        } else {
            out.push(b as char);
        }
    }
    out.push(quote as char);
}

// Places in a sequence

#[inline]
pub fn place(i: i64, len: usize) -> usize {
    (if i < 0 { i + len as i64 } else { i }) as usize
}

pub fn clamp(i: Option<i64>, default: i64, len: i64) -> i64 {
    match i {
        None => default,
        Some(i) => if i < 0 {
            if i < -len { 0 } else { i + len }
        } else if i > len {
            len
        } else {
            i
        },
    }
}

pub fn slice_places(len: usize, from: Option<i64>, to: Option<i64>, step: i64) -> R<Vec<usize>> {
    let (mut i, count) = slice_span(len, from, to, step)?;
    let mut out = Vec::with_capacity(count as usize);
    let mut n = 0;
    while n < count {
        out.push(i as usize);
        i = i.saturating_add(step);
        n += 1;
    }
    Ok(out)
}

// The first place of a slice, and how many it has
pub fn slice_span(len: usize, from: Option<i64>, to: Option<i64>, step: i64) -> R<(i64, i64)> {
    let len = len as i64;
    if step == 0 {
        return Err(value_error("slice step cannot be zero"));
    }
    if step > 0 {
        let a = clamp(from, 0, len);
        let b = clamp(to, len, len);
        return Ok((a, if a < b { (b - a - 1) / step + 1 } else { 0 }));
    }
    let back = |i: Option<i64>, default: i64| match i {
        None => default,
        Some(i) => if i < 0 {
            if i < -len { -1 } else { i + len }
        } else if i >= len {
            len - 1
        } else {
            i
        },
    };
    let a = back(from, len - 1);
    let b = back(to, -1);
    Ok((a, if a > b { if step == i64::MIN { 1 } else { (a - b - 1) / -step + 1 } } else { 0 }))
}

#[derive(Clone)]
pub struct Chars {
    text: Str,
    at: usize,
}

impl Steps for Chars {
    type Item = Str;
    fn step(&mut self) -> R<Option<Str>> {
        let b = match self.text.as_bytes().get(self.at) {
            Some(b) => *b,
            None => return Ok(None),
        };
        if b < 128 {
            self.at += 1;
            return Ok(Some(Str::of_byte(b)));
        }
        let text = self.text.as_str();
        if let Some(rest) = text.get(self.at..text.len()) {
            if let Some(c) = rest.chars().next() {
                self.at += c.len_utf8();
                return Ok(Some(Str::of_char(c)));
            }
        }
        Ok(None)
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
}

pub fn fill_with(out: &mut String, c: char, n: i64) {
    let mut i = 0;
    while i < n {
        out.push(c);
        i += 1;
    }
}

// Letters that are capitals only in their first part
fn is_title(c: char) -> bool {
    matches!(c, 'ǅ' | 'ǈ' | 'ǋ' | 'ǲ' | '\u{1f88}'..='\u{1f8f}' | '\u{1f98}'..='\u{1f9f}' | '\u{1fa8}'..='\u{1faf}' | '\u{1fbc}' | '\u{1fcc}' | '\u{1ffc}')
}

fn is_cased(c: char) -> bool {
    c.is_lowercase() || c.is_uppercase() || is_title(c)
}

// The character as the first of a title
fn title_into(c: char, out: &mut String) {
    if c.is_ascii() {
        out.push(c.to_ascii_uppercase());
        return;
    }
    let code = c as u32;
    match c {
        'Ǆ'..='ǆ' => out.push('ǅ'),
        'Ǉ'..='ǉ' => out.push('ǈ'),
        'Ǌ'..='ǌ' => out.push('ǋ'),
        'Ǳ'..='ǳ' => out.push('ǲ'),
        '\u{10d0}'..='\u{10ff}' => out.push(c),
        '\u{1f80}'..='\u{1faf}' => out.push(char::from_u32(code | 8).unwrap_or(c)),
        '\u{1fb3}' | '\u{1fbc}' => out.push('\u{1fbc}'),
        '\u{1fc3}' | '\u{1fcc}' => out.push('\u{1fcc}'),
        '\u{1ff3}' | '\u{1ffc}' => out.push('\u{1ffc}'),
        _ => {
            let mut first = true;
            for up in c.to_uppercase() {
                if first {
                    out.push(up);
                } else if up == '\u{399}' {
                    out.push('\u{345}');
                } else {
                    out.extend(up.to_lowercase());
                }
                first = c == 'ŉ' && first;
            }
        }
    }
}

// The character at `i` of the text in lower case: a sigma at the end of a word has a form of its own.
fn lower_into(text: &str, i: usize, c: char, out: &mut String) {
    if c != 'Σ' {
        out.extend(c.to_lowercase());
        return;
    }
    let skipped = |c: &char| !c.is_alphanumeric() && matches!(*c, '\'' | '.' | ':' | '^' | '`' | '\u{a8}' | '\u{ad}' | '\u{af}' | '\u{b4}' | '\u{b7}' | '\u{b8}'
        | '\u{300}'..='\u{36f}' | '\u{2018}' | '\u{2019}' | '\u{200b}'..='\u{200f}');
    let before = match text.get(..i) {
        Some(part) => part.chars().rev().find(|c| !skipped(c)),
        None => None,
    };
    let after = match text.get(i + 2..) {
        Some(part) => part.chars().find(|c| !skipped(c)),
        None => None,
    };
    out.push(if before.is_some_and(is_cased) && !after.is_some_and(is_cased) { 'ς' } else { 'σ' });
}
