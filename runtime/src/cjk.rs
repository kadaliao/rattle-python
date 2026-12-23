// The encodings of Chinese, Japanese and Korean text, whose characters take several bytes

use crate::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct Wide {
    pub name: &'static str,
    // For the pairs of a byte from 0x81 on and one from 0x40 to 0xfe, U+FFFD where there is no character
    cells: Vec<char>,
    // The bytes of the characters, in the order of these
    back: Vec<(char, u16)>,
    // For EUC-JP and ISO-2022-JP those of JIS X 0208, for GB18030 the characters that take four bytes
    more: Vec<char>,
    more_back: Vec<(char, u16)>,
}

const NONE: char = '\u{fffd}';
const WIDTH: usize = 191;
const CELLS: usize = 126 * WIDTH;
pub const ILLEGAL: &str = "illegal multibyte sequence";
pub const INCOMPLETE: &str = "incomplete multibyte sequence";

thread_local! {
    // Those that the program has used
    static LOADED: RefCell<Vec<Rc<Wide>>> = const { RefCell::new(Vec::new()) };
}

// The name of such an encoding, for one in small letters with "-" in it
pub fn wide_name(key: &str) -> Option<&'static str> {
    Some(match key {
        "gbk" | "936" | "cp936" | "ms936" | "windows-936" => "gbk",
        "gb2312" | "chinese" | "csiso58gb231280" | "euc-cn" | "euccn" | "eucgb2312-cn" | "gb2312-1980" | "gb2312-80" | "iso-ir-58" => "gb2312",
        "gb18030" | "gb18030-2000" => "gb18030",
        "big5" | "big5-tw" | "csbig5" => "big5",
        "cp950" | "950" | "ms950" => "cp950",
        "euc-kr" | "euckr" | "korean" | "ksc5601" | "ks-c-5601" | "ks-c-5601-1987" | "ksx1001" | "ks-x-1001" => "euc_kr",
        "cp949" | "949" | "ms949" | "uhc" => "cp949",
        "shift-jis" | "csshiftjis" | "shiftjis" | "sjis" | "s-jis" => "shift_jis",
        "cp932" | "932" | "ms932" | "mskanji" | "ms-kanji" | "windows-31j" => "cp932",
        "euc-jp" | "eucjp" | "ujis" | "u-jis" => "euc_jp",
        "iso2022-jp" | "iso-2022-jp" | "iso2022jp" | "csiso2022jp" => "iso2022_jp",
        _ => return None,
    })
}

fn unpack(table: &[u8], base: &Vec<char>) -> Vec<char> {
    let text = std::str::from_utf8(table).unwrap_or("");
    let mut out: Vec<char> = Vec::new();
    for c in text.chars() {
        let code = c as u32;
        match code {
            1..=0x7f => for _ in 0..code {
                out.push(NONE);
            },
            0xf0000..=0xf0fff => {
                let from = match out.last() {
                    Some(last) => *last as u32,
                    None => 0,
                };
                for i in 1..code - 0xf0000 + 1 {
                    out.push(char::from_u32(from.wrapping_add(i)).unwrap_or(NONE));
                }
            }
            0xf1000..=0xf1fff => for _ in 0xf1000..code {
                let at = out.len();
                out.push(if at < base.len() { base[at] } else { NONE });
            },
            0xf2000..=0xf207f => out.push(char::from_u32(code - 0xf2000).unwrap_or(NONE)),
            _ => out.push(c),
        }
    }
    while out.len() < CELLS {
        out.push(NONE);
    }
    out
}

fn cells_of(name: &str) -> Vec<char> {
    let (base, text) = wide_table(name);
    let base = match base {
        "" => Vec::new(),
        // EUC-JP has the characters of Shift JIS at other places.
        "moved" => {
            let from = cells_of("cp932");
            let mut out = Vec::new();
            for a in 0x81u32..0xff {
                for b in 0x40u32..0xff {
                    out.push(if a >= 0xa1 && b >= 0xa1 {
                        let (row, cell) = (a - 0xa1, b - 0xa1);
                        let first = row / 2 + if row < 62 { 0x81 } else { 0xc1 };
                        let second = if row % 2 == 1 { cell + 0x9f } else if cell < 63 { cell + 0x40 } else { cell + 0x41 };
                        at_cell(&from, first as u8, second as u8)
                    } else {
                        NONE
                    });
                }
            }
            out
        }
        base => unpack(wide_table(base).1, &Vec::new()),
    };
    unpack(text, &base)
}

fn at_cell(cells: &Vec<char>, a: u8, b: u8) -> char {
    if a < 0x81 || a == 0xff || b < 0x40 || b == 0xff {
        return NONE;
    }
    let at = (a as usize - 0x81) * WIDTH + (b as usize - 0x40);
    if at < cells.len() { cells[at] } else { NONE }
}

