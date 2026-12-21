// Exponentials and logarithms to any precision. A number here is a vector of limbs, of which some number
// at the start come after the point.

use crate::coef::*;
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;

type Limbs = Vec<u64>;

fn times(a: &[u64], b: &[u64], size: usize) -> Limbs {
    let mut product = mul_limbs(a, b);
    if product.len() <= size {
        return Vec::new();
    }
    product.drain(..size);
    product
}

fn over(a: &[u64], b: &[u64], size: usize) -> Limbs {
    divide(&widen(a, size), b).0
}

// More limbs after the point
fn widen(a: &[u64], by: usize) -> Limbs {
    if a.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0; by];
    out.extend_from_slice(a);
    out
}

fn narrow(a: &[u64], by: usize) -> Limbs {
    if a.len() <= by { Vec::new() } else { a[by..].to_vec() }
}

fn one(size: usize) -> Limbs {
    widen(&[1], size)
}

// coef * 10^exp
fn fixed(coef: &Coef, exp: i64, size: usize) -> Limbs {
    let up = exp + size as i64 * 18;
    if up < 0 {
        return coef.down(-up).0.limbs();
    }
    shift_up(&coef.limbs(), up as usize)
}

fn difference(a: &[u64], b: &[u64]) -> (bool, Limbs) {
    if compare_limbs(a, b) == Ordering::Less { (true, sub_limbs(b, a)) } else { (false, sub_limbs(a, b)) }
}

fn add_signed(a: (bool, Limbs), b: (bool, Limbs)) -> (bool, Limbs) {
    if a.0 == b.0 {
        return (a.0, add_limbs(&a.1, &b.1));
    }
    let (less, out) = difference(&a.1, &b.1);
    (a.0 != less, out)
}

// The inverse hyperbolic tangent of 1 / n
fn artanh_part(n: u64, size: usize) -> Limbs {
    let mut term = div_one(&one(size), n).0;
    let mut sum = term.clone();
    let mut k = 3;
    while !term.is_empty() {
        divide_by(&mut term, n * n);
        add_to(&mut sum, &div_one(&term, k).0);
        k += 2;
    }
    sum
}

// The inverse hyperbolic tangent of z, where z * 10^down is what the limbs say
fn artanh(z: &Limbs, down: i64, size: usize) -> Limbs {
    let mut square = times(z, z, size);
    if down > 0 {
        square = shift_down(&square, 2 * down as usize).0;
    }
    let mut term = z.clone();
    let mut sum = z.clone();
    let mut k = 3;
    while !term.is_empty() {
        term = times(&term, &square, size);
        add_to(&mut sum, &div_one(&term, k).0);
        k += 2;
    }
    sum
}

thread_local! {
    // The logarithm of ten, with as many limbs as were wanted so far
    static LOG_TEN: Cell<Option<&'static RefCell<Limbs>>> = const { Cell::new(None) };
}

fn log_ten(size: usize) -> Limbs {
    let store = match LOG_TEN.with(|c| c.get()) {
        Some(store) => store,
        None => {
            let store: &'static RefCell<Limbs> = Box::leak(Box::new(RefCell::new(Vec::new())));
            LOG_TEN.with(|c| c.set(Some(store)));
            store
        }
    };
    let known = store.borrow().len();
    if known < size + 1 {
        let most = if size < 8 { 9 } else { size + size / 4 + 1 };
        let mut sum = Vec::new();
        for (count, n) in [(46, 31), (34, 49), (20, 161)] {
            sum = add_limbs(&sum, &mul_one(&artanh_part(n, most), count));
        }
        *store.borrow_mut() = narrow(&sum, 1);
    }
    let all = store.borrow();
    all[all.len() - size - 1..].to_vec()
}

// The exponential of a number from 0 to 3. It is off by less than 10^9 in the last limb.
fn exp_small(x: &[u64], size: usize) -> Limbs {
    let bits = (size * 60) as f64;
    let halvings = (bits.sqrt() * 0.75) as usize;
    let more = if halvings > 16 { 1 + halvings / 55 } else { 0 };
    let size = size + more;
    let mut x = widen(x, more);
    let mut left = halvings;
    while left > 0 {
        let step = if left > 60 { 60 } else { left };
        divide_by(&mut x, 1 << step);
        left -= step;
    }
    let mut sum = add_limbs(&one(size), &x);
    let mut term = x.clone();
    let mut k = 2;
    while !term.is_empty() {
        term = times(&term, &x, size);
        divide_by(&mut term, k);
        add_to(&mut sum, &term);
        k += 1;
    }
    for _ in 0..halvings {
        sum = times(&sum, &sum, size);
    }
    narrow(&sum, more)
}

