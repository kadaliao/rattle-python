// The parts of the math, time and random modules that aren't written in Python.

use crate::*;
use std::cell::RefCell;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn domain(what: &str, x: f64) -> Exc {
    value_error(&format!("expected a {} input, got {}", what, float_text(x)))
}

fn finite_result(r: f64, x: f64) -> R<f64> {
    if !is_finite(r) && is_finite(x) { Err(raise(k::OVERFLOW_ERROR, "math range error")) } else { Ok(r) }
}

#[inline]
pub fn sqrt(x: f64) -> R<f64> {
    if x < 0.0 { Err(domain("nonnegative", x)) } else { Ok(x.sqrt()) }
}

pub fn exp(x: f64) -> R<f64> {
    finite_result(x.exp(), x)
}

pub fn expm1(x: f64) -> R<f64> {
    finite_result(x.exp_m1(), x)
}

pub fn log(x: f64) -> R<f64> {
    if x <= 0.0 { Err(domain("positive", x)) } else { Ok(x.ln()) }
}

pub fn log_base(x: f64, base: f64) -> R<f64> {
    float_div(log(x)?, log(base)?)
}

pub fn log2(x: f64) -> R<f64> {
    if x <= 0.0 { Err(domain("positive", x)) } else { Ok(x.log2()) }
}

pub fn log10(x: f64) -> R<f64> {
    if x <= 0.0 { Err(domain("positive", x)) } else { Ok(x.log10()) }
}

pub fn log1p(x: f64) -> R<f64> {
    if x <= -1.0 { Err(value_error(&format!("expected argument value > -1, got {}", float_text(x)))) } else { Ok(x.ln_1p()) }
}

// sin(), cos() and tan() have no value at infinity.
#[inline]
fn angle(x: f64) -> R<f64> {
    if !is_finite(x) && x == x { Err(domain("finite", x)) } else { Ok(x) }
}

#[inline]
pub fn sin(x: f64) -> R<f64> {
    Ok(angle(x)?.sin())
}

#[inline]
pub fn cos(x: f64) -> R<f64> {
    Ok(angle(x)?.cos())
}

pub fn tan(x: f64) -> R<f64> {
    Ok(angle(x)?.tan())
}

fn within_one(x: f64) -> R<f64> {
    if x > 1.0 || x < -1.0 {
        return Err(value_error(&format!("expected a number in range from -1 up to 1, got {}", float_text(x))));
    }
    Ok(x)
}

pub fn asin(x: f64) -> R<f64> {
    Ok(within_one(x)?.asin())
}

pub fn acos(x: f64) -> R<f64> {
    Ok(within_one(x)?.acos())
}

pub fn atan(x: f64) -> R<f64> {
    Ok(x.atan())
}

pub fn atan2(y: f64, x: f64) -> R<f64> {
    Ok(y.atan2(x))
}

pub fn sinh(x: f64) -> R<f64> {
    finite_result(x.sinh(), x)
}

pub fn cosh(x: f64) -> R<f64> {
    finite_result(x.cosh(), x)
}

pub fn tanh(x: f64) -> R<f64> {
    Ok(x.tanh())
}

pub fn asinh(x: f64) -> R<f64> {
    Ok(x.asinh())
}

pub fn acosh(x: f64) -> R<f64> {
    if x < 1.0 { Err(value_error(&format!("expected argument value not less than 1, got {}", float_text(x)))) } else { Ok(x.acosh()) }
}

pub fn atanh(x: f64) -> R<f64> {
    if x >= 1.0 || x <= -1.0 {
        return Err(value_error(&format!("expected a number between -1 and 1, got {}", float_text(x))));
    }
    Ok(x.atanh())
}

pub fn hypot(x: f64, y: f64) -> f64 {
    x.hypot(y)
}

pub fn cbrt(x: f64) -> R<f64> {
    Ok(x.cbrt())
}

pub fn fabs(x: f64) -> R<f64> {
    Ok(x.abs())
}

