// Exact sums for the module `statistics`

use crate::*;

// Digits in base 2^32 of an exact sum of floats, or of their squares. The first one stands for 2^LOWEST.
struct Exact {
    digits: Vec<i64>,
    lowest: i64,
    // How many numbers the digits have taken in since the last time that they were made small
    taken: u32,
}

const FLOATS: i64 = -1074;
const SQUARES: i64 = 2 * FLOATS;

impl Exact {
    fn new(lowest: i64) -> Exact {
        Exact { digits: Vec::new(), lowest, taken: 0 }
    }

    // Adds size * 2^exp.
    #[inline]
    fn add(&mut self, size: u64, exp: i64, negative: bool) {
        if self.digits.is_empty() {
            // From 2^-1074 to 2^1024, or twice as far for squares, and some room above
            self.digits = vec![0; -self.lowest as usize / 16 + 4];
        }
        let place = (exp - self.lowest) as usize;
        let (at, off) = (place / 32, place % 32);
        let sign = if negative { -1 } else { 1 };
        if let [a, b, c] = &mut self.digits[at..at + 3] {
            *a += sign * (size << off) as u32 as i64;
            *b += sign * (size >> (32 - off)) as u32 as i64;
            *c += sign * (size >> 32 >> (32 - off)) as i64;
        }
        self.taken += 1;
        if self.taken == 1 << 29 {
            self.carry();
        }
    }

    // Afterwards each digit but the last one is from 0 to 2^32 - 1.
    fn carry(&mut self) {
        let mut carry = 0i64;
        let last = self.digits.len() - 1;
        for (i, d) in self.digits.iter_mut().enumerate() {
            let sum = *d + carry;
            *d = if i == last { sum } else { sum & 0xffff_ffff };
            carry = sum >> 32;
        }
        self.taken = 0;
    }

    fn value(mut self) -> Frac {
        let (first, last) = match (self.digits.iter().position(|d| *d != 0), self.digits.iter().rposition(|d| *d != 0)) {
            (Some(first), Some(last)) => (first, last),
            _ => return Frac::of_int(0),
        };
        self.digits.truncate(last + 3);
        self.digits.drain(..first);
        self.carry();
        let negative = self.digits.last().is_some_and(|d| *d < 0);
        if negative {
            for d in self.digits.iter_mut() {
                *d = -*d;
            }
            self.carry();
        }
        let digits: Vec<u32> = self.digits.iter().map(|d| *d as u32).collect();
        Frac::scaled(Big::from_digits(negative, digits), self.lowest + 32 * first as i64)
    }
}

// The size of a finite float as size * 2^exp
#[inline]
fn parts(x: f64) -> (u64, i64) {
    let bits = x.to_bits();
    let (field, part) = ((bits >> 52 & 0x7ff) as i64, bits & ((1 << 52) - 1));
    if field == 0 { (part, FLOATS) } else { (part | 1 << 52, field - 1075) }
}

// What a sum is made of: exact parts of all kinds, and the infinities and NaNs
struct Sums {
    squares: bool,
    ints: (i128, i128),
    floats: Exact,
    float_squares: Exact,
    others: (Frac, Frac),
    special: V,
    kinds: Vec<Class>,
    count: i64,
}

impl Sums {
    #[inline]
    fn add_float(&mut self, x: f64) -> R<()> {
        if x - x != 0.0 {
            return self.add_special(&V::Float(x));
        }
        let (size, exp) = parts(x);
        self.floats.add(size, exp, x < 0.0);
        if self.squares {
            let square = size as u128 * size as u128;
            self.float_squares.add(square as u64, 2 * exp, false);
            self.float_squares.add((square >> 64) as u64, 2 * exp + 64, false);
        }
        Ok(())
    }

    // Says whether there was room for it.
    #[inline]
    fn add_int(&mut self, x: i64) -> bool {
        let square = if self.squares { x as i128 * x as i128 } else { 0 };
        match (self.ints.0.checked_add(x as i128), self.ints.1.checked_add(square)) {
            (Some(sum), Some(squares)) => {
                self.ints = (sum, squares);
                true
            }
            _ => false,
        }
    }

    fn add_exact(&mut self, x: &Frac) -> R<()> {
        self.others.0 = self.others.0.plus(x)?;
        if self.squares {
            self.others.1 = self.others.1.plus(&x.times(x)?)?;
        }
        Ok(())
    }

    fn add_special(&mut self, x: &V) -> R<()> {
        self.special = if let V::None = self.special { x.clone() } else { add_v(&self.special, x)? };
        Ok(())
    }

    fn add_kind(&mut self, class: Class) {
        if !self.kinds.iter().any(|k| k.same(&class)) {
            self.kinds.push(class);
        }
    }

