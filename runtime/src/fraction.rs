// The class Fraction of the module `fractions`: two ints without a common divisor, the lower one above
// zero. What isn't here is in lib/fractions.py.

use crate::decimals::{Call, Do, call_own, check, digit_value, holds, install, method_at, new_class, whole_function};
use crate::*;
use std::cell::Cell;
use std::cmp::Ordering;
use std::rc::Rc;

#[derive(Clone)]
pub struct Frac {
    top: V,
    bottom: V,
}

struct State {
    class: Class,
    // For each name the number of the method plus one
    names: Vec<u8>,
}

thread_local! {
    static STATE: Cell<Option<&'static State>> = const { Cell::new(None) };
}

#[inline]
fn state() -> &'static State {
    match STATE.with(|s| s.get()) {
        Some(state) => state,
        None => start(),
    }
}

#[inline(never)]
fn start() -> &'static State {
    let class = new_class("Fraction", "fractions", Vec::new());
    let mut names = Vec::new();
    install(&class, &METHODS, &mut names, call_own);
    class.set_make(Rc::new(|args: &[V], kw: &[Kw]| Ok(new_fraction(args, kw)?.give())));
    class.set(n::__new__, V::Static(Rc::new(whole_function("__new__", |c| made_for(&c.all[0], new_fraction(&c.all[1..], c.kw)?)))));
    let fields: [(&str, fn(Frac) -> V); 6] = [
        ("numerator", |f| f.top), ("denominator", |f| f.bottom), ("_numerator", |f| f.top), ("_denominator", |f| f.bottom),
        ("real", |f| f.give()), ("imag", |_| V::Int(0)),
    ];
    for (name, get) in fields {
        let get = native(name, Rc::new(move |args: &[V], _kw: &[Kw]| Ok(get(operand(&args[0])?))));
        class.set(intern(name), property(&get, &V::None, &V::None));
    }
    for name in ["from_float", "from_decimal", "from_number"] {
        class.set(intern(name), V::ClassMethod(Rc::new(whole_function(name, |c| from_number(c)))));
    }
    let state: &'static State = Box::leak(Box::new(State { class, names }));
    STATE.with(|s| s.set(Some(state)));
    state
}

pub fn fraction_class() -> V {
    V::Class(state().class.clone())
}

impl Object for Frac {
    fn class(&self) -> Class {
        state().class.clone()
    }
    fn address(&self) -> usize {
        address(self)
    }
    fn get(&self, name: u32) -> R<Option<V>> {
        Ok(match name {
            n::numerator => Some(self.top.clone()),
            n::denominator => Some(self.bottom.clone()),
            _ => None,
        })
    }
    fn set(&self, _name: u32, _v: &V) -> R<bool> {
        Ok(false)
    }
    fn call(&self, name: u32, all: &[&V], kw: &[Kw]) -> R<Option<V>> {
        match method_at(&state().names, name) {
            Some(i) => Ok(Some(with_values(all, |all| call_own(METHODS[i].1, &Call { name: METHODS[i].0, all, kw }))?)),
            None => Ok(None),
        }
    }
    fn give(&self) {}
    fn fields(&self) -> Vec<u32> {
        Vec::new()
    }
    fn fraction(&self) -> Option<&Frac> {
        Some(self)
    }
}

const ONE: V = V::Int(1);
const NO_FRACTION: &str = "argument should be a string or a Rational instance";

impl Frac {
    // The parts have no common divisor.
    #[inline]
    fn new(top: V, bottom: V) -> Frac {
        Frac { top, bottom }
    }

    #[inline]
    pub fn give(self) -> V {
        V::Obj(Rc::new(self))
    }

    pub fn of_int(x: i64) -> Frac {
        Frac::new(V::Int(x), ONE)
    }

    pub fn of_wide(x: i128) -> Frac {
        Frac::new(whole(x), ONE)
    }

    // size * 2^exp
    pub fn scaled(size: Big, exp: i64) -> Frac {
        if exp >= 0 {
            return Frac::new(size.shl(exp as usize).into_v(), ONE);
        }
        let zeros = (size.trailing_zeros() as u64).min(exp.unsigned_abs()) as usize;
        let bottom = Big::from_i64(1).shl(exp.unsigned_abs() as usize - zeros);
        Frac::new(size.shr(zeros).into_v(), bottom.into_v())
    }

