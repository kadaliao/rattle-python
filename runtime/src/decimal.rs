// Decimal numbers and what one can do with them, as the General Decimal Arithmetic Specification and
// CPython's library for it have it. Every operation notes in a word of flags what happened to its result.

use crate::coef::*;
use crate::series::*;
use crate::*;
use std::cmp::Ordering;

pub const FINITE: u8 = 0;
pub const INFINITE: u8 = 1;
pub const QUIET: u8 = 2;
pub const SIGNALING: u8 = 3;

// Conditions
pub const CLAMPED: u32 = 1;
pub const BAD_SYNTAX: u32 = 2;
pub const DIVIDED_BY_ZERO: u32 = 4;
pub const DIVISION_IMPOSSIBLE: u32 = 8;
pub const DIVISION_UNDEFINED: u32 = 0x10;
pub const INEXACT: u32 = 0x40;
pub const INVALID_CONTEXT: u32 = 0x80;
pub const INVALID: u32 = 0x100;
pub const NO_MEMORY: u32 = 0x200;
pub const FLOAT_USED: u32 = 0x400;
pub const OVERFLOWED: u32 = 0x800;
pub const ROUNDED: u32 = 0x1000;
pub const SUBNORMAL: u32 = 0x2000;
pub const UNDERFLOWED: u32 = 0x4000;
// All that the signal InvalidOperation stands for
pub const ANY_INVALID: u32 = BAD_SYNTAX | DIVISION_IMPOSSIBLE | DIVISION_UNDEFINED | 0x20 | INVALID_CONTEXT | INVALID;
pub const ERRORS: u32 = ANY_INVALID | DIVIDED_BY_ZERO | NO_MEMORY;

pub const ROUNDINGS: [&str; 8] = [
    "ROUND_UP", "ROUND_DOWN", "ROUND_CEILING", "ROUND_FLOOR", "ROUND_HALF_UP", "ROUND_HALF_DOWN", "ROUND_HALF_EVEN", "ROUND_05UP",
];
pub const R_UP: u8 = 0;
pub const R_DOWN: u8 = 1;
pub const R_CEILING: u8 = 2;
pub const R_FLOOR: u8 = 3;
pub const R_HALF_UP: u8 = 4;
pub const R_HALF_DOWN: u8 = 5;
pub const R_HALF_EVEN: u8 = 6;
pub const R_05UP: u8 = 7;

pub const MOST_PREC: i64 = 999_999_999_999_999_999;
pub const LEAST_EXP: i64 = -999_999_999_999_999_999;

// What a context says about results
#[derive(Clone, Copy)]
pub struct Par {
    pub prec: i64,
    pub emin: i64,
    pub emax: i64,
    pub round: u8,
    pub clamp: bool,
}

// The largest context, for exact results
pub const WIDEST: Par = Par { prec: MOST_PREC, emin: LEAST_EXP, emax: MOST_PREC, round: R_HALF_EVEN, clamp: false };

impl Par {
    // The lowest exponent of a number that isn't zero, and the highest of one with all its digits
    #[inline]
    pub fn tiny(&self) -> i64 {
        self.emin - (self.prec - 1)
    }

    #[inline]
    pub fn top(&self) -> i64 {
        self.emax - (self.prec - 1)
    }

    fn with(&self, prec: i64, round: u8) -> Par {
        Par { prec, round, ..*self }
    }
}

#[derive(Clone)]
pub struct Dec {
    pub kind: u8,
    pub neg: bool,
    pub exp: i64,
    // The digits, or for a NaN its payload
    pub coef: Coef,
}

pub const ZERO: Coef = Coef::Small(0);
pub const ONE: Coef = Coef::Small(1);

impl Dec {
    #[inline]
    pub fn new(neg: bool, coef: Coef, exp: i64) -> Dec {
        Dec { kind: FINITE, neg, exp, coef }
    }

    pub fn infinity(neg: bool) -> Dec {
        Dec { kind: INFINITE, neg, exp: 0, coef: ZERO }
    }

    pub fn nan() -> Dec {
        Dec { kind: QUIET, neg: false, exp: 0, coef: ZERO }
    }

    #[inline]
    pub fn of_int(v: i64) -> Dec {
        Dec::new(v < 0, Coef::Small(v.unsigned_abs() as u128), 0)
    }

    #[inline]
    pub fn is_nan(&self) -> bool {
        self.kind >= QUIET
    }

    #[inline]
    pub fn is_zero(&self) -> bool {
        self.kind == FINITE && self.coef.is_zero()
    }

    // The exponent of the first digit
    #[inline]
    pub fn adjusted(&self) -> i64 {
        self.exp + self.coef.digits() - 1
    }

    pub fn is_whole(&self) -> bool {
        if self.kind != FINITE {
            return false;
        }
        self.exp >= 0 || self.is_zero() || self.coef.strip(-self.exp).1 == -self.exp
    }

    // Whether a whole number is odd
    pub fn is_odd(&self) -> bool {
        if self.exp > 0 || self.is_zero() {
            return false;
        }
        self.coef.down(-self.exp).0.last_digit() % 2 == 1
    }

    pub fn negated(&self) -> Dec {
        Dec { neg: !self.neg, ..self.clone() }
    }

    pub fn magnitude(&self) -> Dec {
        Dec { neg: false, ..self.clone() }
    }

    // A whole number that fits in 64 bits
    pub fn to_i64(&self) -> Option<i64> {
        if !self.is_whole() {
            return None;
        }
        if self.is_zero() {
            return Some(0);
        }
        if self.exp > 19 {
            return None;
        }
        let whole = if self.exp >= 0 { self.coef.up(self.exp)? } else { self.coef.down(-self.exp).0 };
        let size = whole.to_u64()?;
        if size > i64::MAX as u64 {
            return None;
        }
        Some(if self.neg { -(size as i64) } else { size as i64 })
    }
}

#[inline]
fn fail(flag: u32, st: &mut u32) -> Dec {
    *st |= flag;
    Dec::nan()
}

// Rounding

#[inline]
fn rounds_up(round: u8, neg: bool, coef: &Coef, rest: u8) -> bool {
    match round {
        _ if rest == NOTHING => false,
        R_HALF_EVEN => rest == MUCH || (rest == HALF && coef.last_digit() % 2 == 1),
        R_HALF_UP => rest >= HALF,
        R_HALF_DOWN => rest == MUCH,
        R_UP => true,
        R_DOWN => false,
        R_CEILING => !neg,
        R_FLOOR => neg,
        _ => coef.last_digit() % 5 == 0,
    }
}

// The number without its last n digits, and whether they were all zeros
fn round_off(coef: &Coef, n: i64, neg: bool, round: u8) -> (Coef, bool) {
    let (out, rest) = coef.down(n);
    (if rounds_up(round, neg, &out, rest) { out.next() } else { out }, rest == NOTHING)
}

fn nines(n: i64) -> Option<Coef> {
    Some(ONE.up(n)?.sub(&ONE))
}

fn overflow(neg: bool, p: &Par, st: &mut u32) -> Dec {
    *st |= OVERFLOWED | INEXACT | ROUNDED;
    let largest = match p.round {
        R_DOWN | R_05UP => true,
        R_CEILING => neg,
        R_FLOOR => !neg,
        _ => false,
    };
    if !largest {
        return Dec::infinity(neg);
    }
    match nines(p.prec) {
        Some(coef) => Dec::new(neg, coef, p.top()),
        None => fail(NO_MEMORY, st),
    }
}

fn fix_nan(d: Dec, p: &Par) -> Dec {
    let room = p.prec - p.clamp as i64;
    if d.coef.digits() <= room {
        return d;
    }
    Dec { coef: d.coef.tail(room), ..d }
}

