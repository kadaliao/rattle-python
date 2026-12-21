// Natural numbers for decimals: one below 10^38 is a u128, and a longer one has its digits in base 10^18,
// from the lowest.

use crate::Big;
use std::cmp::Ordering;

#[derive(Clone)]
pub enum Coef {
    Small(u128),
    Large(Vec<u64>),
}

// The part that a number loses with its last digits, next to one in the last place that stays
pub const NOTHING: u8 = 0;
pub const LITTLE: u8 = 1;
pub const HALF: u8 = 2;
pub const MUCH: u8 = 3;

// No number gets more digits than this.
pub const MOST_DIGITS: i64 = 2_000_000_000;

const LIMB: u64 = 1_000_000_000_000_000_000;

// The powers of ten that a u128 holds
pub const TENS: [u128; 39] = [
    1, 10, 100, 1000, 10000, 100000, 1000000, 10000000, 100000000, 1000000000, 10000000000, 100000000000,
    1000000000000, 10000000000000, 100000000000000, 1000000000000000, 10000000000000000, 100000000000000000,
    1000000000000000000, 10000000000000000000, 100000000000000000000, 1000000000000000000000, 10000000000000000000000,
    100000000000000000000000, 1000000000000000000000000, 10000000000000000000000000, 100000000000000000000000000,
    1000000000000000000000000000, 10000000000000000000000000000, 100000000000000000000000000000,
    1000000000000000000000000000000, 10000000000000000000000000000000, 100000000000000000000000000000000,
    1000000000000000000000000000000000, 10000000000000000000000000000000000, 100000000000000000000000000000000000,
    1000000000000000000000000000000000000, 10000000000000000000000000000000000000,
    100000000000000000000000000000000000000,
];

// A divisor of 64 bits: its value, that shifted left until its top bit is set, by how much, and the
// reciprocal of the shifted one, 2^128 / d - 2^64
#[derive(Clone, Copy)]
pub struct Divisor {
    value: u64,
    top: u64,
    shift: u32,
    inverse: u64,
}

const fn divisor(value: u64, top: u64, shift: u32, inverse: u64) -> Divisor {
    Divisor { value, top, shift, inverse }
}

// 10^0 to 10^19
static POWERS: [Divisor; 20] = [
    divisor(1, 9223372036854775808, 63, 18446744073709551615),
    divisor(10, 11529215046068469760, 60, 11068046444225730969),
    divisor(100, 14411518807585587200, 57, 5165088340638674452),
    divisor(1000, 18014398509481984000, 54, 442721857769029238),
    divisor(10000, 11258999068426240000, 50, 11776401416656177751),
    divisor(100000, 14073748835532800000, 47, 5731772318583031878),
    divisor(1000000, 17592186044416000000, 44, 896069040124515179),
    divisor(10000000, 10995116277760000000, 40, 12501756908424955256),
    divisor(100000000, 13743895347200000000, 37, 6312056711998053881),
    divisor(1000000000, 17179869184000000000, 34, 1360296554856532782),
    divisor(10000000000, 10737418240000000000, 30, 13244520931996183421),
    divisor(100000000000, 13421772800000000000, 27, 6906267930855036413),
    divisor(1000000000000, 16777216000000000000, 24, 1835665529942118807),
    divisor(10000000000000, 10485760000000000000, 20, 14005111292133121062),
    divisor(100000000000000, 13107200000000000000, 17, 7514740218964586526),
    divisor(1000000000000000, 16384000000000000000, 14, 2322443360429758898),
    divisor(10000000000000000, 10240000000000000000, 10, 14783955820913345206),
    divisor(100000000000000000, 12800000000000000000, 7, 8137815841988765842),
    divisor(1000000000000000000, 16000000000000000000, 4, 2820903858849102350),
    divisor(10000000000000000000, 10000000000000000000, 0, 15581492618384294730),
];

const BY_LIMB: Divisor = divisor(1000000000000000000, 16000000000000000000, 4, 2820903858849102350);

impl Divisor {
    // The value isn't zero.
    fn new(value: u64) -> Divisor {
        let shift = value.leading_zeros();
        let top = value << shift;
        // The quotient is 2^64 and more, which the cast takes off.
        let inverse = (u128::MAX / top as u128) as u64;
        Divisor { value, top, shift, inverse }
    }
}

// Divides high * 2^64 + low, where high is below the divisor: the quotient and the rest. This is the
// method of Moeller and Granlund, "Improved division by invariant integers".
#[inline]
fn div_step(high: u64, low: u64, by: &Divisor) -> (u64, u64) {
    let x = (((high as u128) << 64) | low as u128) << by.shift;
    let (x1, x0) = ((x >> 64) as u64, x as u64);
    let guess = (by.inverse as u128 * x1 as u128).wrapping_add(x);
    let mut q = ((guess >> 64) as u64).wrapping_add(1);
    let mut r = x0.wrapping_sub(q.wrapping_mul(by.top));
    if r > guess as u64 {
        q = q.wrapping_sub(1);
        r = r.wrapping_add(by.top);
    }
    if r >= by.top {
        q = q.wrapping_add(1);
        r = r.wrapping_sub(by.top);
    }
    (q, r >> by.shift)
}