    // The exact value of a number, if it is one
    pub fn of(v: &V) -> R<Option<Frac>> {
        if let V::Float(x) = v {
            return Ok(Some(Frac::of_float(*x)?));
        }
        match rational(v)? {
            Some(f) => Ok(Some(f)),
            None => ratio_of(v),
        }
    }

    pub fn plus(&self, other: &Frac) -> R<Frac> {
        add(self, other, false)
    }

    pub fn times(&self, other: &Frac) -> R<Frac> {
        mul(self, other)
    }

    pub fn bigs(&self) -> R<(Big, Big)> {
        Ok((big_of_int(&self.top)?, big_of_int(&self.bottom)?))
    }

    fn reduced(top: V, bottom: V) -> R<Frac> {
        if let (V::Int(a), V::Int(b)) = (&top, &bottom) {
            if *b != 0 {
                let g = gcd_64(a.unsigned_abs(), b.unsigned_abs()) as i128;
                let g = if *b < 0 { -g } else { g };
                if g == 1 {
                    return Ok(Frac { top, bottom });
                }
                return Ok(Frac::new(whole(*a as i128 / g), whole(*b as i128 / g)));
            }
        }
        if !truth(&bottom)? {
            return Err(no_bottom(&top)?);
        }
        let g = gcd_v(&top, &bottom)?;
        let g = if lt(&bottom, &V::Int(0))? { neg_v(&g)? } else { g };
        Ok(Frac::new(floor(&top, &g)?, floor(&bottom, &g)?))
    }

    fn of_float(x: f64) -> R<Frac> {
        if x != x {
            return Err(value_error("cannot convert NaN to integer ratio"));
        }
        if x - x != 0.0 {
            return Err(raise(k::OVERFLOW_ERROR, "cannot convert Infinity to integer ratio"));
        }
        if x == 0.0 {
            return Ok(Frac::new(V::Int(0), ONE));
        }
        let bits = x.abs().to_bits();
        let field = (bits >> 52) as i64;
        let part = bits & ((1 << 52) - 1);
        let (size, exp) = if field == 0 { (part, -1074) } else { (part | 1 << 52, field - 1075) };
        Ok(Frac::scaled(Big::from_u64(size, x < 0.0), exp))
    }

    #[inline]
    fn ints(&self) -> Option<(i64, i64)> {
        match (&self.top, &self.bottom) {
            (V::Int(a), V::Int(b)) => Some((*a, *b)),
            _ => None,
        }
    }

    fn is_whole(&self) -> bool {
        matches!(self.bottom, V::Int(1))
    }

    fn to_f64(&self) -> R<f64> {
        if let Some((a, b)) = self.ints() {
            if a.unsigned_abs() < 1 << 53 && b < 1 << 53 {
                return Ok(a as f64 / b as f64);
            }
        }
        to_float(&binary(Op::Div, &self.top, &self.bottom)?)
    }

    fn text(&self) -> R<Str> {
        if let Some((a, b)) = self.ints() {
            let mut buffer = [0u8; 48];
            let mut at = 48;
            if b != 1 {
                at = write_before(&mut buffer, at, b.unsigned_abs()) - 1;
                buffer[at] = b'/';
            }
            at = write_before(&mut buffer, at, a.unsigned_abs());
            if a < 0 {
                at -= 1;
                buffer[at] = b'-';
            }
            return Ok(Str::new(std::str::from_utf8(&buffer[at..]).unwrap_or("")));
        }
        let top = text(&self.top)?;
        if self.is_whole() {
            return Ok(top);
        }
        let mut out = String::with_capacity(48);
        out.push_str(top.as_str());
        out.push('/');
        self.bottom.show(&mut out)?;
        Ok(Str::from(out))
    }
}

// Writes a number so that it ends before a place, and gives where it starts.
fn write_before(buffer: &mut [u8; 48], end: usize, x: u64) -> usize {
    let (mut at, mut x) = (end, x);
    loop {
        at -= 1;
        buffer[at] = b'0' + (x % 10) as u8;
        x /= 10;
        if x == 0 {
            return at;
        }
    }
}

fn no_bottom(top: &V) -> R<Exc> {
    Ok(raise(k::ZERO_DIVISION_ERROR, &format!("Fraction({}, 0)", text(top)?.as_str())))
}

#[inline]
fn whole(x: i128) -> V {
    if x == x as i64 as i128 { V::Int(x as i64) } else { Big::from_i128(x).into_v() }
}

