// What the module `fractions` needs of integers: divisors and hashes

use crate::*;

// The greatest common divisor of two ints
pub fn gcd_v(a: &V, b: &V) -> R<V> {
    if let (V::Int(x), V::Int(y)) = (a, b) {
        let g = gcd_64(x.unsigned_abs(), y.unsigned_abs());
        return Ok(int_of(g));
    }
    if let (V::Big(x), V::Int(y)) | (V::Int(y), V::Big(x)) = (a, b) {
        if *y != 0 {
            let size = y.unsigned_abs();
            return Ok(int_of(gcd_64(x.rest_of(size), size)));
        }
    }
    let (a, b) = (big_of_int(a)?, big_of_int(b)?);
    Ok(a.gcd(&b).into_v())
}

fn int_of(x: u64) -> V {
    if x > i64::MAX as u64 { Big::from_u64(x, false).into_v() } else { V::Int(x as i64) }
}

pub fn big_of_int(v: &V) -> R<Big> {
    match plain(v) {
        V::Int(x) => Ok(Big::from_i64(x)),
        V::Bool(x) => Ok(Big::from_i64(x as i64)),
        V::Big(x) => Ok((*x).clone()),
        _ => Err(type_error(&format!("'{}' object cannot be interpreted as an integer", type_name(v)))),
    }
}

// Halving is quicker than dividing.
pub fn gcd_64(a: u64, b: u64) -> u64 {
    if a == 0 || b == 0 {
        return a | b;
    }
    let twos = (a | b).trailing_zeros();
    let mut a = a >> a.trailing_zeros();
    let mut b = b >> b.trailing_zeros();
    while a != b {
        let gap = a.abs_diff(b);
        b = a.min(b);
        a = gap >> gap.trailing_zeros();
    }
    a << twos
}

// The number that gives 1 when it's multiplied by `x`, modulo a prime. Zero has none.
fn inverse(x: u64, prime: u64) -> Option<u64> {
    let (mut a, mut b) = (prime as i64, x as i64);
    let (mut p, mut q) = (0i64, 1i64);
    while b != 0 {
        let times = a / b;
        (a, b) = (b, a - times * b);
        (p, q) = (q, p.wrapping_sub(times.wrapping_mul(q)));
    }
    if x == 0 { None } else { Some(if p < 0 { p + prime as i64 } else { p } as u64) }
}

// The hash of numerator / denominator. It's equal to that of an int, a float or a decimal of the same value.
pub fn fraction_hash(n: &V, d: &V) -> R<i64> {
    if let V::Int(1) = d {
        return hash_v(n);
    }
    let prime = (1 << 61) - 1;
    let h = match inverse(hash_v(d)?.unsigned_abs(), prime) {
        Some(times) => (hash_v(&abs_v(n)?)? as u128 * times as u128 % prime as u128) as i64,
        None => 314159,
    };
    let h = if lt(n, &V::Int(0))? { -h } else { h };
    Ok(if h == -1 { -2 } else { h })
}