// Makes a result fit the context.
#[inline]
pub fn finish(d: Dec, p: &Par, st: &mut u32) -> Dec {
    if d.kind == FINITE && !p.clamp {
        let digits = d.coef.digits();
        let adjusted = d.exp + digits - 1;
        if digits <= p.prec && adjusted <= p.emax && (adjusted >= p.emin || (d.coef.is_zero() && d.exp >= p.tiny())) {
            return d;
        }
        if let Coef::Small(x) = d.coef {
            if digits > p.prec && adjusted < p.emax && adjusted > p.emin {
                return round_small(d.neg, x, d.exp, digits - p.prec, false, p, st);
            }
        }
    }
    finish_slow(d, p, st)
}

#[inline(never)]
fn finish_slow(d: Dec, p: &Par, st: &mut u32) -> Dec {
    if d.kind != FINITE {
        return if d.kind == INFINITE { d } else { fix_nan(d, p) };
    }
    let (tiny, top) = (p.tiny(), p.top());
    if d.coef.is_zero() {
        let most = if p.clamp { top } else { p.emax };
        let exp = if d.exp < tiny { tiny } else if d.exp > most { most } else { d.exp };
        if exp != d.exp {
            *st |= CLAMPED;
        }
        return Dec { exp, ..d };
    }
    let digits = d.coef.digits();
    let mut least = digits + d.exp - p.prec;
    if least > top {
        return overflow(d.neg, p, st);
    }
    let subnormal = least < tiny;
    if subnormal {
        least = tiny;
    }
    if d.exp < least {
        let (mut coef, exact) = round_off(&d.coef, least - d.exp, d.neg, p.round);
        if coef.digits() > p.prec {
            coef = coef.down(1).0;
            least += 1;
        }
        if least > top {
            return overflow(d.neg, p, st);
        }
        if subnormal {
            *st |= if exact { SUBNORMAL } else { SUBNORMAL | UNDERFLOWED };
        }
        *st |= if exact { ROUNDED } else { ROUNDED | INEXACT };
        if coef.is_zero() {
            *st |= CLAMPED;
        }
        return Dec::new(d.neg, coef, least);
    }
    if subnormal {
        *st |= SUBNORMAL;
    }
    if p.clamp && d.exp > top {
        *st |= CLAMPED;
        return match d.coef.up(d.exp - top) {
            Some(coef) => Dec::new(d.neg, coef, top),
            None => fail(NO_MEMORY, st),
        };
    }
    d
}

// Takes digits off a number well inside of the range. There may be others after them that are lost already.
#[inline]
fn round_small(neg: bool, x: u128, exp: i64, drop: i64, more: bool, p: &Par, st: &mut u32) -> Dec {
    let (mut x, rest) = cut(x, drop, more);
    let mut exp = exp + drop;
    if rounds_up(p.round, neg, &Coef::Small(x), rest) {
        x += 1;
        if x == TENS[p.prec as usize] {
            x = TENS[p.prec as usize - 1];
            exp += 1;
        }
    }
    *st |= if rest == NOTHING { ROUNDED } else { ROUNDED | INEXACT };
    Dec::new(neg, Coef::Small(x), exp)
}

// Finishes a result of which only the first digits are known.
#[inline]
fn finish_long(neg: bool, x: u128, exp: i64, p: &Par, st: &mut u32) -> Dec {
    let digits = digits_of(x);
    if digits > p.prec && !p.clamp && exp + digits < p.emax && exp + digits > p.emin + 1 {
        return round_small(neg, x, exp, digits - p.prec, true, p, st);
    }
    // A last digit that isn't 0 or 5 stands for all that comes after it.
    let x = if x % 5 == 0 { x + 1 } else { x };
    finish(Dec::new(neg, Coef::of(x), exp), p, st)
}

// NaNs among the operands: a signaling one comes first.
fn pick_nan(all: &[&Dec], p: &Par, st: &mut u32) -> Option<Dec> {
    for kind in [SIGNALING, QUIET] {
        for d in all.iter() {
            if d.kind == kind {
                if kind == SIGNALING {
                    *st |= INVALID;
                }
                return Some(fix_nan(Dec { kind: QUIET, ..(*d).clone() }, p));
            }
        }
    }
    None
}

// Addition

#[inline]
pub fn dec_add(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    add_signed(a, b, b.neg, p, st)
}

#[inline]
pub fn dec_sub(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    add_signed(a, b, !b.neg, p, st)
}

#[inline]
fn add_signed(a: &Dec, b: &Dec, b_neg: bool, p: &Par, st: &mut u32) -> Dec {
    if a.kind | b.kind == FINITE {
        if let (Coef::Small(x), Coef::Small(y)) = (&a.coef, &b.coef) {
            let (mut x, mut y, mut exp) = (*x, *y, a.exp);
            let gap = a.exp - b.exp;
            let near = if gap == 0 {
                true
            } else if gap > 0 {
                exp = b.exp;
                let fits = gap < 38 && x < TENS[38 - gap as usize];
                if fits {
                    x *= TENS[gap as usize];
                }
                fits
            } else {
                let fits = gap > -38 && y < TENS[(38 + gap) as usize];
                if fits {
                    y *= TENS[-gap as usize];
                }
                fits
            };
            if near {
                let (neg, sum) = if a.neg == b_neg {
                    (a.neg, x + y)
                } else if x > y {
                    (a.neg, x - y)
                } else if x < y {
                    (b_neg, y - x)
                } else {
                    (p.round == R_FLOOR, 0)
                };
                if sum < TENS[38] {
                    return finish(Dec::new(neg, Coef::Small(sum), exp), p, st);
                }
                return finish(Dec::new(neg, Coef::of(sum), exp), p, st);
            }
        }
    }
    add_slow(a, b, b_neg, p, st)
}

#[inline(never)]
fn add_slow(a: &Dec, b: &Dec, b_neg: bool, p: &Par, st: &mut u32) -> Dec {
    if a.kind | b.kind != FINITE {
        if let Some(nan) = pick_nan(&[a, b], p, st) {
            return nan;
        }
        if a.kind == INFINITE && b.kind == INFINITE && a.neg != b_neg {
            return fail(INVALID, st);
        }
        return Dec::infinity(if a.kind == INFINITE { a.neg } else { b_neg });
    }
    let least = if a.exp < b.exp { a.exp } else { b.exp };
    if a.is_zero() && b.is_zero() {
        let neg = if a.neg == b_neg { a.neg } else { p.round == R_FLOOR };
        return finish(Dec::new(neg, ZERO, least), p, st);
    }
    for (zero, other, neg) in [(a, b, b_neg), (b, a, a.neg)] {
        if zero.is_zero() {
            let from = other.exp - p.prec - 1;
            let exp = if least > from { least } else { from };
            return match other.coef.up(other.exp - exp) {
                Some(coef) => finish(Dec::new(neg, coef, exp), p, st),
                None => fail(NO_MEMORY, st),
            };
        }
    }
    // The one with the higher exponent gets zeros.
    let (high, low, high_neg, low_neg) = if a.exp >= b.exp { (a, b, a.neg, b_neg) } else { (b, a, b_neg, a.neg) };
    let len = high.coef.digits() - p.prec - 2;
    let from = high.exp + if len < -1 { len } else { -1 };
    // A number that is too low to change the digits only counts for being there.
    let (low_coef, low_exp) = if low.adjusted() < from { (ONE, from) } else { (low.coef.clone(), low.exp) };
    let high_coef = match high.coef.up(high.exp - low_exp) {
        Some(coef) => coef,
        None => return fail(NO_MEMORY, st),
    };
    let (neg, coef) = if high_neg == low_neg {
        (high_neg, high_coef.add(&low_coef))
    } else {
        match high_coef.compare(&low_coef) {
            Ordering::Greater => (high_neg, high_coef.sub(&low_coef)),
            Ordering::Less => (low_neg, low_coef.sub(&high_coef)),
            Ordering::Equal => (p.round == R_FLOOR, ZERO),
        }
    };
    finish(Dec::new(neg, coef, low_exp), p, st)
}