#[inline]
fn div_wide(x: u128, by: &Divisor) -> (u128, u64) {
    let (high, low) = ((x >> 64) as u64, x as u64);
    if high == 0 {
        let q = low / by.value;
        return (q as u128, low - q * by.value);
    }
    let q1 = if high < by.value { 0 } else { high / by.value };
    let (q0, r) = div_step(high - q1 * by.value, low, by);
    (((q1 as u128) << 64) | q0 as u128, r)
}

// Splits a number below 10^18 * 2^64 in a limb and what goes to the next one.
#[inline]
fn split(x: u128) -> (u64, u64) {
    div_step((x >> 64) as u64, x as u64, &BY_LIMB)
}

#[inline]
pub fn digits_of(x: u128) -> i64 {
    if x == 0 {
        return 1;
    }
    let guess = ((128 - x.leading_zeros()) as usize * 1233) >> 12;
    guess as i64 + (x >= TENS[guess]) as i64
}

// What a number below 10^k is next to 10^k, where more digits after it may not be zeros
#[inline]
fn rest_of(x: u64, k: usize, more: bool) -> u8 {
    let half = if k == 0 { 0 } else { POWERS[k].value / 2 };
    if x == 0 {
        more as u8
    } else if x < half {
        LITTLE
    } else if x == half && !more {
        HALF
    } else {
        MUCH
    }
}

// Takes the last k digits off. There may have been others after them that weren't zeros.
#[inline]
pub fn cut(x: u128, k: i64, more: bool) -> (u128, u8) {
    if k <= 0 {
        return (x, more as u8);
    }
    if k >= 39 {
        return (0, if x == 0 && !more { NOTHING } else { LITTLE });
    }
    let k = k as usize;
    if k < 20 {
        let (q, r) = div_wide(x, &POWERS[k]);
        return (q, rest_of(r, k, more));
    }
    let (q, low) = div_wide(x, &POWERS[19]);
    let (q, r) = div_wide(q, &POWERS[k - 19]);
    (q, rest_of(r, k - 19, more || low != 0))
}

// Numbers of 256 bits, for products that a u128 doesn't hold

pub fn mul_wide(a: u128, b: u128) -> [u64; 4] {
    let (a1, a0) = (a >> 64, a as u64 as u128);
    let (b1, b0) = (b >> 64, b as u64 as u128);
    let low = a0 * b0;
    let (x, y) = (a0 * b1, a1 * b0);
    let middle = (low >> 64) + (x as u64 as u128) + (y as u64 as u128);
    let high = a1 * b1 + (x >> 64) + (y >> 64) + (middle >> 64);
    [low as u64, middle as u64, high as u64, (high >> 64) as u64]
}

#[inline]
fn div_words(x: &mut [u64; 4], by: &Divisor) -> u64 {
    let mut rest = 0;
    let mut i = 4;
    while i > 0 {
        i -= 1;
        if rest != 0 || x[i] != 0 {
            let (q, r) = if x[i] < by.value && rest == 0 { (0, x[i]) } else { div_step(rest, x[i], by) };
            x[i] = q;
            rest = r;
        }
    }
    rest
}

// Takes the last k digits off, which leaves less than 2^128.
pub fn cut_wide(x: [u64; 4], k: i64) -> (u128, u8) {
    let mut x = x;
    let mut k = k as usize;
    let mut more = false;
    while k > 19 {
        more |= div_words(&mut x, &POWERS[19]) != 0;
        k -= 19;
    }
    let r = div_words(&mut x, &POWERS[k]);
    (((x[1] as u128) << 64) | x[0] as u128, rest_of(r, k, more))
}

// a * 10^k / b, and whether that is exact. The quotient has less than 39 digits, and b isn't zero.
pub fn ratio(a: u128, k: i64, b: u128) -> (u128, bool) {
    let mut left = k as usize;
    if b >> 64 == 0 {
        let b = b as u64;
        let (mut q, mut r) = if a >> 64 == 0 {
            ((a as u64 / b) as u128, a as u64 % b)
        } else {
            (a / b as u128, (a % b as u128) as u64)
        };
        if b >> 32 == 0 {
            while left > 0 {
                let step = if left > 9 { 9 } else { left };
                let x = r * POWERS[step].value;
                q = q * TENS[step] + (x / b) as u128;
                r = x % b;
                left -= step;
            }
            return (q, r == 0);
        }
        let by = Divisor::new(b);
        while left > 0 {
            let step = if left > 19 { 19 } else { left };
            let x = r as u128 * TENS[step];
            let (d, rest) = div_step((x >> 64) as u64, x as u64, &by);
            q = q * TENS[step] + d as u128;
            r = rest;
            left -= step;
        }
        return (q, r == 0);
    }
    // The rest is below b, so there is room for as many digits as b has less than 38.
    let room = 38 - digits_of(b) as usize;
    if room == 0 {
        let (q, r) = divide(&limbs_of(a, left), &limbs_of(b, 0));
        return (small_of(&q), r.is_empty());
    }
    let (mut q, mut r) = if a < b { (0, a) } else { (a / b, a % b) };
    while left > 0 {
        let step = if left > room { room } else { left };
        let x = r * TENS[step];
        let d = x / b;
        q = q * TENS[step] + d;
        r = x - d * b;
        left -= step;
    }
    (q, r == 0)
}