    fn add_other(&mut self, x: &V) -> R<()> {
        self.add_kind(class_of(x));
        match plain(x) {
            V::Float(f) => self.add_float(f),
            V::Bool(b) => self.add_exact(&Frac::of_int(b as i64)),
            V::Int(i) if self.add_int(i) => Ok(()),
            other => {
                if let V::Obj(o) = &other {
                    if o.decimal().is_some_and(|d| d.kind != FINITE) {
                        return self.add_special(&other);
                    }
                }
                match Frac::of(&other)? {
                    Some(f) => self.add_exact(&f),
                    None => Err(type_error(&format!("can't convert type '{}' to numerator/denominator", class_of(x).name().as_str()))),
                }
            }
        }
    }
}

// The type of a result, which has to do for two types of numbers
fn common(a: Class, b: Class) -> R<Class> {
    let is = |c: &Class, id: u32| c.is_a(&builtin_class(id));
    let fraction = |c: &Class| matches!(fraction_class(), V::Class(f) if c.is_a(&f));
    if a.same(&b) || b.id() == k::INT || b.id() == k::BOOL {
        return Ok(a);
    }
    if a.id() == k::INT || b.is_a(&a) || (!a.is_a(&b) && is(&a, k::INT)) || (fraction(&a) && is(&b, k::FLOAT)) {
        return Ok(b);
    }
    if a.is_a(&b) || is(&b, k::INT) || (is(&a, k::FLOAT) && fraction(&b)) {
        return Ok(a);
    }
    Err(type_error(&format!("don't know how to coerce {} and {}", a.name().as_str(), b.name().as_str())))
}

// The type that a result should have, the sum, the sum of the squares and the number of the items.
// The sums are fractions, unless there are infinities or NaNs.
pub fn stat_sums(data: &V, squares: bool) -> R<V> {
    let nothing = Frac::of_int(0);
    let mut s = Sums {
        squares, ints: (0, 0), floats: Exact::new(FLOATS), float_squares: Exact::new(if squares { SQUARES } else { FLOATS }),
        others: (nothing.clone(), nothing), special: V::None, kinds: vec![builtin_class(k::INT)], count: 0,
    };
    let mut done = 0;
    let mut any = false;
    if let V::List(l) = data {
        let items = l.0.borrow();
        while let Some(x) = items.get(done) {
            match x {
                V::Float(x) if x - x == 0.0 => {
                    any = true;
                    s.add_float(*x)?;
                }
                V::Int(x) if s.add_int(*x) => {}
                _ => break,
            }
            done += 1;
        }
    }
    if any {
        s.add_kind(builtin_class(k::FLOAT));
    }
    let all = match data {
        V::List(l) if l.len() == done as i64 => Vec::new(),
        _ => collect(data)?,
    };
    for x in all.iter().skip(done) {
        s.add_other(x)?;
    }
    s.count = done.max(all.len()) as i64;
    let mut kind = builtin_class(k::INT);
    for other in s.kinds.iter().skip(1) {
        kind = common(kind, other.clone())?;
    }
    let (total, total_squares) = if let V::None = s.special {
        let total = s.others.0.plus(&Frac::of_wide(s.ints.0))?.plus(&s.floats.value())?;
        let squares = s.others.1.plus(&Frac::of_wide(s.ints.1))?.plus(&s.float_squares.value())?;
        (total.give(), squares.give())
    } else {
        (s.special.clone(), s.special)
    };
    Ok(tuple(vec![V::Class(kind), total, total_squares, V::Int(s.count)]))
}

// The square root of a fraction, rounded correctly
pub fn stat_root(v: &V) -> R<f64> {
    let (top, bottom) = match Frac::of(v)? {
        Some(f) => f.bigs()?,
        None => return Err(type_error("a fraction is necessary")),
    };
    if top.is_zero() {
        return Ok(0.0);
    }
    if top.is_negative() {
        return Err(value_error("math domain error"));
    }
    // An int with more digits than a float has, whose last one says whether something was cut off
    let shift = (top.bit_length() as i64 - bottom.bit_length() as i64 - 109).div_euclid(2);
    let far = 2 * shift.unsigned_abs() as usize;
    let (top, bottom) = if shift >= 0 { (top, bottom.shl(far)) } else { (top.shl(far), bottom) };
    let (whole, rest) = top.divmod(&bottom);
    let mut root = whole.isqrt();
    if !rest.is_zero() || root.mul(&root) != whole {
        root = root.bits(&Big::from_i64(1), '|');
    }
    let one = Big::from_i64(1);
    if shift >= 0 { big_truediv(&root.shl(far / 2), &one) } else { big_truediv(&root, &one.shl(far / 2)) }
}

