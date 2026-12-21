// Integers of any size: a sign, and the digits in base 2^32 from the lowest.

use crate::*;
use std::cmp::Ordering;
use std::rc::Rc;

#[derive(Clone, PartialEq)]
pub struct Big {
    negative: bool,
    digits: Vec<u32>,
}

fn trim(digits: &mut Vec<u32>) {
    while let Some(0) = digits.last() {
        digits.pop();
    }
}

fn compare_digits(a: &[u32], b: &[u32]) -> Ordering {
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

fn add_digits(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (a, b) = if a.len() < b.len() { (b, a) } else { (a, b) };
    let mut out = Vec::with_capacity(a.len() + 1);
    let mut carry = 0u64;
    for (x, y) in a.iter().zip(b.iter()) {
        let sum = *x as u64 + *y as u64 + carry;
        out.push(sum as u32);
        carry = sum >> 32;
    }
    let mut i = b.len();
    while i < a.len() && carry > 0 {
        let sum = a[i] as u64 + carry;
        out.push(sum as u32);
        carry = sum >> 32;
        i += 1;
    }
    out.extend_from_slice(&a[i..]);
    if carry > 0 {
        out.push(carry as u32);
    }
    out
}

// a - b, where a is at least b
fn sub_digits(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i64;
    let mut i = 0;
    while i < a.len() {
        let y = if i < b.len() { b[i] as i64 } else { 0 };
        let mut d = a[i] as i64 - y - borrow;
        borrow = 0;
        if d < 0 {
            d += 1 << 32;
            borrow = 1;
        }
        out.push(d as u32);
        i += 1;
    }
    trim(&mut out);
    out
}

// Two digits as one of 64 bits
#[inline]
fn pair(d: &[u32]) -> u64 {
    d[0] as u64 | (d[1] as u64) << 32
}

// out += x * b, where the two digits of `out` after those of b are still 0
fn add_row(out: &mut [u32], x: u64, b: &[u32]) {
    let n = b.len();
    let mut carry = 0u64;
    for (o, d) in out.chunks_exact_mut(2).zip(b.chunks_exact(2)) {
        let t = x as u128 * pair(d) as u128 + pair(o) as u128 + carry as u128;
        o[0] = t as u32;
        o[1] = (t >> 32) as u32;
        carry = (t >> 64) as u64;
    }
    if n % 2 == 0 {
        out[n] = carry as u32;
        out[n + 1] = (carry >> 32) as u32;
    } else {
        let t = x as u128 * b[n - 1] as u128 + out[n - 1] as u128 + carry as u128;
        out[n - 1] = t as u32;
        out[n] = (t >> 32) as u32;
        out[n + 1] = (t >> 64) as u32;
    }
}

fn mul_digits(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (a, b) = if a.len() > b.len() { (b, a) } else { (a, b) };
    if a.is_empty() {
        return Vec::new();
    }
    let half = (b.len() + 1) / 2;
    if a.len() < 80 || a.len() <= half {
        let mut out = vec![0u32; a.len() + b.len() + 1];
        let mut i = 0;
        while i + 1 < a.len() {
            add_row(&mut out[i..], pair(&a[i..]), b);
            i += 2;
        }
        if i < a.len() {
            add_row(&mut out[i..], a[i] as u64, b);
        }
        trim(&mut out);
        return out;
    }
    // Karatsuba's three products of halves
    let (a0, a1) = (low(a, half), &a[half..]);
    let (b0, b1) = (low(b, half), &b[half..]);
    let p0 = mul_digits(&a0, &b0);
    let p2 = mul_digits(a1, b1);
    let p1 = mul_digits(&add_digits(&a0, a1), &add_digits(&b0, b1));
    let middle = sub_digits(&sub_digits(&p1, &p0), &p2);
    let mut out = vec![0u32; a.len() + b.len() + 1];
    add_at(&mut out, &p0, 0);
    add_at(&mut out, &middle, half);
    add_at(&mut out, &p2, 2 * half);
    trim(&mut out);
    out
}

fn low(a: &[u32], n: usize) -> Vec<u32> {
    let mut out = a[..n].to_vec();
    trim(&mut out);
    out
}

fn add_at(out: &mut Vec<u32>, a: &[u32], at: usize) {
    let mut carry = 0u64;
    let mut i = 0;
    while i < a.len() || carry > 0 {
        let x = if i < a.len() { a[i] as u64 } else { 0 };
        let sum = out[at + i] as u64 + x + carry;
        out[at + i] = sum as u32;
        carry = sum >> 32;
        i += 1;
    }
}

// Divides in place by a small number, and returns the rest.
fn div_small(a: &mut Vec<u32>, b: u32) -> u32 {
    let mut rest = 0u64;
    let mut i = a.len();
    while i > 0 {
        i -= 1;
        let x = (rest << 32) | a[i] as u64;
        a[i] = (x / b as u64) as u32;
        rest = x % b as u64;
    }
    trim(a);
    rest as u32
}

fn shl_digits(a: &[u32], by: usize) -> Vec<u32> {
    if a.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u32; by / 32];
    let bits = by % 32;
    if bits == 0 {
        out.extend_from_slice(a);
        return out;
    }
    let mut carry = 0u32;
    for x in a.iter() {
        out.push((*x << bits) | carry);
        carry = *x >> (32 - bits);
    }
    if carry > 0 {
        out.push(carry);
    }
    out
}