fn floor(a: &V, b: &V) -> R<V> {
    if let V::Int(1) = b {
        return Ok(a.clone());
    }
    binary(Op::FloorDiv, a, b)
}

fn times(a: &V, b: &V) -> R<V> {
    match (a, b) {
        (_, V::Int(1)) => Ok(a.clone()),
        (V::Int(1), _) => Ok(b.clone()),
        (V::Big(x), V::Int(y)) | (V::Int(y), V::Big(x)) => Ok(x.scaled(*y).into_v()),
        _ => mul_v(a, b),
    }
}

// a / b, where b divides a and is above zero
fn part_of(a: &V, b: &V) -> R<V> {
    match (a, b) {
        (_, V::Int(1)) => Ok(a.clone()),
        (V::Big(x), V::Int(y)) => Ok(x.shrunk(*y).into_v()),
        _ => binary(Op::FloorDiv, a, b),
    }
}

fn ten_to(count: i64) -> R<V> {
    binary(Op::Pow, &V::Int(10), &V::Int(count))
}

// Arithmetic

// The divisor that the sum of two fractions still has can only come from the one of the lower parts.
fn add(a: &Frac, b: &Frac, minus: bool) -> R<Frac> {
    if let (Some((na, da)), Some((nb, db))) = (a.ints(), b.ints()) {
        let g = gcd_64(da as u64, db as u64) as i64;
        let (x, y) = (da / g, db / g);
        let (left, right) = (na as i128 * y as i128, nb as i128 * x as i128);
        let sum = if minus { left - right } else { left + right };
        if g == 1 {
            return Ok(Frac::new(whole(sum), whole(da as i128 * db as i128)));
        }
        let rest = if sum == sum as i64 as i128 { sum as i64 % g } else { (sum % g as i128) as i64 };
        let g = gcd_64(rest.unsigned_abs(), g as u64) as i64;
        let top = if g == 1 { sum } else { sum / g as i128 };
        return Ok(Frac::new(whole(top), whole(x as i128 * (db / g) as i128)));
    }
    let sum = |a: &V, b: &V| if minus { sub_v(a, b) } else { add_v(a, b) };
    let g = gcd_v(&a.bottom, &b.bottom)?;
    let x = part_of(&a.bottom, &g)?;
    let top = sum(&times(&a.top, &part_of(&b.bottom, &g)?)?, &times(&b.top, &x)?)?;
    let g = if let V::Int(1) = g { g } else { gcd_v(&top, &g)? };
    Ok(Frac::new(part_of(&top, &g)?, times(&x, &part_of(&b.bottom, &g)?)?))
}

fn mul(a: &Frac, b: &Frac) -> R<Frac> {
    if let (Some((na, da)), Some((nb, db))) = (a.ints(), b.ints()) {
        let g = gcd_64(na.unsigned_abs(), db as u64) as i64;
        let h = gcd_64(nb.unsigned_abs(), da as u64) as i64;
        return Ok(Frac::new(whole((na / g) as i128 * (nb / h) as i128), whole((da / h) as i128 * (db / g) as i128)));
    }
    let (g, h) = (gcd_v(&a.top, &b.bottom)?, gcd_v(&b.top, &a.bottom)?);
    Ok(Frac::new(times(&part_of(&a.top, &g)?, &part_of(&b.top, &h)?)?, times(&part_of(&a.bottom, &h)?, &part_of(&b.bottom, &g)?)?))
}

// 1 / a
fn turned(a: &Frac) -> R<Frac> {
    if !truth(&a.top)? {
        return Err(no_bottom(&a.bottom)?);
    }
    if lt(&a.top, &V::Int(0))? {
        return Ok(Frac::new(neg_v(&a.bottom)?, neg_v(&a.top)?));
    }
    Ok(Frac::new(a.bottom.clone(), a.top.clone()))
}

fn floor_div(a: &Frac, b: &Frac) -> R<V> {
    binary(Op::FloorDiv, &mul_v(&a.top, &b.bottom)?, &mul_v(&a.bottom, &b.top)?)
}

fn rem(a: &Frac, b: &Frac) -> R<Frac> {
    let top = binary(Op::Mod, &mul_v(&a.top, &b.bottom)?, &mul_v(&b.top, &a.bottom)?)?;
    Frac::reduced(top, mul_v(&a.bottom, &b.bottom)?)
}