// Multiplication

#[inline]
pub fn dec_mul(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if a.kind | b.kind == FINITE {
        let (neg, exp) = (a.neg != b.neg, a.exp + b.exp);
        if let (Coef::Small(x), Coef::Small(y)) = (&a.coef, &b.coef) {
            if (*x | *y) >> 64 == 0 {
                let z = (*x as u64) as u128 * (*y as u64) as u128;
                if z < TENS[38] {
                    return finish(Dec::new(neg, Coef::Small(z), exp), p, st);
                }
            }
            let drop = digits_of(*x) + digits_of(*y) - 1 - p.prec;
            if drop > 0 && p.prec < 37 && *x > 0 && *y > 0 {
                let (z, rest) = cut_wide(mul_wide(*x, *y), drop);
                if rest == NOTHING {
                    *st |= ROUNDED;
                }
                return mul_long(neg, z, exp + drop, rest, p, st);
            }
        }
        return finish(Dec::new(neg, a.coef.mul(&b.coef), exp), p, st);
    }
    mul_special(a, b, p, st)
}

// Rounds a product that has the wanted digits, or one more, and what is left of the others.
#[inline]
fn mul_long(neg: bool, z: u128, exp: i64, rest: u8, p: &Par, st: &mut u32) -> Dec {
    let (mut z, mut exp, mut rest) = (z, exp, rest);
    if z >= TENS[p.prec as usize] {
        let (q, r) = cut(z, 1, rest != NOTHING);
        rest = r;
        z = q;
        exp += 1;
    }
    let digits = p.prec;
    if !p.clamp && exp + digits < p.emax && exp + digits > p.emin {
        if rounds_up(p.round, neg, &Coef::Small(z), rest) {
            z += 1;
            if z == TENS[digits as usize] {
                z = TENS[digits as usize - 1];
                exp += 1;
            }
        }
        *st |= if rest == NOTHING { ROUNDED } else { ROUNDED | INEXACT };
        return Dec::new(neg, Coef::Small(z), exp);
    }
    // Two more digits, which say the same as the rest
    let more = [0, 1, 50, 51][rest as usize];
    finish(Dec::new(neg, Coef::Small(z).mul(&Coef::Small(100)).add(&Coef::Small(more)), exp - 2), p, st)
}

fn mul_special(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a, b], p, st) {
        return nan;
    }
    if a.is_zero() || b.is_zero() {
        return fail(INVALID, st);
    }
    Dec::infinity(a.neg != b.neg)
}

// The product as it is
fn mul_exact(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if a.kind | b.kind == FINITE {
        return Dec::new(a.neg != b.neg, a.coef.mul(&b.coef), a.exp + b.exp);
    }
    mul_special(a, b, p, st)
}

pub fn dec_fma(a: &Dec, b: &Dec, c: &Dec, p: &Par, st: &mut u32) -> Dec {
    let mut own = 0;
    let product = mul_exact(a, b, p, &mut own);
    *st |= own;
    if own & INVALID != 0 { product } else { dec_add(&product, c, p, st) }
}

// Division

#[inline]
pub fn dec_div(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if a.kind | b.kind != FINITE || b.coef.is_zero() {
        return div_special(a, b, p, st);
    }
    let neg = a.neg != b.neg;
    if a.coef.is_zero() {
        return finish(Dec::new(neg, ZERO, a.exp - b.exp), p, st);
    }
    let shift = b.coef.digits() - a.coef.digits() + p.prec + 1;
    let exp = a.exp - b.exp - shift;
    if let (Coef::Small(x), Coef::Small(y)) = (&a.coef, &b.coef) {
        if shift >= 0 && p.prec < 37 {
            let (q, exact) = ratio(*x, shift, *y);
            if exact {
                let (q, zeros) = Coef::Small(q).strip(shift);
                return finish(Dec::new(neg, q, exp + zeros), p, st);
            }
            return finish_long(neg, q, exp, p, st);
        }
    }
    let zeros = |c: &Coef, n: i64| c.up(n);
    let (x, y) = match (zeros(&a.coef, shift), zeros(&b.coef, -shift)) {
        (Some(x), Some(y)) => (x, y),
        _ => return fail(NO_MEMORY, st),
    };
    let (q, r) = x.divmod(&y);
    if r.is_zero() {
        let (q, zeros) = if shift > 0 { q.strip(shift) } else { (q, 0) };
        return finish(Dec::new(neg, q, exp + zeros), p, st);
    }
    let q = if q.last_digit() % 5 == 0 { q.next() } else { q };
    finish(Dec::new(neg, q, exp), p, st)
}

fn div_special(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a, b], p, st) {
        return nan;
    }
    let neg = a.neg != b.neg;
    if a.kind == INFINITE {
        return if b.kind == INFINITE { fail(INVALID, st) } else { Dec::infinity(neg) };
    }
    if b.kind == INFINITE {
        *st |= CLAMPED;
        return Dec::new(neg, ZERO, p.tiny());
    }
    if a.is_zero() {
        return fail(DIVISION_UNDEFINED, st);
    }
    *st |= DIVIDED_BY_ZERO;
    Dec::infinity(neg)
}

// The whole part of a quotient and the rest, for a divisor that isn't zero
fn div_whole(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Option<(Dec, Dec)> {
    let neg = a.neg != b.neg;
    let least = if a.exp < b.exp { a.exp } else { b.exp };
    let gap = a.adjusted() - b.adjusted();
    if a.is_zero() || gap <= -2 {
        return match a.coef.up(a.exp - least) {
            Some(rest) => Some((Dec::new(neg, ZERO, 0), Dec::new(a.neg, rest, least))),
            None => {
                *st |= NO_MEMORY;
                None
            }
        };
    }
    if gap <= p.prec {
        let (x, y) = match (a.coef.up(a.exp - least), b.coef.up(b.exp - least)) {
            (Some(x), Some(y)) => (x, y),
            _ => {
                *st |= NO_MEMORY;
                return None;
            }
        };
        let (q, r) = x.divmod(&y);
        if q.digits() <= p.prec {
            return Some((Dec::new(neg, q, 0), Dec::new(a.neg, r, least)));
        }
    }
    *st |= DIVISION_IMPOSSIBLE;
    None
}

pub fn dec_divint(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a, b], p, st) {
        return nan;
    }
    if a.kind == INFINITE {
        return if b.kind == INFINITE { fail(INVALID, st) } else { Dec::infinity(a.neg != b.neg) };
    }
    if b.is_zero() {
        return div_special(a, b, p, st);
    }
    if b.kind == INFINITE {
        return Dec::new(a.neg != b.neg, ZERO, 0);
    }
    match div_whole(a, b, p, st) {
        Some((q, _)) => finish(q, p, st),
        None => Dec::nan(),
    }
}

pub fn dec_rem(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a, b], p, st) {
        return nan;
    }
    if a.kind == INFINITE {
        return fail(INVALID, st);
    }
    if b.kind == INFINITE {
        return finish(a.clone(), p, st);
    }
    if b.is_zero() {
        return fail(if a.is_zero() { DIVISION_UNDEFINED } else { INVALID }, st);
    }
    match div_whole(a, b, p, st) {
        Some((_, r)) => finish(r, p, st),
        None => Dec::nan(),
    }
}

