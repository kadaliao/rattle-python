// Bytes as text and back, for the modules binascii and base64.

use crate::*;
use std::rc::Rc;

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const BASE32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
const BASE32_HEX: &[u8; 32] = b"0123456789ABCDEFGHIJKLMNOPQRSTUV";

// The value of each byte in base64, or 64 and more for others
const FROM_BASE64: [u8; 256] = [
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 62, 255, 255, 255, 63,
    52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 255, 255, 255, 255, 255, 255, 255, 0, 1, 2, 3, 4, 5, 6,
    7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 255, 255, 255, 255, 255,
    255, 26, 27, 28, 29, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46, 47, 48,
    49, 50, 51, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
    255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255,
];

fn error(text: &str) -> Exc {
    library_error("binascii.Error", text)
}

fn bytes_v(out: Vec<u8>) -> R<V> {
    Ok(V::Bytes(Rc::new(out)))
}

// What a decoder takes: bytes, or text of ASCII characters
fn ascii_bytes<T>(v: &V, f: impl FnOnce(&[u8]) -> R<T>) -> R<T> {
    match plain(v) {
        V::Str(s) => {
            if !s.as_str().is_ascii() {
                return Err(value_error("string argument should contain only ASCII characters"));
            }
            f(s.as_bytes())
        }
        own @ (V::Bytes(_) | V::ByteArray(_)) => with_bytes(&own, f),
        _ => match bytes_of(v) {
            Ok(bytes) => f(&bytes),
            Err(e) if e.is(k::TYPE_ERROR) => Err(type_error(&format!(
                "argument should be bytes, buffer or ASCII string, not '{}'", type_name(v)))),
            Err(e) => Err(e),
        },
    }
}

fn separator(sep: &V) -> R<Option<u8>> {
    Ok(match &plain(sep) {
        V::None => None,
        V::Str(s) if s.len() != 1 => return Err(value_error("sep must be length 1.")),
        V::Str(s) => match s.as_str().chars().next() {
            Some(c) if (c as u32) < 256 => Some(c as u32 as u8),
            _ => return Err(value_error("sep must be ASCII.")),
        },
        own @ (V::Bytes(_) | V::ByteArray(_)) => match bytes_of(own)?.as_slice() {
            [b] => Some(*b),
            _ => return Err(value_error("sep must be length 1.")),
        },
        other => return Err(type_error(&format!("object of type '{}' has no len()", type_name(other)))),
    })
}

pub fn hex_encode(data: &V, sep: &V, every: i64) -> R<V> {
    let sep = separator(sep)?;
    with_bytes(data, |data| bytes_v(to_hex(data, sep, every)))
}

fn to_hex(data: &[u8], sep: Option<u8>, every: i64) -> Vec<u8> {
    let group = every.unsigned_abs() as usize;
    let sep = match sep {
        Some(sep) if group > 0 && group < data.len() => sep,
        _ => {
            let mut out = vec![0u8; data.len() * 2];
            for (to, b) in out.chunks_exact_mut(2).zip(data.iter()) {
                to[0] = hex_digit(*b >> 4);
                to[1] = hex_digit(*b & 15);
            }
            return out;
        }
    };
    let mut out = Vec::with_capacity(data.len().saturating_mul(3));
    for (i, b) in data.iter().enumerate() {
        // Groups are counted from the end, or for a negative count from the start.
        let place = if every > 0 { data.len() - i } else { i };
        if i > 0 && place % group == 0 {
            out.push(sep);
        }
        out.push(hex_digit(*b >> 4));
        out.push(hex_digit(*b & 15));
    }
    out
}

// bytes.hex()
pub fn hex_text(data: &[u8], sep: &V, every: i64) -> R<V> {
    let sep = separator(sep)?;
    if let Some(128..) = sep {
        return Err(value_error("sep must be ASCII."));
    }
    match String::from_utf8(to_hex(data, sep, every)) {
        Ok(text) => Ok(V::Str(Str::from(text))),
        Err(_) => Err(value_error("sep must be ASCII.")),
    }
}

