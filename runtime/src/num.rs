// Arithmetic on numbers whose type is known.

use crate::*;

// A number that may be an int or a float
#[derive(Clone, Copy)]
pub enum Num {
    I(i64),
    F(f64),
}

#[inline]
pub fn add(a: i64, b: i64) -> R<i64> {
    match a.checked_add(b) {
        Some(v) => Ok(v),
        None => Err(too_big()),
    }
}

#[inline]
pub fn sub(a: i64, b: i64) -> R<i64> {
    match a.checked_sub(b) {
        Some(v) => Ok(v),
        None => Err(too_big()),
    }
}

#[inline]
pub fn mul(a: i64, b: i64) -> R<i64> {
    match a.checked_mul(b) {
        Some(v) => Ok(v),
        None => Err(too_big()),
    }
}

#[inline]
pub fn neg(a: i64) -> R<i64> {
    match a.checked_neg() {
        Some(v) => Ok(v),
        None => Err(too_big()),
    }
}

#[inline]
pub fn abs(a: i64) -> R<i64> {
    if a < 0 { neg(a) } else { Ok(a) }
}

#[inline]
pub fn floordiv(a: i64, b: i64) -> R<i64> {
    if b == 0 {
        return Err(zero_division("division by zero"));
    }
    if b == -1 {
        return neg(a);
    }
    let q = a / b;
    Ok(if a % b != 0 && (a < 0) != (b < 0) { q - 1 } else { q })
}

#[inline]
pub fn modulo(a: i64, b: i64) -> R<i64> {
    if b == 0 {
        return Err(zero_division("division by zero"));
    }
    if b == -1 {
        return Ok(0);
    }
    let r = a % b;
    Ok(if r != 0 && (r < 0) != (b < 0) { r + b } else { r })
}

pub fn divmod(a: i64, b: i64) -> R<(i64, i64)> {
    Ok((floordiv(a, b)?, modulo(a, b)?))
}

const EXACT: i64 = 1 << 53;

// The nearest double to the quotient. Integers above 2^53 aren't all doubles, so they need more care.
#[inline]
pub fn truediv(a: i64, b: i64) -> R<f64> {
    if b == 0 {
        return Err(zero_division("division by zero"));
    }
    if a >= -EXACT && a <= EXACT && b >= -EXACT && b <= EXACT {
        return Ok(a as f64 / b as f64);
    }
    big_truediv(&Big::from_i64(a), &Big::from_i64(b))
}

pub fn power(base: i64, exp: i64) -> R<i64> {
    if exp < 0 {
        return Err(type_error("a negative power of an int is a float"));
    }
    let (mut base, mut exp) = (base, exp);
    let mut acc: i64 = 1;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = mul(acc, base)?;
        }
        exp >>= 1;
        if exp > 0 {
            base = mul(base, base)?;
        }
    }
    Ok(acc)
}

#[inline]
pub fn shl(a: i64, by: i64) -> R<i64> {
    if by < 0 {
        return Err(value_error("negative shift count"));
    }
    if a == 0 {
        return Ok(0);
    }
    if by > 62 || (a << by) >> by != a {
        return Err(too_big());
    }
    Ok(a << by)
}

#[inline]
pub fn shr(a: i64, by: i64) -> R<i64> {
    if by < 0 {
        return Err(value_error("negative shift count"));
    }
    Ok(a >> (if by > 63 { 63 } else { by }))
}

// How an int compares to a float: below, at or above zero, or a NaN
pub fn order(a: i64, b: f64) -> f64 {
    let x = a as f64;
    if x == b && (a < -EXACT || a > EXACT) {
        let (a, b) = (a as i128, b as i128);
        return if a < b { -1.0 } else if a > b { 1.0 } else { 0.0 };
    }
    if x < b { -1.0 } else if x > b { 1.0 } else if x == b { 0.0 } else { b }
}

#[inline]
pub fn float_div(a: f64, b: f64) -> R<f64> {
    if b == 0.0 {
        return Err(zero_division("division by zero"));
    }
    Ok(a / b)
}

pub fn float_floordiv(a: f64, b: f64) -> R<f64> {
    if b == 0.0 {
        return Err(zero_division("division by zero"));
    }
    let rem = a % b;
    let mut div = (a - rem) / b;
    if rem != 0.0 && (b < 0.0) != (rem < 0.0) {
        div -= 1.0;
    }
    if div == 0.0 {
        let zero = a / b;
        return Ok(if zero < 0.0 || (zero == 0.0 && zero.to_bits() != 0) { -0.0 } else { 0.0 });
    }
    let whole = div.floor();
    Ok(if div - whole > 0.5 { whole + 1.0 } else { whole })
}