pub fn dec_divmod(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> (Dec, Dec) {
    if let Some(nan) = pick_nan(&[a, b], p, st) {
        return (nan.clone(), nan);
    }
    if a.kind == INFINITE {
        *st |= INVALID;
        return (if b.kind == INFINITE { Dec::nan() } else { Dec::infinity(a.neg != b.neg) }, Dec::nan());
    }
    if b.is_zero() {
        if a.is_zero() {
            return (fail(DIVISION_UNDEFINED, st), Dec::nan());
        }
        *st |= DIVIDED_BY_ZERO | INVALID;
        return (Dec::infinity(a.neg != b.neg), Dec::nan());
    }
    if b.kind == INFINITE {
        return (Dec::new(a.neg != b.neg, ZERO, 0), finish(a.clone(), p, st));
    }
    match div_whole(a, b, p, st) {
        Some((q, r)) => (finish(q, p, st), finish(r, p, st)),
        None => (Dec::nan(), Dec::nan()),
    }
}

pub fn dec_rem_near(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a, b], p, st) {
        return nan;
    }
    if a.kind == INFINITE {
        return fail(INVALID, st);
    }
    if b.kind == INFINITE {
        return finish(a.clone(), p, st);
    }
    if b.is_zero() {
        return fail(if a.is_zero() { DIVISION_UNDEFINED } else { INVALID }, st);
    }
    let least = if a.exp < b.exp { a.exp } else { b.exp };
    if a.is_zero() {
        return finish(Dec::new(a.neg, ZERO, least), p, st);
    }
    let gap = a.adjusted() - b.adjusted();
    if gap > p.prec {
        return fail(DIVISION_IMPOSSIBLE, st);
    }
    let x = match a.coef.up(a.exp - least) {
        Some(x) => x,
        None => return fail(NO_MEMORY, st),
    };
    if gap <= -2 {
        return finish(Dec::new(a.neg, x, least), p, st);
    }
    let y = match b.coef.up(b.exp - least) {
        Some(y) => y,
        None => return fail(NO_MEMORY, st),
    };
    let (mut q, mut r) = x.divmod(&y);
    let mut neg = a.neg;
    let order = r.add(&r).compare(&y);
    if order == Ordering::Greater || (order == Ordering::Equal && q.last_digit() % 2 == 1) {
        r = y.sub(&r);
        q = q.next();
        neg = !neg;
    }
    if q.digits() > p.prec {
        return fail(DIVISION_IMPOSSIBLE, st);
    }
    finish(Dec::new(neg, r, least), p, st)
}

// Comparisons

// The order of the values of two numbers that aren't NaNs
#[inline]
pub fn dec_order(a: &Dec, b: &Dec) -> Ordering {
    if a.kind | b.kind == FINITE && a.neg == b.neg && a.exp == b.exp {
        let order = a.coef.compare(&b.coef);
        return if a.neg { order.reverse() } else { order };
    }
    let sign = |d: &Dec| if d.is_zero() { 0 } else if d.neg { -1 } else { 1 };
    let (x, y) = (sign(a), sign(b));
    if x != y {
        return x.cmp(&y);
    }
    if x == 0 {
        return Ordering::Equal;
    }
    let order = size_order(a, b);
    if x < 0 { order.reverse() } else { order }
}

fn size_order(a: &Dec, b: &Dec) -> Ordering {
    if a.kind != b.kind {
        return a.kind.cmp(&b.kind);
    }
    if a.kind == INFINITE {
        return Ordering::Equal;
    }
    if a.is_zero() || b.is_zero() {
        return b.is_zero().cmp(&a.is_zero());
    }
    if a.adjusted() != b.adjusted() {
        return a.adjusted().cmp(&b.adjusted());
    }
    // So the exponents differ by less than the number of digits of one of them.
    let least = if a.exp < b.exp { a.exp } else { b.exp };
    match (a.coef.up(a.exp - least), b.coef.up(b.exp - least)) {
        (Some(x), Some(y)) => x.compare(&y),
        _ => Ordering::Equal,
    }
}

fn order_dec(o: Ordering) -> Dec {
    Dec::of_int(match o {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    })
}

pub fn dec_compare(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    match pick_nan(&[a, b], p, st) {
        Some(nan) => nan,
        None => order_dec(dec_order(a, b)),
    }
}

pub fn dec_compare_signal(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    match pick_nan(&[a, b], p, st) {
        Some(nan) => {
            *st |= INVALID;
            nan
        }
        None => order_dec(dec_order(a, b)),
    }
}

// An order of all numbers, also those that are equal but written in another way
pub fn total_order(a: &Dec, b: &Dec) -> Ordering {
    if a.neg != b.neg {
        return b.neg.cmp(&a.neg);
    }
    let order = if a.is_nan() || b.is_nan() {
        // A signaling NaN comes before a quiet one, and numbers before both.
        let rank = |d: &Dec| match d.kind {
            QUIET => 2,
            SIGNALING => 1,
            _ => 0,
        };
        if rank(a) != rank(b) { rank(a).cmp(&rank(b)) } else { a.coef.compare(&b.coef) }
    } else {
        match size_order(a, b) {
            Ordering::Equal if a.kind == FINITE => a.exp.cmp(&b.exp),
            order => order,
        }
    };
    if a.neg { order.reverse() } else { order }
}

pub fn dec_compare_total(a: &Dec, b: &Dec) -> Dec {
    order_dec(total_order(a, b))
}

// max(), min() and those that only look at the size
pub fn dec_extreme(a: &Dec, b: &Dec, largest: bool, sizes: bool, p: &Par, st: &mut u32) -> Dec {
    if a.is_nan() || b.is_nan() {
        if b.kind == QUIET && !a.is_nan() {
            return finish(a.clone(), p, st);
        }
        if a.kind == QUIET && !b.is_nan() {
            return finish(b.clone(), p, st);
        }
        if let Some(nan) = pick_nan(&[a, b], p, st) {
            return nan;
        }
    }
    let order = match if sizes { size_order(a, b) } else { dec_order(a, b) } {
        Ordering::Equal => total_order(a, b),
        order => order,
    };
    let first = if largest { order != Ordering::Less } else { order == Ordering::Less };
    finish(if first { a.clone() } else { b.clone() }, p, st)
}

// Single numbers

pub fn dec_plus(a: &Dec, neg: bool, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a], p, st) {
        return nan;
    }
    let neg = if a.is_zero() && p.round != R_FLOOR { false } else { neg };
    finish(Dec { neg, ..a.clone() }, p, st)
}

pub fn dec_reduce(a: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a], p, st) {
        return nan;
    }
    let d = finish(a.clone(), p, st);
    if d.kind != FINITE {
        return d;
    }
    if d.is_zero() {
        return Dec::new(d.neg, ZERO, 0);
    }
    let most = if p.clamp { p.top() } else { p.emax } - d.exp;
    let (coef, zeros) = d.coef.strip(if most > 0 { most } else { 0 });
    Dec::new(d.neg, coef, d.exp + zeros)
}

// The number with another exponent, and whether it stays the same
pub fn rescale(a: &Dec, exp: i64, round: u8) -> Option<(Dec, bool)> {
    if a.is_zero() {
        return Some((Dec::new(a.neg, ZERO, exp), true));
    }
    if a.exp >= exp {
        return Some((Dec::new(a.neg, a.coef.up(a.exp - exp)?, exp), true));
    }
    let (coef, exact) = round_off(&a.coef, exp - a.exp, a.neg, round);
    Some((Dec::new(a.neg, coef, exp), exact))
}