fn limbs_of(x: u128, zeros: usize) -> Vec<u64> {
    let mut out = Vec::new();
    push_limbs(x, &mut out);
    shift_up(&out, zeros)
}

pub fn small_of(x: &[u64]) -> u128 {
    let mut out = 0u128;
    let mut i = x.len();
    while i > 0 {
        i -= 1;
        out = out.wrapping_mul(LIMB as u128).wrapping_add(x[i] as u128);
    }
    out
}

// Numbers of many limbs

fn trim(x: &mut Vec<u64>) {
    while let Some(0) = x.last() {
        x.pop();
    }
}

pub fn push_limbs(x: u128, out: &mut Vec<u64>) {
    let mut x = x;
    while x > 0 {
        let (q, r) = div_wide(x, &BY_LIMB);
        out.push(r);
        x = q;
    }
}

pub fn compare_limbs(a: &[u64], b: &[u64]) -> Ordering {
    if a.len() != b.len() {
        return a.len().cmp(&b.len());
    }
    let mut i = a.len();
    while i > 0 {
        i -= 1;
        if a[i] != b[i] {
            return a[i].cmp(&b[i]);
        }
    }
    Ordering::Equal
}

fn count_limbs(x: &[u64]) -> i64 {
    match x.last() {
        Some(top) => (x.len() as i64 - 1) * 18 + digits_of(*top as u128),
        None => 1,
    }
}

pub fn add_limbs(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (a, b) = if a.len() < b.len() { (b, a) } else { (a, b) };
    let mut out = Vec::with_capacity(a.len() + 1);
    let mut carry = 0;
    let mut i = 0;
    while i < a.len() {
        let mut x = a[i] + carry + if i < b.len() { b[i] } else { 0 };
        carry = 0;
        if x >= LIMB {
            x -= LIMB;
            carry = 1;
        }
        out.push(x);
        i += 1;
    }
    if carry > 0 {
        out.push(carry);
    }
    out
}

// a - b, where a is at least b
pub fn sub_limbs(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0;
    let mut i = 0;
    while i < a.len() {
        let y = borrow + if i < b.len() { b[i] } else { 0 };
        borrow = (a[i] < y) as u64;
        out.push(if borrow == 1 { a[i] + LIMB - y } else { a[i] - y });
        i += 1;
    }
    trim(&mut out);
    out
}

fn add_at(out: &mut Vec<u64>, a: &[u64], at: usize) {
    let mut carry = 0;
    let mut i = 0;
    while (i < a.len() || carry > 0) && at + i < out.len() {
        let mut x = out[at + i] + carry + if i < a.len() { a[i] } else { 0 };
        carry = 0;
        if x >= LIMB {
            x -= LIMB;
            carry = 1;
        }
        out[at + i] = x;
        i += 1;
    }
}

// Below so many limbs Karatsuba's method doesn't pay.
const FEW: usize = 32;

pub fn mul_limbs(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (a, b) = if a.len() < b.len() { (a, b) } else { (b, a) };
    if a.is_empty() {
        return Vec::new();
    }
    if a.len() < FEW {
        return mul_columns(a, b);
    }
    let half = (b.len() + 1) / 2;
    let mut out = vec![0; a.len() + b.len()];
    if a.len() <= half {
        let mut at = 0;
        for part in b.chunks(a.len()) {
            add_at(&mut out, &mul_limbs(a, part), at);
            at += a.len();
        }
        trim(&mut out);
        return out;
    }
    let (a0, a1) = (&a[..half], &a[half..]);
    let (b0, b1) = (&b[..half], &b[half..]);
    let low = mul_limbs(a0, b0);
    let high = mul_limbs(a1, b1);
    let both = mul_limbs(&add_limbs(a0, a1), &add_limbs(b0, b1));
    add_at(&mut out, &low, 0);
    add_at(&mut out, &sub_limbs(&sub_limbs(&both, &low), &high), half);
    add_at(&mut out, &high, 2 * half);
    trim(&mut out);
    out
}

// Adds up each column of the products before it splits the sum, which a u128 holds for up to 340 of them.
fn mul_columns(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (n, m) = (a.len(), b.len());
    let mut out = Vec::with_capacity(n + m);
    let mut carry = 0u128;
    let mut k = 0;
    while k + 1 < n + m {
        let from = if k < m { 0 } else { k - m + 1 };
        let to = if k < n { k + 1 } else { n };
        let mut sum = carry;
        for (x, y) in a[from..to].iter().zip(b[k + 1 - to..k + 1 - from].iter().rev()) {
            sum += *x as u128 * *y as u128;
        }
        let (q, r) = div_wide(sum, &BY_LIMB);
        out.push(r);
        carry = q;
        k += 1;
    }
    push_limbs(carry, &mut out);
    trim(&mut out);
    out
}

