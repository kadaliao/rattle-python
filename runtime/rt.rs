// The runtime of the programs that `rattle-python --emit` writes. It is compiled, and proven
// memory safe, together with each of them.
//
// Every operation either does what CPython does or ends the program with an error.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::fmt;
use std::io;
use std::process;
use std::rc::Rc;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

// Runs the program on a thread with a large stack, for deep recursion.
pub fn start(program: fn()) {
    let code = match thread::Builder::new().stack_size(1024 * 1024 * 1024).spawn(move || program()) {
        Ok(worker) => if worker.join().is_ok() { 0 } else { 1 },
        Err(_) => {
            eprintln!("cannot start the program's thread");
            1
        }
    };
    process::exit(code);
}

pub fn fail(kind: &str, message: &str) -> ! {
    if message.is_empty() {
        eprintln!("{}", kind);
    } else {
        eprintln!("{}: {}", kind, message);
    }
    process::exit(1)
}

fn too_big() -> ! {
    fail("OverflowError", "integer overflow: compiled programs have 64-bit integers")
}

// A variable that may not have a value yet.
pub fn bound<'a, T>(value: &'a T, is_set: bool, name: &str) -> &'a T {
    if !is_set {
        fail("UnboundLocalError", &format!("cannot access local variable '{}' where it is not associated with a value", name));
    }
    value
}

// The same for a variable of the module.
pub fn defined<'a, T>(value: &'a T, is_set: bool, name: &str) -> &'a T {
    if !is_set {
        fail("NameError", &format!("name '{}' is not defined", name));
    }
    value
}

// A module variable that functions use too.
pub struct Global<T> {
    name: &'static str,
    slot: RefCell<Option<T>>,
}

impl<T: Clone> Global<T> {
    pub fn new(name: &'static str) -> Global<T> {
        Global { name, slot: RefCell::new(None) }
    }

    pub fn get(&self) -> T {
        match &*self.slot.borrow() {
            Some(v) => v.clone(),
            None => fail("NameError", &format!("name '{}' is not defined", self.name)),
        }
    }

    pub fn set(&self, v: T) {
        *self.slot.borrow_mut() = Some(v);
    }
}

// What every type of value can do.
pub trait Value: Clone {
    fn repr(&self, out: &mut String);
    // None is for a NaN.
    fn compare(&self, other: &Self) -> Option<Ordering>;
    fn blank() -> Self;
    fn show(&self, out: &mut String) {
        self.repr(out);
    }
    fn equal(&self, other: &Self) -> bool {
        matches!(self.compare(other), Some(Ordering::Equal))
    }
}

pub trait Key: Value {
    fn hash(&self) -> u64;
}

pub fn text<T: Value>(v: &T) -> Str {
    let mut out = String::new();
    v.show(&mut out);
    Str::from(out)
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

pub fn repr<T: Value>(v: &T) -> Str {
    let mut out = String::new();
    v.repr(&mut out);
    Str::from(out)
}

pub fn eq<T: Value>(a: &T, b: &T) -> bool {
    a.equal(b)
}

pub fn lt<T: Value>(a: &T, b: &T) -> bool {
    matches!(a.compare(b), Some(Ordering::Less))
}

pub fn le<T: Value>(a: &T, b: &T) -> bool {
    matches!(a.compare(b), Some(Ordering::Less) | Some(Ordering::Equal))
}

pub fn gt<T: Value>(a: &T, b: &T) -> bool {
    matches!(a.compare(b), Some(Ordering::Greater))
}

pub fn ge<T: Value>(a: &T, b: &T) -> bool {
    matches!(a.compare(b), Some(Ordering::Greater) | Some(Ordering::Equal))
}

pub fn min<T: Value>(a: T, b: T) -> T {
    if lt(&b, &a) { b } else { a }
}

pub fn max<T: Value>(a: T, b: T) -> T {
    if gt(&b, &a) { b } else { a }
}

fn mix(h: u64) -> u64 {
    let h = h.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    h ^ (h >> 32)
}

impl Value for i64 {
    fn repr(&self, out: &mut String) {
        out.push_str(&self.to_string());
    }
    fn compare(&self, other: &i64) -> Option<Ordering> {
        if *self < *other {
            Some(Ordering::Less)
        } else if *self > *other {
            Some(Ordering::Greater)
        } else {
            Some(Ordering::Equal)
        }
    }
    fn equal(&self, other: &i64) -> bool {
        *self == *other
    }
    fn blank() -> i64 {
        0
    }
}

impl Key for i64 {
    fn hash(&self) -> u64 {
        mix(*self as u64)
    }
}

impl Value for f64 {
    fn repr(&self, out: &mut String) {
        out.push_str(&float_text(*self));
    }
    fn compare(&self, other: &f64) -> Option<Ordering> {
        if *self < *other {
            Some(Ordering::Less)
        } else if *self > *other {
            Some(Ordering::Greater)
        } else if *self == *other {
            Some(Ordering::Equal)
        } else {
            None
        }
    }
    fn equal(&self, other: &f64) -> bool {
        *self == *other
    }
    fn blank() -> f64 {
        0.0
    }
}

impl Value for bool {
    fn repr(&self, out: &mut String) {
        out.push_str(if *self { "True" } else { "False" });
    }
    fn compare(&self, other: &bool) -> Option<Ordering> {
        (*self as i64).compare(&(*other as i64))
    }
    fn blank() -> bool {
        false
    }
}

impl Key for bool {
    fn hash(&self) -> u64 {
        mix(*self as u64)
    }
}

impl<A: Value, B: Value> Value for (A, B) {
    fn repr(&self, out: &mut String) {
        out.push('(');
        self.0.repr(out);
        out.push_str(", ");
        self.1.repr(out);
        out.push(')');
    }
    fn compare(&self, other: &(A, B)) -> Option<Ordering> {
        if self.0.equal(&other.0) { self.1.compare(&other.1) } else { self.0.compare(&other.0) }
    }
    fn blank() -> (A, B) {
        (A::blank(), B::blank())
    }
}

impl<A: Key, B: Key> Key for (A, B) {
    fn hash(&self) -> u64 {
        mix(self.0.hash() ^ 1).wrapping_add(self.1.hash())
    }
}

impl<A: Value, B: Value, C: Value> Value for (A, B, C) {
    fn repr(&self, out: &mut String) {
        out.push('(');
        self.0.repr(out);
        out.push_str(", ");
        self.1.repr(out);
        out.push_str(", ");
        self.2.repr(out);
        out.push(')');
    }
    fn compare(&self, other: &(A, B, C)) -> Option<Ordering> {
        if !self.0.equal(&other.0) {
            self.0.compare(&other.0)
        } else if !self.1.equal(&other.1) {
            self.1.compare(&other.1)
        } else {
            self.2.compare(&other.2)
        }
    }
    fn blank() -> (A, B, C) {
        (A::blank(), B::blank(), C::blank())
    }
}

impl<A: Key, B: Key, C: Key> Key for (A, B, C) {
    fn hash(&self) -> u64 {
        mix(mix(self.0.hash() ^ 1).wrapping_add(self.1.hash())).wrapping_add(self.2.hash())
    }
}

impl<A: Value, B: Value, C: Value, D: Value> Value for (A, B, C, D) {
    fn repr(&self, out: &mut String) {
        out.push('(');
        self.0.repr(out);
        out.push_str(", ");
        self.1.repr(out);
        out.push_str(", ");
        self.2.repr(out);
        out.push_str(", ");
        self.3.repr(out);
        out.push(')');
    }
    fn compare(&self, other: &(A, B, C, D)) -> Option<Ordering> {
        if !self.0.equal(&other.0) {
            self.0.compare(&other.0)
        } else if !self.1.equal(&other.1) {
            self.1.compare(&other.1)
        } else if !self.2.equal(&other.2) {
            self.2.compare(&other.2)
        } else {
            self.3.compare(&other.3)
        }
    }
    fn blank() -> (A, B, C, D) {
        (A::blank(), B::blank(), C::blank(), D::blank())
    }
}

// Integers. `+`, `-` and `*` are the native ones, which stop the program when they overflow.

// Arithmetic on ints. A result that doesn't fit stops the program, and never wraps around.
pub fn add(a: i64, b: i64) -> i64 {
    match a.checked_add(b) {
        Some(v) => v,
        None => too_big(),
    }
}

pub fn sub(a: i64, b: i64) -> i64 {
    match a.checked_sub(b) {
        Some(v) => v,
        None => too_big(),
    }
}

pub fn mul(a: i64, b: i64) -> i64 {
    match a.checked_mul(b) {
        Some(v) => v,
        None => too_big(),
    }
}

pub fn neg(a: i64) -> i64 {
    match a.checked_neg() {
        Some(v) => v,
        None => too_big(),
    }
}

pub fn abs(a: i64) -> i64 {
    if a < 0 { neg(a) } else { a }
}

pub fn floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        fail("ZeroDivisionError", "division by zero")
    }
    if b == -1 {
        return neg(a);
    }
    let q = a / b;
    if a % b != 0 && (a < 0) != (b < 0) { q - 1 } else { q }
}