pub fn degrees(x: f64) -> R<f64> {
    Ok(x * (180.0 / std::f64::consts::PI))
}

pub fn radians(x: f64) -> R<f64> {
    Ok(x * (std::f64::consts::PI / 180.0))
}

pub fn fmod(x: f64, y: f64) -> R<f64> {
    if (y == 0.0 && x == x) || (!is_finite(x) && x == x) {
        return Err(value_error("math domain error"));
    }
    Ok(x % y)
}

pub fn copysign(x: f64, y: f64) -> R<f64> {
    Ok(x.copysign(y))
}

// math.pow(), which always works on floats
pub fn pow(x: f64, y: f64) -> R<f64> {
    if x == 1.0 || y == 0.0 {
        return Ok(1.0);
    }
    if (x < 0.0 && is_finite(x) && is_finite(y) && y != y.floor()) || (x == 0.0 && y < 0.0 && is_finite(y)) {
        return Err(value_error("math domain error"));
    }
    let r = x.powf(y);
    if !is_finite(r) && is_finite(x) && is_finite(y) { Err(raise(k::OVERFLOW_ERROR, "math range error")) } else { Ok(r) }
}

pub fn ldexp(x: f64, e: i64) -> R<f64> {
    if x == 0.0 || !is_finite(x) {
        return Ok(x);
    }
    let (m, own) = frexp(x);
    let e = own + if e > 5000 { 5000 } else if e < -5000 { -5000 } else { e };
    if e > 1024 {
        return Err(raise(k::OVERFLOW_ERROR, "math range error"));
    }
    if e < -1021 {
        return Ok(m * power_of_two(-1021) * power_of_two(e + 1021));
    }
    Ok(m * 2.0 * power_of_two(e - 1))
}

pub fn isclose(a: f64, b: f64, rel: f64, abs: f64) -> R<bool> {
    if rel < 0.0 || abs < 0.0 {
        return Err(value_error("tolerances must be non-negative"));
    }
    if a == b {
        return Ok(true);
    }
    if !is_finite(a) || !is_finite(b) {
        return Ok(false);
    }
    let diff = (b - a).abs();
    Ok(diff <= (rel * b).abs() || diff <= (rel * a).abs() || diff <= abs)
}

pub fn isqrt(x: i64) -> R<i64> {
    if x < 0 {
        return Err(value_error("isqrt() argument must be nonnegative"));
    }
    let mut r = (x as f64).sqrt() as i64;
    while r as i128 * r as i128 > x as i128 {
        r -= 1;
    }
    while (r + 1) as i128 * (r + 1) as i128 <= x as i128 {
        r += 1;
    }
    Ok(r)
}

// fsum(): Shewchuk's exact sum
pub fn fsum<I: Steps<Item = f64>>(items: I) -> R<f64> {
    let mut items = items;
    let mut partials: Vec<f64> = Vec::new();
    let mut special = 0.0;
    while let Some(x) = items.step()? {
        if !is_finite(x) {
            special += x;
            continue;
        }
        let mut x = x;
        let mut n = 0;
        let mut i = 0;
        while i < partials.len() {
            let mut y = partials[i];
            if x.abs() < y.abs() {
                (x, y) = (y, x);
            }
            let hi = x + y;
            let lo = y - (hi - x);
            if lo != 0.0 {
                partials[n] = lo;
                n += 1;
            }
            x = hi;
            i += 1;
        }
        if !is_finite(x) {
            return Err(raise(k::OVERFLOW_ERROR, "intermediate overflow in fsum"));
        }
        partials.truncate(n);
        partials.push(x);
    }
    if special != 0.0 {
        return Ok(special);
    }
    let mut n = partials.len();
    let mut hi = 0.0;
    let mut lo = 0.0;
    if n > 0 {
        n -= 1;
        hi = partials[n];
        while n > 0 {
            let x = hi;
            n -= 1;
            let y = partials[n];
            hi = x + y;
            lo = y - (hi - x);
            if lo != 0.0 {
                break;
            }
        }
        if n > 0 && ((lo < 0.0 && partials[n - 1] < 0.0) || (lo > 0.0 && partials[n - 1] > 0.0)) {
            let y = lo * 2.0;
            let x = hi + y;
            if y == x - hi {
                hi = x;
            }
        }
    }
    Ok(hi)
}