#[inline]
fn hex_digit(v: u8) -> u8 {
    if v > 9 { v + (b'a' - 10) } else { v + b'0' }
}

// 255 for a byte that isn't a digit
#[inline]
fn hex_value(b: u8) -> u8 {
    let digit = b.wrapping_sub(b'0');
    let letter = (b | 32).wrapping_sub(b'a');
    if digit < 10 { digit } else if letter < 6 { letter + 10 } else { 255 }
}

pub fn hex_decode(text: &V) -> R<V> {
    ascii_bytes(text, |text| {
        if text.len() % 2 != 0 {
            return Err(error("Odd-length string"));
        }
        let mut out = vec![0u8; text.len() / 2];
        let mut all = 0;
        for (to, pair) in out.iter_mut().zip(text.chunks_exact(2)) {
            let (a, b) = (hex_value(pair[0]), hex_value(pair[1]));
            all |= a | b;
            *to = a << 4 | b;
        }
        if all > 15 {
            return Err(error("Non-hexadecimal digit found"));
        }
        bytes_v(out)
    })
}

fn to_base64(data: &[u8], line_end: bool) -> Vec<u8> {
    let digit = |bits: u32| BASE64[bits as usize & 63];
    let mut out = vec![b'='; data.len().div_ceil(3) * 4];
    let parts = data.chunks_exact(3);
    let rest = parts.remainder();
    for (to, from) in out.chunks_exact_mut(4).zip(parts) {
        let bits = (from[0] as u32) << 16 | (from[1] as u32) << 8 | from[2] as u32;
        to[0] = digit(bits >> 18);
        to[1] = digit(bits >> 12);
        to[2] = digit(bits >> 6);
        to[3] = digit(bits);
    }
    let at = data.len() / 3 * 4;
    match rest {
        [a] => {
            out[at] = digit(*a as u32 >> 2);
            out[at + 1] = digit((*a as u32) << 4);
        }
        [a, b] => {
            let bits = (*a as u32) << 8 | *b as u32;
            out[at] = digit(bits >> 10);
            out[at + 1] = digit(bits >> 4);
            out[at + 2] = digit(bits << 2);
        }
        _ => {}
    }
    if line_end {
        out.push(b'\n');
    }
    out
}

fn swap_bytes(text: &mut [u8], from: [u8; 2], to: [u8; 2]) {
    for b in text.iter_mut() {
        if *b == from[0] {
            *b = to[0];
        } else if *b == from[1] {
            *b = to[1];
        }
    }
}

fn two_bytes(v: &V) -> R<Option<[u8; 2]>> {
    if let V::None = v {
        return Ok(None);
    }
    ascii_bytes(v, |b| match b {
        [a, b] => Ok(Some([*a, *b])),
        _ => Err(raise(k::ASSERTION_ERROR, &repr(&bytes_v(b.to_vec())?)?.as_str())),
    })
}

// `others` are the two characters for "+/", or None.
pub fn base64_encode(data: &V, others: &V, line_end: bool) -> R<V> {
    let others = two_bytes(others)?;
    let mut out = with_bytes(data, |data| Ok(to_base64(data, line_end)))?;
    if let Some(to) = others {
        swap_bytes(&mut out, *b"+/", to);
    }
    bytes_v(out)
}

pub fn base64_decode(text: &V, others: &V, strict: bool) -> R<V> {
    let others = two_bytes(others)?;
    ascii_bytes(text, |text| {
        bytes_v(match others {
            Some(from) => {
                let mut text = text.to_vec();
                swap_bytes(&mut text, from, *b"+/");
                from_base64(&text, strict)?
            }
            None => from_base64(text, strict)?,
        })
    })
}