pub fn modulo(a: i64, b: i64) -> i64 {
    if b == 0 {
        fail("ZeroDivisionError", "division by zero")
    }
    let r = a.wrapping_rem(b);
    if r != 0 && (r < 0) != (b < 0) { r + b } else { r }
}

const EXACT: i64 = 1 << 53;

// The nearest double to the quotient. Integers above 2^53 aren't all doubles, so they need more care.
pub fn truediv(a: i64, b: i64) -> f64 {
    if b == 0 {
        fail("ZeroDivisionError", "division by zero")
    }
    if a >= -EXACT && a <= EXACT && b >= -EXACT && b <= EXACT {
        return a as f64 / b as f64;
    }
    if a == 0 {
        return if b < 0 { -0.0 } else { 0.0 };
    }
    let (x, y) = (a.unsigned_abs() as u128, b.unsigned_abs() as u128);
    let shift = x.leading_zeros() - 1;
    let q = (x << shift) / y;
    let q = if (x << shift) % y != 0 { q | 1 } else { q };
    let scale = f64::from_bits(((1023 - shift) as u64) << 52);
    let r = q as f64 * scale;
    if (a < 0) != (b < 0) { -r } else { r }
}

pub fn power(base: i64, exp: i64) -> i64 {
    if exp < 0 {
        fail("TypeError", "a negative power of an int is a float: write float(x) ** y")
    }
    let (mut base, mut exp) = (base, exp);
    let mut acc: i64 = 1;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = match acc.checked_mul(base) {
                Some(v) => v,
                None => too_big(),
            };
        }
        exp >>= 1;
        if exp > 0 {
            base = match base.checked_mul(base) {
                Some(v) => v,
                None => too_big(),
            };
        }
    }
    acc
}

pub fn power_modulo(base: i64, exp: i64, m: i64) -> i64 {
    if exp < 0 {
        fail("TypeError", "pow() with a modulus and a negative power is not supported")
    }
    if m == 0 {
        fail("ValueError", "pow() 3rd argument cannot be 0")
    }
    let wide = m as i128;
    let mut exp = exp;
    let mut acc: i128 = 1 % wide;
    let mut square: i128 = base as i128 % wide;
    while exp > 0 {
        if exp & 1 == 1 {
            acc = acc * square % wide;
        }
        square = square * square % wide;
        exp >>= 1;
    }
    if acc != 0 && (acc < 0) != (m < 0) { (acc + wide) as i64 } else { acc as i64 }
}

pub fn shl(a: i64, by: i64) -> i64 {
    if by < 0 {
        fail("ValueError", "negative shift count")
    }
    if a == 0 {
        return 0;
    }
    if by > 62 || (a << by) >> by != a {
        too_big()
    }
    a << by
}

pub fn shr(a: i64, by: i64) -> i64 {
    if by < 0 {
        fail("ValueError", "negative shift count")
    }
    a >> (if by > 63 { 63 } else { by })
}

// How an int compares to a float: below, at or above zero, or a NaN.
pub fn order(a: i64, b: f64) -> f64 {
    let x = a as f64;
    if x == b && (a < -EXACT || a > EXACT) {
        let (a, b) = (a as i128, b as i128);
        return if a < b { -1.0 } else if a > b { 1.0 } else { 0.0 };
    }
    if x < b { -1.0 } else if x > b { 1.0 } else if x == b { 0.0 } else { b }
}

pub fn gcd(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a.unsigned_abs(), b.unsigned_abs());
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    if a > i64::MAX as u64 {
        too_big()
    }
    a as i64
}

pub fn isqrt(n: i64) -> i64 {
    if n < 0 {
        fail("ValueError", "isqrt() argument must be nonnegative")
    }
    let mut r = (n as f64).sqrt() as i64;
    while r > 0 && r > n / r {
        r -= 1;
    }
    while (r + 1) <= n / (r + 1) {
        r += 1;
    }
    r
}

pub fn factorial(n: i64) -> i64 {
    if n < 0 {
        fail("ValueError", "factorial() not defined for negative values")
    }
    let mut acc: i64 = 1;
    let mut i: i64 = 2;
    while i <= n {
        acc = match acc.checked_mul(i) {
            Some(v) => v,
            None => too_big(),
        };
        i += 1;
    }
    acc
}

// Floats.

pub fn float_div(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        fail("ZeroDivisionError", "division by zero")
    }
    a / b
}

pub fn float_floordiv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        fail("ZeroDivisionError", "division by zero")
    }
    let rem = a % b;
    let mut div = (a - rem) / b;
    if rem != 0.0 && (b < 0.0) != (rem < 0.0) {
        div -= 1.0;
    }
    if div == 0.0 {
        let zero = a / b;
        return if zero < 0.0 || (zero == 0.0 && zero.to_bits() != 0) { -0.0 } else { 0.0 };
    }
    let whole = div.floor();
    if div - whole > 0.5 { whole + 1.0 } else { whole }
}

pub fn float_modulo(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        fail("ZeroDivisionError", "division by zero")
    }
    let rem = a % b;
    if rem == 0.0 {
        return if b < 0.0 { -0.0 } else { 0.0 };
    }
    if (rem < 0.0) != (b < 0.0) { rem + b } else { rem }
}

fn is_finite(x: f64) -> bool {
    x - x == 0.0
}

pub fn float_power(a: f64, b: f64) -> f64 {
    if a == 0.0 && b < 0.0 {
        fail("ZeroDivisionError", "zero to a negative power")
    }
    if a < 0.0 && is_finite(a) && is_finite(b) && b != b.floor() {
        fail("TypeError", "a fractional power of a negative number is complex, which is not supported")
    }
    let r = a.powf(b);
    if !is_finite(r) && is_finite(a) && is_finite(b) {
        fail("OverflowError", "(34, 'Result too large')")
    }
    r
}

pub fn sqrt(x: f64) -> f64 {
    if x < 0.0 {
        fail("ValueError", &format!("expected a nonnegative input, got {}", float_text(x)))
    }
    x.sqrt()
}

pub fn exp(x: f64) -> f64 {
    let r = x.exp();
    if !is_finite(r) && is_finite(x) {
        fail("OverflowError", "math range error")
    }
    r
}