const LANCZOS_G: f64 = 6.024680040776729583740234375;
const LANCZOS_NUM: [f64; 13] = [
    23531376880.410759688572007674451636754734846804940, 42919803642.649098768957899047001988850926355848959,
    35711959237.355668049440185451547166705960488635843, 17921034426.037209699919755754458931112671403265390,
    6039542586.3520280050642916443072979210699388420708, 1439720407.3117216736632230727949123939715485786372,
    248874557.86205415651146038641322942321632125127801, 31426415.585400194380614231628318205362874684987640,
    2876370.6289353724412254090516208496135991145378768, 186056.26539522349504029498971604569928220784236328,
    8071.6720023658162106380029022722506138218516325024, 210.82427775157934587250973392071336271166969580291,
    2.5066282746310002701649081771338373386264310793408,
];
const LANCZOS_DEN: [f64; 13] = [
    0.0, 39916800.0, 120543840.0, 150917976.0, 105258076.0, 45995730.0, 13339535.0, 2637558.0, 357423.0, 32670.0, 1925.0,
    66.0, 1.0,
];

fn lanczos_sum(x: f64) -> f64 {
    let (mut num, mut den) = (0.0, 0.0);
    if x < 5.0 {
        let mut i = 13;
        while i > 0 {
            i -= 1;
            num = num * x + LANCZOS_NUM[i];
            den = den * x + LANCZOS_DEN[i];
        }
    } else {
        let mut i = 0;
        while i < 13 {
            num = num / x + LANCZOS_NUM[i];
            den = den / x + LANCZOS_DEN[i];
            i += 1;
        }
    }
    num / den
}

pub fn gamma(x: f64) -> R<f64> {
    if !is_finite(x) {
        return if x != x || x > 0.0 { Ok(x) } else { Err(value_error("math domain error")) };
    }
    if x == 0.0 || (x < 0.0 && x == x.floor()) {
        return Err(value_error("math domain error"));
    }
    if x == x.floor() && x <= 23.0 {
        let mut out = 1.0;
        let mut i = 2.0;
        while i < x {
            out *= i;
            i += 1.0;
        }
        return Ok(out);
    }
    let size = x.abs();
    if size > 200.0 {
        return if x < 0.0 { Ok(0.0) } else { Err(raise(k::OVERFLOW_ERROR, "math range error")) };
    }
    let y = size + LANCZOS_G - 0.5;
    let pi = std::f64::consts::PI;
    let r = if x < 0.0 {
        -pi / (size * (pi * (size % 2.0)).sin()) * y.exp() / lanczos_sum(size) / y.powf(size - 0.5)
    } else {
        lanczos_sum(size) / y.exp() * y.powf(size - 0.5)
    };
    finite_result(r, x)
}

pub fn lgamma(x: f64) -> R<f64> {
    if !is_finite(x) {
        return Ok(if x != x { x } else { f64::INFINITY });
    }
    if x <= 0.0 && x == x.floor() {
        return Err(value_error("math domain error"));
    }
    if x == 1.0 || x == 2.0 {
        return Ok(0.0);
    }
    let size = x.abs();
    if size < 1e-20 {
        return Ok(-size.ln());
    }
    let r = lanczos_sum(size).ln() - LANCZOS_G + (size - 0.5) * ((size + LANCZOS_G - 0.5).ln() - 1.0);
    if x < 0.0 {
        let pi = std::f64::consts::PI;
        return Ok(pi.ln() - (size * (pi * (size % 1.0)).sin().abs()).ln() - r);
    }
    finite_result(r, x)
}