pub fn dec_quantize(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    let drop = b.exp - a.exp;
    if let Coef::Small(x) = a.coef {
        let inside = b.exp > p.emin && b.exp + 40 < p.emax && !p.clamp;
        if a.kind | b.kind == FINITE && drop > 0 && drop < 20 && x != 0 && inside {
            let (mut x, rest) = cut(x, drop, false);
            if rounds_up(p.round, a.neg, &Coef::Small(x), rest) {
                x += 1;
            }
            if digits_of(x) <= p.prec {
                *st |= if rest == NOTHING { ROUNDED } else { ROUNDED | INEXACT };
                return Dec::new(a.neg, Coef::Small(x), b.exp);
            }
            return fail(INVALID, st);
        }
    }
    if a.kind | b.kind != FINITE {
        if let Some(nan) = pick_nan(&[a, b], p, st) {
            return nan;
        }
        return if a.kind == b.kind { a.clone() } else { fail(INVALID, st) };
    }
    if b.exp > p.emax || b.exp < p.tiny() {
        return fail(INVALID, st);
    }
    if a.is_zero() {
        return finish(Dec::new(a.neg, ZERO, b.exp), p, st);
    }
    let adjusted = a.adjusted();
    if adjusted > p.emax || adjusted - b.exp + 1 > p.prec {
        return fail(INVALID, st);
    }
    let (d, exact) = match rescale(a, b.exp, p.round) {
        Some(found) => found,
        None => return fail(NO_MEMORY, st),
    };
    let digits = d.coef.digits();
    let adjusted = d.exp + digits - 1;
    if adjusted > p.emax || digits > p.prec {
        return fail(INVALID, st);
    }
    if !d.coef.is_zero() && adjusted < p.emin {
        *st |= SUBNORMAL;
    }
    if d.exp > a.exp {
        *st |= if exact { ROUNDED } else { ROUNDED | INEXACT };
    }
    finish(d, p, st)
}

// to_integral_exact(), and to_integral_value(), which is quiet about what it does
pub fn dec_to_whole(a: &Dec, quiet: bool, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a], p, st) {
        return nan;
    }
    if a.kind != FINITE || a.exp >= 0 {
        return a.clone();
    }
    if a.is_zero() {
        return Dec::new(a.neg, ZERO, 0);
    }
    let (coef, exact) = round_off(&a.coef, -a.exp, a.neg, p.round);
    if !quiet {
        *st |= if exact { ROUNDED } else { ROUNDED | INEXACT };
    }
    Dec::new(a.neg, coef, 0)
}

pub fn dec_sqrt(a: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a], p, st) {
        return nan;
    }
    if a.is_zero() {
        return finish(Dec::new(a.neg, ZERO, a.exp >> 1), p, st);
    }
    if a.neg {
        return fail(INVALID, st);
    }
    if a.kind == INFINITE {
        return a.clone();
    }
    // One more digit than wanted, rounded down
    let prec = p.prec + 1;
    let ideal = a.exp >> 1;
    let coef = match a.coef.up(a.exp & 1) {
        Some(c) => c,
        None => return fail(NO_MEMORY, st),
    };
    let shift = prec - ((coef.digits() + 1) >> 1);
    if let Coef::Small(x) = &coef {
        if shift >= 0 && prec <= 37 {
            let (out, exact) = root_small(*x, 2 * shift, prec);
            return finish_root(out, exact, ideal, shift, p, st);
        }
    }
    let (coef, rest) = if shift >= 0 {
        match coef.up(2 * shift) {
            Some(c) => (c, NOTHING),
            None => return fail(NO_MEMORY, st),
        }
    } else {
        coef.down(-2 * shift)
    };
    let mut out = coef.root();
    let mut exp = ideal - shift;
    if rest == NOTHING && out.mul(&out).compare(&coef) == Ordering::Equal {
        if shift >= 0 {
            let (short, zeros) = out.strip(shift);
            out = short;
            exp += zeros;
        } else {
            out = match out.up(-shift) {
                Some(c) => c,
                None => return fail(NO_MEMORY, st),
            };
            exp = ideal;
        }
    } else if out.last_digit() % 5 == 0 {
        out = out.next();
    }
    finish(Dec::new(false, out, exp), &p.with(p.prec, R_HALF_EVEN), st)
}

fn finish_root(x: u128, exact: bool, ideal: i64, shift: i64, p: &Par, st: &mut u32) -> Dec {
    let own = p.with(p.prec, R_HALF_EVEN);
    if exact {
        let (out, zeros) = Coef::Small(x).strip(shift);
        return finish(Dec::new(false, out, ideal - shift + zeros), &own, st);
    }
    finish_long(false, x, ideal - shift, &own, st)
}

// The nearest number above or below
pub fn dec_step(a: &Dec, up: bool, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a], p, st) {
        return nan;
    }
    if a.kind == INFINITE {
        if a.neg != up {
            return a.clone();
        }
        return match nines(p.prec) {
            Some(coef) => Dec::new(a.neg, coef, p.top()),
            None => fail(NO_MEMORY, st),
        };
    }
    let own = p.with(p.prec, if up { R_CEILING } else { R_FLOOR });
    let mut quiet = 0;
    let near = finish(a.clone(), &own, &mut quiet);
    if near.kind != FINITE || dec_order(&near, a) != Ordering::Equal {
        return near;
    }
    let out = dec_add(a, &Dec::new(!up, ONE, p.tiny() - 1), &own, &mut quiet);
    *st |= quiet & NO_MEMORY;
    out
}

pub fn dec_toward(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a, b], p, st) {
        return nan;
    }
    let order = dec_order(a, b);
    if order == Ordering::Equal {
        return Dec { neg: b.neg, ..a.clone() };
    }
    let out = dec_step(a, order == Ordering::Less, p, st);
    if out.kind == INFINITE {
        *st |= OVERFLOWED | ROUNDED | INEXACT;
    } else if out.adjusted() < p.emin {
        *st |= UNDERFLOWED | SUBNORMAL | ROUNDED | INEXACT;
        if out.is_zero() {
            *st |= CLAMPED;
        }
    }
    out
}

pub fn dec_logb(a: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a], p, st) {
        return nan;
    }
    if a.kind == INFINITE {
        return Dec::infinity(false);
    }
    if a.is_zero() {
        *st |= DIVIDED_BY_ZERO;
        return Dec::infinity(true);
    }
    finish(Dec::of_int(a.adjusted()), p, st)
}

pub fn dec_scaleb(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a, b], p, st) {
        return nan;
    }
    let most = 2 * (p.emax + p.prec);
    let by = match b.to_i64() {
        Some(n) if b.exp == 0 && n >= -most && n <= most => n,
        _ => return fail(INVALID, st),
    };
    if a.kind == INFINITE {
        return a.clone();
    }
    finish(Dec { exp: a.exp + by, ..a.clone() }, p, st)
}

// shift() and rotate(): moves the digits within the precision.
pub fn dec_move(a: &Dec, b: &Dec, around: bool, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a, b], p, st) {
        return nan;
    }
    let by = match b.to_i64() {
        Some(n) if b.exp == 0 && n >= -p.prec && n <= p.prec => n,
        _ => return fail(INVALID, st),
    };
    if a.kind == INFINITE {
        return a.clone();
    }
    let coef = a.coef.tail(p.prec);
    let left = |c: &Coef, n: i64| c.tail(p.prec - n).up(n);
    let out = if by >= 0 {
        let low = if around { coef.down(p.prec - by).0 } else { ZERO };
        left(&coef, by).map(|c| c.add(&low))
    } else {
        let low = coef.down(-by).0;
        if around { left(&coef, p.prec + by).map(|c| c.add(&low)) } else { Some(low) }
    };
    match out {
        Some(coef) => Dec { coef, ..a.clone() },
        None => fail(NO_MEMORY, st),
    }
}