// The sum of the products of two lists, as math.sumprod() has it: floats with three times their digits, and all
// others with their own operators
pub fn stat_products(a: &V, b: &V) -> R<V> {
    let (a, b) = (collect(a)?, collect(b)?);
    if a.len() != b.len() {
        return Err(value_error("Inputs are not the same length"));
    }
    let mut total = V::Int(0);
    let (mut high, mut low, mut tiny) = (0.0f64, 0.0f64, 0.0f64);
    let (mut ints, mut only_ints, mut floats, mut any) = (0i64, true, true, false);
    let two_sum = |a: f64, b: f64| {
        let x = a + b;
        let z = x - a;
        (x, (a - (x - z)) + (b - z))
    };
    for (x, y) in a.iter().zip(b.iter()) {
        if only_ints {
            if let (V::Int(x), V::Int(y)) = (x, y) {
                if let Some(sum) = x.checked_mul(*y).and_then(|product| ints.checked_add(product)) {
                    ints = sum;
                    continue;
                }
            }
            only_ints = false;
            total = V::Int(ints);
        }
        if floats {
            let pair = match (x, y) {
                (V::Float(x), V::Float(y)) => Some((*x, *y)),
                (V::Float(x), V::Int(y)) => Some((*x, *y as f64)),
                (V::Int(x), V::Float(y)) => Some((*x as f64, *y)),
                (V::Float(x), V::Bool(y)) => Some((*x, *y as i64 as f64)),
                (V::Bool(x), V::Float(y)) => Some((*x as i64 as f64, *y)),
                _ => None,
            };
            if let Some((x, y)) = pair {
                let product = x * y;
                let more = x.mul_add(y, -product);
                let (sum, a) = two_sum(high, product);
                let (r, b) = two_sum(low, more);
                let (r, c) = two_sum(r, a);
                if sum - sum == 0.0 {
                    (high, low, tiny) = (sum, r, tiny + b + c);
                    any = true;
                    continue;
                }
            }
            floats = false;
            if any {
                total = add_v(&total, &V::Float(three_to_one(high, low, tiny)))?;
            }
        }
        total = add_v(&total, &mul_v(x, y)?)?;
    }
    if only_ints {
        return Ok(V::Int(ints));
    }
    if floats && any { add_v(&total, &V::Float(three_to_one(high, low, tiny))) } else { Ok(total) }
}

fn three_to_one(high: f64, low: f64, tiny: f64) -> f64 {
    let sum = low + high;
    let z = sum - low;
    let rest = (low - (sum - z)) + (high - z);
    tiny + rest + sum
}

// A polynomial, from the highest power on. As in the C of CPython, each step rounds only once.
fn polynomial(factors: &[f64; 8], r: f64) -> f64 {
    factors.iter().fold(0.0, |sum, x| r.mul_add(sum, *x))
}

const MIDDLE: [[f64; 8]; 2] = [
    [2.5090809287301226727e3, 3.3430575583588128105e4, 6.7265770927008700853e4, 4.5921953931549871457e4,
     1.3731693765509461125e4, 1.9715909503065514427e3, 1.3314166789178437745e2, 3.3871328727963666080],
    [5.2264952788528545610e3, 2.8729085735721942674e4, 3.9307895800092710610e4, 2.1213794301586595867e4,
     5.3941960214247511077e3, 6.8718700749205790830e2, 4.2313330701600911252e1, 1.0],
];
const SIDE: [[f64; 8]; 2] = [
    [7.74545014278341407640e-4, 2.27238449892691845833e-2, 2.41780725177450611770e-1, 1.27045825245236838258,
     3.64784832476320460504, 5.76949722146069140550, 4.63033784615654529590, 1.42343711074968357734],
    [1.05075007164441684324e-9, 5.47593808499534494600e-4, 1.51986665636164571966e-2, 1.48103976427480074590e-1,
     6.89767334985100004550e-1, 1.67638483018380384940, 2.05319162663775882187, 1.0],
];
const EDGE: [[f64; 8]; 2] = [
    [2.01033439929228813265e-7, 2.71155556874348757815e-5, 1.24266094738807843860e-3, 2.65321895265761230930e-2,
     2.96560571828504891230e-1, 1.78482653991729133580, 5.46378491116411436990, 6.65790464350110377720],
    [2.04426310338993978564e-15, 1.42151175831644588870e-7, 1.84631831751005468180e-5, 7.86869131145613259100e-4,
     1.48753612908506148525e-2, 1.36929880922735805310e-1, 5.99832206555887937690e-1, 1.0],
];

// Where a normal distribution has reached the part p of its area. This is algorithm AS241 of Michael Wichura.
pub fn normal_inverse(p: f64, mu: f64, sigma: f64) -> f64 {
    let q = p - 0.5;
    if q.abs() <= 0.425 {
        let r = (-q).mul_add(q, 0.180625);
        return (polynomial(&MIDDLE[0], r) * q / polynomial(&MIDDLE[1], r)).mul_add(sigma, mu);
    }
    let r = (-(if q <= 0.0 { p } else { 1.0 - p }).ln()).sqrt();
    let (table, r) = if r <= 5.0 { (&SIDE, r - 1.6) } else { (&EDGE, r - 5.0) };
    let x = polynomial(&table[0], r) / polynomial(&table[1], r);
    (if q < 0.0 { -x } else { x }).mul_add(sigma, mu)
}