pub fn float_modulo(a: f64, b: f64) -> R<f64> {
    if b == 0.0 {
        return Err(zero_division("division by zero"));
    }
    let rem = a % b;
    if rem == 0.0 {
        return Ok(if b < 0.0 { -0.0 } else { 0.0 });
    }
    Ok(if (rem < 0.0) != (b < 0.0) { rem + b } else { rem })
}

pub fn float_divmod(a: f64, b: f64) -> R<(f64, f64)> {
    Ok((float_floordiv(a, b)?, float_modulo(a, b)?))
}

#[inline]
pub fn is_finite(x: f64) -> bool {
    x - x == 0.0
}

pub fn float_power(a: f64, b: f64) -> R<f64> {
    if b == 2.0 {
        return square(a);
    }
    if a == 0.0 && b < 0.0 {
        return Err(zero_division("zero to a negative power"));
    }
    if a < 0.0 && is_finite(a) && is_finite(b) && b != b.floor() {
        return Err(type_error("a fractional power of a negative number is complex, which compiled code only supports for complex numbers"));
    }
    let r = a.powf(b);
    if !is_finite(r) && is_finite(a) && is_finite(b) {
        return Err(raise(k::OVERFLOW_ERROR, "(34, 'Numerical result out of range')"));
    }
    Ok(r)
}

#[inline]
pub fn square(x: f64) -> R<f64> {
    let r = x * x;
    if !is_finite(r) && is_finite(x) {
        return Err(raise(k::OVERFLOW_ERROR, "(34, 'Numerical result out of range')"));
    }
    Ok(r)
}

// Numbers that may be either

impl Num {
    #[inline]
    pub fn float(self) -> f64 {
        match self {
            Num::I(i) => i as f64,
            Num::F(x) => x,
        }
    }
}

#[inline]
pub fn num_add(a: Num, b: Num) -> R<Num> {
    match (a, b) {
        (Num::I(x), Num::I(y)) => Ok(Num::I(add(x, y)?)),
        _ => Ok(Num::F(a.float() + b.float())),
    }
}

#[inline]
pub fn num_sub(a: Num, b: Num) -> R<Num> {
    match (a, b) {
        (Num::I(x), Num::I(y)) => Ok(Num::I(sub(x, y)?)),
        _ => Ok(Num::F(a.float() - b.float())),
    }
}

#[inline]
pub fn num_mul(a: Num, b: Num) -> R<Num> {
    match (a, b) {
        (Num::I(x), Num::I(y)) => Ok(Num::I(mul(x, y)?)),
        _ => Ok(Num::F(a.float() * b.float())),
    }
}

#[inline]
pub fn num_div(a: Num, b: Num) -> R<f64> {
    match (a, b) {
        (Num::I(x), Num::I(y)) => truediv(x, y),
        _ => float_div(a.float(), b.float()),
    }
}

pub fn num_floordiv(a: Num, b: Num) -> R<Num> {
    match (a, b) {
        (Num::I(x), Num::I(y)) => Ok(Num::I(floordiv(x, y)?)),
        _ => Ok(Num::F(float_floordiv(a.float(), b.float())?)),
    }
}

pub fn num_modulo(a: Num, b: Num) -> R<Num> {
    match (a, b) {
        (Num::I(x), Num::I(y)) => Ok(Num::I(modulo(x, y)?)),
        _ => Ok(Num::F(float_modulo(a.float(), b.float())?)),
    }
}

pub fn num_power(a: Num, b: Num) -> R<Num> {
    match (a, b) {
        (Num::I(x), Num::I(y)) if y >= 0 => Ok(Num::I(power(x, y)?)),
        _ => Ok(Num::F(float_power(a.float(), b.float())?)),
    }
}

#[inline]
pub fn num_neg(a: Num) -> R<Num> {
    match a {
        Num::I(x) => Ok(Num::I(neg(x)?)),
        Num::F(x) => Ok(Num::F(-x)),
    }
}

#[inline]
pub fn num_abs(a: Num) -> R<Num> {
    match a {
        Num::I(x) => Ok(Num::I(abs(x)?)),
        Num::F(x) => Ok(Num::F(x.abs())),
    }
}

// Below, at or above zero, or a NaN
#[inline]
pub fn num_order(a: Num, b: Num) -> f64 {
    match (a, b) {
        (Num::F(x), Num::F(y)) => if x < y { -1.0 } else if x > y { 1.0 } else if x == y { 0.0 } else { f64::NAN },
        (Num::I(x), Num::I(y)) => if x < y { -1.0 } else if x > y { 1.0 } else { 0.0 },
        (Num::I(x), Num::F(y)) => order(x, y),
        (Num::F(x), Num::I(y)) => -order(y, x),
    }
}

pub fn gcd(a: i64, b: i64) -> R<i64> {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    if a > i64::MAX as u64 { Err(too_big()) } else { Ok(a as i64) }
}