// Adds b to a, which doesn't have fewer limbs.
pub fn add_to(a: &mut Vec<u64>, b: &[u64]) {
    let mut carry = 0;
    let mut i = 0;
    while i < b.len() || (carry > 0 && i < a.len()) {
        let mut x = a[i] + carry + if i < b.len() { b[i] } else { 0 };
        carry = 0;
        if x >= LIMB {
            x -= LIMB;
            carry = 1;
        }
        a[i] = x;
        i += 1;
    }
    if carry > 0 {
        a.push(carry);
    }
}

pub fn mul_one(a: &[u64], by: u64) -> Vec<u64> {
    let mut out = Vec::with_capacity(a.len() + 1);
    let mut carry = 0;
    for x in a.iter() {
        let (high, low) = split(*x as u128 * by as u128 + carry as u128);
        out.push(low);
        carry = high;
    }
    if carry > 0 {
        out.push(carry);
    }
    out
}

// Divides by a small number that isn't zero, and returns the rest.
pub fn divide_by(a: &mut Vec<u64>, by: u64) -> u64 {
    let by = Divisor::new(by);
    let mut rest = 0;
    for x in a.iter_mut().rev() {
        let sum = rest as u128 * LIMB as u128 + *x as u128;
        (*x, rest) = div_step((sum >> 64) as u64, sum as u64, &by);
    }
    trim(a);
    rest
}

pub fn div_one(a: &[u64], by: u64) -> (Vec<u64>, u64) {
    let mut out = a.to_vec();
    let rest = divide_by(&mut out, by);
    (out, rest)
}

// a * 10^n
pub fn shift_up(a: &[u64], n: usize) -> Vec<u64> {
    if a.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(a.len() + n / 18 + 1);
    out.resize(n / 18, 0);
    if n % 18 == 0 {
        out.extend_from_slice(a);
        return out;
    }
    let (up, down) = (POWERS[n % 18].value, POWERS[18 - n % 18].value);
    let mut carry = 0;
    for x in a.iter() {
        let high = *x / down;
        out.push((*x - high * down) * up + carry);
        carry = high;
    }
    if carry > 0 {
        out.push(carry);
    }
    out
}

pub fn shift_down(a: &[u64], n: usize) -> (Vec<u64>, u8) {
    let (skip, digits) = (n / 18, n % 18);
    let limb = |i: usize| if i < a.len() { a[i] } else { 0 };
    let any = |count: usize| a.iter().take(count).any(|x| *x != 0);
    if digits == 0 {
        if skip == 0 {
            return (a.to_vec(), NOTHING);
        }
        let rest = rest_of(limb(skip - 1), 18, any(skip - 1));
        return (if skip < a.len() { a[skip..].to_vec() } else { Vec::new() }, rest);
    }
    let (up, down) = (POWERS[18 - digits].value, POWERS[digits].value);
    let rest = rest_of(limb(skip) % down, digits, any(skip));
    let mut out = Vec::new();
    let mut i = skip;
    while i < a.len() {
        out.push(a[i] / down + limb(i + 1) % down * up);
        i += 1;
    }
    trim(&mut out);
    (out, rest)
}