fn power(a: &Frac, b: &Frac) -> R<V> {
    if !b.is_whole() {
        return binary(Op::Pow, &V::Float(a.to_f64()?), &V::Float(b.to_f64()?));
    }
    let (base, times) = if lt(&b.top, &V::Int(0))? {
        let times = neg_v(&b.top)?;
        if !truth(&a.top)? {
            return Err(no_bottom(&binary(Op::Pow, &a.bottom, &times)?)?);
        }
        (turned(a)?, times)
    } else {
        (a.clone(), b.top.clone())
    };
    Ok(Frac::new(binary(Op::Pow, &base.top, &times)?, binary(Op::Pow, &base.bottom, &times)?).give())
}

fn apply(op: Op, a: &Frac, b: &Frac) -> R<Option<V>> {
    Ok(Some(match op {
        Op::Add => add(a, b, false)?.give(),
        Op::Sub => add(a, b, true)?.give(),
        Op::Mul => mul(a, b)?.give(),
        Op::Div => mul(a, &turned(b)?)?.give(),
        Op::FloorDiv => floor_div(a, b)?,
        Op::Mod => rem(a, b)?.give(),
        Op::Pow => power(a, b)?,
        _ => return Ok(None),
    }))
}

// One of the operands is a float or a complex number.
fn mixed(op: Op, a: &V, b: &V) -> R<Option<V>> {
    let complex = matches!(a, V::Complex(_)) || matches!(b, V::Complex(_));
    if complex && matches!(op, Op::FloorDiv | Op::Mod) {
        return Ok(None);
    }
    let float = |v: &V| match fraction_in(v) {
        Some(f) => Ok(V::Float(f.to_f64()?)),
        None => Ok(v.clone()),
    };
    if let (Op::Pow, Some(times)) = (op, fraction_in(b)) {
        if times.is_whole() {
            return Ok(Some(binary(op, &float(a)?, &times.top)?));
        }
    }
    Ok(Some(binary(op, &float(a)?, &float(b)?)?))
}

fn is_object(v: &V) -> bool {
    matches!(v, V::Inst(_) | V::Obj(_))
}

#[inline]
fn fraction_in(v: &V) -> Option<&Frac> {
    match v {
        V::Obj(o) => o.fraction(),
        _ => None,
    }
}

// An operand that is a fraction or an int
fn exact(v: &V) -> Option<Frac> {
    match v {
        V::Int(_) | V::Big(_) => Some(Frac::new(v.clone(), ONE)),
        V::Bool(b) => Some(Frac::new(V::Int(*b as i64), ONE)),
        V::Obj(o) => o.fraction().map(|f| f.clone()),
        V::Inst(i) => match i.base() {
            V::Inst(_) | V::None => None,
            base => exact(&base),
        },
        _ => None,
    }
}

// The same, and other objects that have a numerator and a denominator
fn rational(v: &V) -> R<Option<Frac>> {
    if let Some(f) = exact(v) {
        return Ok(Some(f));
    }
    if !is_object(v) {
        return Ok(None);
    }
    Ok(match (getattr_or(v, n::numerator, None)?, getattr_or(v, n::denominator, None)?) {
        (Some(top), Some(bottom)) => match (exact(&top), exact(&bottom)) {
            (Some(top), Some(bottom)) => Some(Frac::new(top.top, bottom.top)),
            _ => None,
        },
        _ => None,
    })
}

fn operand(v: &V) -> R<Frac> {
    match exact(v) {
        Some(f) => Ok(f),
        None => Err(type_error(NO_FRACTION)),
    }
}

fn binary_slow(op: Op, a: &V, b: &V) -> R<Option<V>> {
    match (a, b) {
        (V::Float(_) | V::Complex(_), _) | (_, V::Float(_) | V::Complex(_)) => return mixed(op, a, b),
        _ => {}
    }
    if let (Op::Pow, None, Some(times)) = (op, fraction_in(a), fraction_in(b)) {
        if times.is_whole() && !lt(&times.top, &V::Int(0))? {
            return Ok(Some(binary(op, a, &times.top)?));
        }
    }
    match (exact(a), exact(b)) {
        (Some(a), Some(b)) => apply(op, &a, &b),
        _ => Ok(None),
    }
}