pub fn power_modulo(base: i64, exp: i64, m: i64) -> R<i64> {
    if m == 0 {
        return Err(value_error("pow() 3rd argument cannot be 0"));
    }
    let wide = m as i128;
    let mut exp = exp;
    let mut square: i128 = base as i128 % wide;
    if exp < 0 {
        // The inverse, by Euclid's algorithm
        let (mut a, mut b) = (modulo(base, abs(m)?)? as i128, (m as i128).abs());
        let (mut x, mut y) = (1i128, 0i128);
        while b != 0 {
            let q = a / b;
            (a, b) = (b, a - q * b);
            (x, y) = (y, x - q * y);
        }
        if a != 1 {
            return Err(value_error("base is not invertible for the given modulus"));
        }
        square = x % wide;
        exp = neg(exp)?;
    }
    let mut acc: i128 = 1 % wide;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = acc * square % wide;
        }
        square = square * square % wide;
        exp >>= 1;
    }
    Ok(if acc != 0 && (acc < 0) != (m < 0) { (acc + wide) as i64 } else { acc as i64 })
}

// The integer part, as int() and the like take it from a float
pub fn float_int(x: f64) -> R<i64> {
    if x >= -9223372036854775808.0 && x < 9223372036854775808.0 {
        return Ok(x as i64);
    }
    match float_int_v(x)? {
        V::Int(i) => Ok(i),
        _ => Err(too_big()),
    }
}

pub fn float_int_v(x: f64) -> R<V> {
    if x != x {
        return Err(value_error("cannot convert float NaN to integer"));
    }
    if !is_finite(x) {
        return Err(raise(k::OVERFLOW_ERROR, "cannot convert float infinity to integer"));
    }
    if x >= -9223372036854775808.0 && x < 9223372036854775808.0 {
        return Ok(V::Int(x as i64));
    }
    Ok(Big::from_f64(x).into_v())
}

pub fn half_even(x: f64) -> f64 {
    let down = x.floor();
    let rest = x - down;
    if rest < 0.5 {
        down
    } else if rest > 0.5 {
        down + 1.0
    } else if down % 2.0 == 0.0 {
        down
    } else {
        down + 1.0
    }
}

pub fn round(x: f64) -> R<i64> {
    float_int(if is_finite(x) { half_even(x) } else { x })
}

pub fn round_to(x: f64, digits: i64) -> R<f64> {
    if !is_finite(x) || digits > 300 {
        return Ok(x);
    }
    if digits >= 0 {
        return Ok(match format!("{:.*}", digits as usize, x).parse::<f64>() {
            Ok(v) => v,
            Err(_) => x,
        });
    }
    // The digits of the whole part, where those that go decide how the rest is rounded
    let whole = format!("{:.0}", x.abs().trunc());
    let gone = digits.unsigned_abs() as usize;
    let mut out = 0.0;
    if digits >= -308 && gone <= whole.len() {
        let (kept, rest) = whole.split_at(whole.len() - gone);
        let first = rest.bytes().next().unwrap_or(b'0');
        let more = rest.bytes().skip(1).any(|c| c != b'0') || x.fract() != 0.0;
        let odd = kept.bytes().last().is_some_and(|c| c % 2 == 1);
        let up = first > b'5' || first == b'5' && (more || odd);
        let kept = Big::parse(kept, 10).unwrap_or(Big::from_i64(0)).add(&Big::from_i64(up as i64));
        out = format!("{}e{}", kept.text(10), gone).parse::<f64>().unwrap_or(0.0);
        if out.is_infinite() {
            return Err(raise(k::OVERFLOW_ERROR, "rounded value too large to represent"));
        }
    }
    Ok(if x.is_sign_negative() { -out } else { out })
}

// round() of an int to tens, hundreds and so on
pub fn round_int(x: i64, digits: i64) -> R<i64> {
    if digits >= 0 {
        return Ok(x);
    }
    if digits < -18 {
        return Ok(0);
    }
    let unit = power(10, -digits)?;
    let rest = modulo(x, unit)?;
    let down = x - rest;
    let up = rest > unit / 2 || (rest == unit / 2 && (down / unit) % 2 != 0);
    if up { add(down, unit) } else { Ok(down) }
}

// sum() of floats, with the correction that CPython has had since 3.12
pub struct FloatSum {
    total: f64,
    lost: f64,
}

impl FloatSum {
    pub fn new(from: f64) -> FloatSum {
        FloatSum { total: from, lost: 0.0 }
    }

    // The first float after an int
    pub fn begin(&mut self, x: f64) {
        self.total += x;
    }

    #[inline]
    pub fn add(&mut self, x: f64) {
        let t = self.total + x;
        if self.total.abs() >= x.abs() {
            self.lost += (self.total - t) + x;
        } else {
            self.lost += (x - t) + self.total;
        }
        self.total = t;
    }

    pub fn value(&self) -> f64 {
        if self.lost != 0.0 && is_finite(self.lost) { self.total + self.lost } else { self.total }
    }
}