// The bytes of the characters, where those that `name` has rules for come first
fn turned(cells: &Vec<char>, name: &str) -> Vec<(char, u16)> {
    let mut out: Vec<(char, u16)> = Vec::new();
    for (own, given) in WIDE_BACK.iter() {
        if *own == name {
            for (c, code) in given.iter() {
                out.push((char::from_u32(*c as u32).unwrap_or(NONE), *code));
            }
        }
    }
    let mut at = 0;
    for c in cells.iter() {
        if *c != NONE {
            out.push((*c, (((at / WIDTH) + 0x81) << 8 | ((at % WIDTH) + 0x40)) as u16));
        }
        at += 1;
    }
    // Sorting keeps the order of those that are equal.
    out.sort_by_key(|x| x.0);
    out.dedup_by_key(|x| x.0);
    out
}

fn look_up(back: &Vec<(char, u16)>, c: char) -> Option<u16> {
    match back.binary_search_by_key(&c, |x| x.0) {
        Ok(at) if at < back.len() && back[at].1 != 0 => Some(back[at].1),
        _ => None,
    }
}

pub fn wide(name: &'static str) -> Rc<Wide> {
    if let Some(found) = LOADED.with(|all| all.borrow().iter().find(|w| w.name == name).cloned()) {
        return found;
    }
    let own = if name == "iso2022_jp" { "euc_jp" } else { name };
    let cells = cells_of(own);
    let back = turned(&cells, own);
    let mut more = Vec::new();
    let mut more_back = Vec::new();
    if own == "euc_jp" {
        more = cells_of("jisx0212");
        more_back = turned(&more, "jisx0212");
    }
    if name == "gb18030" {
        // The other characters of the first plane are numbered in their order.
        for code in 0x80u32..0x10000 {
            if let Some(c) = char::from_u32(code) {
                if c == NONE || look_up(&back, c).is_none() {
                    more.push(c);
                }
            }
        }
        let mut at = 0;
        for c in more.iter() {
            more_back.push((*c, at));
            at = at.wrapping_add(1);
        }
    }
    let made = Rc::new(Wide { name, cells, back, more, more_back });
    LOADED.with(|all| all.borrow_mut().push(made.clone()));
    made
}

// The parts of a Hangul syllable, for the ones that EUC-KR spells out
const FIRST: &[u8] = &[0xa1, 0xa2, 0xa4, 0xa7, 0xa8, 0xa9, 0xb1, 0xb2, 0xb3, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xbb, 0xbc, 0xbd, 0xbe];
const LAST: &[u8] = &[
    0xd4, 0xa1, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa9, 0xaa, 0xab, 0xac, 0xad, 0xae, 0xaf, 0xb0, 0xb1, 0xb2, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xba,
    0xbb, 0xbc, 0xbd, 0xbe,
];

const KATAKANA: u32 = 0xff61 - 0xa1;

fn letter(code: u32) -> Option<char> {
    char::from_u32(code)
}