// The quotient and the rest. The divisor isn't zero.
pub fn divide(a: &[u64], b: &[u64]) -> (Vec<u64>, Vec<u64>) {
    if compare_limbs(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    let m = b.len();
    if m == 1 {
        let (q, r) = div_one(a, b[0]);
        return (q, if r == 0 { Vec::new() } else { vec![r] });
    }
    // The first limb of the divisor has to be large.
    let scale = LIMB / (b[m - 1] + 1);
    let (a, b) = (mul_one(a, scale), mul_one(b, scale));
    let (q, r) = divide_scaled(a, &b);
    if scale == 1 {
        return (q, r);
    }
    (q, div_one(&r, scale).0)
}

// Below so many limbs dividing by halves doesn't pay.
const FEW_TO_DIVIDE: usize = 20;

fn divide_scaled(a: Vec<u64>, b: &[u64]) -> (Vec<u64>, Vec<u64>) {
    let m = b.len();
    let more = if a.len() > m { a.len() - m } else { 0 };
    if m < 2 * FEW_TO_DIVIDE || more < FEW_TO_DIVIDE {
        return divide_digits(a, b);
    }
    if more + 2 < m {
        // The last limbs hardly change such a short quotient.
        let skip = m - more - 2;
        let mut q = divide_scaled(a[skip..].to_vec(), &b[skip..]).0;
        let mut product = mul_limbs(&q, b);
        while compare_limbs(&product, &a) == Ordering::Greater {
            q = sub_limbs(&q, &[1]);
            product = sub_limbs(&product, b);
        }
        return (q, sub_limbs(&a, &product));
    }
    // Zeros that make the number of limbs one that can be halved often enough
    let mut size = 1;
    while size * FEW_TO_DIVIDE < m {
        size *= 2;
    }
    let pad = (size - m % size) % size;
    let (a, b, m) = (join(&a, &[], pad), join(b, &[], pad), m + pad);
    let mut q = vec![0; a.len()];
    let mut rest = Vec::new();
    for (i, part) in a.chunks(m).enumerate().rev() {
        let (own, r) = divide_halves(join(&rest, part, part.len()), &b, m);
        q[i * m..i * m + own.len()].copy_from_slice(&own);
        rest = r;
    }
    trim(&mut q);
    (q, split_at(&rest, pad).0.to_vec())
}

// The method of Burnikel and Ziegler: the divisor has n limbs, and the quotient no more than that.
fn divide_halves(a: Vec<u64>, b: &[u64], n: usize) -> (Vec<u64>, Vec<u64>) {
    if n < 2 * FEW_TO_DIVIDE || n % 2 == 1 {
        return divide_digits(a, b);
    }
    let half = n / 2;
    let (high, low) = split_at(&a, half);
    let (q1, rest) = divide_part(high, b, half);
    let (q0, rest) = divide_part(&join(&rest, low, half), b, half);
    (join(&q1, &q0, half), rest)
}

// Here the divisor has twice as many limbs as the quotient.
fn divide_part(a: &[u64], b: &[u64], half: usize) -> (Vec<u64>, Vec<u64>) {
    let (b1, b0) = split_at(b, half);
    let (high, low) = split_at(a, half);
    let (mut q, rest) = if compare_limbs(split_at(high, half).0, b1) == Ordering::Less {
        divide_halves(high.to_vec(), b1, half)
    } else {
        (vec![LIMB - 1; half], sub_limbs(&add_limbs(high, b1), &join(b1, &[], half)))
    };
    let product = mul_limbs(&q, b0);
    let mut rest = join(&rest, low, half);
    while compare_limbs(&rest, &product) == Ordering::Less {
        q = sub_limbs(&q, &[1]);
        rest = add_limbs(&rest, b);
    }
    (q, sub_limbs(&rest, &product))
}

// high * 10^(18 * size) + low
fn join(high: &[u64], low: &[u64], size: usize) -> Vec<u64> {
    let mut out = low.to_vec();
    if !high.is_empty() {
        out.resize(size, 0);
        out.extend_from_slice(high);
    }
    trim(&mut out);
    out
}

fn split_at(a: &[u64], size: usize) -> (&[u64], &[u64]) {
    if a.len() <= size { (&[], a) } else { (&a[size..], &a[..size]) }
}

// Knuth's algorithm D, for a divisor whose first limb is at least half of the largest one
fn divide_digits(a: Vec<u64>, b: &[u64]) -> (Vec<u64>, Vec<u64>) {
    if compare_limbs(&a, b) == Ordering::Less {
        return (Vec::new(), a);
    }
    let m = b.len();
    let mut a = a;
    let want = a.len() + 1;
    a.resize(want, 0);
    let top = Divisor::new(b[m - 1]);
    let next = b[m - 2] as u128;
    let steps = want - m;
    let mut q = vec![0; steps];
    let mut j = steps;
    while j > 0 {
        j -= 1;
        let x = a[j + m] as u128 * LIMB as u128 + a[j + m - 1] as u128;
        let (mut guess, mut rest) = div_step((x >> 64) as u64, x as u64, &top);
        while guess >= LIMB || guess as u128 * next > rest as u128 * LIMB as u128 + a[j + m - 2] as u128 {
            guess -= 1;
            rest += top.value;
            if rest >= LIMB {
                break;
            }
        }
        if guess == 0 {
            continue;
        }
        let part = &mut a[j..j + m + 1];
        let mut carry = 0;
        let mut borrow = 0;
        for (x, y) in part.iter_mut().zip(b.iter()) {
            let (high, low) = split(guess as u128 * *y as u128 + carry as u128);
            carry = high;
            let low = low + borrow;
            borrow = (*x < low) as u64;
            *x = if borrow == 1 { *x + LIMB - low } else { *x - low };
        }
        let last = carry + borrow;
        if part[m] < last {
            guess -= 1;
            let mut carry = 0;
            for (x, y) in part.iter_mut().zip(b.iter()) {
                let mut sum = *x + *y + carry;
                carry = 0;
                if sum >= LIMB {
                    sum -= LIMB;
                    carry = 1;
                }
                *x = sum;
            }
        }
        part[m] = 0;
        q[j] = guess;
    }
    trim(&mut q);
    trim(&mut a);
    (q, a)
}

fn root_128(x: u128) -> u128 {
    let mut r = (x as f64).sqrt() as u128;
    // The estimate has 53 good bits, and a step of Newton's method doubles them.
    if r > 0 {
        r = (r + x / r) / 2;
    }
    while match r.checked_mul(r) {
        Some(square) => square > x,
        None => true,
    } {
        r -= 1;
    }
    while match (r + 1).checked_mul(r + 1) {
        Some(square) => square <= x,
        None => false,
    } {
        r += 1;
    }
    r
}

// The square root of x * 10^zeros, rounded down, and whether it is exact. It has `digits` of them, up to 37.
pub fn root_small(x: u128, zeros: i64, digits: i64) -> (u128, bool) {
    let low = digits - 19;
    if low <= 0 {
        let x = x * TENS[zeros as usize];
        let r = root_128(x);
        return (r, r * r == x);
    }
    // The root of the first digits, and then the others by a division
    let gone = 2 * low - zeros;
    let (high, rest) = if gone <= 0 {
        (x * TENS[-gone as usize], 0)
    } else {
        let unit = TENS[gone as usize];
        (x / unit, x % unit * TENS[zeros as usize])
    };
    let unit = TENS[low as usize];
    let first = root_128(high);
    let left = (high - first * first) * unit + rest / unit;
    let more = left / (2 * first);
    let mut out = first * unit + more;
    let mut left = ((left - more * 2 * first) * unit + rest % unit) as i128 - (more * more) as i128;
    while left < 0 {
        out -= 1;
        left += 2 * out as i128 + 1;
    }
    (out, left == 0)
}

// The square root, rounded down
fn root(x: &Coef) -> Coef {
    let limbs = match x {
        Coef::Small(x) => return Coef::Small(root_128(*x)),
        Coef::Large(limbs) => limbs,
    };
    // The root of about half of the digits, and then one step of Newton's method
    let drop = count_limbs(limbs) as usize / 4 - 1;
    let start = root(&x.down(drop as i64 * 2).0).limbs();
    let guess = shift_up(&start, drop);
    let sum = add_limbs(&guess, &divide(limbs, &guess).0);
    let mut out = div_one(&sum, 2).0;
    while compare_limbs(&mul_limbs(&out, &out), limbs) == Ordering::Greater {
        out = sub_limbs(&out, &[1]);
    }
    loop {
        let next = add_limbs(&out, &[1]);
        if compare_limbs(&mul_limbs(&next, &next), limbs) == Ordering::Greater {
            return Coef::of_limbs(out);
        }
        out = next;
    }
}

// The number of zeros at the end, up to some number of them, and what is before
fn zeros_128(x: u128, most: i64) -> (u128, i64) {
    let (mut x, mut count) = (x, 0);
    while x >> 64 != 0 && count + 19 <= most {
        let (q, r) = div_wide(x, &POWERS[19]);
        if r != 0 {
            break;
        }
        x = q;
        count += 19;
    }
    while x >> 64 != 0 && count < most {
        let (q, r) = div_wide(x, &POWERS[1]);
        if r != 0 {
            return (x, count);
        }
        x = q;
        count += 1;
    }
    if x >> 64 != 0 {
        return (x, count);
    }
    let mut x = x as u64;
    while count + 8 <= most && x % 100_000_000 == 0 {
        x /= 100_000_000;
        count += 8;
    }
    while count < most && x % 10 == 0 {
        x /= 10;
        count += 1;
    }
    (x as u128, count)
}

// Writes the last digits of a number to the end of a slice, and says where they start.
fn write_low(x: u64, out: &mut [u8]) -> usize {
    let mut x = x;
    let mut i = out.len();
    while x >= 10 && i > 1 {
        let pair = (x % 100) as u8;
        x /= 100;
        i -= 2;
        out[i] = b'0' + pair / 10;
        out[i + 1] = b'0' + pair % 10;
    }
    if (x > 0 || i == out.len()) && i > 0 {
        i -= 1;
        out[i] = b'0' + x as u8;
    }
    i
}

// The digits of a number below 10^38, at the end of the slice
fn write_small(x: u128, out: &mut [u8; 40]) -> usize {
    if x < TENS[18] {
        return write_low(x as u64, out);
    }
    let (high, low) = div_wide(x, &BY_LIMB);
    *out = [b'0'; 40];
    write_low(low, &mut out[22..]);
    if high < TENS[18] {
        return write_low(high as u64, &mut out[..22]);
    }
    let (top, middle) = div_wide(high, &BY_LIMB);
    write_low(middle, &mut out[4..22]);
    write_low(top as u64, &mut out[..4])
}

impl Coef {
    // Limbs from the lowest, none of them zero at the end
    pub fn of_limbs(limbs: Vec<u64>) -> Coef {
        let mut limbs = limbs;
        trim(&mut limbs);
        if limbs.len() < 3 || (limbs.len() == 3 && limbs[2] < 100) {
            return Coef::Small(small_of(&limbs));
        }
        Coef::Large(limbs)
    }

    pub fn of(x: u128) -> Coef {
        if x < TENS[38] {
            return Coef::Small(x);
        }
        let mut limbs = Vec::new();
        push_limbs(x, &mut limbs);
        Coef::Large(limbs)
    }

    pub fn limbs(&self) -> Vec<u64> {
        match self {
            Coef::Small(x) => {
                let mut out = Vec::new();
                push_limbs(*x, &mut out);
                out
            }
            Coef::Large(limbs) => limbs.clone(),
        }
    }

    #[inline]
    pub fn is_zero(&self) -> bool {
        matches!(self, Coef::Small(0))
    }

    // How many digits it has, which is one for zero
    #[inline]
    pub fn digits(&self) -> i64 {
        match self {
            Coef::Small(x) => digits_of(*x),
            Coef::Large(limbs) => count_limbs(limbs),
        }
    }

    pub fn last_digit(&self) -> u64 {
        match self {
            Coef::Small(x) => if *x >> 64 == 0 { *x as u64 % 10 } else { div_wide(*x, &POWERS[1]).1 },
            Coef::Large(limbs) => limbs[0] % 10,
        }
    }

    pub fn compare(&self, other: &Coef) -> Ordering {
        match (self, other) {
            (Coef::Small(a), Coef::Small(b)) => a.cmp(b),
            (Coef::Small(_), _) => Ordering::Less,
            (_, Coef::Small(_)) => Ordering::Greater,
            (Coef::Large(a), Coef::Large(b)) => compare_limbs(a, b),
        }
    }

    pub fn add(&self, other: &Coef) -> Coef {
        if let (Coef::Small(a), Coef::Small(b)) = (self, other) {
            return Coef::of(*a + *b);
        }
        Coef::of_limbs(add_limbs(&self.limbs(), &other.limbs()))
    }

    // self - other, where that isn't negative
    pub fn sub(&self, other: &Coef) -> Coef {
        if let (Coef::Small(a), Coef::Small(b)) = (self, other) {
            return Coef::Small(a.wrapping_sub(*b));
        }
        Coef::of_limbs(sub_limbs(&self.limbs(), &other.limbs()))
    }

    pub fn mul(&self, other: &Coef) -> Coef {
        match (self, other) {
            (Coef::Small(a), Coef::Small(b)) => {
                if let Some(x) = a.checked_mul(*b) {
                    return Coef::of(x);
                }
                Coef::of_limbs(mul_limbs(&self.limbs(), &other.limbs()))
            }
            (Coef::Large(a), Coef::Large(b)) => Coef::of_limbs(mul_limbs(a, b)),
            (Coef::Large(a), _) => Coef::of_limbs(mul_limbs(a, &other.limbs())),
            (_, Coef::Large(b)) => Coef::of_limbs(mul_limbs(&self.limbs(), b)),
        }
    }

    // The quotient and the rest. The divisor isn't zero.
    pub fn divmod(&self, other: &Coef) -> (Coef, Coef) {
        if let (Coef::Small(a), Coef::Small(b)) = (self, other) {
            if *b >> 64 == 0 && *a >> 64 == 0 {
                let (a, b) = (*a as u64, *b as u64);
                return (Coef::Small((a / b) as u128), Coef::Small((a % b) as u128));
            }
            return (Coef::Small(*a / *b), Coef::Small(*a % *b));
        }
        let (q, r) = divide(&self.limbs(), &other.limbs());
        (Coef::of_limbs(q), Coef::of_limbs(r))
    }

    // self * 10^n, or None if that has too many digits
    pub fn up(&self, n: i64) -> Option<Coef> {
        if n <= 0 || self.is_zero() {
            return Some(self.clone());
        }
        if n > MOST_DIGITS || self.digits() + n > MOST_DIGITS {
            return None;
        }
        if let Coef::Small(x) = self {
            if digits_of(*x) + n <= 38 {
                return Some(Coef::Small(*x * TENS[n as usize]));
            }
        }
        Some(Coef::of_limbs(shift_up(&self.limbs(), n as usize)))
    }

    // Takes the last n digits off.
    pub fn down(&self, n: i64) -> (Coef, u8) {
        match self {
            Coef::Small(x) => {
                let (q, rest) = cut(*x, n, false);
                (Coef::Small(q), rest)
            }
            Coef::Large(_) if n <= 0 => (self.clone(), NOTHING),
            Coef::Large(limbs) => {
                if n > limbs.len() as i64 * 18 {
                    return (Coef::Small(0), LITTLE);
                }
                let (out, rest) = shift_down(limbs, n as usize);
                (Coef::of_limbs(out), rest)
            }
        }
    }

    // The last n digits
    pub fn tail(&self, n: i64) -> Coef {
        if n >= self.digits() {
            return self.clone();
        }
        match self {
            Coef::Small(x) => Coef::Small(*x % TENS[n as usize]),
            Coef::Large(limbs) => {
                let n = n as usize;
                let mut out = limbs[..n / 18].to_vec();
                if n % 18 > 0 {
                    out.push(limbs[n / 18] % POWERS[n % 18].value);
                }
                Coef::of_limbs(out)
            }
        }
    }

    pub fn next(&self) -> Coef {
        self.add(&Coef::Small(1))
    }

    // Takes zeros off the end, no more than some number of them, and says how many went.
    pub fn strip(&self, most: i64) -> (Coef, i64) {
        match self {
            Coef::Small(0) => (Coef::Small(0), 0),
            Coef::Small(x) => {
                let (x, count) = zeros_128(*x, most);
                (Coef::Small(x), count)
            }
            Coef::Large(limbs) => {
                let mut count = 0;
                let mut i = 0;
                while i < limbs.len() && limbs[i] == 0 {
                    count += 18;
                    i += 1;
                }
                if i < limbs.len() {
                    count += zeros_128(limbs[i] as u128, 18).1;
                }
                let count = if count > most { most } else { count };
                (self.down(count).0, count)
            }
        }
    }

    pub fn is_power_of_ten(&self) -> bool {
        matches!(self.strip(i64::MAX).0, Coef::Small(1))
    }

    pub fn root(&self) -> Coef {
        root(self)
    }

    pub fn power(&self, n: u64) -> Coef {
        let mut out = Coef::Small(1);
        let mut base = self.clone();
        let mut n = n;
        while n > 0 {
            if n & 1 == 1 {
                out = out.mul(&base);
            }
            n >>= 1;
            if n > 0 {
                base = base.mul(&base);
            }
        }
        out
    }

    pub fn to_u64(&self) -> Option<u64> {
        match self {
            Coef::Small(x) if *x >> 64 == 0 => Some(*x as u64),
            _ => None,
        }
    }

    // Digits from '0' to '9'
    pub fn parse(text: &[u8]) -> Coef {
        let mut from = 0;
        while from < text.len() && text[from] == b'0' {
            from += 1;
        }
        let text = &text[from..];
        let mut out = Vec::new();
        let mut end = text.len();
        let mut small = 0u128;
        while end > 0 {
            let start = if end > 18 { end - 18 } else { 0 };
            let mut x = 0u64;
            for c in text[start..end].iter() {
                x = x * 10 + (*c - b'0') as u64;
            }
            if text.len() <= 36 {
                small += if end == text.len() { x as u128 } else { x as u128 * LIMB as u128 };
            } else {
                out.push(x);
            }
            end = start;
        }
        if text.len() <= 36 { Coef::Small(small) } else { Coef::of_limbs(out) }
    }

    pub fn write(&self, out: &mut Vec<u8>) {
        match self {
            Coef::Small(x) => {
                let mut digits = [0; 40];
                let from = write_small(*x, &mut digits);
                out.extend_from_slice(&digits[from..]);
            }
            Coef::Large(limbs) => {
                let mut i = limbs.len();
                while i > 0 {
                    i -= 1;
                    let mut part = [b'0'; 18];
                    let from = write_low(limbs[i], &mut part);
                    out.extend_from_slice(if i + 1 == limbs.len() { &part[from..] } else { &part });
                }
            }
        }
    }

    // Calls the function with the digits.
    #[inline]
    pub fn with_digits<T>(&self, f: impl FnOnce(&[u8]) -> T) -> T {
        if let Coef::Small(x) = self {
            let mut digits = [0; 40];
            let from = write_small(*x, &mut digits);
            return f(&digits[from..]);
        }
        let mut digits = Vec::new();
        self.write(&mut digits);
        f(&digits)
    }

    pub fn from_big(v: &Big) -> Coef {
        match v.to_i64() {
            Some(i) => Coef::Small(i.unsigned_abs() as u128),
            None => Coef::parse(v.text(10).trim_start_matches('-').as_bytes()),
        }
    }

    pub fn to_big(&self) -> Big {
        match self {
            Coef::Small(x) if *x >> 64 == 0 => Big::from_u64(*x as u64, false),
            Coef::Small(x) => Big::from_u64((*x >> 64) as u64, false).shl(64).add(&Big::from_u64(*x as u64, false)),
            Coef::Large(limbs) => big_of_limbs(limbs),
        }
    }

    // The value modulo a number below 2^61
    pub fn modulo(&self, by: u64) -> u64 {
        match self {
            Coef::Small(x) => if *x >> 64 == 0 { *x as u64 % by } else { (*x % by as u128) as u64 },
            Coef::Large(limbs) => {
                let mut out = 0u64;
                let mut i = limbs.len();
                while i > 0 {
                    i -= 1;
                    out = ((out as u128 * LIMB as u128 + limbs[i] as u128) % by as u128) as u64;
                }
                out
            }
        }
    }
}

fn big_of_limbs(limbs: &[u64]) -> Big {
    if limbs.len() < 9 {
        let base = Big::from_u64(LIMB, false);
        let mut out = Big::from_i64(0);
        let mut i = limbs.len();
        while i > 0 {
            i -= 1;
            out = out.mul(&base).add(&Big::from_u64(limbs[i], false));
        }
        return out;
    }
    let half = limbs.len() / 2;
    let scale = Big::from_u64(LIMB, false).power(half as u64);
    big_of_limbs(&limbs[half..]).mul(&scale).add(&big_of_limbs(&limbs[..half]))
}