// The operators of ops.rs come here when an operand is an object: decimals first, and then fractions.
#[inline]
pub fn exact_binary(op: Op, a: &V, b: &V) -> R<Option<V>> {
    if let Some(out) = decimal_binary(op, a, b)? {
        return Ok(Some(out));
    }
    match (fraction_in(a), fraction_in(b)) {
        (Some(x), Some(y)) => apply(op, x, y),
        (None, None) => Ok(None),
        _ => binary_slow(op, a, b),
    }
}

fn operate(op: Op, c: &Call, swapped: bool) -> R<V> {
    check(c, &["other"], 1)?;
    let (me, mut other) = (operand(&c.all[0])?.give(), plain(&c.all[1]));
    if swapped && is_object(&other) {
        other = match rational(&other)? {
            Some(f) => f.give(),
            None => return Ok(V::NotImplemented),
        };
    }
    let out = if swapped { exact_binary(op, &other, &me)? } else { exact_binary(op, &me, &other)? };
    Ok(out.unwrap_or(V::NotImplemented))
}

fn divide_both(c: &Call, swapped: bool) -> R<V> {
    let quotient = operate(Op::FloorDiv, c, swapped)?;
    if matches!(quotient, V::NotImplemented) {
        return Ok(quotient);
    }
    Ok(pair(quotient, operate(Op::Mod, c, swapped)?))
}

// Comparisons

fn compare(a: &Frac, b: &Frac) -> R<Ordering> {
    if let (Some((na, da)), Some((nb, db))) = (a.ints(), b.ints()) {
        return Ok((na as i128 * db as i128).cmp(&(nb as i128 * da as i128)));
    }
    let (left, right) = (times(&a.top, &b.bottom)?, times(&b.top, &a.bottom)?);
    Ok(if lt(&left, &right)? {
        Ordering::Less
    } else if eq(&left, &right)? {
        Ordering::Equal
    } else {
        Ordering::Greater
    })
}

fn compare_to(op: &str, a: &Frac, b: &V) -> R<Option<bool>> {
    let order = match b {
        V::Float(x) if x != x => return Ok(Some(op == "!=")),
        V::Float(x) if x - x != 0.0 => if *x > 0.0 { Ordering::Less } else { Ordering::Greater },
        V::Float(x) => compare(a, &Frac::of_float(*x)?)?,
        V::Complex(z) if op == "==" || op == "!=" => {
            if z.1 != 0.0 {
                return Ok(Some(op == "!="));
            }
            return compare_to(op, a, &V::Float(z.0));
        }
        _ => match rational(b)? {
            Some(b) => compare(a, &b)?,
            None => return Ok(None),
        },
    };
    Ok(Some(holds(op, order)))
}

fn swapped(op: &str) -> &str {
    match op {
        "<" => ">",
        "<=" => ">=",
        ">" => "<",
        ">=" => "<=",
        _ => op,
    }
}

// The comparisons of ops.rs, in the same way as exact_binary
#[inline]
pub fn exact_order(op: &str, a: &V, b: &V) -> R<Option<bool>> {
    if let Some(out) = decimal_order(op, a, b)? {
        return Ok(Some(out));
    }
    match (fraction_in(a), fraction_in(b)) {
        (Some(x), Some(y)) => Ok(Some(holds(op, compare(x, y)?))),
        (Some(x), None) if !is_object(b) => compare_to(op, x, b),
        (None, Some(y)) if !is_object(a) => compare_to(swapped(op), y, a),
        _ => Ok(None),
    }
}

fn order(op: &str, c: &Call) -> R<V> {
    check(c, &["other"], 1)?;
    Ok(match compare_to(op, &operand(&c.all[0])?, &plain(&c.all[1]))? {
        Some(out) => V::Bool(out),
        None => V::NotImplemented,
    })
}

pub fn exact_hash(v: &V) -> R<Option<i64>> {
    match fraction_in(v) {
        Some(f) => Ok(Some(fraction_hash(&f.top, &f.bottom)?)),
        None => decimal_hash(v),
    }
}

// Making fractions