impl Wide {
    // The character at `i` of the bytes, which are not ASCII there, and its size; or the size of what is wrong and why
    fn next(&self, bytes: &[u8], i: usize) -> Result<(char, usize), (usize, &'static str)> {
        let left = bytes.len() - i;
        let a = bytes[i];
        match self.name {
            "shift_jis" | "cp932" => {
                if a >= 0xa1 && a <= 0xdf {
                    return letter(a as u32 + KATAKANA).map(|c| (c, 1)).ok_or((1, ILLEGAL));
                }
                if self.name == "cp932" && (a == 0x80 || a == 0xa0 || a >= 0xfd) {
                    let code = if a == 0x80 { 0x80 } else if a == 0xa0 { 0xf8f0 } else { a as u32 - 0xfd + 0xf8f1 };
                    return letter(code).map(|c| (c, 1)).ok_or((1, ILLEGAL));
                }
                if a == 0x80 || a == 0xa0 || a >= if self.name == "cp932" { 0xfd } else { 0xeb } {
                    return Err((1, ILLEGAL));
                }
            }
            "euc_jp" if a == 0x8e => {
                if left < 2 {
                    return Err((left, INCOMPLETE));
                }
                let b = bytes[i + 1];
                return if b >= 0xa1 && b <= 0xdf { letter(b as u32 + KATAKANA).map(|c| (c, 2)).ok_or((1, ILLEGAL)) } else { Err((1, ILLEGAL)) };
            }
            "euc_jp" if a == 0x8f => {
                if left < 3 {
                    return Err((left, INCOMPLETE));
                }
                let c = at_cell(&self.more, bytes[i + 1], bytes[i + 2]);
                return if c == NONE { Err((1, ILLEGAL)) } else { Ok((c, 3)) };
            }
            _ => {}
        }
        if left < 2 {
            return Err((left, INCOMPLETE));
        }
        let b = bytes[i + 1];
        if self.name == "euc_kr" && a == 0xa4 && b == 0xd4 {
            if left < 8 {
                return Err((left, INCOMPLETE));
            }
            let part = |set: &[u8], at: usize| if bytes[i + at] == 0xa4 { set.iter().position(|x| *x == bytes[i + at + 1]) } else { None };
            let middle = bytes[i + 5];
            return match (part(FIRST, 2), part(LAST, 6)) {
                (Some(first), Some(last)) if bytes[i + 4] == 0xa4 && middle >= 0xbf && middle <= 0xd3 => {
                    letter(0xac00 + first as u32 * 588 + (middle as u32 - 0xbf) * 28 + last as u32).map(|c| (c, 8)).ok_or((1, ILLEGAL))
                }
                _ => Err((1, ILLEGAL)),
            };
        }
        if self.name == "gb18030" && b >= 0x30 && b <= 0x39 {
            if left < 4 {
                return Err((left, INCOMPLETE));
            }
            let (c, d) = (bytes[i + 2], bytes[i + 3]);
            if a < 0x81 || a > 0xfe || c < 0x81 || c > 0xfe || d < 0x30 || d > 0x39 {
                return Err((1, ILLEGAL));
            }
            let at = (((a as usize - 0x81) * 10 + (b as usize - 0x30)) * 126 + (c as usize - 0x81)) * 10 + (d as usize - 0x30);
            if at < self.more.len() {
                return Ok((self.more[at], 4));
            }
            if at >= 189000 {
                if let Some(c) = letter((at - 189000 + 0x10000) as u32) {
                    return Ok((c, 4));
                }
            }
            return Err((1, ILLEGAL));
        }
        let c = at_cell(&self.cells, a, b);
        if c == NONE { Err((1, ILLEGAL)) } else { Ok((c, 2)) }
    }

    // Puts the bytes of a character that isn't ASCII there; whether there are any
    pub fn put(&self, c: char, out: &mut Vec<u8>) -> bool {
        let code = c as u32;
        let katakana = code >= 0xff61 && code <= 0xff9f;
        match self.name {
            "shift_jis" | "cp932" if katakana => {
                out.push((code - KATAKANA) as u8);
                return true;
            }
            "euc_jp" if katakana => {
                out.push(0x8e);
                out.push((code - KATAKANA) as u8);
                return true;
            }
            "cp932" if code == 0x80 || code >= 0xf8f0 && code <= 0xf8f3 => {
                out.push(match code {
                    0x80 => 0x80,
                    0xf8f0 => 0xa0,
                    _ => (code - 0xf8f1 + 0xfd) as u8,
                });
                return true;
            }
            _ => {}
        }
        if let Some(found) = look_up(&self.back, c) {
            if found >= 0x100 {
                out.push((found >> 8) as u8);
            }
            out.push(found as u8);
            return true;
        }
        if self.name == "euc_kr" && code >= 0xac00 && code < 0xac00 + 11172 {
            let at = code as usize - 0xac00;
            out.extend_from_slice(&[0xa4, 0xd4, 0xa4, FIRST[at / 588], 0xa4, (0xbf + at / 28 % 21) as u8, 0xa4, LAST[at % 28]]);
            return true;
        }
        if self.name == "euc_jp" {
            if let Some(found) = look_up(&self.more_back, c) {
                out.extend_from_slice(&[0x8f, (found >> 8) as u8, found as u8]);
                return true;
            }
        }
        if self.name == "gb18030" && !is_half(c) {
            let at = if code >= 0x10000 {
                code - 0x10000 + 189000
            } else {
                match self.more_back.binary_search_by_key(&c, |x| x.0) {
                    Ok(at) => at as u32,
                    Err(_) => return false,
                }
            };
            out.extend_from_slice(&[(0x81 + at / 12600) as u8, (0x30 + at / 1260 % 10) as u8, (0x81 + at / 10 % 126) as u8, (0x30 + at % 10) as u8]);
            return true;
        }
        false
    }
}

// What the bytes of ISO-2022-JP are of
#[derive(Clone, Copy, PartialEq)]
enum Set {
    Ascii,
    Roman,
    Wide,
}

