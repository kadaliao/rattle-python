// The encoding punycode (RFC 3492), which domain names use

use crate::*;

fn adapt(delta: u64, count: u64, first: bool) -> u64 {
    let mut d = if first { delta / 700 } else { delta / 2 };
    d += d / count;
    let mut k = 0;
    while d > 455 {
        d /= 35;
        k += 36;
    }
    k + 36 * d / (d + 38)
}

fn limit(k: u64, bias: u64) -> u64 {
    if k <= bias { 1 } else if k >= bias + 26 { 26 } else { k - bias }
}

pub fn encode_punycode(text: &str) -> Vec<u8> {
    let chars: Vec<u64> = text.chars().map(|c| c as u64).collect();
    let mut out: Vec<u8> = Vec::new();
    for c in chars.iter() {
        if *c < 128 {
            out.push(*c as u8);
        }
    }
    let plain = out.len() as u64;
    if plain > 0 {
        out.push(b'-');
    }
    let (mut n, mut delta, mut bias, mut done) = (128u64, 0u64, 72u64, plain);
    while done < chars.len() as u64 {
        let mut next = u64::MAX;
        for c in chars.iter() {
            if *c >= n && *c < next {
                next = *c;
            }
        }
        delta = delta.saturating_add((next - n).saturating_mul(done + 1));
        n = next;
        for c in chars.iter() {
            if *c < n {
                delta = delta.saturating_add(1);
            }
            if *c == n {
                let mut q = delta;
                let mut k = 36;
                loop {
                    let t = limit(k, bias);
                    let digit = if q < t { q } else { t + (q - t) % (36 - t) };
                    out.push(if digit < 26 { b'a' + digit as u8 } else { b'0' + (digit - 26) as u8 });
                    if q < t {
                        break;
                    }
                    q = (q - t) / (36 - t);
                    k += 36;
                }
                bias = adapt(delta, done + 1, done == plain);
                delta = 0;
                done += 1;
            }
        }
        delta = delta.saturating_add(1);
        n += 1;
    }
    out
}

// The text, or where the bytes make no sense and why
pub fn decode_punycode(bytes: &[u8]) -> Result<String, (usize, &'static str)> {
    let mut chars: Vec<char> = Vec::new();
    let mut from = 0;
    if let Some(at) = bytes.iter().rposition(|b| *b == b'-') {
        for (i, b) in bytes[..at].iter().enumerate() {
            if *b >= 128 {
                return Err((i, "ordinal not in range(128)"));
            }
            chars.push(*b as char);
        }
        from = at + 1;
    }
    let (mut n, mut i, mut bias) = (128u64, 0u64, 72u64);
    let mut first = true;
    let mut at = from;
    while at < bytes.len() {
        let before = i;
        let mut w = 1u64;
        let mut k = 36;
        loop {
            if at >= bytes.len() {
                return Err((at, "incomplete punicode string"));
            }
            let digit = match bytes[at] {
                b @ b'a'..=b'z' => b - b'a',
                b @ b'A'..=b'Z' => b - b'A',
                b @ b'0'..=b'9' => b - b'0' + 26,
                _ => return Err((at, "Invalid extended code point")),
            } as u64;
            at += 1;
            i = i.saturating_add(digit.saturating_mul(w));
            let t = limit(k, bias);
            if digit < t {
                break;
            }
            w = w.saturating_mul(36 - t);
            k += 36;
        }
        let count = chars.len() as u64 + 1;
        bias = adapt(i - before, count, first);
        first = false;
        n = n.saturating_add(i / count);
        i %= count;
        match char::from_u32(if n < 0x110000 { n as u32 } else { u32::MAX }) {
            Some(c) => chars.insert(i as usize, c),
            None => return Err((at - 1, "Invalid character")),
        }
        i += 1;
    }
    Ok(chars.iter().collect())
}