fn new_fraction(args: &[V], kw: &[Kw]) -> R<Frac> {
    if kw.is_empty() {
        match args {
            [V::Int(_)] => return Ok(Frac::new(args[0].clone(), ONE)),
            [V::Int(_), V::Int(_)] => return Frac::reduced(args[0].clone(), args[1].clone()),
            _ => {}
        }
    }
    let mut all = vec![V::None];
    all.extend_from_slice(args);
    if args.len() > 2 {
        return Err(type_error(&format!(
            "Fraction.__new__() takes from 1 to 3 positional arguments but {} were given", args.len() + 1)));
    }
    let c = Call { name: "Fraction.__new__", all: &all, kw };
    check(&c, &["numerator", "denominator"], 0)?;
    let top = match c.arg(1, "numerator") {
        Some(v) => v,
        None => &V::Int(0),
    };
    let bottom = match c.given(2, "denominator") {
        Some(v) => v,
        None => return from_one(top),
    };
    match (rational(top)?, rational(bottom)?) {
        (Some(a), Some(b)) => Frac::reduced(mul_v(&a.top, &b.bottom)?, mul_v(&b.top, &a.bottom)?),
        _ => Err(type_error("both arguments should be Rational instances")),
    }
}

fn from_one(v: &V) -> R<Frac> {
    match plain(v) {
        V::Float(x) => return Frac::of_float(x),
        V::Str(s) => return match read(s.strip(None, true, true).as_str())? {
            Some((top, bottom)) => Frac::reduced(top, bottom),
            None => {
                let mut text = String::new();
                repr_v(v, &mut text)?;
                Err(value_error(&format!("Invalid literal for Fraction: {}", text)))
            }
        },
        _ => {}
    }
    match rational(v)? {
        Some(f) => Ok(f),
        None => match ratio_of(v)? {
            Some(f) => Ok(f),
            None => Err(type_error(NO_FRACTION)),
        },
    }
}

// What as_integer_ratio() of an object says
fn ratio_of(v: &V) -> R<Option<Frac>> {
    let f = match getattr_or(v, n::as_integer_ratio, None)? {
        Some(f) if is_object(v) || matches!(v, V::Float(_) | V::Int(_) | V::Big(_) | V::Bool(_)) => f,
        _ => return Ok(None),
    };
    let parts = collect(&call(&f, &[], &[])?)?;
    match (parts.get(0).and_then(exact), parts.get(1).and_then(exact)) {
        (Some(top), Some(bottom)) if parts.len() == 2 => Ok(Some(Frac::new(top.top, bottom.top))),
        _ => Err(type_error(NO_FRACTION)),
    }
}

// An object of `class`, which may be one of the program that extends Fraction
fn made_for(class: &V, f: Frac) -> R<V> {
    Ok(match class {
        V::Class(class) if !class.same(&state().class) => V::Inst(Instance::new(class, f.give())),
        _ => f.give(),
    })
}

fn same_kind(class: &V, f: Frac) -> R<V> {
    match class {
        V::Class(class) if !class.same(&state().class) => construct(class, &[f.top, f.bottom], &[]),
        _ => Ok(f.give()),
    }
}

// Fraction.from_float(x), Fraction.from_decimal(x) and Fraction.from_number(x)
fn from_number(c: &Call) -> R<V> {
    check(c, &[if c.name == "from_float" { "f" } else if c.name == "from_decimal" { "dec" } else { "number" }], 1)?;
    let v = plain(&c.all[1]);
    let whole = matches!(v, V::Int(_) | V::Big(_) | V::Bool(_));
    let (fits, wanted) = match c.name {
        "from_float" => (matches!(v, V::Float(_)), "floats"),
        "from_decimal" => (matches!(&v, V::Obj(o) if o.decimal().is_some()), "Decimals"),
        _ => {
            let f = match rational(&v)? {
                Some(f) => Some(f),
                None => ratio_of(&v)?,
            };
            return match f {
                Some(f) => same_kind(&c.all[0], f),
                None => Err(type_error("argument should be a Rational instance or have the as_integer_ratio() method")),
            };
        }
    };
    if !fits && !whole {
        let (mut class, mut text) = ("Fraction".to_string(), String::new());
        if let V::Class(own) = &c.all[0] {
            class = own.name().as_str().to_string();
        }
        repr_v(&v, &mut text)?;
        return Err(type_error(&format!("{}.{}() only takes {}, not {} ({})", class, c.name, wanted, text, type_name(&v))));
    }
    same_kind(&c.all[0], from_one(&v)?)
}

// Reads digits, which may have single underscores between them. Gives them and the place after them.
fn digits_at(text: &[char], from: usize) -> (String, usize) {
    let mut out = String::new();
    let mut i = from;
    while i < text.len() {
        if let Some(d) = digit_value(text[i]) {
            out.push((b'0' + d) as char);
        } else if text[i] != '_' || out.is_empty() || text[i - 1] == '_' || i + 1 == text.len() || digit_value(text[i + 1]).is_none() {
            break;
        }
        i += 1;
    }
    (out, i)
}