pub fn erf(x: f64) -> R<f64> {
    if x != x {
        return Ok(x);
    }
    let size = x.abs();
    if size < 1.5 {
        // The series that CPython used
        let xx = x * x;
        let mut acc = 0.0;
        let mut fk = 25.0 + 0.5;
        let mut i = 0;
        while i < 25 {
            acc = 2.0 + xx * acc / fk;
            fk -= 1.0;
            i += 1;
        }
        return Ok(acc * x * (-xx).exp() / 1.772453850905516027298167483341145182798);
    }
    let c = erfc_far(size);
    Ok(if x > 0.0 { 1.0 - c } else { c - 1.0 })
}

pub fn erfc(x: f64) -> R<f64> {
    if x != x {
        return Ok(x);
    }
    let size = x.abs();
    if size < 1.5 {
        return Ok(1.0 - erf(x)?);
    }
    let c = erfc_far(size);
    Ok(if x > 0.0 { c } else { 2.0 - c })
}

fn erfc_far(x: f64) -> f64 {
    if x >= 30.0 {
        return 0.0;
    }
    let xx = x * x;
    let (mut a, mut da) = (0.0, 0.5);
    let (mut p, mut p1) = (1.0, 0.0);
    let (mut q, mut q1) = (da + xx, 1.0);
    let mut i = 0;
    while i < 50 {
        a += da;
        da += 2.0;
        let b = da + xx;
        (p, p1) = (b * p - a * p1, p);
        (q, q1) = (b * q - a * q1, q);
        i += 1;
    }
    p / q * x * (-xx).exp() / 1.772453850905516027298167483341145182798
}

// Time

pub fn now() -> f64 {
    now_ns() as f64 / 1e9
}

pub fn now_ns() -> i64 {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64 * 1_000_000_000 + d.subsec_nanos() as i64,
        Err(_) => 0,
    }
}

pub fn sleep(seconds: f64) -> R<()> {
    if seconds < 0.0 {
        return Err(value_error("sleep length must be non-negative"));
    }
    flush_output();
    std::thread::sleep(Duration::from_nanos((seconds * 1e9) as u64));
    Ok(())
}

// Random numbers: the Mersenne Twister, seeded as CPython does, so that programs get the same ones

struct Twister {
    state: Vec<u32>,
    at: usize,
}

thread_local! {
    static TWISTERS: RefCell<Vec<Twister>> = const { RefCell::new(Vec::new()) };
}

const N: usize = 624;