pub fn decode_wide(bytes: &[u8], name: &'static str, errors: &str, out: &mut String) -> R<()> {
    let table = wide(name);
    let shifts = name == "iso2022_jp";
    let mut set = Set::Ascii;
    // In an escape sequence that is not for a set of characters
    let mut other = false;
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let mut wrong = (1, ILLEGAL);
        if shifts {
            if other {
                out.push(b as char);
                i += 1;
                other = !matches!(b, b'@'..=b'Z');
                continue;
            }
            if b == 0x1b {
                if i + 1 >= bytes.len() {
                    wrong = (1, INCOMPLETE);
                } else if !matches!(bytes[i + 1], b'(' | b')' | b'$' | b'.' | b'&') {
                    out.push('\u{1b}');
                    other = true;
                    i += 1;
                    continue;
                } else {
                    // An escape sequence ends with a capital letter or "@".
                    let mut end = i + 2;
                    while end < bytes.len() && end < i + 16 && !matches!(bytes[end], b'@'..=b'Z') {
                        end += 1;
                    }
                    let found = if end >= bytes.len() || end >= i + 16 { None } else {
                        match &bytes[i + 1..end + 1] {
                            b"(B" => Some(Set::Ascii),
                            b"(J" => Some(Set::Roman),
                            // For a second set, which this encoding doesn't use
                            b")B" | b")J" => Some(set),
                            b"$@" | b"$B" => Some(Set::Wide),
                            _ => None,
                        }
                    };
                    match found {
                        Some(next) => {
                            set = next;
                            i = end + 1;
                            continue;
                        }
                        None => wrong = if end >= i + 16 {
                            (1, ILLEGAL)
                        } else if end >= bytes.len() {
                            (bytes.len() - i, INCOMPLETE)
                        } else {
                            (end + 1 - i, ILLEGAL)
                        },
                    }
                }
            } else if b < 0x20 {
                out.push(b as char);
                i += 1;
                continue;
            } else if b < 128 {
                if set != Set::Wide {
                    out.push(match b {
                        b'\\' if set == Set::Roman => '\u{a5}',
                        b'~' if set == Set::Roman => '\u{203e}',
                        _ => b as char,
                    });
                    i += 1;
                    continue;
                }
                if i + 1 >= bytes.len() {
                    wrong = (1, INCOMPLETE);
                } else {
                    let c = at_cell(&table.cells, b | 0x80, bytes[i + 1] | 0x80);
                    if c != NONE && bytes[i + 1] < 128 {
                        out.push(c);
                        i += 2;
                        continue;
                    }
                    wrong = (2, ILLEGAL);
                }
            }
        } else {
            if b < 128 {
                out.push(b as char);
                i += 1;
                continue;
            }
            match table.next(bytes, i) {
                Ok((c, size)) => {
                    out.push(c);
                    i += size;
                    continue;
                }
                Err(e) => wrong = e,
            }
        }
        i = bad(out, name, bytes, i, i + wrong.0, wrong.1, errors)?;
    }
    Ok(())
}

pub fn encode_wide(text: &Str, name: &'static str, errors: &str) -> R<Vec<u8>> {
    let table = wide(name);
    let shifts = name == "iso2022_jp";
    let chars: Vec<char> = text.as_str().chars().collect();
    let mut out: Vec<u8> = Vec::new();
    let mut set = Set::Ascii;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if (c as u32) < 128 && !shifts {
            out.push(c as u8);
            i += 1;
            continue;
        }
        if shifts {
            let mut found = Vec::new();
            let next = if (c as u32) < 128 {
                found.push(c as u8);
                if set == Set::Roman && c != '\\' && c != '~' && c != '\n' { Set::Roman } else { Set::Ascii }
            } else if c == '\u{a5}' || c == '\u{203e}' {
                found.push(if c == '\u{a5}' { b'\\' } else { b'~' });
                Set::Roman
            } else {
                match look_up(&table.back, c) {
                    Some(code) if code >= 0xa1a1 => found.extend_from_slice(&[(code >> 8) as u8 & 0x7f, code as u8 & 0x7f]),
                    _ => {
                        if set != Set::Ascii && errors != "strict" {
                            out.extend_from_slice(b"\x1b(B");
                            set = Set::Ascii;
                        }
                        i = replaced(&mut out, text, &chars, i, i + 1, (name, ILLEGAL), errors)?;
                        continue;
                    }
                }
                Set::Wide
            };
            if next != set {
                out.extend_from_slice(match next {
                    Set::Ascii => b"\x1b(B",
                    Set::Roman => b"\x1b(J",
                    Set::Wide => b"\x1b$B",
                });
                set = next;
            }
            out.extend_from_slice(&found);
            i += 1;
            continue;
        }
        if table.put(c, &mut out) {
            i += 1;
        } else {
            i = replaced(&mut out, text, &chars, i, i + 1, (name, ILLEGAL), errors)?;
        }
    }
    if set != Set::Ascii {
        out.extend_from_slice(b"\x1b(B");
    }
    Ok(out)
}
