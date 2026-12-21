// The shortest digits that read back as the same float, for floats of a usual size.

use crate::*;

const POWERS: [u128; 22] = [
    1, 10, 100, 1000, 10000, 100000, 1000000, 10000000, 100000000, 1000000000, 10000000000, 100000000000, 1000000000000,
    10000000000000, 100000000000000, 1000000000000000, 10000000000000000, 100000000000000000, 1000000000000000000,
    10000000000000000000, 100000000000000000000, 1000000000000000000000,
];

const PAIRS: &[u8; 200] = b"0001020304050607080910111213141516171819202122232425262728293031323334353637383940414243444546474849\
5051525354555657585960616263646566676869707172737475767778798081828384858687888990919293949596979899";

// The digits of a number, right-aligned, and where they start
#[inline]
fn digits_of(v: u64) -> ([u8; 20], usize) {
    let mut out = [b'0'; 20];
    let mut rest = v;
    let mut at = 20;
    while rest >= 100 && at >= 4 {
        let two = (rest % 100) as usize * 2;
        rest /= 100;
        at -= 2;
        out[at] = PAIRS[two];
        out[at + 1] = PAIRS[two + 1];
    }
    if rest >= 10 {
        at -= 1;
        out[at] = b'0' + (rest % 10) as u8;
        rest /= 10;
    }
    at -= 1;
    out[at] = b'0' + rest as u8;
    (out, at)
}

pub fn push_int(out: &mut Vec<u8>, v: i64) {
    if v < 0 {
        out.push(b'-');
    }
    let size = v.unsigned_abs();
    if size < 10 {
        out.push(b'0' + size as u8);
        return;
    }
    let (digits, at) = digits_of(size);
    out.extend_from_slice(&digits[at..]);
}

// Writes `whole / 10^places`, where the last digit is a zero only if there is no other place.
fn push_places(out: &mut Vec<u8>, whole: u64, places: usize) {
    let (digits, at) = digits_of(whole);
    let point = 20 - places;
    if at < point {
        out.extend_from_slice(&digits[at..point]);
    } else {
        out.push(b'0');
    }
    out.push(b'.');
    out.extend_from_slice(&digits[point..]);
}

// Writes a float as repr() does.
pub fn push_float(out: &mut Vec<u8>, x: f64) {
    let size = x.abs();
    if !(size >= 1e-4 && size < 1e16) {
        if size == 0.0 {
            out.extend_from_slice(if x.is_sign_negative() { b"-0.0" } else { b"0.0" });
        } else {
            out.extend_from_slice(float_text(x).as_bytes());
        }
        return;
    }
    if x < 0.0 {
        out.push(b'-');
    }
    // Most floats that people write have few places. One of at most 15 digits is the shortest.
    let mut scale = 1.0;
    let mut places = 0;
    while places < 4 {
        let whole = (size * scale + 0.5) as u64;
        if whole < 1_000_000_000_000_000 && whole as f64 / scale == size {
            if places == 0 {
                push_places(out, whole * 10, 1);
            } else {
                push_places(out, whole, places);
            }
            return;
        }
        scale *= 10.0;
        places += 1;
    }
    let (digits, places) = shortest(size);
    push_places(out, digits, places);
}

// The digits and the number of places, for a float from 1e-4 to 1e16. This is the search of the
// algorithm Ryu, on exact numbers.
fn shortest(x: f64) -> (u64, usize) {
    let bits = x.to_bits();
    let m = (bits & ((1 << 52) - 1)) | (1 << 52);
    // x = m / 2^down
    let down = 1075 - (bits >> 52) as i64;
    // So many places that there are 17 or 18 digits
    let mut places = 1;
    let mut size = x;
    while size < 1e15 && places < 21 {
        size *= 10.0;
        places += 1;
    }
    let power = POWERS[places];
    // Four times the number and the ends of what rounds to it, in units of 1 / 2^(down + 2)
    let (shift, scaled) = if down >= 0 { (down as u32 + 2, m as u128 * power) } else { (2, (m as u128 * power) << 1) };
    let half = if down >= 0 { power } else { power << 1 };
    let low = scaled * 4 - if m == 1 << 52 { half } else { half * 2 };
    let mid = scaled * 4;
    let high = scaled * 4 + half * 2;
    let mask = (1u128 << shift) - 1;
    let even = m & 1 == 0;
    let mut a = (low >> shift) as u64;
    let mut b = (mid >> shift) as u64;
    let mut c = (high >> shift) as u64;
    // Whether what was cut off is nothing
    let mut a_exact = low & mask == 0;
    let mut b_exact = mid & mask == 0;
    let c_exact = high & mask == 0;
    if c_exact && !even {
        c -= 1;
    }
    let mut last = 0;
    if !b_exact {
        // The first digit after the point, and whether something follows it
        let rest = (mid & mask) * 10;
        last = (rest >> shift) as u64;
        b_exact = rest & mask == 0;
    }
    let mut left = places;
    while left > 1 && c / 10 > a / 10 {
        a_exact = a_exact && a % 10 == 0;
        b_exact = b_exact && last == 0;
        last = b % 10;
        a /= 10;
        b /= 10;
        c /= 10;
        left -= 1;
    }
    if a_exact && even {
        while left > 1 && a % 10 == 0 {
            b_exact = b_exact && last == 0;
            last = b % 10;
            a /= 10;
            b /= 10;
            c /= 10;
            left -= 1;
        }
    }
    let half_way = b_exact && last == 5;
    let up = if half_way { b % 2 == 1 } else { last >= 5 };
    let inside = b > a || (a_exact && even);
    if (up || !inside) && b < c {
        b += 1;
    }
    (b, left)
}