// The digits of an operand of a logical operation, which are all 0 or 1, from the last one
fn logical_digits(d: &Dec) -> Option<Vec<u8>> {
    if d.kind != FINITE || d.neg || d.exp != 0 {
        return None;
    }
    let mut out = Vec::new();
    d.coef.write(&mut out);
    out.reverse();
    if out.iter().all(|c| *c == b'0' || *c == b'1') { Some(out) } else { None }
}

pub fn dec_logical(a: &Dec, b: &Dec, op: char, p: &Par, st: &mut u32) -> Dec {
    let (x, y) = match (logical_digits(a), logical_digits(b)) {
        (Some(x), Some(y)) => (x, y),
        _ => return fail(INVALID, st),
    };
    let mut len = if x.len() > y.len() { x.len() } else { y.len() };
    if op == '~' {
        if p.prec > MOST_DIGITS {
            return fail(NO_MEMORY, st);
        }
        len = p.prec as usize;
    }
    if len as i64 > p.prec {
        len = p.prec as usize;
    }
    let one = |x: &Vec<u8>, i: usize| i < x.len() && x[i] == b'1';
    let mut out = Vec::with_capacity(len);
    let mut i = len;
    while i > 0 {
        i -= 1;
        let (s, t) = (one(&x, i), one(&y, i));
        let bit = match op {
            '&' => s && t,
            '|' => s || t,
            '^' => s != t,
            _ => !s,
        };
        out.push(b'0' + bit as u8);
    }
    Dec::new(false, Coef::parse(&out), 0)
}

pub fn dec_class_name(a: &Dec, p: &Par) -> &'static str {
    match (a.kind, a.neg) {
        (SIGNALING, _) => "sNaN",
        (QUIET, _) => "NaN",
        (INFINITE, true) => "-Infinity",
        (INFINITE, false) => "+Infinity",
        (_, neg) => {
            if a.is_zero() {
                if neg { "-Zero" } else { "+Zero" }
            } else if a.adjusted() < p.emin {
                if neg { "-Subnormal" } else { "+Subnormal" }
            } else if neg {
                "-Normal"
            } else {
                "+Normal"
            }
        }
    }
}

// Powers

// The power as if by repeated multiplication, for a whole exponent that isn't zero. CPython rounds each
// product to a few digits more than wanted, and the last digit of the result may depend on that.
fn power_whole(a: &Dec, b: &Dec, neg: bool, p: &Par, st: &mut u32) -> Dec {
    let extra = b.coef.digits() + b.exp + 2;
    let mut own = Par { clamp: false, ..p.with(p.prec + extra, R_HALF_EVEN) };
    let mut base = a.clone();
    if b.neg {
        own.prec += 1;
        let mut more = 0;
        base = dec_div(&Dec::new(false, ONE, 0), a, &own, &mut more);
        *st |= more;
        if more & ERRORS != 0 {
            return Dec::nan();
        }
    }
    let mut more = 0;
    let gone = |d: &Dec, more: u32| d.kind != FINITE || (d.is_zero() && more & CLAMPED != 0);
    let mut out = match b.magnitude().to_i64() {
        Some(n) => {
            let mut out = base.clone();
            let mut bit = (1i64 << 62) >> (n.leading_zeros() - 1);
            while bit > 1 {
                bit >>= 1;
                out = dec_mul(&out, &out, &own, &mut more);
                if n & bit != 0 {
                    out = dec_mul(&out, &base, &own, &mut more);
                }
                if gone(&out, more) {
                    break;
                }
            }
            out
        }
        None => {
            let mut out = Dec::new(false, ONE, 0);
            let mut left = match b.coef.up(b.exp) {
                Some(n) => n,
                None => return fail(NO_MEMORY, st),
            };
            while !left.is_zero() {
                if left.last_digit() % 2 == 1 {
                    out = dec_mul(&out, &base, &own, &mut more);
                    if gone(&out, more) {
                        break;
                    }
                }
                base = dec_mul(&base, &base, &own, &mut more);
                left = left.divmod(&Coef::Small(2)).0;
            }
            out
        }
    };
    *st |= more;
    out.neg = neg;
    if out.kind == INFINITE {
        return overflow(neg, p, st);
    }
    finish(out, p, st)
}

// A power of one that keeps its zeros, or one with all digits where the exponent isn't whole
fn power_of_one(a: &Dec, b: &Dec, neg: bool, p: &Par, st: &mut u32) -> Dec {
    let mut zeros = p.prec - 1;
    if b.is_whole() {
        if b.neg {
            return Dec::new(neg, ONE, 0);
        }
        // Too many for the number to count are too many in any case, and so are more than the context can hold.
        let count = match b.to_i64() {
            Some(n) => n as i128 * -(a.exp as i128),
            None => if a.exp < 0 { i128::MAX } else { 0 },
        };
        if count > zeros as i128 || digits_of(count as u128) - 1 > p.emax {
            *st |= ROUNDED;
        } else {
            zeros = count as i64;
        }
    } else {
        *st |= INEXACT | ROUNDED;
    }
    match ONE.up(zeros) {
        Some(coef) => Dec::new(neg, coef, -zeros),
        None => fail(NO_MEMORY, st),
    }
}

// A lower bound for the exponent of the logarithm of a positive number other than one
fn log_exponent(a: &Dec) -> i64 {
    let adjusted = a.adjusted();
    let length = |n: i64| digits_of(n as u128);
    if adjusted > 0 {
        return length(adjusted) - 1;
    }
    if adjusted < -1 {
        return length(-1 - adjusted) - 1;
    }
    let one = ONE.up(-a.exp).unwrap_or(ONE);
    let off = if adjusted == 0 { a.coef.sub(&one) } else { one.sub(&a.coef) };
    a.exp + off.digits() - 1 - if adjusted == 0 { 2 } else { 1 }
}

pub fn dec_pow(a: &Dec, b: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a, b], p, st) {
        return nan;
    }
    let whole = b.is_whole();
    let neg = whole && a.neg && b.is_odd();
    if a.is_zero() {
        if b.is_zero() {
            return fail(INVALID, st);
        }
        return if b.neg { Dec::infinity(neg) } else { Dec::new(neg, ZERO, 0) };
    }
    if a.neg && (!whole || b.kind == INFINITE) {
        return fail(INVALID, st);
    }
    let one = Dec::new(false, ONE, 0);
    if b.kind == INFINITE {
        let order = size_order(a, &one);
        if order == Ordering::Equal {
            *st |= INEXACT | ROUNDED;
            return match ONE.up(p.prec - 1) {
                Some(coef) => Dec::new(neg, coef, 1 - p.prec),
                None => fail(NO_MEMORY, st),
            };
        }
        return if (order == Ordering::Greater) == b.neg { Dec::new(neg, ZERO, 0) } else { Dec::infinity(neg) };
    }
    if a.kind == INFINITE {
        return if b.is_zero() {
            Dec::new(neg, ONE, 0)
        } else if b.neg {
            Dec::new(neg, ZERO, 0)
        } else {
            Dec::infinity(neg)
        };
    }
    if b.is_zero() {
        return Dec::new(neg, ONE, 0);
    }
    if size_order(a, &one) == Ordering::Equal {
        return power_of_one(a, b, neg, p, st);
    }
    // Results that are far too large or small need no more work.
    let size = log_exponent(&a.magnitude()) + b.adjusted();
    if (a.adjusted() < 0) == b.neg {
        if size > digits_of(p.emax as u128) {
            return overflow(neg, p, st);
        }
    } else if size > digits_of(p.tiny().unsigned_abs() as u128) {
        return finish(Dec::new(neg, ONE, p.tiny() - 1), p, st);
    }
    if whole {
        return power_whole(a, b, neg, p, st);
    }
    let digits = a.coef.digits();
    let own = WIDEST.with(if digits > p.prec { digits } else { p.prec } + 23, R_HALF_EVEN);
    let mut more = 0;
    let log = dec_ln(a, &own, &mut more);
    let out = dec_exp(&dec_mul(&log, b, &own, &mut more), &own, &mut more);
    *st |= more & ERRORS | INEXACT | ROUNDED;
    if out.kind == INFINITE {
        return overflow(neg, p, st);
    }
    if out.is_zero() {
        *st |= UNDERFLOWED | SUBNORMAL | CLAMPED;
        return Dec::new(neg, ZERO, p.tiny());
    }
    if out.kind == FINITE && dec_order(&out, &one) == Ordering::Equal {
        return match ONE.up(p.prec - 1) {
            Some(coef) => finish(Dec::new(false, coef, 1 - p.prec), p, st),
            None => fail(NO_MEMORY, st),
        };
    }
    finish(out, p, st)
}