fn whole_of(digits: &str) -> V {
    if digits.len() < 19 {
        return V::Int(digits.parse().unwrap_or(0));
    }
    match Big::parse(digits, 10) {
        Some(x) => x.into_v(),
        None => V::Int(0),
    }
}

// "3/4", "-1.25" or "1e-3", without space around it, as two ints that may have a common divisor
fn read(text: &str) -> R<Option<(V, V)>> {
    let text: Vec<char> = text.chars().collect();
    let at = |i: usize| text.get(i).copied().unwrap_or('\0');
    let sign = at(0);
    let (digits, end) = digits_at(&text, if sign == '-' || sign == '+' { 1 } else { 0 });
    let (mut top, mut bottom) = (whole_of(&digits), ONE);
    let mut slash = end;
    while at(slash).is_whitespace() {
        slash += 1;
    }
    let mut i = end;
    if !digits.is_empty() && at(slash) == '/' {
        slash += 1;
        while at(slash).is_whitespace() {
            slash += 1;
        }
        let (digits, end) = digits_at(&text, slash);
        if digits.is_empty() {
            return Ok(None);
        }
        bottom = whole_of(&digits);
        i = end;
    } else {
        if at(i) == '.' {
            let (part, end) = digits_at(&text, i + 1);
            if digits.is_empty() && part.is_empty() {
                return Ok(None);
            }
            bottom = ten_to(part.len() as i64)?;
            top = whole_of(&(digits + &part));
            i = end;
        } else if digits.is_empty() {
            return Ok(None);
        }
        if at(i) == 'e' || at(i) == 'E' {
            let minus = at(i + 1) == '-';
            let (exp, end) = digits_at(&text, if minus || at(i + 1) == '+' { i + 2 } else { i + 1 });
            if exp.is_empty() {
                return Ok(None);
            }
            let scale = binary(Op::Pow, &V::Int(10), &whole_of(&exp))?;
            if minus {
                bottom = mul_v(&bottom, &scale)?;
            } else {
                top = mul_v(&top, &scale)?;
            }
            i = end;
        }
    }
    if i < text.len() {
        return Ok(None);
    }
    Ok(Some((if sign == '-' { neg_v(&top)? } else { top }, bottom)))
}

// Methods

// The nearest int to a / b, and the even one of two that are as near
fn nearest(a: &V, b: &V) -> R<V> {
    let (q, r) = (floor(a, b)?, binary(Op::Mod, a, b)?);
    let twice = mul_v(&r, &V::Int(2))?;
    let up = if eq(&twice, b)? { truth(&binary(Op::Mod, &q, &V::Int(2))?)? } else { lt(b, &twice)? };
    if up { add_v(&q, &ONE) } else { Ok(q) }
}

fn round_to(c: &Call) -> R<V> {
    check(c, &["ndigits"], 0)?;
    let f = operand(&c.all[0])?;
    let count = match c.given(1, "ndigits") {
        None => return nearest(&f.top, &f.bottom),
        Some(v) => to_index(v)?,
    };
    let scale = ten_to(count.checked_abs().unwrap_or(i64::MAX))?;
    if count > 0 {
        return Ok(Frac::reduced(nearest(&mul_v(&f.top, &scale)?, &f.bottom)?, scale)?.give());
    }
    Ok(Frac::new(mul_v(&nearest(&f.top, &mul_v(&f.bottom, &scale)?)?, &scale)?, ONE).give())
}

fn ceiling(f: &Frac) -> R<V> {
    neg_v(&floor(&neg_v(&f.top)?, &f.bottom)?)
}

// A method that only looks at the fraction
fn alone(c: &Call, f: fn(Frac) -> R<V>) -> R<V> {
    check(c, &[], 0)?;
    f(operand(&c.all[0])?)
}

fn towards_zero(c: &Call) -> R<V> {
    alone(c, |f| if lt(&f.top, &V::Int(0))? { ceiling(&f) } else { floor(&f.top, &f.bottom) })
}

fn copied(c: &Call) -> R<V> {
    let class = class_of(&c.all[0]);
    if class.same(&state().class) { Ok(c.all[0].clone()) } else { same_kind(&V::Class(class), operand(&c.all[0])?) }
}