fn from_base64(text: &[u8], strict: bool) -> R<Vec<u8>> {
    let value = |b: u8| FROM_BASE64[b as usize];
    let mut out = vec![0u8; text.len() / 4 * 3 + 3];
    let mut done = 0;
    // The common case: four digits at a time
    for (to, from) in out.chunks_exact_mut(3).zip(text.chunks_exact(4)) {
        let (a, b, c, d) = (value(from[0]), value(from[1]), value(from[2]), value(from[3]));
        if a | b | c | d >= 64 {
            break;
        }
        to[0] = a << 2 | b >> 4;
        to[1] = b << 4 | c >> 2;
        to[2] = c << 6 | d;
        done += 1;
    }
    out.truncate(done * 3);
    let mut place = 0;
    let mut pads = 0;
    let mut left = 0u8;
    for (i, b) in text.iter().enumerate().skip(done * 4) {
        if *b == b'=' {
            if place >= 2 {
                pads += 1;
                if place + pads <= 4 {
                    continue;
                }
            }
            if !strict {
                continue;
            }
            if place == 1 {
                break;
            }
            return Err(error(if i == 0 { "Leading padding not allowed" } else { "Excess padding not allowed" }));
        }
        let v = value(*b);
        if v >= 64 {
            if strict {
                return Err(error("Only base64 data is allowed"));
            }
            continue;
        }
        if strict && pads > 0 {
            return Err(error(if place + pads == 4 { "Excess data after padding" } else { "Discontinuous padding not allowed" }));
        }
        pads = 0;
        match place {
            0 => {}
            1 => out.push(left << 2 | v >> 4),
            2 => out.push(left << 4 | v >> 2),
            _ => out.push(left << 6 | v),
        }
        left = v;
        place = (place + 1) & 3;
    }
    if place == 1 {
        return Err(error(&format!(
            "Invalid base64-encoded string: number of data characters ({}) cannot be 1 more than a multiple of 4", out.len() / 3 * 4 + 1)));
    }
    if place != 0 && place + pads < 4 {
        return Err(error("Incorrect padding"));
    }
    Ok(out)
}

pub fn base32_encode(data: &V, hex: bool) -> R<V> {
    let digits = if hex { BASE32_HEX } else { BASE32 };
    with_bytes(data, |data| {
        let mut out = Vec::with_capacity(data.len().div_ceil(5) * 8);
        for part in data.chunks(5) {
            let mut bits = 0u64;
            for i in 0..5 {
                bits = bits << 8 | match part.get(i) {
                    Some(b) => *b as u64,
                    None => 0,
                };
            }
            let count = (part.len() * 8).div_ceil(5);
            for i in 0..8 {
                out.push(if i < count { digits[(bits >> (35 - 5 * i as u32)) as usize & 31] } else { b'=' });
            }
        }
        bytes_v(out)
    })
}

pub fn base32_decode(text: &V, hex: bool, fold: bool) -> R<V> {
    ascii_bytes(text, |text| {
        if text.len() % 8 != 0 {
            return Err(error("Incorrect padding"));
        }
        let mut len = text.len();
        while len > 0 && text[len - 1] == b'=' {
            len -= 1;
        }
        let pads = text.len() - len;
        let mut out = Vec::with_capacity(len / 8 * 5 + 5);
        for part in text[..len].chunks(8) {
            let mut bits = 0u64;
            for i in 0..8 {
                bits = bits << 5 | match part.get(i) {
                    Some(b) => match base32_value(if fold { b.to_ascii_uppercase() } else { *b }, hex) {
                        Some(v) => v as u64,
                        None => return Err(error("Non-base32 digit found")),
                    },
                    None => 0,
                };
            }
            out.extend_from_slice(&bits.to_be_bytes()[3..]);
        }
        if !matches!(pads, 0 | 1 | 3 | 4 | 6) {
            return Err(error("Incorrect padding"));
        }
        if pads > 0 {
            out.truncate((out.len() + (43 - 5 * pads) / 8).saturating_sub(5));
        }
        bytes_v(out)
    })
}

fn base32_value(b: u8, hex: bool) -> Option<u8> {
    match b {
        b'0'..=b'9' if hex => Some(b - b'0'),
        b'A'..=b'V' if hex => Some(b - b'A' + 10),
        b'A'..=b'Z' if !hex => Some(b - b'A'),
        b'2'..=b'7' if !hex => Some(b - b'2' + 26),
        _ => None,
    }
}