pub fn dec_pow_mod(a: &Dec, b: &Dec, m: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a, b, m], p, st) {
        return nan;
    }
    if !a.is_whole() || !b.is_whole() || !m.is_whole() || (b.neg && !b.is_zero()) || m.is_zero() || m.adjusted() >= p.prec {
        return fail(INVALID, st);
    }
    let neg = a.neg && b.is_odd();
    if a.is_zero() && b.is_zero() {
        return fail(INVALID, st);
    }
    let whole = |d: &Dec| if d.exp >= 0 { d.coef.up(d.exp) } else { Some(d.coef.down(-d.exp).0) };
    let m = match whole(m) {
        Some(m) => m,
        None => return fail(NO_MEMORY, st),
    };
    // The parts of a number are the digits and the power of ten.
    let power = |base: &Coef, n: &Coef| {
        let mut out = ONE.divmod(&m).1;
        let mut base = base.divmod(&m).1;
        let mut n = n.clone();
        while !n.is_zero() {
            if n.last_digit() % 2 == 1 {
                out = out.mul(&base).divmod(&m).1;
            }
            base = base.mul(&base).divmod(&m).1;
            n = n.divmod(&Coef::Small(2)).0;
        }
        out
    };
    let split = |d: &Dec| if d.exp >= 0 { (d.coef.clone(), d.exp) } else { (d.coef.down(-d.exp).0, 0) };
    let ((x, up), (n, zeros)) = (split(a), split(b));
    let scale = power(&Coef::Small(10), &Coef::Small(up as u128));
    let mut out = power(&x.divmod(&m).1.mul(&scale), &n);
    let mut left = zeros;
    while left > 0 && !out.is_zero() && left < MOST_DIGITS {
        out = power(&out, &Coef::Small(10));
        left -= 1;
    }
    Dec::new(neg, out, 0)
}

// Exponentials and logarithms: `settle` rounds a result once it is known well enough.

const NEAREST: u8 = R_HALF_EVEN;

fn settle(neg: bool, value: &Coef, error: &Coef, exp: i64, p: &Par, st: &mut u32) -> Option<Dec> {
    let own = p.with(p.prec, NEAREST);
    let (mut s, mut t) = (0, 0);
    let low = finish(Dec::new(neg, value.sub(error), exp), &own, &mut s);
    let high = finish(Dec::new(neg, value.add(error), exp), &own, &mut t);
    if low.kind != high.kind || low.exp != high.exp || low.coef.compare(&high.coef) != Ordering::Equal {
        return None;
    }
    *st |= s | t | INEXACT | ROUNDED;
    Some(high)
}

pub fn dec_exp(a: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(nan) = pick_nan(&[a], p, st) {
        return nan;
    }
    if a.kind == INFINITE {
        return if a.neg { Dec::new(false, ZERO, 0) } else { a.clone() };
    }
    if a.is_zero() {
        return Dec::new(false, ONE, 0);
    }
    let own = p.with(p.prec, NEAREST);
    let adjusted = a.adjusted();
    // Beyond that the result is too large or too small, or indistinguishable from one.
    if adjusted >= digits_of((p.emax - p.emin) as u128 * 3 + p.prec as u128 * 3) {
        return if a.neg { finish(Dec::new(false, ONE, p.tiny() - 1), &own, st) } else { overflow(false, &own, st) };
    }
    if size_order(a, &Dec::new(false, Coef::Small(9), -p.prec - 4)) != Ordering::Greater {
        *st |= INEXACT | ROUNDED;
        return match ONE.up(p.prec - 1) {
            Some(coef) => finish(Dec::new(false, coef, 1 - p.prec), &own, st),
            None => fail(NO_MEMORY, st),
        };
    }
    if p.prec > MOST_DIGITS / 4 {
        return fail(NO_MEMORY, st);
    }
    let mut size = (p.prec as usize + 8 + 17) / 18;
    loop {
        let (value, error, exp) = exp_fixed(&a.coef, a.exp, a.neg, size);
        if let Some(out) = settle(false, &value, &error, exp, p, st) {
            return out;
        }
        size += 1 + size / 2;
    }
}

// Whether a logarithm needs no work, and its value then
fn log_special(a: &Dec, p: &Par, st: &mut u32) -> Option<Dec> {
    if let Some(nan) = pick_nan(&[a], p, st) {
        return Some(nan);
    }
    if a.is_zero() {
        return Some(Dec::infinity(true));
    }
    if a.neg {
        return Some(fail(INVALID, st));
    }
    if a.kind == INFINITE {
        return Some(a.clone());
    }
    if p.prec > MOST_DIGITS / 4 || a.coef.digits() > MOST_DIGITS / 4 {
        return Some(fail(NO_MEMORY, st));
    }
    None
}

fn log(a: &Dec, tens: bool, p: &Par, st: &mut u32) -> Dec {
    let mut size = (p.prec + 8 + 17) as usize / 18;
    loop {
        let (neg, value, error, exp) = log_fixed(&a.coef, a.exp, tens, size);
        if value.compare(&error) == Ordering::Greater {
            if let Some(out) = settle(neg, &value, &error, exp, p, st) {
                return out;
            }
        }
        size += 1 + size / 2;
    }
}

pub fn dec_ln(a: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(out) = log_special(a, p, st) {
        return out;
    }
    if dec_order(a, &Dec::new(false, ONE, 0)) == Ordering::Equal {
        return Dec::new(false, ZERO, 0);
    }
    log(a, false, p, st)
}

pub fn dec_log10(a: &Dec, p: &Par, st: &mut u32) -> Dec {
    if let Some(out) = log_special(a, p, st) {
        return out;
    }
    if a.coef.is_power_of_ten() {
        return finish(Dec::of_int(a.adjusted()), &p.with(p.prec, NEAREST), st);
    }
    log(a, true, p, st)
}

// Text