const METHODS: [(&str, Do); 42] = [
    ("__add__", Do::Own(|c| operate(Op::Add, c, false))),
    ("__radd__", Do::Own(|c| operate(Op::Add, c, true))),
    ("__sub__", Do::Own(|c| operate(Op::Sub, c, false))),
    ("__rsub__", Do::Own(|c| operate(Op::Sub, c, true))),
    ("__mul__", Do::Own(|c| operate(Op::Mul, c, false))),
    ("__rmul__", Do::Own(|c| operate(Op::Mul, c, true))),
    ("__truediv__", Do::Own(|c| operate(Op::Div, c, false))),
    ("__rtruediv__", Do::Own(|c| operate(Op::Div, c, true))),
    ("__floordiv__", Do::Own(|c| operate(Op::FloorDiv, c, false))),
    ("__rfloordiv__", Do::Own(|c| operate(Op::FloorDiv, c, true))),
    ("__mod__", Do::Own(|c| operate(Op::Mod, c, false))),
    ("__rmod__", Do::Own(|c| operate(Op::Mod, c, true))),
    ("__divmod__", Do::Own(|c| divide_both(c, false))),
    ("__rdivmod__", Do::Own(|c| divide_both(c, true))),
    ("__pow__", Do::Own(|c| {
        if c.all.len() > 2 {
            return Err(type_error("Fraction.__pow__() takes 2 positional arguments but 3 were given"));
        }
        operate(Op::Pow, c, false)
    })),
    ("__rpow__", Do::Own(|c| if c.all.len() > 2 { Ok(V::NotImplemented) } else { operate(Op::Pow, c, true) })),
    ("__eq__", Do::Own(|c| order("==", c))),
    ("__ne__", Do::Own(|c| order("!=", c))),
    ("__lt__", Do::Own(|c| order("<", c))),
    ("__le__", Do::Own(|c| order("<=", c))),
    ("__gt__", Do::Own(|c| order(">", c))),
    ("__ge__", Do::Own(|c| order(">=", c))),
    ("__hash__", Do::Own(|c| alone(c, |f| Ok(V::Int(fraction_hash(&f.top, &f.bottom)?))))),
    ("__pos__", Do::Own(|c| alone(c, |f| Ok(f.give())))),
    ("conjugate", Do::Own(|c| alone(c, |f| Ok(f.give())))),
    ("__neg__", Do::Own(|c| alone(c, |f| Ok(Frac::new(neg_v(&f.top)?, f.bottom).give())))),
    ("__abs__", Do::Own(|c| alone(c, |f| Ok(Frac::new(abs_v(&f.top)?, f.bottom).give())))),
    ("__bool__", Do::Own(|c| alone(c, |f| Ok(V::Bool(truth(&f.top)?))))),
    ("__int__", Do::Own(towards_zero)),
    ("__trunc__", Do::Own(towards_zero)),
    ("__floor__", Do::Own(|c| alone(c, |f| floor(&f.top, &f.bottom)))),
    ("__ceil__", Do::Own(|c| alone(c, |f| ceiling(&f)))),
    ("__round__", Do::Own(round_to)),
    ("__float__", Do::Own(|c| alone(c, |f| Ok(V::Float(f.to_f64()?))))),
    ("__complex__", Do::Own(|c| alone(c, |f| construct_builtin(k::COMPLEX, &[V::Float(f.to_f64()?)], &[])))),
    ("__str__", Do::Own(|c| alone(c, |f| Ok(V::Str(f.text()?))))),
    ("__repr__", Do::Own(|c| {
        let (f, class) = (operand(&c.all[0])?, class_of(&c.all[0]));
        let text = format!("{}({}, {})", class.name().as_str(), text(&f.top)?.as_str(), text(&f.bottom)?.as_str());
        Ok(V::Str(Str::from(text)))
    })),
    ("is_integer", Do::Own(|c| alone(c, |f| Ok(V::Bool(f.is_whole()))))),
    ("as_integer_ratio", Do::Own(|c| alone(c, |f| Ok(pair(f.top, f.bottom))))),
    ("__reduce__", Do::Own(|c| {
        let f = operand(&c.all[0])?;
        Ok(tuple(vec![V::Class(class_of(&c.all[0])), tuple(vec![f.top, f.bottom])]))
    })),
    ("__copy__", Do::Own(copied)),
    ("__deepcopy__", Do::Own(copied)),
];