impl Twister {
    fn new(key: &Vec<u32>) -> Twister {
        let mut mt = vec![0u32; N];
        mt[0] = 19650218;
        let mut i = 1;
        while i < N {
            mt[i] = 1812433253u32.wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_add(i as u32);
            i += 1;
        }
        let (mut i, mut j) = (1, 0);
        let mut left = if N > key.len() { N } else { key.len() };
        while left > 0 {
            mt[i] = (mt[i] ^ (mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1664525)).wrapping_add(key[j]).wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= N {
                mt[0] = mt[N - 1];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
            left -= 1;
        }
        left = N - 1;
        while left > 0 {
            mt[i] = (mt[i] ^ (mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1566083941)).wrapping_sub(i as u32);
            i += 1;
            if i >= N {
                mt[0] = mt[N - 1];
                i = 1;
            }
            left -= 1;
        }
        mt[0] = 0x80000000;
        Twister { state: mt, at: N }
    }

    fn next(&mut self) -> u32 {
        if self.at >= N {
            let mt = &mut self.state;
            let mut i = 0;
            while i < N {
                let y = (mt[i] & 0x80000000) | (mt[(i + 1) % N] & 0x7fffffff);
                mt[i] = mt[(i + 397) % N] ^ (y >> 1) ^ (if y & 1 == 1 { 0x9908b0df } else { 0 });
                i += 1;
            }
            self.at = 0;
        }
        let mut y = self.state[self.at];
        self.at += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c5680;
        y ^= (y << 15) & 0xefc60000;
        y ^ (y >> 18)
    }
}

fn with_twister<T>(which: i64, f: fn(&mut Twister, i64) -> T, arg: i64) -> R<T> {
    TWISTERS.with(|all| match all.borrow_mut().get_mut(which as usize) {
        Some(t) => Ok(f(t, arg)),
        None => Err(value_error("no such random number generator")),
    })
}

// Whether the int needs more than 64 bits
pub fn is_big(v: &V) -> R<bool> {
    Ok(matches!(v, V::Big(_)))
}

// Whether something isn't an int yet, so that its __index__ has to give one
pub fn needs_index(v: &V) -> R<bool> {
    Ok(!matches!(v, V::Int(_) | V::Big(_)))
}

// Makes a generator and returns its number.
pub fn random_new() -> R<i64> {
    TWISTERS.with(|all| {
        all.borrow_mut().push(Twister::new(&vec![5489]));
        Ok(all.borrow().len() as i64 - 1)
    })
}

pub fn random_seed(which: i64, seed: &V) -> R<()> {
    let big = match seed {
        V::None => Big::from_i64(now_ns()),
        _ => big_of(seed)?,
    };
    let bytes = (if big.is_negative() { big.neg() } else { big }).bytes(4096);
    let mut key = Vec::new();
    for part in bytes.chunks(4) {
        key.push(part[0] as u32 | (part[1] as u32) << 8 | (part[2] as u32) << 16 | (part[3] as u32) << 24);
    }
    while key.len() > 1 && key[key.len() - 1] == 0 {
        key.pop();
    }
    TWISTERS.with(|all| match all.borrow_mut().get_mut(which as usize) {
        Some(t) => {
            *t = Twister::new(&key);
            Ok(())
        }
        None => Err(value_error("no such random number generator")),
    })
}

pub fn random_float(which: i64) -> R<f64> {
    with_twister(which, |t, _| {
        let a = t.next() >> 5;
        let b = t.next() >> 6;
        (a as f64 * 67108864.0 + b as f64) * (1.0 / 9007199254740992.0)
    }, 0)
}

// Up to 63 random bits
pub fn random_bits(which: i64, bits: i64) -> R<i64> {
    if bits < 0 || bits > 63 {
        return Err(value_error("number of bits must be from 0 to 63"));
    }
    if bits == 0 {
        return Ok(0);
    }
    with_twister(which, |t, bits| {
        if bits <= 32 {
            return (t.next() >> (32 - bits)) as i64;
        }
        let low = t.next() as i64;
        low | ((t.next() >> (64 - bits)) as i64) << 32
    }, bits)
}

// Any number of random bits, as bytes with the lowest first
pub fn random_bytes(which: i64, bits: i64) -> R<V> {
    if bits < 0 {
        return Err(value_error("number of bits must be non-negative"));
    }
    let mut out = Vec::new();
    let mut left = bits;
    while left > 0 {
        let word = with_twister(which, |t, bits| (if bits < 32 { t.next() >> (32 - bits) } else { t.next() }) as i64, left)?;
        let mut word = word as u32;
        let mut n = 0;
        while n < 32 && n < left {
            out.push((word & 255) as u8);
            word >>= 8;
            n += 8;
        }
        left -= 32;
    }
    Ok(V::Bytes(std::rc::Rc::new(out)))
}

// The state of a generator, as a list of numbers with the place last
pub fn random_state(which: i64) -> R<List<i64>> {
    TWISTERS.with(|all| match all.borrow().get(which as usize) {
        Some(t) => {
            let mut out: Vec<i64> = t.state.iter().map(|x| *x as i64).collect();
            out.push(t.at as i64);
            Ok(List::of(out))
        }
        None => Err(value_error("no such random number generator")),
    })
}

pub fn random_restore(which: i64, state: &List<i64>) -> R<()> {
    let items = state.0.borrow();
    if items.len() != N + 1 {
        return Err(value_error("state vector is the wrong size"));
    }
    TWISTERS.with(|all| match all.borrow_mut().get_mut(which as usize) {
        Some(t) => {
            t.state = items[..N].iter().map(|x| *x as u32).collect();
            t.at = items[N] as usize;
            Ok(())
        }
        None => Err(value_error("no such random number generator")),
    })
}