pub fn dec_text(d: &Dec, engineering: bool, capitals: bool) -> Str {
    let mut out = Builder::new();
    if d.neg {
        out.add(b"-");
    }
    if d.kind != FINITE {
        out.add(match d.kind {
            INFINITE => b"Infinity",
            QUIET => b"NaN",
            _ => b"sNaN",
        });
        if !d.coef.is_zero() {
            d.coef.with_digits(|digits| out.add(digits));
        }
        return out.end();
    }
    d.coef.with_digits(|digits| {
        let len = digits.len() as i64;
        let left = d.exp + len;
        let point = if d.exp <= 0 && left > -6 {
            left
        } else if !engineering {
            1
        } else if d.coef.is_zero() {
            (left + 1).rem_euclid(3) - 1
        } else {
            (left - 1).rem_euclid(3) + 1
        };
        if point <= 0 {
            out.add(b"0.");
            out.fill('0', (-point) as usize);
            out.add(digits);
        } else if point >= len {
            out.add(digits);
            out.fill('0', (point - len) as usize);
        } else {
            out.add(&digits[..point as usize]);
            out.add(b".");
            out.add(&digits[point as usize..]);
        }
        if left != point {
            add_exponent(&mut out, if capitals { b"E" } else { b"e" }, left - point);
        }
    });
    out.end()
}

pub fn add_exponent(out: &mut Builder, letter: &[u8], exp: i64) {
    out.add(letter);
    if exp >= 0 {
        out.add(b"+");
    }
    out.add(int_text(exp).as_bytes());
}

// Reads a number, which isn't rounded yet. `None` means that the text isn't one.
pub fn dec_parse(text: &[u8]) -> Option<Dec> {
    let mut i = 0;
    let mut neg = false;
    if i < text.len() && (text[i] == b'-' || text[i] == b'+') {
        neg = text[i] == b'-';
        i += 1;
    }
    let from = i;
    let mut small = 0u128;
    let mut count = 0;
    let mut point = None;
    while i < text.len() {
        let c = text[i];
        if c.is_ascii_digit() {
            if count < 38 {
                small = small * 10 + (c - b'0') as u128;
            }
            count += 1;
        } else if c == b'.' && point.is_none() {
            point = Some(i);
        } else {
            break;
        }
        i += 1;
    }
    if count == 0 {
        return parse_special(&text[from..], neg);
    }
    let coef = if count <= 38 {
        Coef::Small(small)
    } else {
        let digits: Vec<u8> = text[from..i].iter().filter(|c| **c != b'.').map(|c| *c).collect();
        Coef::parse(&digits)
    };
    let mut exp = match point {
        Some(at) => -((i - at - 1) as i64),
        None => 0,
    };
    if i < text.len() {
        if text[i] != b'e' && text[i] != b'E' {
            return None;
        }
        i += 1;
        let mut down = false;
        if i < text.len() && (text[i] == b'-' || text[i] == b'+') {
            down = text[i] == b'-';
            i += 1;
        }
        if i == text.len() {
            return None;
        }
        let mut power = 0i64;
        while i < text.len() {
            if !text[i].is_ascii_digit() {
                return None;
            }
            // Larger ones are all out of range in the same way.
            if power < 400_000_000_000_000_000 {
                power = power * 10 + (text[i] - b'0') as i64;
            }
            i += 1;
        }
        exp += if down { -power } else { power };
    }
    Some(Dec::new(neg, coef, exp))
}

fn parse_special(text: &[u8], neg: bool) -> Option<Dec> {
    let lower: Vec<u8> = text.iter().map(|c| c.to_ascii_lowercase()).collect();
    if &lower[..] == b"inf" || &lower[..] == b"infinity" {
        return Some(Dec::infinity(neg));
    }
    let (kind, rest) = match (lower.strip_prefix(b"nan"), lower.strip_prefix(b"snan")) {
        (Some(rest), _) => (QUIET, rest),
        (_, Some(rest)) => (SIGNALING, rest),
        _ => return None,
    };
    if !rest.iter().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some(Dec { kind, neg, exp: 0, coef: Coef::parse(rest) })
}

// Conversions

pub fn dec_of_big(v: &Big) -> Dec {
    Dec::new(v.is_negative(), Coef::from_big(v), 0)
}

// The exact value of a float
pub fn dec_of_float(x: f64) -> Dec {
    let neg = x.to_bits() >> 63 == 1;
    if x != x {
        return Dec { neg, ..Dec::nan() };
    }
    if x - x != 0.0 {
        return Dec::infinity(neg);
    }
    if x == 0.0 {
        return Dec::new(neg, ZERO, 0);
    }
    let bits = x.to_bits();
    let power = ((bits >> 52) & 2047) as i64;
    let mut size = bits & ((1 << 52) - 1);
    let mut exp = -1074;
    if power > 0 {
        size |= 1 << 52;
        exp = power - 1075;
    }
    let zeros = size.trailing_zeros();
    size >>= zeros;
    exp += zeros as i64;
    let size = Coef::Small(size as u128);
    if exp >= 0 {
        return Dec::new(neg, size.mul(&Coef::Small(2).power(exp as u64)), 0);
    }
    Dec::new(neg, size.mul(&Coef::Small(5).power((-exp) as u64)), exp)
}

const EXACT_TENS: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16, 1e17, 1e18, 1e19, 1e20, 1e21,
    1e22,
];

// The nearest float. A NaN has none that keeps its payload.
pub fn dec_to_float(d: &Dec) -> f64 {
    if d.kind != FINITE {
        let x = if d.kind == INFINITE { f64::INFINITY } else { f64::NAN };
        return if d.neg { -x } else { x };
    }
    if let Some(x) = d.coef.to_u64() {
        if x <= 1 << 53 && d.exp >= -22 && d.exp <= 22 {
            let x = x as f64;
            let x = if d.exp < 0 { x / EXACT_TENS[-d.exp as usize] } else { x * EXACT_TENS[d.exp as usize] };
            return if d.neg { -x } else { x };
        }
    }
    match dec_text(d, false, false).as_str().parse::<f64>() {
        Ok(x) => x,
        Err(_) => 0.0,
    }
}

// int() of a finite number: what is after the point goes, or rounds.
pub fn dec_to_int(d: &Dec, round: u8) -> R<V> {
    let coef = if d.exp >= 0 {
        match d.coef.up(d.exp) {
            Some(c) => c,
            None => return Err(raise(k::MEMORY_ERROR, "")),
        }
    } else {
        round_off(&d.coef, -d.exp, d.neg, round).0
    };
    if let Some(x) = coef.to_u64() {
        if x <= i64::MAX as u64 {
            return Ok(V::Int(if d.neg { -(x as i64) } else { x as i64 }));
        }
    }
    let big = coef.to_big();
    Ok((if d.neg { big.neg() } else { big }).into_v())
}

const HASH_MODULUS: u64 = (1 << 61) - 1;
// The inverse of ten
const HASH_TENTH: u64 = 2075258708292324556;

fn hash_product(a: u64, b: u64) -> u64 {
    let x = a as u128 * b as u128;
    let sum = (x as u64 & HASH_MODULUS) + (x >> 61) as u64;
    if sum >= HASH_MODULUS { sum - HASH_MODULUS } else { sum }
}

fn hash_power(base: u64, exp: u64) -> u64 {
    let (mut out, mut base, mut exp) = (1, base, exp);
    while exp > 0 {
        if exp & 1 == 1 {
            out = hash_product(out, base);
        }
        base = hash_product(base, base);
        exp >>= 1;
    }
    out
}

// The hash of a number, which is that of an equal int or float
pub fn dec_hash(d: &Dec) -> i64 {
    if d.kind == INFINITE {
        return if d.neg { -314159 } else { 314159 };
    }
    let scale = hash_power(if d.exp > 0 { 10 } else { HASH_TENTH }, d.exp.unsigned_abs());
    let h = hash_product(d.coef.modulo(HASH_MODULUS), scale) as i64;
    let h = if d.neg { -h } else { h };
    if h == -1 { -2 } else { h }
}