pub fn log(x: f64) -> f64 {
    if x <= 0.0 {
        fail("ValueError", &format!("expected a positive input, got {}", float_text(x)))
    }
    x.ln()
}

pub fn log2(x: f64) -> f64 {
    if x <= 0.0 {
        fail("ValueError", &format!("expected a positive input, got {}", float_text(x)))
    }
    x.log2()
}

pub fn log10(x: f64) -> f64 {
    if x <= 0.0 {
        fail("ValueError", &format!("expected a positive input, got {}", float_text(x)))
    }
    x.log10()
}

// For sin(), cos() and tan(), which have no value at infinity.
pub fn angle(x: f64) -> f64 {
    if !is_finite(x) && x == x {
        fail("ValueError", &format!("expected a finite input, got {}", float_text(x)))
    }
    x
}

// The integer part, as int() and the like take it from a float.
pub fn to_int(x: f64) -> i64 {
    if x != x {
        fail("ValueError", "cannot convert float NaN to integer")
    }
    if !is_finite(x) {
        fail("OverflowError", "cannot convert float infinity to integer")
    }
    if x >= 9223372036854775808.0 || x < -9223372036854775808.0 {
        too_big()
    }
    x as i64
}

fn half_even(x: f64) -> f64 {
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

pub fn round(x: f64) -> i64 {
    if !is_finite(x) {
        return to_int(x);
    }
    to_int(half_even(x))
}

pub fn round_to(x: f64, digits: i64) -> f64 {
    if digits < 0 {
        fail("ValueError", "round() to a negative number of digits is not supported")
    }
    if !is_finite(x) || digits > 300 {
        return x;
    }
    match format!("{:.*}", digits as usize, x).parse::<f64>() {
        Ok(v) => v,
        Err(_) => x,
    }
}

// sum() of floats, with the correction that CPython has had since 3.12.
pub struct FloatSum {
    total: f64,
    lost: f64,
    count: usize,
}

impl FloatSum {
    pub fn new(from: f64) -> FloatSum {
        FloatSum { total: from, lost: 0.0, count: 0 }
    }

    pub fn add(&mut self, x: f64) {
        let t = self.total + x;
        if self.total.abs() >= x.abs() {
            self.lost += (self.total - t) + x;
        } else {
            self.lost += (x - t) + self.total;
        }
        self.total = t;
        self.count += 1;
    }

    pub fn value(&self) -> f64 {
        if self.lost != 0.0 && is_finite(self.lost) { self.total + self.lost } else { self.total }
    }

    // The sum where an empty one, which is the int 0 in Python, would show.
    pub fn strict_value(&self) -> f64 {
        if self.count == 0 {
            fail("TypeError", "the sum of no floats is the int 0: write sum(..., 0.0)")
        }
        self.value()
    }
}

pub fn sum_floats<I: Iterator<Item = f64>>(items: I, from: f64) -> FloatSum {
    let mut sum = FloatSum::new(from);
    for x in items {
        sum.add(x);
    }
    sum
}

pub fn sum_ints<I: Iterator<Item = i64>>(items: I, from: i64) -> i64 {
    let mut total = from;
    for x in items {
        total = add(total, x);
    }
    total
}

pub fn sum_bools<I: Iterator<Item = bool>>(items: I, from: i64) -> i64 {
    let mut total = from;
    for x in items {
        total += x as i64;
    }
    total
}

pub fn min_of<T: Value, I: Iterator<Item = T>>(items: I) -> T {
    let mut items = items;
    let mut best = match items.next() {
        Some(v) => v,
        None => fail("ValueError", "min() iterable argument is empty"),
    };
    for x in items {
        if lt(&x, &best) {
            best = x;
        }
    }
    best
}

pub fn max_of<T: Value, I: Iterator<Item = T>>(items: I) -> T {
    let mut items = items;
    let mut best = match items.next() {
        Some(v) => v,
        None => fail("ValueError", "max() iterable argument is empty"),
    };
    for x in items {
        if gt(&x, &best) {
            best = x;
        }
    }
    best
}

pub fn min_by<T: Value, K: Value, I: Iterator<Item = T>, F: Fn(T) -> K>(items: I, key: F) -> T {
    let mut items = items;
    let mut best = match items.next() {
        Some(v) => v,
        None => fail("ValueError", "min() iterable argument is empty"),
    };
    let mut low = key(best.clone());
    for x in items {
        let k = key(x.clone());
        if lt(&k, &low) {
            best = x;
            low = k;
        }
    }
    best
}

pub fn max_by<T: Value, K: Value, I: Iterator<Item = T>, F: Fn(T) -> K>(items: I, key: F) -> T {
    let mut items = items;
    let mut best = match items.next() {
        Some(v) => v,
        None => fail("ValueError", "max() iterable argument is empty"),
    };
    let mut high = key(best.clone());
    for x in items {
        let k = key(x.clone());
        if gt(&k, &high) {
            best = x;
            high = k;
        }
    }
    best
}

// Text.

pub struct Text {
    chars: String,
    ascii: bool,
}

// A short string is kept in place, and a longer one is shared.
#[derive(Clone)]
pub enum Str {
    Short(u8, [u8; SHORT]),
    Long(Rc<Text>),
}

const SHORT: usize = 22;

fn first_char(s: &str) -> char {
    match s.chars().next() {
        Some(c) => c,
        None => ' ',
    }
}

fn is_space(c: char) -> bool {
    c.is_whitespace() || (c >= '\u{1c}' && c <= '\u{1f}')
}

impl Str {
    pub fn new(s: &str) -> Str {
        match Str::short(s.as_bytes()) {
            Some(short) => short,
            None => Str::Long(Rc::new(Text { chars: s.to_string(), ascii: s.is_ascii() })),
        }
    }

    pub fn from(chars: String) -> Str {
        match Str::short(chars.as_bytes()) {
            Some(short) => short,
            None => {
                let ascii = chars.is_ascii();
                Str::Long(Rc::new(Text { chars, ascii }))
            }
        }
    }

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

    fn of_byte(b: u8) -> Str {
        let mut out = [0u8; SHORT];
        out[0] = b;
        Str::Short(1, out)
    }

    fn of_char(c: char) -> Str {
        if (c as u32) < 128 {
            return Str::of_byte(c as u8);
        }
        let mut chars = String::new();
        chars.push(c);
        Str::from(chars)
    }

    fn as_bytes(&self) -> &[u8] {
        match self {
            Str::Short(n, bytes) => &bytes[..*n as usize],
            Str::Long(text) => text.chars.as_bytes(),
        }
    }

    pub fn as_str(&self) -> &str {
        match self {
            Str::Short(_, _) => match std::str::from_utf8(self.as_bytes()) {
                Ok(s) => s,
                Err(_) => fail("SystemError", "a string is broken"),
            },
            Str::Long(text) => text.chars.as_str(),
        }
    }

    fn is_ascii(&self) -> bool {
        match self {
            Str::Short(_, _) => self.as_bytes().iter().all(|b| *b < 128),
            Str::Long(text) => text.ascii,
        }
    }

    pub fn is(&self, other: &str) -> bool {
        self.as_bytes() == other.as_bytes()
    }

    pub fn is_empty(&self) -> bool {
        self.as_bytes().is_empty()
    }

    pub fn len(&self) -> i64 {
        if self.is_ascii() { self.as_bytes().len() as i64 } else { self.as_str().chars().count() as i64 }
    }

    pub fn get(&self, i: i64) -> Str {
        if self.is_ascii() {
            let bytes = self.as_bytes();
            return match bytes.get(place(i, bytes.len())) {
                Some(b) => Str::of_byte(*b),
                None => fail("IndexError", "string index out of range"),
            };
        }
        let found = if i < 0 {
            self.as_str().chars().rev().nth((-(i + 1)) as usize)
        } else {
            self.as_str().chars().nth(i as usize)
        };
        match found {
            Some(c) => Str::of_char(c),
            None => fail("IndexError", "string index out of range"),
        }
    }

    pub fn slice(&self, from: Option<i64>, to: Option<i64>, step: i64) -> Str {
        if self.is_ascii() && step == 1 {
            let len = self.as_bytes().len() as i64;
            let a = clamp(from, 0, len);
            let b = clamp(to, len, len);
            if a >= b {
                return Str::new("");
            }
            return match self.as_str().get(a as usize..b as usize) {
                Some(part) => Str::new(part),
                None => fail("IndexError", "string index out of range"),
            };
        }
        let chars: Vec<char> = self.as_str().chars().collect();
        let mut out = String::new();
        for i in slice_places(chars.len(), from, to, step) {
            out.push(chars[i]);
        }
        Str::from(out)
    }

    pub fn add(&self, other: &str) -> Str {
        let mut out = String::with_capacity(self.as_bytes().len() + other.len());
        out.push_str(self.as_str());
        out.push_str(other);
        Str::from(out)
    }

    // `+=`, which writes in place when nothing else has the string.
    pub fn push(&mut self, other: &str) {
        let done = match self {
            Str::Short(_, _) => false,
            Str::Long(text) => match Rc::get_mut(text) {
                Some(text) => {
                    text.chars.push_str(other);
                    text.ascii = text.ascii && other.is_ascii();
                    true
                }
                None => false,
            },
        };
        if !done {
            let next = self.add(other);
            *self = next;
        }
    }

    pub fn repeat(&self, n: i64) -> Str {
        let mut out = String::new();
        let mut i = 0;
        while i < n {
            out.push_str(self.as_str());
            i += 1;
        }
        Str::from(out)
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

    pub fn startswith(&self, part: &Str) -> bool {
        self.as_str().starts_with(part.as_str())
    }

    pub fn endswith(&self, part: &Str) -> bool {
        self.as_str().ends_with(part.as_str())
    }

    pub fn find(&self, part: &Str) -> i64 {
        match self.as_str().find(part.as_str()) {
            Some(at) => if self.is_ascii() {
                at as i64
            } else {
                match self.as_str().get(0..at) {
                    Some(before) => before.chars().count() as i64,
                    None => -1,
                }
            },
            None => -1,
        }
    }

    pub fn count(&self, part: &Str) -> i64 {
        if part.is_empty() {
            return self.len() + 1;
        }
        self.as_str().matches(part.as_str()).count() as i64
    }

    pub fn replace(&self, old: &Str, new: &Str) -> Str {
        Str::from(self.as_str().replace(old.as_str(), new.as_str()))
    }

    pub fn split(&self) -> List<Str> {
        let mut out = Vec::new();
        let mut word = String::new();
        for c in self.as_str().chars() {
            if !is_space(c) {
                word.push(c);
            } else if !word.is_empty() {
                out.push(Str::from(word));
                word = String::new();
            }
        }
        if !word.is_empty() {
            out.push(Str::from(word));
        }
        List::of(out)
    }

    pub fn split_at(&self, sep: &Str) -> List<Str> {
        if sep.is_empty() {
            fail("ValueError", "empty separator")
        }
        let mut out = Vec::new();
        for part in self.as_str().split(sep.as_str()) {
            out.push(Str::new(part));
        }
        List::of(out)
    }

    pub fn join(&self, parts: &List<Str>) -> Str {
        let mut out = String::new();
        let mut first = true;
        for part in parts.0.borrow().iter() {
            if !first {
                out.push_str(self.as_str());
            }
            first = false;
            out.push_str(part.as_str());
        }
        Str::from(out)
    }

    // strip(), lstrip() and rstrip()
    pub fn strip(&self, set: Option<Str>, left: bool, right: bool) -> Str {
        let chars: Vec<char> = self.as_str().chars().collect();
        let drops = |c: char| match &set {
            Some(set) => set.as_str().chars().any(|x| x == c),
            None => is_space(c),
        };
        let mut a = 0;
        let mut b = chars.len();
        while left && a < b && drops(chars[a]) {
            a += 1;
        }
        while right && b > a && drops(chars[b - 1]) {
            b -= 1;
        }
        let mut out = String::new();
        while a < b {
            out.push(chars[a]);
            a += 1;
        }
        Str::from(out)
    }

    // isdigit() and the like. Python's classes of other characters differ from Rust's.
    pub fn all_are(&self, class: fn(char) -> bool) -> bool {
        if !self.is_ascii() {
            fail("ValueError", "isdigit(), isalpha() and the like only support ASCII text")
        }
        !self.is_empty() && self.as_str().chars().all(|c| class(c))
    }

    pub fn is_case(&self, upper: bool) -> bool {
        if !self.is_ascii() {
            fail("ValueError", "isupper() and islower() only support ASCII text")
        }
        let mut cased = false;
        for c in self.as_str().chars() {
            if c.is_ascii_uppercase() || c.is_ascii_lowercase() {
                if c.is_ascii_uppercase() != upper {
                    return false;
                }
                cased = true;
            }
        }
        cased
    }

    // ljust(), rjust() and center(); `align` is `<`, `>` or `^`.
    pub fn pad(&self, width: i64, fill: &str, align: char) -> Str {
        if fill.chars().count() != 1 {
            fail("TypeError", "The fill character must be exactly one character long")
        }
        let len = self.len();
        if width <= len {
            return self.clone();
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
        fill_with(&mut out, first_char(fill), left);
        out.push_str(self.as_str());
        fill_with(&mut out, first_char(fill), room - left);
        Str::from(out)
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

    pub fn to_int(&self) -> i64 {
        let digits = self.strip(None, true, true);
        let mut out: i64 = 0;
        let mut any = false;
        let mut negative = false;
        let mut start = true;
        let mut gap = false;
        for c in digits.as_str().chars() {
            if start && (c == '-' || c == '+') {
                negative = c == '-';
            } else if c == '_' && any && !gap {
                gap = true;
            } else if c.is_ascii_digit() {
                let digit = c as i64 - '0' as i64;
                out = match out.checked_mul(10) {
                    Some(v) => match v.checked_sub(digit) {
                        Some(v) => v,
                        None => too_big(),
                    },
                    None => too_big(),
                };
                any = true;
                gap = false;
            } else {
                any = false;
                break;
            }
            start = false;
        }
        if !any || gap {
            fail("ValueError", &format!("invalid literal for int() with base 10: {}", repr(self).as_str()))
        }
        if negative {
            return out;
        }
        match out.checked_neg() {
            Some(v) => v,
            None => too_big(),
        }
    }

    pub fn to_float(&self) -> f64 {
        match self.strip(None, true, true).as_str().parse::<f64>() {
            Ok(v) => v,
            Err(_) => fail("ValueError", &format!("could not convert string to float: {}", repr(self).as_str())),
        }
    }

    pub fn ord(&self) -> i64 {
        if self.len() != 1 {
            fail("TypeError", &format!("ord() expected a character, but string of length {} found", self.len()))
        }
        first_char(self.as_str()) as i64
    }
}

pub fn chr(code: i64) -> Str {
    if code < 0 || code > 0x10ffff {
        fail("ValueError", "chr() arg not in range(0x110000)")
    }
    match char::from_u32(code as u32) {
        Some(c) => Str::of_char(c),
        None => fail("ValueError", "chr() of a surrogate is not supported"),
    }
}

impl fmt::Display for Str {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

// Whether repr() writes a character as it is: the rest are controls, spaces and private ones.
fn is_printable(c: char) -> bool {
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

fn escaped(c: char) -> String {
    let code = c as u32;
    if code < 0x100 {
        format!("\\x{:02x}", code)
    } else if code < 0x10000 {
        format!("\\u{:04x}", code)
    } else {
        format!("\\U{:08x}", code)
    }
}

impl Value for Str {
    fn repr(&self, out: &mut String) {
        let s = self.as_str();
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
            } else if !is_printable(c) {
                out.push_str(&escaped(c));
            } else {
                out.push(c);
            }
        }
        out.push(quote);
    }
    fn show(&self, out: &mut String) {
        out.push_str(self.as_str());
    }
    fn compare(&self, other: &Str) -> Option<Ordering> {
        let (a, b) = (self.as_bytes(), other.as_bytes());
        let mut i = 0;
        while i < a.len() && i < b.len() {
            if a[i] != b[i] {
                return if a[i] < b[i] { Some(Ordering::Less) } else { Some(Ordering::Greater) };
            }
            i += 1;
        }
        (a.len() as i64).compare(&(b.len() as i64))
    }
    fn equal(&self, other: &Str) -> bool {
        self.as_bytes() == other.as_bytes()
    }
    fn blank() -> Str {
        Str::new("")
    }
}

impl Key for Str {
    fn hash(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in self.as_bytes().iter() {
            h = (h ^ *b as u64).wrapping_mul(0x100_0000_01b3);
        }
        mix(h)
    }
}

pub fn input() -> Str {
    let mut line = String::new();
    match io::stdin().read_line(&mut line) {
        Ok(0) => fail("EOFError", "EOF when reading a line"),
        Ok(_) => {}
        Err(_) => fail("OSError", "cannot read the input"),
    }
    if line.ends_with('\n') {
        line.pop();
    }
    Str::from(line)
}

pub fn now() -> f64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as f64 + d.subsec_nanos() as f64 / 1e9,
        Err(_) => 0.0,
    }
}

// Formatting.

fn fill_with(out: &mut String, c: char, n: i64) {
    let mut i = 0;
    while i < n {
        out.push(c);
        i += 1;
    }
}

// The shortest digits that read back as `x`, in the form `1.5e-7`. Where two are equally near, the
// last digit is the even one, as in CPython.
fn shortest_digits(x: f64) -> String {
    let short = format!("{:e}", x);
    let digits = short.chars().take_while(|c| *c != 'e').filter(|c| c.is_ascii_digit()).count();
    if digits < 15 {
        return short;
    }
    let exact = format!("{:.*e}", digits - 1, x);
    match exact.parse::<f64>() {
        Ok(v) if v == x => exact,
        _ => short,
    }
}

// A float as Python writes it.
pub fn float_text(x: f64) -> String {
    if x != x {
        return "nan".to_string();
    }
    if !is_finite(x) {
        return if x > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    let size = x.abs();
    if size != 0.0 && (size >= 1e16 || size < 1e-4) {
        let digits = shortest_digits(x);
        let mut out = String::new();
        let mut power = String::new();
        let mut in_power = false;
        for c in digits.chars() {
            if c == 'e' {
                in_power = true;
            } else if in_power {
                power.push(c);
            } else {
                out.push(c);
            }
        }
        out.push('e');
        let negative = power.starts_with('-');
        out.push(if negative { '-' } else { '+' });
        if power.len() < (if negative { 3 } else { 2 }) {
            out.push('0');
        }
        for c in power.chars() {
            if c != '-' {
                out.push(c);
            }
        }
        return out;
    }
    if x == x.floor() {
        return format!("{:.1}", x);
    }
    let text = format!("{}", x);
    let digits = text.chars().filter(|c| c.is_ascii_digit()).count();
    if digits < 15 {
        return text;
    }
    let places = text.chars().rev().take_while(|c| *c != '.').count();
    let exact = format!("{:.*}", places, x);
    match exact.parse::<f64>() {
        Ok(v) if v == x => exact,
        _ => text,
    }
}

// The parts of a format such as `>8,.2f`. The compiler has already checked it.
struct Spec {
    fill: char,
    align: char,
    plus: bool,
    zero: bool,
    width: i64,
    comma: bool,
    precision: Option<usize>,
    kind: char,
}

fn read_spec(spec: &str) -> Spec {
    let c: Vec<char> = spec.chars().collect();
    let n = c.len();
    let mut out =
        Spec { fill: ' ', align: ' ', plus: false, zero: false, width: 0, comma: false, precision: None, kind: ' ' };
    let mut i = 0;
    if n >= 2 && (c[1] == '<' || c[1] == '>' || c[1] == '^') {
        out.fill = c[0];
        out.align = c[1];
        i = 2;
    } else if n >= 1 && (c[0] == '<' || c[0] == '>' || c[0] == '^') {
        out.align = c[0];
        i = 1;
    }
    if i < n && (c[i] == '+' || c[i] == '-') {
        out.plus = c[i] == '+';
        i += 1;
    }
    if i < n && c[i] == '0' {
        out.zero = true;
        i += 1;
    }
    while i < n && c[i].is_ascii_digit() {
        out.width = out.width * 10 + (c[i] as i64 - '0' as i64);
        i += 1;
    }
    if i < n && c[i] == ',' {
        out.comma = true;
        i += 1;
    }
    if i < n && c[i] == '.' {
        i += 1;
        let mut p = 0usize;
        while i < n && c[i].is_ascii_digit() {
            p = p * 10 + (c[i] as usize - '0' as usize);
            i += 1;
        }
        out.precision = Some(p);
    }
    if i < n {
        out.kind = c[i];
    }
    out
}

fn with_commas(digits: &str) -> String {
    let c: Vec<char> = digits.chars().collect();
    let mut end = 0;
    while end < c.len() && c[end] != '.' && c[end] != '%' && c[end] != 'e' {
        end += 1;
    }
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if i > 0 && i < end && (end - i) % 3 == 0 && c[i - 1] != '-' {
            out.push(',');
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

fn lay_out(body: String, spec: &Spec, number: bool) -> Str {
    let mut body = body;
    if spec.comma {
        body = with_commas(&body);
    }
    if spec.plus && !body.starts_with('-') {
        body = format!("+{}", body);
    }
    let text = Str::from(body);
    if spec.zero && spec.align == ' ' && number {
        return text.zfill(spec.width);
    }
    let align = if spec.align != ' ' {
        spec.align
    } else if number {
        '>'
    } else {
        '<'
    };
    let fill = if spec.zero && spec.fill == ' ' { '0' } else { spec.fill };
    let room = spec.width - text.len();
    if room <= 0 {
        return text;
    }
    let left = if align == '<' {
        0
    } else if align == '>' {
        room
    } else {
        room / 2
    };
    let mut out = String::new();
    fill_with(&mut out, fill, left);
    out.push_str(text.as_str());
    fill_with(&mut out, fill, room - left);
    Str::from(out)
}

pub fn format_int(v: i64, spec: &str) -> Str {
    let spec = read_spec(spec);
    let size = v.unsigned_abs();
    let digits = match spec.kind {
        'x' => format!("{:x}", size),
        'X' => format!("{:X}", size),
        'b' => format!("{:b}", size),
        'o' => format!("{:o}", size),
        _ => size.to_string(),
    };
    lay_out(if v < 0 { format!("-{}", digits) } else { digits }, &spec, true)
}

pub fn format_float(v: f64, spec: &str) -> Str {
    let spec = read_spec(spec);
    let places = match spec.precision {
        Some(p) => p,
        None => 6,
    };
    let body = if spec.kind == ' ' || !is_finite(v) {
        float_text(v)
    } else if spec.kind == '%' {
        format!("{:.*}%", places, v * 100.0)
    } else {
        format!("{:.*}", places, v)
    };
    lay_out(body, &spec, true)
}

pub fn format_str(v: &Str, spec: &str) -> Str {
    let spec = read_spec(spec);
    let body = match spec.precision {
        Some(p) => v.as_str().chars().take(p).collect(),
        None => v.as_str().to_string(),
    };
    lay_out(body, &spec, false)
}

// Lists. A list is shared: two variables can have the same one.

pub struct List<T>(Rc<RefCell<Vec<T>>>);

impl<T> Clone for List<T> {
    fn clone(&self) -> List<T> {
        List(self.0.clone())
    }
}

// The place of an index that may count from the end. A wrong one becomes a place that no list has.
fn place(i: i64, len: usize) -> usize {
    (if i < 0 { i + len as i64 } else { i }) as usize
}

fn clamp(i: Option<i64>, default: i64, len: i64) -> i64 {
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

fn slice_places(len: usize, from: Option<i64>, to: Option<i64>, step: i64) -> Vec<usize> {
    let len = len as i64;
    let mut out = Vec::new();
    if step == 0 {
        fail("ValueError", "slice step cannot be zero")
    }
    if step > 0 {
        let mut i = clamp(from, 0, len);
        let end = clamp(to, len, len);
        while i < end {
            out.push(i as usize);
            i = i.saturating_add(step);
        }
    } else {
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
        let mut i = back(from, len - 1);
        let end = back(to, -1);
        while i > end {
            out.push(i as usize);
            i = i.saturating_add(step);
        }
    }
    out
}

fn sort_items<T: Value>(items: &mut Vec<T>, reverse: bool) {
    items.sort_by(|a: &T, b: &T| match (if reverse { b.compare(a) } else { a.compare(b) }) {
        Some(order) => order,
        None => fail("ValueError", "sorting a NaN is not supported"),
    });
}

impl<T: Value> List<T> {
    pub fn of(items: Vec<T>) -> List<T> {
        List(Rc::new(RefCell::new(items)))
    }

    // [item] * n
    pub fn filled(item: T, n: i64) -> List<T> {
        let mut items = Vec::new();
        if n > 0 {
            items.resize(n as usize, item);
        }
        List::of(items)
    }

    pub fn collect<I: Iterator<Item = T>>(items: I) -> List<T> {
        let mut out = Vec::new();
        for x in items {
            out.push(x);
        }
        List::of(out)
    }

    pub fn len(&self) -> i64 {
        self.0.borrow().len() as i64
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    pub fn get(&self, i: i64) -> T {
        let items = self.0.borrow();
        match items.get(place(i, items.len())) {
            Some(v) => v.clone(),
            None => fail("IndexError", "list index out of range"),
        }
    }

    pub fn set(&self, i: i64, v: T) {
        let mut items = self.0.borrow_mut();
        let i = place(i, items.len());
        match items.get_mut(i) {
            Some(slot) => *slot = v,
            None => fail("IndexError", "list assignment index out of range"),
        }
    }

    pub fn append(&self, v: T) {
        self.0.borrow_mut().push(v);
    }

    pub fn pop(&self) -> T {
        match self.0.borrow_mut().pop() {
            Some(v) => v,
            None => fail("IndexError", "pop from empty list"),
        }
    }

    pub fn pop_at(&self, i: i64) -> T {
        let mut items = self.0.borrow_mut();
        if items.is_empty() {
            fail("IndexError", "pop from empty list")
        }
        let i = place(i, items.len());
        if i >= items.len() {
            fail("IndexError", "pop index out of range")
        }
        items.remove(i)
    }

    pub fn delete(&self, i: i64) {
        let mut items = self.0.borrow_mut();
        let i = place(i, items.len());
        if i >= items.len() {
            fail("IndexError", "list assignment index out of range")
        }
        items.remove(i);
    }

    pub fn insert(&self, i: i64, v: T) {
        let mut items = self.0.borrow_mut();
        let i = clamp(Some(i), 0, items.len() as i64);
        items.insert(i as usize, v);
    }

    pub fn extend(&self, other: &List<T>) {
        let more = other.0.borrow().clone();
        let mut items = self.0.borrow_mut();
        for x in more {
            items.push(x);
        }
    }

    pub fn add(&self, other: &List<T>) -> List<T> {
        let mut items = self.0.borrow().clone();
        for x in other.0.borrow().iter() {
            items.push(x.clone());
        }
        List::of(items)
    }

    pub fn repeat(&self, n: i64) -> List<T> {
        let items = self.0.borrow();
        let mut out = Vec::new();
        let mut i = 0;
        while i < n {
            for x in items.iter() {
                out.push(x.clone());
            }
            i += 1;
        }
        List::of(out)
    }

    pub fn slice(&self, from: Option<i64>, to: Option<i64>, step: i64) -> List<T> {
        let items = self.0.borrow();
        let mut out = Vec::new();
        if step == 1 {
            let len = items.len() as i64;
            let mut i = clamp(from, 0, len);
            let end = clamp(to, len, len);
            while i < end {
                out.push(items[i as usize].clone());
                i += 1;
            }
            return List::of(out);
        }
        for i in slice_places(items.len(), from, to, step) {
            out.push(items[i].clone());
        }
        List::of(out)
    }

    pub fn contains(&self, v: &T) -> bool {
        self.0.borrow().iter().any(|x| x.equal(v))
    }

    pub fn index(&self, v: &T) -> i64 {
        let mut i = 0;
        for x in self.0.borrow().iter() {
            if x.equal(v) {
                return i;
            }
            i += 1;
        }
        fail("ValueError", "list.index(x): x not in list")
    }

    pub fn count(&self, v: &T) -> i64 {
        let mut n = 0;
        for x in self.0.borrow().iter() {
            if x.equal(v) {
                n += 1;
            }
        }
        n
    }

    pub fn remove(&self, v: &T) {
        let mut items = self.0.borrow_mut();
        let mut i = 0;
        while i < items.len() {
            if items[i].equal(v) {
                items.remove(i);
                return;
            }
            i += 1;
        }
        fail("ValueError", "list.remove(x): x not in list")
    }

    pub fn reverse(&self) {
        self.0.borrow_mut().reverse();
    }

    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }

    pub fn sort(&self, reverse: bool) {
        sort_items(&mut *self.0.borrow_mut(), reverse);
    }

    pub fn sort_by<K: Value, F: Fn(T) -> K>(&self, key: F, reverse: bool) {
        let items = self.0.borrow().clone();
        let mut pairs: Vec<(K, T)> = Vec::new();
        for x in items {
            pairs.push((key(x.clone()), x));
        }
        pairs.sort_by(|a: &(K, T), b: &(K, T)| match (if reverse { b.0.compare(&a.0) } else { a.0.compare(&b.0) }) {
            Some(order) => order,
            None => fail("ValueError", "sorting a NaN is not supported"),
        });
        let mut out = Vec::new();
        for (_, x) in pairs {
            out.push(x);
        }
        *self.0.borrow_mut() = out;
    }

    pub fn iter(&self) -> Items<T> {
        Items { list: self.clone(), at: 0 }
    }

    pub fn iter_back(&self) -> Back<T> {
        Back { list: self.clone(), left: self.0.borrow().len() }
    }

    // For `a, b = items`.
    pub fn unpack(&self, n: i64) {
        let len = self.len();
        if len > n {
            fail("ValueError", &format!("too many values to unpack (expected {}, got {})", n, len))
        }
        if len < n {
            fail("ValueError", &format!("not enough values to unpack (expected {}, got {})", n, len))
        }
    }
}

// `rows[i][j]` without a new reference to the row.
impl<T: Value> List<List<T>> {
    pub fn get2(&self, i: i64, j: i64) -> T {
        let rows = self.0.borrow();
        match rows.get(place(i, rows.len())) {
            Some(row) => row.get(j),
            None => fail("IndexError", "list index out of range"),
        }
    }

    pub fn set2(&self, i: i64, j: i64, v: T) {
        let rows = self.0.borrow();
        match rows.get(place(i, rows.len())) {
            Some(row) => row.set(j, v),
            None => fail("IndexError", "list index out of range"),
        }
    }
}

impl<T: Value> Value for List<T> {
    fn repr(&self, out: &mut String) {
        out.push('[');
        let mut first = true;
        for x in self.0.borrow().iter() {
            if !first {
                out.push_str(", ");
            }
            first = false;
            x.repr(out);
        }
        out.push(']');
    }
    fn compare(&self, other: &List<T>) -> Option<Ordering> {
        let (a, b) = (self.0.borrow(), other.0.borrow());
        let mut i = 0;
        while i < a.len() && i < b.len() {
            if !a[i].equal(&b[i]) {
                return a[i].compare(&b[i]);
            }
            i += 1;
        }
        (a.len() as i64).compare(&(b.len() as i64))
    }
    fn equal(&self, other: &List<T>) -> bool {
        self.len() == other.len() && matches!(self.compare(other), Some(Ordering::Equal))
    }
    fn blank() -> List<T> {
        List::of(Vec::new())
    }
}

// Dictionaries. `entries` has the pairs in the order they came in, and `slots` finds them by hash:
// 0 is a free slot, 1 one whose pair is gone, and n + 2 the entry n.

struct Table<K, V> {
    slots: Vec<usize>,
    entries: Vec<Option<(K, V)>>,
    len: usize,
}

pub struct Dict<K, V>(Rc<RefCell<Table<K, V>>>);

impl<K, V> Clone for Dict<K, V> {
    fn clone(&self) -> Dict<K, V> {
        Dict(self.0.clone())
    }
}

impl<K: Key, V: Value> Table<K, V> {
    fn new() -> Table<K, V> {
        Table { slots: Vec::new(), entries: Vec::new(), len: 0 }
    }

    // The slot and the entry of a key.
    fn find(&self, key: &K) -> Option<(usize, usize)> {
        let n = self.slots.len();
        if n == 0 {
            return None;
        }
        let mut at = key.hash() as usize & (n - 1);
        loop {
            let slot = self.slots[at];
            if slot == 0 {
                return None;
            }
            if slot > 1 {
                if let Some((k, _)) = &self.entries[slot - 2] {
                    if k.equal(key) {
                        return Some((at, slot - 2));
                    }
                }
            }
            at = (at + 1) & (n - 1);
        }
    }

    // Makes room for one more entry, and drops the ones that are gone.
    fn grow(&mut self) {
        if (self.entries.len() + 1) * 2 <= self.slots.len() {
            return;
        }
        let mut n = 8;
        while n < (self.len + 1) * 4 {
            n *= 2;
        }
        let mut slots: Vec<usize> = Vec::new();
        slots.resize(n, 0);
        let mut entries: Vec<Option<(K, V)>> = Vec::new();
        while let Some(entry) = self.entries.pop() {
            if entry.is_some() {
                entries.push(entry);
            }
        }
        entries.reverse();
        let mut i = 0;
        while i < entries.len() {
            if let Some((k, _)) = &entries[i] {
                let mut at = k.hash() as usize & (n - 1);
                while slots[at] != 0 {
                    at = (at + 1) & (n - 1);
                }
                slots[at] = i + 2;
            }
            i += 1;
        }
        self.slots = slots;
        self.entries = entries;
    }

    fn set(&mut self, key: K, v: V) {
        if let Some((_, i)) = self.find(&key) {
            if let Some(entry) = &mut self.entries[i] {
                entry.1 = v;
            }
            return;
        }
        self.grow();
        let n = self.slots.len();
        let mut at = key.hash() as usize & (n - 1);
        while self.slots[at] != 0 {
            at = (at + 1) & (n - 1);
        }
        self.slots[at] = self.entries.len() + 2;
        self.entries.push(Some((key, v)));
        self.len += 1;
    }

    fn take(&mut self, key: &K) -> Option<V> {
        let (at, i) = self.find(key)?;
        self.slots[at] = 1;
        self.len -= 1;
        match self.entries[i].take() {
            Some((_, v)) => Some(v),
            None => None,
        }
    }
}

fn no_key<K: Value>(key: &K) -> ! {
    fail("KeyError", repr(key).as_str())
}

impl<K: Key, V: Value> Dict<K, V> {
    pub fn new() -> Dict<K, V> {
        Dict(Rc::new(RefCell::new(Table::new())))
    }

    pub fn of(items: Vec<(K, V)>) -> Dict<K, V> {
        let mut table = Table::new();
        for (k, v) in items {
            table.set(k, v);
        }
        Dict(Rc::new(RefCell::new(table)))
    }

    pub fn len(&self) -> i64 {
        self.0.borrow().len as i64
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().len == 0
    }

    fn find(&self, key: &K) -> Option<V> {
        let table = self.0.borrow();
        let (_, i) = table.find(key)?;
        match &table.entries[i] {
            Some((_, v)) => Some(v.clone()),
            None => None,
        }
    }

    pub fn get(&self, key: &K) -> V {
        match self.find(key) {
            Some(v) => v,
            None => no_key(key),
        }
    }

    pub fn get_or(&self, key: &K, default: V) -> V {
        match self.find(key) {
            Some(v) => v,
            None => default,
        }
    }

    pub fn set(&self, key: K, v: V) {
        self.0.borrow_mut().set(key, v);
    }

    pub fn set_default(&self, key: K, default: V) -> V {
        match self.find(&key) {
            Some(v) => v,
            None => {
                self.set(key, default.clone());
                default
            }
        }
    }

    pub fn contains(&self, key: &K) -> bool {
        self.0.borrow().find(key).is_some()
    }

    pub fn delete(&self, key: &K) {
        if self.0.borrow_mut().take(key).is_none() {
            no_key(key)
        }
    }

    pub fn pop(&self, key: &K) -> V {
        let taken = self.0.borrow_mut().take(key);
        match taken {
            Some(v) => v,
            None => no_key(key),
        }
    }

    pub fn pop_or(&self, key: &K, default: V) -> V {
        let taken = self.0.borrow_mut().take(key);
        match taken {
            Some(v) => v,
            None => default,
        }
    }

    pub fn clear(&self) {
        *self.0.borrow_mut() = Table::new();
    }

    pub fn copy(&self) -> Dict<K, V> {
        let copy = Dict::new();
        copy.update(self);
        copy
    }

    pub fn update(&self, other: &Dict<K, V>) {
        for (k, v) in List::collect(other.items()).iter() {
            self.set(k, v);
        }
    }

    pub fn iter(&self) -> Keys<K, V> {
        Keys { dict: self.clone(), at: 0, len: self.len() }
    }

    pub fn values(&self) -> Values<K, V> {
        Values { dict: self.clone(), at: 0, len: self.len() }
    }

    pub fn items(&self) -> Pairs<K, V> {
        Pairs { dict: self.clone(), at: 0, len: self.len() }
    }

    // The next entry from `at` on, for the iterators.
    fn next_from(&self, at: usize, len: i64) -> usize {
        let table = self.0.borrow();
        if table.len as i64 != len {
            fail("RuntimeError", "dictionary changed size during iteration")
        }
        let mut at = at;
        while at < table.entries.len() && table.entries[at].is_none() {
            at += 1;
        }
        at
    }
}

impl<K: Key, V: Value> Value for Dict<K, V> {
    fn repr(&self, out: &mut String) {
        out.push('{');
        let mut first = true;
        for entry in self.0.borrow().entries.iter() {
            if let Some((k, v)) = entry {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                k.repr(out);
                out.push_str(": ");
                v.repr(out);
            }
        }
        out.push('}');
    }
    fn compare(&self, other: &Dict<K, V>) -> Option<Ordering> {
        if self.len() != other.len() {
            return None;
        }
        for entry in self.0.borrow().entries.iter() {
            if let Some((k, v)) = entry {
                match other.find(k) {
                    Some(w) => if !w.equal(v) {
                        return None;
                    },
                    None => return None,
                }
            }
        }
        Some(Ordering::Equal)
    }
    fn blank() -> Dict<K, V> {
        Dict::new()
    }
}

// What a `for` loop goes over.

pub struct Range {
    next: i64,
    step: i64,
    left: u64,
}

fn range_len(from: i64, to: i64, step: i64) -> u64 {
    if step == 0 {
        fail("ValueError", "range() arg 3 must not be zero")
    }
    let (from, to, step) = (from as i128, to as i128, step as i128);
    let n = if step > 0 { (to - from + step - 1) / step } else { (from - to - step - 1) / -step };
    if n > 0 { n as u64 } else { 0 }
}

pub fn range(from: i64, to: i64, step: i64) -> Range {
    Range { next: from, step, left: range_len(from, to, step) }
}

pub fn range_back(from: i64, to: i64, step: i64) -> Range {
    let n = range_len(from, to, step);
    let last = if n == 0 { from } else { (from as i128 + (n - 1) as i128 * step as i128) as i64 };
    Range { next: last, step: step.wrapping_neg(), left: n }
}

impl Iterator for Range {
    type Item = i64;
    fn next(&mut self) -> Option<i64> {
        if self.left == 0 {
            return None;
        }
        let i = self.next;
        self.left -= 1;
        self.next = i.wrapping_add(self.step);
        Some(i)
    }
}

// A list may change while a loop goes over it, as in Python.
pub struct Items<T> {
    list: List<T>,
    at: usize,
}

impl<T: Value> Iterator for Items<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        let items = self.list.0.borrow();
        match items.get(self.at) {
            Some(v) => {
                self.at += 1;
                Some(v.clone())
            }
            None => None,
        }
    }
}

pub struct Back<T> {
    list: List<T>,
    left: usize,
}

impl<T: Value> Iterator for Back<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        if self.left == 0 {
            return None;
        }
        self.left -= 1;
        let items = self.list.0.borrow();
        match items.get(self.left) {
            Some(v) => Some(v.clone()),
            None => {
                self.left = 0;
                None
            }
        }
    }
}

pub struct Chars {
    text: Str,
    at: usize,
}

impl Iterator for Chars {
    type Item = Str;
    fn next(&mut self) -> Option<Str> {
        let b = *self.text.as_bytes().get(self.at)?;
        if b < 128 {
            self.at += 1;
            return Some(Str::of_byte(b));
        }
        let text = self.text.as_str();
        let c = text.get(self.at..text.len())?.chars().next()?;
        self.at += c.len_utf8();
        Some(Str::of_char(c))
    }
}

pub struct Keys<K, V> {
    dict: Dict<K, V>,
    at: usize,
    len: i64,
}

impl<K: Key, V: Value> Iterator for Keys<K, V> {
    type Item = K;
    fn next(&mut self) -> Option<K> {
        let at = self.dict.next_from(self.at, self.len);
        self.at = at + 1;
        match self.dict.0.borrow().entries.get(at) {
            Some(Some((k, _))) => Some(k.clone()),
            _ => None,
        }
    }
}

pub struct Values<K, V> {
    dict: Dict<K, V>,
    at: usize,
    len: i64,
}

impl<K: Key, V: Value> Iterator for Values<K, V> {
    type Item = V;
    fn next(&mut self) -> Option<V> {
        let at = self.dict.next_from(self.at, self.len);
        self.at = at + 1;
        match self.dict.0.borrow().entries.get(at) {
            Some(Some((_, v))) => Some(v.clone()),
            _ => None,
        }
    }
}

pub struct Pairs<K, V> {
    dict: Dict<K, V>,
    at: usize,
    len: i64,
}

impl<K: Key, V: Value> Iterator for Pairs<K, V> {
    type Item = (K, V);
    fn next(&mut self) -> Option<(K, V)> {
        let at = self.dict.next_from(self.at, self.len);
        self.at = at + 1;
        match self.dict.0.borrow().entries.get(at) {
            Some(Some((k, v))) => Some((k.clone(), v.clone())),
            _ => None,
        }
    }
}

pub struct Enumerate<I> {
    items: I,
    at: i64,
}

pub fn enumerate<I: Iterator>(items: I, from: i64) -> Enumerate<I> {
    Enumerate { items, at: from }
}

impl<I: Iterator> Iterator for Enumerate<I> {
    type Item = (i64, I::Item);
    fn next(&mut self) -> Option<(i64, I::Item)> {
        match self.items.next() {
            Some(x) => {
                let i = self.at;
                self.at += 1;
                Some((i, x))
            }
            None => None,
        }
    }
}

pub struct Zip<A, B> {
    left: A,
    right: B,
}

pub fn zip<A: Iterator, B: Iterator>(left: A, right: B) -> Zip<A, B> {
    Zip { left, right }
}

impl<A: Iterator, B: Iterator> Iterator for Zip<A, B> {
    type Item = (A::Item, B::Item);
    fn next(&mut self) -> Option<(A::Item, B::Item)> {
        let a = self.left.next()?;
        let b = self.right.next()?;
        Some((a, b))
    }
}

pub fn quit(code: i64) -> ! {
    process::exit((code & 255) as i32)
}

pub fn square(x: f64) -> f64 {
    let r = x * x;
    if !is_finite(r) && is_finite(x) {
        fail("OverflowError", "(34, 'Result too large')")
    }
    r
}

pub fn divmod(a: i64, b: i64) -> (i64, i64) {
    (floordiv(a, b), modulo(a, b))
}

pub fn float_divmod(a: f64, b: f64) -> (f64, f64) {
    (float_floordiv(a, b), float_modulo(a, b))
}

pub fn sorted<T: Value, I: Iterator<Item = T>>(items: I, reverse: bool) -> List<T> {
    let out = List::collect(items);
    out.sort(reverse);
    out
}

pub fn sorted_by<T: Value, K: Value, I: Iterator<Item = T>, F: Fn(T) -> K>(items: I, key: F, reverse: bool) -> List<T> {
    let out = List::collect(items);
    out.sort_by(key, reverse);
    out
}

// print(*items)
pub fn spread<T: Value, I: Iterator<Item = T>>(items: I, sep: &str) -> String {
    let mut out = String::new();
    let mut first = true;
    for x in items {
        if !first {
            out.push_str(sep);
        }
        first = false;
        x.show(&mut out);
    }
    out
}

pub fn ask(prompt: &str) -> Str {
    print!("{}", prompt);
    input()
}

pub fn is_digit(c: char) -> bool {
    c.is_ascii_digit()
}

pub fn is_letter(c: char) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_lowercase()
}

pub fn is_letter_or_digit(c: char) -> bool {
    is_letter(c) || is_digit(c)
}

pub fn is_blank(c: char) -> bool {
    is_space(c)
}