fn shr_digits(a: &[u32], by: usize) -> Vec<u32> {
    let skip = by / 32;
    let bits = by % 32;
    let mut out = Vec::new();
    let mut i = skip;
    while i < a.len() {
        let high = if bits > 0 && i + 1 < a.len() { a[i + 1] << (32 - bits) } else { 0 };
        out.push((a[i] >> bits) | high);
        i += 1;
    }
    trim(&mut out);
    out
}

// Knuth's algorithm D: the quotient and the rest
fn divmod_digits(a: &[u32], b: &[u32]) -> (Vec<u32>, Vec<u32>) {
    if compare_digits(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    if b.len() == 1 {
        let mut q = a.to_vec();
        let r = div_small(&mut q, b[0]);
        return (q, if r == 0 { Vec::new() } else { vec![r] });
    }
    let shift = b[b.len() - 1].leading_zeros() as usize;
    let b = shl_digits(b, shift);
    let mut a = shl_digits(a, shift);
    a.push(0);
    let m = b.len();
    let steps = a.len() - m;
    let mut q = vec![0u32; steps];
    let top = b[m - 1] as u64;
    let next = b[m - 2] as u64;
    let mut j = steps;
    while j > 0 {
        j -= 1;
        let high = ((a[j + m] as u64) << 32) | a[j + m - 1] as u64;
        let mut guess = high / top;
        let mut rest = high % top;
        while guess >> 32 != 0 || guess * next > ((rest << 32) | a[j + m - 2] as u64) {
            guess -= 1;
            rest += top;
            if rest >> 32 != 0 {
                break;
            }
        }
        let mut borrow = 0i64;
        let mut carry = 0u64;
        let part = &mut a[j..];
        let mut i = 0;
        while i < m {
            let p = guess * b[i] as u64 + carry;
            carry = p >> 32;
            let d = part[i] as i64 - borrow - (p & 0xffff_ffff) as i64;
            part[i] = d as u32;
            borrow = if d < 0 { 1 } else { 0 };
            i += 1;
        }
        let d = part[m] as i64 - borrow - carry as i64;
        part[m] = d as u32;
        if d < 0 {
            guess -= 1;
            let mut carry = 0u64;
            let mut i = 0;
            while i < m {
                let sum = part[i] as u64 + b[i] as u64 + carry;
                part[i] = sum as u32;
                carry = sum >> 32;
                i += 1;
            }
            part[m] = (part[m] as u64 + carry) as u32;
        }
        q[j] = guess as u32;
    }
    trim(&mut q);
    trim(&mut a);
    (q, shr_digits(&a, shift))
}

// The greatest common divisor by Lehmer's method: the first 62 bits of both numbers tell many steps of
// Euclid's algorithm at once.
fn gcd_digits(a: Vec<u32>, b: Vec<u32>) -> Vec<u32> {
    let (mut a, mut b) = if compare_digits(&a, &b) == Ordering::Less { (b, a) } else { (a, b) };
    while a.len() > 2 {
        if b.is_empty() {
            return a;
        }
        let shift = 32 * a.len() - 62 - a[a.len() - 1].leading_zeros() as usize;
        let (mut x, mut y) = (bits_from(&a, shift) as i64, bits_from(&b, shift) as i64);
        // The numbers after the steps are p * a - q * b and s * b - r * a, or the opposite if `odd`.
        let (mut p, mut q, mut r, mut s) = (1i64, 0i64, 0i64, 1i64);
        let mut odd = false;
        while y != r {
            let times = (x + (p - 1)) / (y - r);
            let next = q + times * s;
            let rest = x - times * y;
            if next > rest {
                break;
            }
            (x, y) = (y, rest);
            (p, q, r, s) = (s, r, next, p + times * r);
            odd = !odd;
        }
        if r == 0 {
            let rest = divmod_digits(&a, &b).1;
            a = b;
            b = rest;
            continue;
        }
        let (next_a, next_b) = if odd {
            (combine(&b, p, &a, q), combine(&a, s, &b, r))
        } else {
            (combine(&a, p, &b, q), combine(&b, s, &a, r))
        };
        a = next_a;
        b = next_b;
    }
    let size = |d: &[u32]| d.iter().rev().fold(0u64, |acc, x| acc << 32 | *x as u64);
    Big::from_u64(gcd_64(size(&a), size(&b)), false).digits
}

// The 62 bits from a place on
fn bits_from(a: &[u32], shift: usize) -> u64 {
    let (at, by) = (shift / 32, shift % 32);
    let mut out = 0u128;
    for i in 0..3 {
        if let Some(d) = a.get(at + i) {
            out |= (*d as u128) << (32 * i);
        }
    }
    (out >> by) as u64 & ((1 << 62) - 1)
}

// a * x - b * y, which isn't negative
fn combine(a: &[u32], x: i64, b: &[u32], y: i64) -> Vec<u32> {
    let len = a.len().max(b.len());
    let mut out = Vec::with_capacity(len);
    let mut carry = 0i128;
    for i in 0..len {
        let (d, e) = (a.get(i).copied().unwrap_or(0), b.get(i).copied().unwrap_or(0));
        carry += d as i128 * x as i128 - e as i128 * y as i128;
        out.push(carry as u32);
        carry >>= 32;
    }
    trim(&mut out);
    out
}

impl Big {
    pub fn gcd(&self, other: &Big) -> Big {
        Big::make(false, gcd_digits(self.digits.clone(), other.digits.clone()))
    }

    pub fn scaled(&self, by: i64) -> Big {
        let size = by.unsigned_abs() as u128;
        let mut out = Vec::with_capacity(self.digits.len() + 2);
        let mut carry = 0u128;
        for d in self.digits.iter() {
            carry += *d as u128 * size;
            out.push(carry as u32);
            carry >>= 32;
        }
        out.push(carry as u32);
        out.push((carry >> 32) as u32);
        trim(&mut out);
        Big::make(self.negative != (by < 0), out)
    }

    // What is left when the size is divided by a number, which isn't zero
    pub fn rest_of(&self, by: u64) -> u64 {
        if by >> 32 == 0 {
            return self.digits.iter().rev().fold(0, |rest, d| (rest << 32 | *d as u64) % by);
        }
        self.digits.iter().rev().fold(0, |rest, d| (((rest as u128) << 32 | *d as u128) % by as u128) as u64)
    }

    // Divides by a positive number, of which this is a multiple.
    pub fn shrunk(&self, by: i64) -> Big {
        let by = by.unsigned_abs();
        let mut out = self.digits.clone();
        let mut rest = 0u64;
        for d in out.iter_mut().rev() {
            if by >> 32 == 0 {
                let part = rest << 32 | *d as u64;
                *d = (part / by) as u32;
                rest = part % by;
            } else {
                let part = (rest as u128) << 32 | *d as u128;
                let q = (part / by as u128) as u32;
                rest = (part - q as u128 * by as u128) as u64;
                *d = q;
            }
        }
        trim(&mut out);
        Big::make(self.negative, out)
    }

    pub fn from_i64(v: i64) -> Big {
        let size = v.unsigned_abs();
        let mut digits = vec![size as u32, (size >> 32) as u32];
        trim(&mut digits);
        Big { negative: v < 0, digits }
    }

    pub fn from_u64(size: u64, negative: bool) -> Big {
        let mut digits = vec![size as u32, (size >> 32) as u32];
        trim(&mut digits);
        Big { negative, digits }
    }

    pub fn from_i128(v: i128) -> Big {
        let size = v.unsigned_abs();
        let mut digits = vec![size as u32, (size >> 32) as u32, (size >> 64) as u32, (size >> 96) as u32];
        trim(&mut digits);
        Big { negative: v < 0, digits }
    }

    // From the digits in base 2^32, the lowest first
    pub fn from_digits(negative: bool, digits: Vec<u32>) -> Big {
        let mut digits = digits;
        trim(&mut digits);
        Big::make(negative, digits)
    }

    pub fn trailing_zeros(&self) -> usize {
        match self.digits.iter().position(|d| *d != 0) {
            Some(i) => 32 * i + self.digits[i].trailing_zeros() as usize,
            None => 0,
        }
    }

    fn make(negative: bool, digits: Vec<u32>) -> Big {
        Big { negative: negative && !digits.is_empty(), digits }
    }

    // As a value: one that fits in 64 bits is a plain int.
    pub fn into_v(self) -> V {
        match self.to_i64() {
            Some(v) => V::Int(v),
            None => V::Big(Rc::new(self)),
        }
    }

    pub fn to_i64(&self) -> Option<i64> {
        if self.digits.len() > 2 {
            return None;
        }
        let mut size = 0u64;
        if self.digits.len() > 0 {
            size = self.digits[0] as u64;
        }
        if self.digits.len() > 1 {
            size |= (self.digits[1] as u64) << 32;
        }
        if self.negative {
            if size > 1 << 63 { None } else { Some((size as i64).wrapping_neg()) }
        } else if size >= 1 << 63 {
            None
        } else {
            Some(size as i64)
        }
    }

    pub fn is_negative(&self) -> bool {
        self.negative
    }

    pub fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    pub fn neg(&self) -> Big {
        Big::make(!self.negative, self.digits.clone())
    }

    pub fn compare(&self, other: &Big) -> Ordering {
        if self.negative != other.negative {
            return if self.negative { Ordering::Less } else { Ordering::Greater };
        }
        let order = compare_digits(&self.digits, &other.digits);
        if self.negative { order.reverse() } else { order }
    }

    pub fn add(&self, other: &Big) -> Big {
        if self.negative == other.negative {
            return Big::make(self.negative, add_digits(&self.digits, &other.digits));
        }
        if compare_digits(&self.digits, &other.digits) == Ordering::Less {
            return Big::make(other.negative, sub_digits(&other.digits, &self.digits));
        }
        Big::make(self.negative, sub_digits(&self.digits, &other.digits))
    }

    pub fn sub(&self, other: &Big) -> Big {
        self.add(&other.neg())
    }

    pub fn mul(&self, other: &Big) -> Big {
        Big::make(self.negative != other.negative, mul_digits(&self.digits, &other.digits))
    }

    // Rounds down, as Python does. The divisor isn't zero.
    pub fn divmod(&self, other: &Big) -> (Big, Big) {
        let (q, r) = divmod_digits(&self.digits, &other.digits);
        let q = Big::make(self.negative != other.negative, q);
        let r = Big::make(self.negative, r);
        if !r.is_zero() && r.negative != other.negative {
            return (q.sub(&Big::from_i64(1)), r.add(other));
        }
        (q, r)
    }

    pub fn power(&self, mut exp: u64) -> Big {
        let mut acc = Big::from_i64(1);
        let mut base = self.clone();
        while exp > 0 {
            if exp & 1 == 1 {
                acc = acc.mul(&base);
            }
            exp >>= 1;
            if exp > 0 {
                base = base.mul(&base);
            }
        }
        acc
    }

    pub fn shl(&self, by: usize) -> Big {
        Big::make(self.negative, shl_digits(&self.digits, by))
    }

    pub fn shr(&self, by: usize) -> Big {
        let out = Big::make(self.negative, shr_digits(&self.digits, by));
        if self.negative && self.low_bits(by) {
            return out.sub(&Big::from_i64(1));
        }
        out
    }

    // Whether any of the lowest bits is set
    fn low_bits(&self, count: usize) -> bool {
        let mut i = 0;
        while i < self.digits.len() && i * 32 < count {
            let part = if (i + 1) * 32 <= count { self.digits[i] } else { self.digits[i] & ((1u32 << (count % 32)) - 1) };
            if part != 0 {
                return true;
            }
            i += 1;
        }
        false
    }

    // The digits of two's complement, with room for the sign
    fn twos(&self, len: usize) -> Vec<u32> {
        let mut out = self.digits.clone();
        out.resize(len, 0);
        if self.negative {
            let mut carry = 1u64;
            for x in out.iter_mut() {
                let sum = !*x as u64 + carry;
                *x = sum as u32;
                carry = sum >> 32;
            }
        }
        out
    }

    pub fn bits(&self, other: &Big, op: char) -> Big {
        let len = (if self.digits.len() > other.digits.len() { self.digits.len() } else { other.digits.len() }) + 1;
        let (a, b) = (self.twos(len), other.twos(len));
        let mut out = Vec::with_capacity(len);
        let mut i = 0;
        while i < len {
            out.push(match op {
                '&' => a[i] & b[i],
                '|' => a[i] | b[i],
                _ => a[i] ^ b[i],
            });
            i += 1;
        }
        let negative = out[len - 1] >> 31 == 1;
        if negative {
            let mut carry = 1u64;
            for x in out.iter_mut() {
                let sum = !*x as u64 + carry;
                *x = sum as u32;
                carry = sum >> 32;
            }
        }
        trim(&mut out);
        Big::make(negative, out)
    }

    pub fn bit_length(&self) -> usize {
        match self.digits.last() {
            Some(top) => self.digits.len() * 32 - top.leading_zeros() as usize,
            None => 0,
        }
    }

    pub fn bit_count(&self) -> i64 {
        self.digits.iter().map(|d| d.count_ones() as i64).sum()
    }

    // The nearest double, or None when it's too large.
    pub fn to_f64(&self) -> Option<f64> {
        let bits = self.bit_length();
        if bits > 1024 {
            return None;
        }
        let drop = if bits > 64 { bits - 64 } else { 0 };
        let top = shr_digits(&self.digits, drop);
        let mut size = 0u64;
        let mut i = top.len();
        while i > 0 {
            i -= 1;
            size = (size << 32) | top[i] as u64;
        }
        if drop > 0 && self.low_bits(drop) {
            size |= 1;
        }
        let out = size as f64 * power_of_two(drop as i64);
        if out - out != 0.0 {
            return None;
        }
        Some(if self.negative { -out } else { out })
    }

    // The integer part of a finite double
    pub fn from_f64(x: f64) -> Big {
        let bits = x.abs().to_bits();
        let exponent = (bits >> 52) as i64 - 1075;
        let size = (bits & ((1 << 52) - 1)) | (1 << 52);
        if exponent < -52 {
            return Big::from_i64(0);
        }
        let whole = Big::from_u64(size, false);
        let out = if exponent < 0 { whole.shr((-exponent) as usize) } else { whole.shl(exponent as usize) };
        Big::make(x < 0.0, out.digits)
    }

    pub fn parse(text: &str, radix: u32) -> Option<Big> {
        let mut out: Vec<u32> = Vec::new();
        let mut any = false;
        let mut chunk = 0u32;
        let mut scale = 1u32;
        for c in text.chars() {
            let d = c.to_digit(radix)?;
            any = true;
            chunk = chunk * radix + d;
            scale *= radix;
            if scale > u32::MAX / radix / radix {
                mul_add(&mut out, scale, chunk);
                chunk = 0;
                scale = 1;
            }
        }
        mul_add(&mut out, scale, chunk);
        if any { Some(Big::make(false, out)) } else { None }
    }

    pub fn text(&self, radix: u32) -> String {
        if self.digits.is_empty() {
            return "0".to_string();
        }
        let mut out = String::new();
        if self.negative {
            out.push('-');
        }
        if radix == 10 {
            self.decimal(&mut out);
            return out;
        }
        let mut digits = self.digits.clone();
        let mut back = Vec::new();
        while !digits.is_empty() {
            let d = div_small(&mut digits, radix);
            back.push(match char::from_digit(d, radix) {
                Some(c) => c,
                None => '0',
            });
        }
        out.extend(back.iter().rev());
        out
    }

    fn decimal(&self, out: &mut String) {
        // Splits a long number in halves, which divides far less than digit by digit.
        let mut powers = vec![Big::from_i64(1_000_000_000)];
        while powers[powers.len() - 1].digits.len() * 2 <= self.digits.len() + 1 {
            let last = &powers[powers.len() - 1];
            let next = last.mul(last);
            powers.push(next);
        }
        write_decimal(&self.digits, &powers, powers.len(), false, out);
    }

    pub fn hash(&self) -> u64 {
        let mut h = if self.negative { 7u64 } else { 3 };
        for d in self.digits.iter() {
            h = mix(h ^ *d as u64);
        }
        h
    }

    // The bytes from the lowest, in two's complement if it's negative
    pub fn bytes(&self, count: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(count);
        for d in self.twos(count / 4 + 2).iter() {
            for b in d.to_le_bytes().iter() {
                out.push(*b);
            }
        }
        out.truncate(count);
        out
    }

    pub fn from_bytes(bytes: &[u8], signed: bool) -> Big {
        let mut digits = Vec::new();
        for part in bytes.chunks(4) {
            let mut d = 0u32;
            let mut i = part.len();
            while i > 0 {
                i -= 1;
                d = (d << 8) | part[i] as u32;
            }
            digits.push(d);
        }
        trim(&mut digits);
        let out = Big::make(false, digits);
        if signed && !bytes.is_empty() && bytes[bytes.len() - 1] >= 128 {
            return out.sub(&Big::from_i64(1).shl(bytes.len() * 8));
        }
        out
    }

    pub fn isqrt(&self) -> Big {
        if self.is_zero() {
            return self.clone();
        }
        let mut x = Big::from_i64(1).shl((self.bit_length() + 1) / 2);
        loop {
            let y = x.add(&self.divmod(&x).0).shr(1);
            if y.compare(&x) != Ordering::Less {
                return x;
            }
            x = y;
        }
    }
}

fn mul_add(a: &mut Vec<u32>, by: u32, plus: u32) {
    let mut carry = plus as u64;
    for x in a.iter_mut() {
        let t = *x as u64 * by as u64 + carry;
        *x = t as u32;
        carry = t >> 32;
    }
    if carry > 0 {
        a.push(carry as u32);
    }
}

fn write_decimal(digits: &[u32], powers: &Vec<Big>, level: usize, padded: bool, out: &mut String) {
    if level == 0 {
        let v = if digits.is_empty() { 0 } else { digits[0] };
        out.push_str(&(if padded { format!("{:09}", v) } else { format!("{}", v) }));
        return;
    }
    let (q, r) = divmod_digits(digits, &powers[level - 1].digits);
    if padded || !q.is_empty() {
        write_decimal(&q, powers, level - 1, padded, out);
        write_decimal(&r, powers, level - 1, true, out);
    } else {
        write_decimal(&r, powers, level - 1, false, out);
    }
}

// 2 ** e, for exponents that a double can hold
pub fn power_of_two(e: i64) -> f64 {
    if e > 1023 {
        return f64::INFINITY;
    }
    if e >= -1022 {
        return f64::from_bits(((e + 1023) as u64) << 52);
    }
    if e >= -1074 { f64::from_bits(1u64 << (e + 1074)) } else { 0.0 }
}

// The true quotient of two ints, rounded once
pub fn big_truediv(a: &Big, b: &Big) -> R<f64> {
    if b.is_zero() {
        return Err(zero_division("division by zero"));
    }
    if a.is_zero() {
        return Ok(if b.negative { -0.0 } else { 0.0 });
    }
    // A quotient of 64 to 65 bits, whose last bit also stands for what is left over
    let shift = b.bit_length() as i64 - a.bit_length() as i64 + 65;
    let x = Big::make(false, a.digits.clone());
    let y = Big::make(false, b.digits.clone());
    let (q, r) = if shift >= 0 { x.shl(shift as usize).divmod(&y) } else { x.divmod(&y.shl((-shift) as usize)) };
    let mut size = 0u128;
    let mut i = q.digits.len();
    while i > 0 {
        i -= 1;
        size = (size << 32) | q.digits[i] as u128;
    }
    if !r.is_zero() {
        size |= 1;
    }
    // A result below the normal doubles has fewer bits, so it is rounded where they end.
    let bits = 128 - size.leading_zeros() as i64;
    let lowest = -1074 + shift;
    let mut out = size as f64;
    if bits - shift < -1021 && lowest > 0 && lowest < 127 {
        let half = 1u128 << (lowest - 1);
        let rest = size & ((1u128 << lowest) - 1);
        let mut whole = size >> lowest;
        if rest > half || (rest == half && whole & 1 == 1) {
            whole += 1;
        }
        out = whole as f64 * power_of_two(-1074);
    } else if shift > 1000 {
        out = out * power_of_two(-1000) * power_of_two(1000 - shift);
    } else {
        out = out * power_of_two(-shift);
    }
    if out - out != 0.0 {
        return Err(raise(k::OVERFLOW_ERROR, "integer division result too large for a float"));
    }
    Ok(if a.negative != b.negative { -out } else { out })
}