// The exponential of coef * 10^exp, below 10^19: digits, by how much they may be off, and the power of
// ten that they are to be multiplied with.
pub fn exp_fixed(coef: &Coef, exp: i64, neg: bool, size: usize) -> (Coef, Coef, i64) {
    let work = size + if exp + coef.digits() > 8 { 2 } else { 1 };
    let ten = log_ten(work);
    let x = fixed(coef, exp, work);
    let (mut tens, mut rest) = (0, x);
    if compare_limbs(&rest, &ten) != Ordering::Less {
        let (q, r) = divide(&rest, &ten);
        tens = small_of(&q) as i64;
        rest = r;
    }
    if neg {
        tens = -tens - 1;
        rest = sub_limbs(&ten, &rest);
    }
    let out = narrow(&exp_small(&rest, work), work - size);
    (Coef::of_limbs(out), Coef::Small(2), tens - size as i64 * 18)
}

// The logarithm of a number from 0.3 to 3.2, of which there is also a float
fn log_small(x: &Limbs, near: f64, size: usize) -> (bool, Limbs) {
    let (neg, start) = if size <= 8 {
        let log = near.ln();
        let mut digits = Vec::new();
        push_limbs((log.abs() * 1e18) as u128, &mut digits);
        (log < 0.0, widen(&digits, size - 1))
    } else {
        let few = size / 3 + 2;
        let (neg, log) = log_small(&narrow(x, size - few), near, few);
        (neg, widen(&log, size - few))
    };
    let guess = exp_small(&start, size);
    let (a, b) = if neg { (times(x, &guess, size), one(size)) } else { (x.clone(), guess) };
    let (less, gap) = difference(&a, &b);
    let z = over(&gap, &add_limbs(&a, &b), size);
    add_signed((neg, start), (less, mul_one(&artanh(&z, 0, size), 2)))
}

// The logarithm of coef * 10^exp, a number other than 1, to base e or 10: the sign, digits, by how much
// they may be off, and their exponent.
pub fn log_fixed(coef: &Coef, exp: i64, tens: bool, size: usize) -> (bool, Coef, Coef, i64) {
    let adjusted = exp + coef.digits() - 1;
    if adjusted == 0 || adjusted == -1 {
        let unit = Coef::Small(1).up(-exp).unwrap_or(Coef::Small(1));
        let less = adjusted == -1;
        let gap = if less { unit.sub(coef) } else { coef.sub(&unit) };
        let zeros = -(exp + gap.digits());
        if zeros > 1 {
            return log_near_one(&gap, exp, zeros, less, tens, size);
        }
    }
    let first = coef.down(coef.digits() - 17).0.up(17 - coef.digits()).unwrap_or(Coef::Small(1));
    let mut near = first.to_u64().unwrap_or(1) as f64 / 1e16;
    let mut power = adjusted;
    if near > 3.16 {
        near /= 10.0;
        power += 1;
    }
    let work = size + if power.unsigned_abs() > 100_000_000 { 2 } else { 1 };
    let x = fixed(coef, exp - power, work);
    let log = log_small(&x, near, work);
    let size_of = power.unsigned_abs();
    let whole = |unit: &Limbs| (power < 0, mul_limbs(unit, &[size_of % 1_000_000_000_000_000_000, size_of / 1_000_000_000_000_000_000]));
    let (neg, out) = if tens {
        add_signed((log.0, over(&log.1, &log_ten(work), work)), whole(&one(work)))
    } else {
        add_signed(log, whole(&log_ten(work)))
    };
    (neg, Coef::of_limbs(narrow(&out, work - size)), Coef::Small(2), -(size as i64) * 18)
}

// The same for 1 + gap * 10^exp or 1 - gap * 10^exp. The digits start after the zeros that the gap has.
fn log_near_one(gap: &Coef, exp: i64, zeros: i64, less: bool, tens: bool, size: usize) -> (bool, Coef, Coef, i64) {
    let work = size + 1;
    let x = fixed(gap, exp + zeros, work);
    let two = widen(&[2], work);
    let small = shift_down(&x, zeros as usize).0;
    let sum = if less { sub_limbs(&two, &small) } else { add_limbs(&two, &small) };
    let mut out = mul_one(&artanh(&over(&x, &sum, work), zeros, work), 2);
    if tens {
        out = over(&out, &log_ten(work), work);
    }
    (less, Coef::of_limbs(narrow(&out, 1)), Coef::Small(2), -(size as i64) * 18 - zeros)
}
