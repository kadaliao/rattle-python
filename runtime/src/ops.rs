// Operators on dynamic values.

use crate::*;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    MatMul,
    Div,
    FloorDiv,
    Mod,
    Pow,
    Shl,
    Shr,
    And,
    Or,
    Xor,
}

// The sign of an operator, and its method, the one of the right operand and the one that works in place
fn op_names(op: Op) -> (&'static str, u32, u32, u32) {
    match op {
        Op::Add => ("+", n::__add__, n::__radd__, n::__iadd__),
        Op::Sub => ("-", n::__sub__, n::__rsub__, n::__isub__),
        Op::Mul => ("*", n::__mul__, n::__rmul__, n::__imul__),
        Op::MatMul => ("@", n::__matmul__, n::__rmatmul__, n::__imatmul__),
        Op::Div => ("/", n::__truediv__, n::__rtruediv__, n::__itruediv__),
        Op::FloorDiv => ("//", n::__floordiv__, n::__rfloordiv__, n::__ifloordiv__),
        Op::Mod => ("%", n::__mod__, n::__rmod__, n::__imod__),
        Op::Pow => ("** or pow()", n::__pow__, n::__rpow__, n::__ipow__),
        Op::Shl => ("<<", n::__lshift__, n::__rlshift__, n::__ilshift__),
        Op::Shr => (">>", n::__rshift__, n::__rrshift__, n::__irshift__),
        Op::And => ("&", n::__and__, n::__rand__, n::__iand__),
        Op::Or => ("|", n::__or__, n::__ror__, n::__ior__),
        Op::Xor => ("^", n::__xor__, n::__rxor__, n::__ixor__),
    }
}

// Whether a value's class may have its own operators
#[inline]
fn is_object(v: &V) -> bool {
    matches!(v, V::Inst(_) | V::Obj(_) | V::Class(_))
}

// What an operator gives where only a float can come out. The compiler sees to that: the program has no complex
// numbers and no class that takes a float there.
#[inline(never)]
fn float_only(op: Op, a: &V, b: &V) -> R<f64> {
    match binary(op, a, b)? {
        V::Float(x) => Ok(x),
        v => Err(type_error(&format!("a float was expected here, not '{}'", type_name(&v)))),
    }
}

// A float and a value that is only known now
#[inline]
pub fn float_and(op: Op, a: f64, b: &V) -> R<f64> {
    let y = match b {
        V::Float(y) => *y,
        V::Int(y) => *y as f64,
        _ => return float_only(op, &V::Float(a), b),
    };
    match op {
        Op::Add => Ok(a + y),
        Op::Sub => Ok(a - y),
        Op::Mul => Ok(a * y),
        Op::Div if y != 0.0 => Ok(a / y),
        _ => float_only(op, &V::Float(a), b),
    }
}

#[inline]
pub fn and_float(op: Op, a: &V, b: f64) -> R<f64> {
    let x = match a {
        V::Float(x) => *x,
        V::Int(x) => *x as f64,
        _ => return float_only(op, a, &V::Float(b)),
    };
    match op {
        Op::Add => Ok(x + b),
        Op::Sub => Ok(x - b),
        Op::Mul => Ok(x * b),
        Op::Div if b != 0.0 => Ok(x / b),
        _ => float_only(op, a, &V::Float(b)),
    }
}

// `a / b` for numbers, which is a float
#[inline]
pub fn div_v(a: &V, b: &V) -> R<f64> {
    match (a, b) {
        (V::Float(x), V::Float(y)) if *y != 0.0 => Ok(*x / *y),
        (V::Float(x), V::Int(y)) if *y != 0 => Ok(*x / *y as f64),
        (V::Int(x), V::Float(y)) if *y != 0.0 => Ok(*x as f64 / *y),
        (V::Int(x), V::Int(y)) => truediv(*x, *y),
        _ => float_only(Op::Div, a, b),
    }
}

#[inline]
pub fn add_v(a: &V, b: &V) -> R<V> {
    match (a, b) {
        (V::Int(x), V::Int(y)) => match x.checked_add(*y) {
            Some(v) => Ok(V::Int(v)),
            None => Ok(V::Big(Rc::new(Big::from_i64(*x).add(&Big::from_i64(*y))))),
        },
        (V::Float(x), V::Float(y)) => Ok(V::Float(*x + *y)),
        (V::Str(x), V::Str(y)) => Ok(V::Str(x.add(y.as_str()))),
        _ => binary(Op::Add, a, b),
    }
}

#[inline]
pub fn sub_v(a: &V, b: &V) -> R<V> {
    match (a, b) {
        (V::Int(x), V::Int(y)) => match x.checked_sub(*y) {
            Some(v) => Ok(V::Int(v)),
            None => Ok(V::Big(Rc::new(Big::from_i64(*x).sub(&Big::from_i64(*y))))),
        },
        (V::Float(x), V::Float(y)) => Ok(V::Float(*x - *y)),
        _ => binary(Op::Sub, a, b),
    }
}

#[inline]
pub fn mul_v(a: &V, b: &V) -> R<V> {
    match (a, b) {
        (V::Int(x), V::Int(y)) => match x.checked_mul(*y) {
            Some(v) => Ok(V::Int(v)),
            None => Ok(V::Big(Rc::new(Big::from_i64(*x).mul(&Big::from_i64(*y))))),
        },
        (V::Float(x), V::Float(y)) => Ok(V::Float(*x * *y)),
        _ => binary(Op::Mul, a, b),
    }
}

#[inline(never)]
pub fn binary(op: Op, a: &V, b: &V) -> R<V> {
    if is_object(a) || is_object(b) {
        if let (Op::Add, V::Bytes(_) | V::ByteArray(_) | V::Inst(_), V::Obj(o)) = (op, a, b) {
            // Bytes take those of a memoryview or an array.
            if (o.as_view().is_some() || o.as_array().is_some()) && matches!(plain(a), V::Bytes(_) | V::ByteArray(_)) {
                let mut all = bytes_of(a)?;
                all.extend_from_slice(&bytes_of(b)?);
                return Ok(like_bytes(&plain(a), all));
            }
        }
        if let Some(out) = exact_binary(op, a, b)? {
            return Ok(out);
        }
        if let Some(out) = object_binary(op, a, b)? {
            return Ok(out);
        }
    }
    let out = binary_builtin(op, a, b)?;
    match out {
        Some(v) => Ok(v),
        None => match repeated(op, a, b)? {
            Some(v) => Ok(v),
            None => Err(bad_operands(op, a, b, false)),
        },
    }
}

// `items * n` and `n * items` where n is an object that has an __index__()
fn repeated(op: Op, a: &V, b: &V) -> R<Option<V>> {
    if op != Op::Mul {
        return Ok(None);
    }
    let (x, y) = (plain(a), plain(b));
    let (items, count) = if is_sequence(&x) { (x, b) } else if is_sequence(&y) { (y, a) } else { return Ok(None) };
    match count {
        V::Inst(_) | V::Obj(_) => match index_value(count)? {
            Some(n) => binary_builtin(op, &items, &n),
            None => Ok(None),
        },
        _ => Ok(None),
    }
}

fn bad_operands(op: Op, a: &V, b: &V, in_place: bool) -> Exc {
    if op == Op::Add {
        if let V::Str(_) = a {
            return type_error(&format!("can only concatenate str (not \"{}\") to str", type_name(b)));
        }
        if let V::List(_) = a {
            return type_error(&format!("can only concatenate list (not \"{}\") to list", type_name(b)));
        }
        if let V::Tuple(_) = a {
            return type_error(&format!("can only concatenate tuple (not \"{}\") to tuple", type_name(b)));
        }
    }
    if op == Op::Mul && (is_sequence(a) || is_sequence(b)) {
        let other = if is_sequence(a) { b } else { a };
        return type_error(&format!("can't multiply sequence by non-int of type '{}'", type_name(other)));
    }
    type_error(&format!(
        "unsupported operand type(s) for {}{}: '{}' and '{}'", op_names(op).0, if in_place { "=" } else { "" }, type_name(a), type_name(b)))
}

fn is_sequence(v: &V) -> bool {
    matches!(v, V::Str(_) | V::List(_) | V::Tuple(_) | V::Bytes(_) | V::ByteArray(_))
}

// The operator methods of the program's classes
fn object_binary(op: Op, a: &V, b: &V) -> R<Option<V>> {
    let (_, name, right, _) = op_names(op);
    let mut tried = false;
    if is_object(a) && is_object(b) {
        // The right operand goes first where its class comes from the left one's and has its own method.
        let (x, y) = (class_of(a), class_of(b));
        if !x.same(&y) && y.is_a(&x) {
            let own = y.special(right);
            let above = x.special(right);
            let differs = match (&own, &above) {
                (Some(V::Func(f)), Some(V::Func(g))) => address(&**f) != address(&**g),
                (Some(_), _) => true,
                _ => false,
            };
            if differs {
                tried = true;
                if let Some(out) = call_special(b, right, &[a.clone()])? {
                    if !matches!(out, V::NotImplemented) {
                        return Ok(Some(out));
                    }
                }
            }
        }
        if x.same(&y) {
            tried = true;
        }
    }
    if let Some(out) = call_special(a, name, &[b.clone()])? {
        if !matches!(out, V::NotImplemented) {
            return Ok(Some(out));
        }
    }
    if !tried {
        if let Some(out) = call_special(b, right, &[a.clone()])? {
            if !matches!(out, V::NotImplemented) {
                return Ok(Some(out));
            }
        }
    }
    let (x, y) = (plain(a), plain(b));
    if let (Op::Or, V::Dict(_), V::Dict(_)) = (op, &x, &y) {
        return merged_dicts(a, b);
    }
    if (matches!(a, V::Inst(_)) && !matches!(x, V::Inst(_))) || (matches!(b, V::Inst(_)) && !matches!(y, V::Inst(_))) {
        return Ok(Some(binary(op, &x, &y)?));
    }
    Ok(None)
}

pub fn big_of(v: &V) -> R<Big> {
    match v {
        V::Int(i) => Ok(Big::from_i64(*i)),
        V::Bool(b) => Ok(Big::from_i64(*b as i64)),
        V::Big(b) => Ok((**b).clone()),
        V::Inst(_) | V::Obj(_) => {
            if let Some(out) = call_special(v, n::__index__, &[])? {
                return big_of(&out);
            }
            match plain(v) {
                V::Inst(_) | V::Obj(_) => Err(type_error(&format!("'{}' object cannot be interpreted as an integer", type_name(v)))),
                base => big_of(&base),
            }
        }
        _ => Err(type_error(&format!("'{}' object cannot be interpreted as an integer", type_name(v)))),
    }
}

fn small(v: &V) -> Option<i64> {
    match v {
        V::Int(i) => Some(*i),
        V::Bool(b) => Some(*b as i64),
        _ => None,
    }
}

fn is_whole(v: &V) -> bool {
    matches!(v, V::Int(_) | V::Bool(_) | V::Big(_))
}

// The value of a number as a float
fn real(v: &V) -> R<Option<f64>> {
    Ok(Some(match v {
        V::Float(x) => *x,
        V::Int(i) => *i as f64,
        V::Bool(b) => *b as i64 as f64,
        V::Big(b) => match b.to_f64() {
            Some(x) => x,
            None => return Err(raise(k::OVERFLOW_ERROR, "int too large to convert to float")),
        },
        _ => return Ok(None),
    }))
}

fn whole_binary(op: Op, a: &V, b: &V) -> R<Option<V>> {
    if let (Some(x), Some(y)) = (small(a), small(b)) {
        let quick = match op {
            Op::Add => x.checked_add(y),
            Op::Sub => x.checked_sub(y),
            Op::Mul => x.checked_mul(y),
            Op::FloorDiv => if y != -1 { Some(floordiv(x, y)?) } else { None },
            Op::Mod => Some(modulo(x, y)?),
            Op::And => Some(x & y),
            Op::Or => Some(x | y),
            Op::Xor => Some(x ^ y),
            Op::Shr => Some(shr(x, y)?),
            Op::Shl => if y >= 0 && y < 62 && (x << y) >> y == x { Some(x << y) } else { None },
            Op::Div => return Ok(Some(V::Float(truediv(x, y)?))),
            _ => None,
        };
        if let Some(v) = quick {
            if matches!((a, b, op), (V::Bool(_), V::Bool(_), Op::And | Op::Or | Op::Xor)) {
                return Ok(Some(V::Bool(v != 0)));
            }
            return Ok(Some(V::Int(v)));
        }
    }
    let (x, y) = (big_of(a)?, big_of(b)?);
    Ok(Some(match op {
        Op::Add => x.add(&y),
        Op::Sub => x.sub(&y),
        Op::Mul => x.mul(&y),
        Op::FloorDiv | Op::Mod => {
            if y.is_zero() {
                return Err(zero_division("division by zero"));
            }
            let (q, r) = x.divmod(&y);
            if op == Op::Mod { r } else { q }
        }
        Op::And => x.bits(&y, '&'),
        Op::Or => x.bits(&y, '|'),
        Op::Xor => x.bits(&y, '^'),
        Op::Shl | Op::Shr => {
            if y.is_negative() {
                return Err(value_error("negative shift count"));
            }
            match y.to_i64() {
                Some(by) if op == Op::Shr => x.shr(by as usize),
                Some(by) if by < 1 << 36 => x.shl(by as usize),
                _ if x.is_zero() => x,
                _ => return Err(raise(k::OVERFLOW_ERROR, "too many digits in integer")),
            }
        }
        Op::Div => return Ok(Some(V::Float(big_truediv(&x, &y)?))),
        Op::Pow => {
            if y.is_negative() {
                return match (real(a)?, real(b)?) {
                    (Some(x), Some(y)) => Ok(Some(V::Float(float_power(x, y)?))),
                    _ => Ok(None),
                };
            }
            match y.to_i64() {
                Some(exp) => x.power(exp as u64),
                None => return Err(raise(k::OVERFLOW_ERROR, "too many digits in integer")),
            }
        }
        Op::MatMul => return Ok(None),
    }.into_v()))
}

fn complex_of(v: &V) -> R<Option<(f64, f64)>> {
    match v {
        V::Complex(c) => Ok(Some(**c)),
        _ => match real(v)? {
            Some(x) => Ok(Some((x, 0.0))),
            None => Ok(None),
        },
    }
}

pub fn complex(re: f64, im: f64) -> V {
    V::Complex(Rc::new((re, im)))
}

fn complex_binary(op: Op, a: (f64, f64), b: (f64, f64)) -> R<Option<V>> {
    Ok(Some(match op {
        Op::Add => complex(a.0 + b.0, a.1 + b.1),
        Op::Sub => complex(a.0 - b.0, a.1 - b.1),
        Op::Mul => complex(a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0),
        Op::Div => {
            // Smith's method, as CPython has it
            if b.0.abs() >= b.1.abs() {
                if b.0 == 0.0 {
                    return Err(zero_division("division by zero"));
                }
                let r = b.1 / b.0;
                let d = b.0 + b.1 * r;
                complex((a.0 + a.1 * r) / d, (a.1 - a.0 * r) / d)
            } else {
                let r = b.0 / b.1;
                let d = b.0 * r + b.1;
                complex((a.0 * r + a.1) / d, (a.1 * r - a.0) / d)
            }
        }
        Op::Pow => {
            if b.1 == 0.0 && b.0 == b.0.floor() && b.0.abs() <= 100.0 {
                let mut n = b.0.abs() as i64;
                let mut acc = (1.0, 0.0);
                let mut base = a;
                while n > 0 {
                    if n & 1 == 1 {
                        acc = (acc.0 * base.0 - acc.1 * base.1, acc.0 * base.1 + acc.1 * base.0);
                    }
                    base = (base.0 * base.0 - base.1 * base.1, 2.0 * base.0 * base.1);
                    n >>= 1;
                }
                if b.0 < 0.0 {
                    return complex_binary(Op::Div, (1.0, 0.0), acc);
                }
                return Ok(Some(complex(acc.0, acc.1)));
            }
            if a.0 == 0.0 && a.1 == 0.0 {
                if b.0 < 0.0 || b.1 != 0.0 {
                    return Err(zero_division("zero to a negative or complex power"));
                }
                return Ok(Some(complex(0.0, 0.0)));
            }
            let size = hypot(a.0, a.1);
            let angle = a.1.atan2(a.0);
            let mut len = size.powf(b.0);
            let mut turn = angle * b.0;
            if b.1 != 0.0 {
                len /= (angle * b.1).exp();
                turn += b.1 * size.ln();
            }
            complex(len * turn.cos(), len * turn.sin())
        }
        _ => return Ok(None),
    }))
}

fn repeat(items: &[V], count: i64) -> Vec<V> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < count {
        out.extend_from_slice(items);
        i += 1;
    }
    out
}

// `a | b` of dicts. An OrderedDict or a defaultdict, or an object of such a class, gives one of its own kind.
fn merged_dicts(a: &V, b: &V) -> R<Option<V>> {
    let (x, y) = match (plain(a), plain(b)) {
        (V::Dict(x), V::Dict(y)) => (x, y),
        _ => return Ok(None),
    };
    let (v, d) = if x.kind() != k::DICT { (a, &x) } else if y.kind() != k::DICT { (b, &y) } else {
        return Ok(Some(V::Dict(x.merged(&y)?)));
    };
    let out = match v {
        V::Inst(_) => {
            let args = match d.factory() {
                Some(f) => vec![f, a.clone()],
                None => vec![a.clone()],
            };
            call(&V::Class(class_of(v)), &args, &[])?
        }
        _ => {
            let out = d.like();
            out.update(&x)?;
            V::Dict(out)
        }
    };
    if let V::Dict(d) = plain(&out) {
        d.update(&y)?;
    }
    Ok(Some(out))
}

pub fn binary_builtin(op: Op, a: &V, b: &V) -> R<Option<V>> {
    if is_whole(a) && is_whole(b) {
        return whole_binary(op, a, b);
    }
    if let (V::Complex(_), _) | (_, V::Complex(_)) = (a, b) {
        if let (Some(x), Some(y)) = (complex_of(a)?, complex_of(b)?) {
            return complex_binary(op, x, y);
        }
    }
    if let (V::Float(_), _) | (_, V::Float(_)) = (a, b) {
        if let (Some(x), Some(y)) = (real(a)?, real(b)?) {
            return Ok(Some(V::Float(match op {
                Op::Add => x + y,
                Op::Sub => x - y,
                Op::Mul => x * y,
                Op::Div => float_div(x, y)?,
                Op::FloorDiv => float_floordiv(x, y)?,
                Op::Mod => float_modulo(x, y)?,
                Op::Pow => {
                    if x < 0.0 && is_finite(x) && is_finite(y) && y != y.floor() {
                        return complex_binary(op, (x, 0.0), (y, 0.0));
                    }
                    float_power(x, y)?
                }
                _ => return Ok(None),
            })));
        }
    }
    Ok(match (op, a, b) {
        (Op::Add, V::Str(x), V::Str(y)) => Some(V::Str(x.add(y.as_str()))),
        (Op::Add, V::List(x), V::List(y)) => Some(V::List(x.add(y))),
        (Op::Add, V::Tuple(x), V::Tuple(y)) => {
            let mut out = x.to_vec();
            out.extend_from_slice(y);
            Some(tuple(out))
        }
        (Op::Add, V::Bytes(_) | V::ByteArray(_), V::Bytes(_) | V::ByteArray(_)) => {
            let mut out = bytes_of(a)?;
            out.extend(bytes_of(b)?);
            Some(like_bytes(a, out))
        }
        (Op::Add, V::Bytes(_) | V::ByteArray(_), _) if is_buffer(b) => {
            let mut out = bytes_of(a)?;
            out.extend(bytes_of(b)?);
            Some(like_bytes(a, out))
        }
        (Op::Add, V::Bytes(_) | V::ByteArray(_), V::Int(_) | V::Str(_) | V::None | V::List(_) | V::Tuple(_) | V::Float(_)) => {
            return Err(type_error(&format!("can't concat {} to {}", type_name(b), type_name(a))));
        }
        (Op::Add, V::Deque(d), _) => Some(d.add(b)?),
        (Op::Mul, V::Deque(d), _) if is_whole(b) => Some(d.times(clip(b))),
        (Op::Mul, _, V::Deque(d)) if is_whole(a) => Some(d.times(clip(a))),
        (Op::Mul, _, _) if is_sequence(a) && (is_whole(b)) => Some(times(a, clip(b))?),
        (Op::Mul, _, _) if is_sequence(b) && (is_whole(a)) => Some(times(b, clip(a))?),
        (Op::Mod, V::Str(x), _) => Some(V::Str(percent(x.as_str(), b)?)),
        (Op::Mod, V::Bytes(_) | V::ByteArray(_), _) => {
            let text: String = held_bytes(a)?.iter().map(|b| *b as char).collect();
            let out = percent_of(&text, b, true)?;
            Some(like_bytes(a, out.as_str().chars().map(|c| c as u32 as u8).collect()))
        }
        (Op::Or, V::Dict(_), V::Dict(_)) => merged_dicts(a, b)?,
        (Op::Or, V::Class(_) | V::None, V::Class(_) | V::None) if !matches!((a, b), (V::None, V::None)) => {
            Some(make_union(&pair(a.clone(), b.clone()))?)
        }
        // The keys and the items of a dict take any iterable.
        (Op::And | Op::Or | Op::Sub | Op::Xor, V::View(view), _) if view.0 != 'v' && set_of(b).is_none() => {
            binary_builtin(op, a, &V::Set(Set::of(collect(b)?)?))?
        }
        (Op::And | Op::Or | Op::Sub | Op::Xor, _, V::View(view)) if view.0 != 'v' && set_of(a).is_none() => {
            binary_builtin(op, &V::Set(Set::of(collect(a)?)?), b)?
        }
        (Op::And | Op::Or | Op::Sub | Op::Xor, _, _) => match (set_of(a), set_of(b)) {
            (Some(x), Some(y)) => {
                let out = match op {
                    Op::And => x.intersection(&y)?,
                    Op::Or => x.union(&y)?,
                    Op::Sub => x.difference(&y)?,
                    _ => x.symmetric_difference(&y)?,
                };
                // Any keys or items make it a set
                Some(if matches!((a, b), (V::Frozen(_), V::Set(_) | V::Frozen(_))) { V::Frozen(out) } else { V::Set(out) })
            }
            _ => None,
        },
        _ => None,
    })
}

// A set, or the keys or items of a dict as one
fn set_of(v: &V) -> Option<Set<V>> {
    match v {
        V::Set(s) | V::Frozen(s) => Some(s.clone()),
        V::View(view) if view.0 != 'v' => match collect(v) {
            Ok(items) => match Set::of(items) {
                Ok(s) => Some(s),
                Err(_) => None,
            },
            Err(_) => None,
        },
        _ => None,
    }
}

fn clip(v: &V) -> i64 {
    match v {
        V::Big(b) => if b.is_negative() { 0 } else { i64::MAX },
        _ => match small(v) {
            Some(i) => i,
            None => 0,
        },
    }
}

fn times(v: &V, count: i64) -> R<V> {
    if count > 1 << 40 {
        return Err(raise(k::OVERFLOW_ERROR, "cannot fit 'int' into an index-sized integer"));
    }
    Ok(match v {
        V::Str(s) => V::Str(s.repeat(count)?),
        V::List(l) => V::List(l.repeat(count)),
        V::Tuple(t) => tuple(repeat(t, count)),
        _ => {
            let bytes = bytes_of(v)?;
            let mut out = Vec::new();
            let mut i = 0;
            while i < count {
                out.extend_from_slice(&bytes);
                i += 1;
            }
            like_bytes(v, out)
        }
    })
}

// The bytes of a value that may be shared, so that a bytes object is not copied
pub fn held_bytes(v: &V) -> R<Rc<Vec<u8>>> {
    match v {
        V::Bytes(b) => Ok(b.clone()),
        _ => Ok(Rc::new(bytes_of(v)?)),
    }
}

pub fn bytes_of(v: &V) -> R<Vec<u8>> {
    match v {
        V::Bytes(b) => Ok((**b).clone()),
        V::ByteArray(b) => Ok(b.borrow().clone()),
        V::Inst(_) | V::Obj(_) => match plain(v) {
            V::Inst(_) | V::Obj(_) => match call_special(v, n::__bytes__, &[])? {
                Some(out) => bytes_of(&out),
                None if has_special(v, n::__buffer__) => bytes_of(&view(v)?),
                None => Err(type_error(&format!("a bytes-like object is required, not '{}'", type_name(v)))),
            },
            base => bytes_of(&base),
        },
        _ => Err(type_error(&format!("a bytes-like object is required, not '{}'", type_name(v)))),
    }
}

pub fn like_bytes(v: &V, out: Vec<u8>) -> V {
    if let V::ByteArray(_) = v { V::ByteArray(Rc::new(std::cell::RefCell::new(out))) } else { V::Bytes(Rc::new(out)) }
}

// `a op= b`
#[inline]
pub fn in_place(op: Op, a: &mut V, b: &V) -> R<()> {
    if op == Op::Add {
        match (&mut *a, b) {
            (V::Int(x), V::Int(y)) => if let Some(v) = x.checked_add(*y) {
                *x = v;
                return Ok(());
            },
            (V::Float(x), V::Float(y)) => {
                *x += *y;
                return Ok(());
            }
            (V::Str(x), V::Str(y)) => {
                x.push(y.as_str());
                return Ok(());
            }
            _ => {}
        }
    }
    let out = in_place_slow(op, a, b)?;
    *a = out;
    Ok(())
}

// `x += n` and `x -= n`, for a number in the program
#[inline]
pub fn in_place_by(a: &mut V, n: i64) -> R<()> {
    if let V::Int(x) = a {
        if let Some(v) = x.checked_add(n) {
            *x = v;
            return Ok(());
        }
    }
    if n < 0 { in_place(Op::Sub, a, &V::Int(-n)) } else { in_place(Op::Add, a, &V::Int(n)) }
}

#[inline(never)]
fn in_place_slow(op: Op, a: &V, b: &V) -> R<V> {
    if let (Op::Mul, V::List(_) | V::ByteArray(_), V::Inst(_) | V::Obj(_)) = (op, a, b) {
        if let (Some(n), false) = (index_value(b)?, has_special(b, n::__rmul__)) {
            return in_place_slow(op, a, &n);
        }
    }
    if let V::Obj(_) = a {
        if let Some(out) = exact_binary(op, a, b)? {
            return Ok(out);
        }
    }
    match (op, a) {
        (Op::Add, V::List(l)) => {
            l.0.borrow_mut().extend(match b {
                V::List(m) if m.same(l) => Vec::new(),
                _ => collect(b)?,
            });
            if let V::List(m) = b {
                if m.same(l) {
                    l.extend(m);
                }
            }
            return Ok(a.clone());
        }
        (Op::Add, V::Deque(d)) => {
            d.extend(b)?;
            return Ok(a.clone());
        }
        (Op::Mul, V::List(l)) if is_whole(b) => {
            let out = l.repeat(clip(b));
            l.0.swap(&out.0);
            return Ok(a.clone());
        }
        (Op::Mul, V::ByteArray(x)) if is_whole(b) => {
            if let V::ByteArray(y) = times(a, clip(b))? {
                x.swap(&y);
            }
            return Ok(a.clone());
        }
        (Op::Add, V::ByteArray(x)) => {
            if !is_buffer(b) {
                return Err(type_error(&format!("can't concat {} to bytearray", type_name(b))));
            }
            let more = bytes_of(b)?;
            x.borrow_mut().extend(more);
            return Ok(a.clone());
        }
        (Op::Or, V::Dict(d)) => {
            update_dict(d, &[b.clone()], &[])?;
            return Ok(a.clone());
        }
        (Op::Or, V::Set(s)) => if let Some(other) = set_of(b) {
            s.update(&other)?;
            return Ok(a.clone());
        },
        (Op::And, V::Set(s)) => if let Some(other) = set_of(b) {
            s.take_over(&s.intersection(&other)?);
            return Ok(a.clone());
        },
        (Op::Sub, V::Set(s)) => if let Some(other) = set_of(b) {
            for x in other.items() {
                s.discard(&x)?;
            }
            return Ok(a.clone());
        },
        (Op::Xor, V::Set(s)) => if let Some(other) = set_of(b) {
            s.symmetric_update(&other)?;
            return Ok(a.clone());
        },
        (_, V::Inst(i)) => {
            if let Some(out) = call_special(a, op_names(op).3, &[b.clone()])? {
                if !matches!(out, V::NotImplemented) {
                    return Ok(out);
                }
            }
            if !has_special(a, op_names(op).1) {
                let base = i.base();
                if let V::List(_) | V::Dict(_) | V::Set(_) | V::ByteArray(_) | V::Deque(_) = base {
                    in_place_slow(op, &base, b)?;
                    return Ok(a.clone());
                }
            }
        }
        (_, V::Obj(_)) => if let Some(out) = call_special(a, op_names(op).3, &[b.clone()])? {
            if !matches!(out, V::NotImplemented) {
                return Ok(out);
            }
        },
        _ => {}
    }
    if is_object(a) || is_object(b) {
        if let Some(out) = exact_binary(op, a, b)? {
            return Ok(out);
        }
        if let Some(out) = object_binary(op, a, b)? {
            return Ok(out);
        }
    }
    match binary_builtin(op, a, b)? {
        Some(v) => Ok(v),
        None => Err(bad_operands(op, a, b, true)),
    }
}

// pow(a, b, m)
pub fn power_mod(a: &V, b: &V, m: &V) -> R<V> {
    if let V::None = m {
        return binary(Op::Pow, a, b);
    }
    if let (Some(x), Some(y), Some(z)) = (small(a), small(b), small(m)) {
        return Ok(V::Int(power_modulo(x, y, z)?));
    }
    for (v, name, other) in [(a, n::__pow__, b), (b, n::__rpow__, a)] {
        if let Some(out) = call_special(v, name, &[other.clone(), m.clone()])? {
            if !matches!(out, V::NotImplemented) {
                return Ok(out);
            }
        }
    }
    let is_int = |v: &V| matches!(plain(v), V::Int(_) | V::Big(_) | V::Bool(_));
    if [a, b, m].iter().any(|v| matches!(plain(v), V::Float(_))) {
        return Err(type_error("pow() 3rd argument not allowed unless all arguments are integers"));
    }
    if !is_int(a) || !is_int(b) || !is_int(m) {
        return Err(type_error(&format!(
            "unsupported operand type(s) for ** or pow(): '{}', '{}', '{}'", type_name(a), type_name(b), type_name(m))));
    }
    let (x, y, z) = (big_of(a)?, big_of(b)?, big_of(m)?);
    if z.is_zero() {
        return Err(value_error("pow() 3rd argument cannot be 0"));
    }
    let (mut base, mut exp) = (x.divmod(&z).1, y);
    if exp.is_negative() {
        let (mut a, mut b) = (base, z.clone());
        let (mut s, mut t) = (Big::from_i64(1), Big::from_i64(0));
        while !b.is_zero() {
            let (q, r) = a.divmod(&b);
            a = b;
            b = r;
            let next = s.sub(&q.mul(&t));
            s = t;
            t = next;
        }
        if a.to_i64() != Some(1) {
            return Err(value_error("base is not invertible for the given modulus"));
        }
        base = s.divmod(&z).1;
        exp = exp.neg();
    }
    let mut acc = Big::from_i64(1).divmod(&z).1;
    let bits = exp.bit_length();
    let mut i = bits;
    while i > 0 {
        i -= 1;
        acc = acc.mul(&acc).divmod(&z).1;
        if !exp.shr(i).bits(&Big::from_i64(1), '&').is_zero() {
            acc = acc.mul(&base).divmod(&z).1;
        }
    }
    Ok(acc.into_v())
}

pub fn divmod_v(a: &V, b: &V) -> R<V> {
    if is_object(a) || is_object(b) {
        for (v, name, other) in [(a, n::__divmod__, b), (b, n::__rdivmod__, a)] {
            if let Some(out) = call_special(v, name, &[other.clone()])? {
                if !matches!(out, V::NotImplemented) {
                    return Ok(out);
                }
            }
        }
    }
    Ok(pair(binary(Op::FloorDiv, a, b)?, binary(Op::Mod, a, b)?))
}

pub fn neg_v(v: &V) -> R<V> {
    match v {
        V::Int(i) => match i.checked_neg() {
            Some(i) => Ok(V::Int(i)),
            None => Ok(Big::from_i64(*i).neg().into_v()),
        },
        V::Float(x) => Ok(V::Float(-*x)),
        V::Bool(b) => Ok(V::Int(-(*b as i64))),
        V::Big(b) => Ok(b.neg().into_v()),
        V::Complex(c) => Ok(complex(-c.0, -c.1)),
        _ => unary(v, n::__neg__, "-", neg_v),
    }
}

pub fn pos_v(v: &V) -> R<V> {
    match v {
        V::Int(_) | V::Float(_) | V::Big(_) | V::Complex(_) => Ok(v.clone()),
        V::Bool(b) => Ok(V::Int(*b as i64)),
        _ => unary(v, n::__pos__, "+", pos_v),
    }
}

pub fn invert_v(v: &V) -> R<V> {
    match v {
        V::Int(i) => Ok(V::Int(!*i)),
        V::Bool(b) => {
            deprecated("Bitwise inversion '~' on bool is deprecated and will be removed in Python 3.16. This returns the bitwise inversion of the underlying int object and is usually not what you expect from the negation of a bool object. Use the 'not' operator for boolean negation or ~int(x) for the bitwise inversion of the underlying int.")?;
            Ok(V::Int(!(*b as i64)))
        }
        V::Big(b) => Ok(b.neg().sub(&Big::from_i64(1)).into_v()),
        _ => unary(v, n::__invert__, "~", invert_v),
    }
}

fn unary(v: &V, name: u32, sign: &str, plain_op: fn(&V) -> R<V>) -> R<V> {
    if let Some(out) = call_special(v, name, &[])? {
        return Ok(out);
    }
    match (v, plain(v)) {
        (V::Inst(_), base) if !matches!(base, V::Inst(_)) => plain_op(&base),
        _ => Err(type_error(&format!("bad operand type for unary {}: '{}'", sign, type_name(v)))),
    }
}

pub fn abs_v(v: &V) -> R<V> {
    match v {
        V::Int(i) => if *i < 0 { neg_v(v) } else { Ok(v.clone()) },
        V::Float(x) => Ok(V::Float(x.abs())),
        V::Bool(b) => Ok(V::Int(*b as i64)),
        V::Big(b) => if b.is_negative() { neg_v(v) } else { Ok(v.clone()) },
        V::Complex(c) => Ok(V::Float(hypot(c.0, c.1))),
        _ => match call_special(v, n::__abs__, &[])? {
            Some(out) => Ok(out),
            None => match (v, plain(v)) {
                (V::Inst(_), base) if !matches!(base, V::Inst(_)) => abs_v(&base),
                _ => Err(type_error(&format!("bad operand type for abs(): '{}'", type_name(v)))),
            },
        },
    }
}

#[inline]
pub fn truth(v: &V) -> R<bool> {
    match v {
        V::Bool(b) => Ok(*b),
        V::None => Ok(false),
        V::Int(i) => Ok(*i != 0),
        V::Float(x) => Ok(*x != 0.0),
        V::Str(s) => Ok(!s.is_empty()),
        V::List(l) => Ok(!l.is_empty()),
        _ => truth_slow(v),
    }
}

// What __bool__() gave, and what __len__() gave where there is no __bool__()
pub fn bool_of(out: &V) -> R<bool> {
    match out {
        V::Bool(b) => Ok(*b),
        other => Err(type_error(&format!("__bool__ should return bool, returned {}", type_name(other)))),
    }
}

pub fn has_len(out: &V) -> R<bool> {
    let n = to_index(out)?;
    if n < 0 {
        return Err(value_error("__len__() should return >= 0"));
    }
    Ok(n > 0)
}

fn truth_slow(v: &V) -> R<bool> {
    Ok(match v {
        V::Complex(c) => c.0 != 0.0 || c.1 != 0.0,
        V::Bytes(b) => !b.is_empty(),
        V::ByteArray(b) => !b.borrow().is_empty(),
        V::Tuple(t) => !t.is_empty(),
        V::Dict(d) => !d.is_empty(),
        V::Deque(d) => d.len() > 0,
        V::Set(s) | V::Frozen(s) => !s.is_empty(),
        V::Range(r) => r.len() > 0,
        V::View(view) => !view.1.is_empty(),
        V::NotImplemented => return Err(type_error("NotImplemented should not be used in a boolean context")),
        V::Inst(_) | V::Obj(_) | V::Class(_) => {
            if let Some(out) = call_special(v, n::__bool__, &[])? {
                return bool_of(&out);
            }
            if let Some(out) = call_special(v, n::__len__, &[])? {
                return has_len(&out);
            }
            match plain(v) {
                V::Inst(_) | V::Obj(_) | V::Class(_) => true,
                base => truth(&base)?,
            }
        }
        _ => true,
    })
}

// Comparisons

pub fn same(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::None, V::None) | (V::NotImplemented, V::NotImplemented) | (V::Ellipsis, V::Ellipsis) => true,
        (V::Bool(x), V::Bool(y)) => *x == *y,
        (V::Int(x), V::Int(y)) => *x == *y,
        (V::Float(x), V::Float(y)) => x.to_bits() == y.to_bits(),
        (V::Str(x), V::Str(y)) => x.same(y),
        (V::Class(x), V::Class(y)) => x.same(y),
        _ => {
            let at = identity(a);
            at != 0 && at == identity(b)
        }
    }
}

// Where a value is, or 0 for one that isn't shared
pub fn identity(v: &V) -> usize {
    match v {
        V::Big(x) => address(&**x),
        V::Complex(x) => address(&**x),
        V::Bytes(x) => address(&**x),
        V::ByteArray(x) => address(&**x),
        V::Tuple(x) => match x.first() {
            Some(first) => address(first),
            None => 1,
        },
        V::List(x) => x.address(),
        V::Dict(x) => x.address(),
        V::Deque(x) => address(&**x),
        V::Set(x) | V::Frozen(x) => x.address(),
        V::Range(x) => address(&**x),
        V::Slice(x) => address(&**x),
        V::View(x) => address(&**x),
        V::Func(x) => address(&**x),
        V::Bound(x) => address(&**x),
        V::Class(x) => x.address(),
        V::Inst(x) => address(&**x),
        V::Obj(x) => x.address(),
        V::Iter(x) => x.0.address(),
        V::Module(x) => address(&**x),
        V::Property(x) => address(&**x),
        V::Static(x) | V::ClassMethod(x) => address(&**x),
        V::Super(x) => address(&**x),
        V::File(x) => x.address(),
        _ => 0,
    }
}

// id()
pub fn id(v: &V) -> i64 {
    match v {
        V::None => 16,
        V::Bool(b) => 32 + 16 * *b as i64,
        V::Int(i) => i.wrapping_mul(32) & 0x7fff_ffff_ffff | 1 << 48,
        V::Float(x) => (x.to_bits() >> 3) as i64 & 0x7fff_ffff_ffff | 1 << 49,
        V::Str(s) => (hash_bytes(s.as_bytes()) >> 8) as i64 | 1 << 56,
        _ => identity(v) as i64,
    }
}

#[inline]
pub fn eq(a: &V, b: &V) -> R<bool> {
    match (a, b) {
        (V::Int(x), V::Int(y)) => Ok(*x == *y),
        (V::Str(x), V::Str(y)) => Ok(x.same(y)),
        (V::None, V::None) => Ok(true),
        (V::Tuple(x), V::Tuple(y)) => if x.same(y) { Ok(true) } else if x.differs(y) { Ok(false) } else { equal_items(x, y) },
        _ => eq_slow(a, b),
    }
}

// `a == n`
#[inline]
pub fn eq_int(a: &V, n: i64) -> R<bool> {
    match a {
        V::Int(i) => Ok(*i == n),
        _ => eq_slow(a, &V::Int(n)),
    }
}

// Whether nothing but itself is equal to an object
fn is_only_itself(v: &V) -> bool {
    match v {
        V::Inst(i) => i.is_plainly_equal() && i.is_bare(),
        V::Obj(o) => {
            let class = o.class();
            class.is_program() && class.layout() == k::OBJECT && class.is_plainly_equal()
        }
        _ => false,
    }
}

// `a == b` for objects whose classes say nothing about it
fn equal_objects(a: &V, b: &V) -> Option<bool> {
    match (is_object(a), is_object(b)) {
        (true, true) if is_only_itself(a) && is_only_itself(b) => Some(identity(a) == identity(b)),
        (true, false) if is_only_itself(a) => Some(false),
        (false, true) if is_only_itself(b) => Some(false),
        _ => None,
    }
}

fn eq_slow(a: &V, b: &V) -> R<bool> {
    // A list can have itself in it.
    if is_deep() {
        return Err(too_deep());
    }
    if let (V::Inst(x), V::Inst(y)) = (a, b) {
        if x.is_plainly_equal() && y.is_plainly_equal() {
            if Rc::ptr_eq(x, y) {
                return Ok(true);
            }
            return if x.is_bare() || y.is_bare() { Ok(false) } else { eq(&x.base(), &y.base()) };
        }
    }
    if is_object(a) || is_object(b) {
        if let Some(out) = equal_objects(a, b) {
            return Ok(out);
        }
        if let Some(out) = exact_order("==", a, b)? {
            return Ok(out);
        }
        // As CPython, which takes an object as equal to itself
        if identity(a) == identity(b) && matches!(a, V::Inst(_) | V::Obj(_)) && !has_special(a, n::__eq__) {
            return Ok(true);
        }
        return truth(&rich_eq(a, b, false)?);
    }
    equal_builtin(a, b)
}

fn number_order(a: &V, b: &V) -> R<Option<f64>> {
    let sign = |o: std::cmp::Ordering| match o {
        std::cmp::Ordering::Less => -1.0,
        std::cmp::Ordering::Equal => 0.0,
        std::cmp::Ordering::Greater => 1.0,
    };
    Ok(Some(match (a, b) {
        (V::Float(x), V::Float(y)) => num_order(Num::F(*x), Num::F(*y)),
        (V::Float(x), V::Int(y)) => num_order(Num::F(*x), Num::I(*y)),
        (V::Int(x), V::Float(y)) => num_order(Num::I(*x), Num::F(*y)),
        (V::Int(x), V::Int(y)) => num_order(Num::I(*x), Num::I(*y)),
        (V::Bool(x), _) => return number_order(&V::Int(*x as i64), b),
        (_, V::Bool(y)) => return number_order(a, &V::Int(*y as i64)),
        (V::Big(x), V::Big(y)) => sign(x.compare(y)),
        (V::Big(x), V::Int(_)) => if x.is_negative() { -1.0 } else { 1.0 },
        (V::Int(_), V::Big(y)) => if y.is_negative() { 1.0 } else { -1.0 },
        (V::Big(x), V::Float(y)) => if !is_finite(*y) {
            if *y != *y { f64::NAN } else if *y > 0.0 { -1.0 } else { 1.0 }
        } else {
            let order = sign(x.compare(&Big::from_f64(*y)));
            if order == 0.0 { 0.0 - (*y - y.trunc()) } else { order }
        },
        (V::Float(_), V::Big(_)) => match number_order(b, a)? {
            Some(o) => -o,
            None => return Ok(None),
        },
        _ => return Ok(None),
    }))
}

fn equal_builtin(a: &V, b: &V) -> R<bool> {
    match (a, b) {
        (V::Tuple(x), V::Tuple(y)) => return if x.same(y) { Ok(true) } else if x.differs(y) { Ok(false) } else { equal_items(x, y) },
        (V::Bytes(x), V::Bytes(y)) => return Ok(x == y),
        (V::Str(x), V::Str(y)) => return Ok(x.same(y)),
        (V::Str(_), _) | (_, V::Str(_)) => return Ok(false),
        _ => {}
    }
    if let Some(o) = number_order(a, b)? {
        return Ok(o == 0.0);
    }
    match (a, b) {
        (V::List(x), V::List(y)) => x.equal(y),
        (V::Deque(x), V::Deque(y)) => equal_items(&x.list(), &y.list()),
        (V::Dict(x), V::Dict(y)) => x.equal(y),
        (V::Set(x) | V::Frozen(x), V::Set(y) | V::Frozen(y)) => x.equal(y),
        (V::Range(x), V::Range(y)) => (**x).equal(y),
        (V::Bytes(_) | V::ByteArray(_), V::Bytes(_) | V::ByteArray(_)) => with_bytes(a, |a| with_bytes(b, |b| Ok(a == b))),
        (V::Complex(_), _) | (_, V::Complex(_)) => match (complex_of(a)?, complex_of(b)?) {
            (Some(x), Some(y)) => Ok(x.0 == y.0 && x.1 == y.1),
            _ => Ok(false),
        },
        (V::Slice(x), V::Slice(y)) => Ok(eq(&x.0, &y.0)? && eq(&x.1, &y.1)? && eq(&x.2, &y.2)?),
        (V::Bound(x), V::Bound(y)) => Ok(same(&x.0, &y.0) && same(&x.1, &y.1)),
        (V::View(x), _) if x.0 != 'v' => match (set_of(a), set_of(b)) {
            (Some(x), Some(y)) => x.equal(&y),
            _ => Ok(false),
        },
        (_, V::View(_)) if matches!(a, V::Set(_) | V::Frozen(_)) => equal_builtin(b, a),
        _ => Ok(same(a, b)),
    }
}

// `a == b` as an object's __eq__ gives it, or its negation
fn rich_eq(a: &V, b: &V, negate: bool) -> R<V> {
    if negate {
        for (v, other) in [(a, b), (b, a)] {
            if let Some(out) = call_special(v, n::__ne__, std::slice::from_ref(other))? {
                if !matches!(out, V::NotImplemented) {
                    return Ok(out);
                }
            }
        }
    }
    let mut pairs = [(a, b), (b, a)];
    if is_object(a) && is_object(b) {
        let (x, y) = (class_of(a), class_of(b));
        if !x.same(&y) && y.is_a(&x) {
            pairs = [(b, a), (a, b)];
        }
    }
    for (v, other) in pairs {
        if let Some(out) = call_special(v, n::__eq__, std::slice::from_ref(other))? {
            if !matches!(out, V::NotImplemented) {
                return if negate { Ok(V::Bool(!truth(&out)?)) } else { Ok(out) };
            }
        }
    }
    let (x, y) = (base_of(a), base_of(b));
    let (x, y) = (x.as_ref().unwrap_or(a), y.as_ref().unwrap_or(b));
    let out = if is_object(x) || is_object(y) { same(x, y) } else { equal_builtin(x, y)? };
    Ok(V::Bool(out != negate))
}

#[cold]
fn unordered(op: &str, a: &V, b: &V) -> Exc {
    no_order(op, &type_name(a), &type_name(b))
}

// `<`, `<=`, `>` or `>=`
#[inline]
pub fn compare(op: &str, a: &V, b: &V) -> R<bool> {
    match (a, b) {
        (V::Int(x), V::Int(y)) => Ok(holds(op, num_order(Num::I(*x), Num::I(*y)))),
        (V::Float(x), V::Float(y)) => Ok(holds(op, num_order(Num::F(*x), Num::F(*y)))),
        _ => compare_slow(op, a, b),
    }
}

#[inline]
pub fn lt(a: &V, b: &V) -> R<bool> {
    match (a, b) {
        (V::Int(x), V::Int(y)) => Ok(*x < *y),
        (V::Float(x), V::Float(y)) => Ok(*x < *y),
        (V::Str(x), V::Str(y)) => Ok(str_order(x, y) < 0),
        _ => compare_slow("<", a, b),
    }
}

macro_rules! order {
    ($name:ident, $op:tt, $text:expr) => {
        #[inline]
        pub fn $name(a: &V, b: &V) -> R<bool> {
            match (a, b) {
                (V::Int(x), V::Int(y)) => Ok(*x $op *y),
                (V::Float(x), V::Float(y)) => Ok(*x $op *y),
                _ => compare_slow($text, a, b),
            }
        }
    };
}

order!(le, <=, "<=");
order!(gt, >, ">");
order!(ge, >=, ">=");

#[inline]
pub fn ne(a: &V, b: &V) -> R<bool> {
    match (a, b) {
        (V::Int(x), V::Int(y)) => Ok(*x != *y),
        (V::Str(x), V::Str(y)) => Ok(!x.same(y)),
        (V::None, V::None) => Ok(false),
        _ => {
            if !is_object(a) && !is_object(b) {
                return Ok(!eq_slow(a, b)?);
            }
            if let Some(out) = equal_objects(a, b) {
                return Ok(!out);
            }
            match exact_order("!=", a, b)? {
                Some(out) => Ok(out),
                None => truth(&rich_eq(a, b, true)?),
            }
        }
    }
}

#[inline]
fn holds(op: &str, order: f64) -> bool {
    match op {
        "<" => order < 0.0,
        "<=" => order <= 0.0,
        ">" => order > 0.0,
        _ => order >= 0.0,
    }
}

fn compare_slow(op: &str, a: &V, b: &V) -> R<bool> {
    if is_deep() {
        return Err(too_deep());
    }
    if is_object(a) || is_object(b) {
        return match exact_order(op, a, b)? {
            Some(out) => Ok(out),
            None => truth(&rich(op, a, b)?),
        };
    }
    compare_builtin(op, a, b)
}

fn compare_builtin(op: &str, a: &V, b: &V) -> R<bool> {
    if let Some(o) = number_order(a, b)? {
        return Ok(holds(op, o));
    }
    match (a, b) {
        (V::Str(x), V::Str(y)) => Ok(holds(op, str_order(x, y) as f64)),
        (V::Tuple(x), V::Tuple(y)) => compare_items(op, x, y),
        (V::List(x), V::List(y)) => {
            let (x, y) = (x.0.borrow().clone(), y.0.borrow().clone());
            compare_items(op, &x, &y)
        }
        (V::Deque(x), V::Deque(y)) => compare_items(op, &x.list(), &y.list()),
        (V::Bytes(_) | V::ByteArray(_), V::Bytes(_) | V::ByteArray(_)) => {
            Ok(holds(op, with_bytes(a, |a| with_bytes(b, |b| Ok(bytes_order(a, b))))? as f64))
        }
        _ => match (set_of(a), set_of(b)) {
            (Some(x), Some(y)) => match op {
                "<" => x.less(&y),
                "<=" => x.is_subset(&y),
                ">" => y.less(&x),
                _ => y.is_subset(&x),
            },
            _ => Err(unordered(op, a, b)),
        },
    }
}

fn compare_items(op: &str, a: &[V], b: &[V]) -> R<bool> {
    let mut i = 0;
    while i < a.len() && i < b.len() {
        if !eq(&a[i], &b[i])? {
            return compare(op, &a[i], &b[i]);
        }
        i += 1;
    }
    Ok(holds(op, a.len() as f64 - b.len() as f64))
}

// A comparison whose result may be any object
pub fn rich(op: &str, a: &V, b: &V) -> R<V> {
    if !is_object(a) && !is_object(b) {
        return Ok(V::Bool(match op {
            "==" => eq(a, b)?,
            "!=" => !eq(a, b)?,
            _ => compare_builtin(op, a, b)?,
        }));
    }
    if let Some(out) = exact_order(op, a, b)? {
        return Ok(V::Bool(out));
    }
    let (name, back) = match op {
        "==" => return rich_eq(a, b, false),
        "!=" => return rich_eq(a, b, true),
        "<" => (n::__lt__, n::__gt__),
        "<=" => (n::__le__, n::__ge__),
        ">" => (n::__gt__, n::__lt__),
        _ => (n::__ge__, n::__le__),
    };
    let mut calls = [(a, name, b), (b, back, a)];
    if is_object(a) && is_object(b) {
        let (x, y) = (class_of(a), class_of(b));
        if !x.same(&y) && y.is_a(&x) {
            calls = [(b, back, a), (a, name, b)];
        }
    }
    for (v, name, other) in calls {
        if let Some(out) = call_special(v, name, &[other.clone()])? {
            if !matches!(out, V::NotImplemented) {
                return Ok(out);
            }
        }
    }
    let (x, y) = (plain(a), plain(b));
    if is_object(&x) || is_object(&y) {
        return Err(unordered(op, a, b));
    }
    match compare_builtin(op, &x, &y) {
        Ok(out) => Ok(V::Bool(out)),
        Err(_) => Err(unordered(op, a, b)),
    }
}

pub fn hash_v(v: &V) -> R<i64> {
    let at = |v: &V| {
        let h = (identity(v) >> 4) as i64;
        if h == -1 { -2 } else { h }
    };
    Ok(match v {
        V::Int(i) => hash_int(*i),
        V::Str(s) => s.hash()?,
        V::None => NONE_HASH,
        V::Bool(b) => *b as i64,
        V::Float(x) => hash_float(*x),
        V::Big(b) => hash_big(b),
        V::Complex(c) => {
            let h = hash_float(c.0).wrapping_add(hash_float(c.1).wrapping_mul(1000003));
            if h == -1 { -2 } else { h }
        }
        V::Bytes(b) => Str::new("").hash()? ^ hash_bytes(b) as i64,
        V::Tuple(items) => {
            let kept = items.hash().get();
            if kept != -1 {
                return Ok(kept);
            }
            let mut h = TupleHash::new();
            // An object of the program may have another hash the next time.
            let mut stays = true;
            for x in items.iter() {
                h.add(match x {
                    V::Int(i) => hash_int(*i),
                    V::Str(s) => s.hash()?,
                    V::Inst(i) if i.kept_hash().get() != -1 => {
                        stays = stays && i.is_plainly_equal();
                        i.kept_hash().get()
                    }
                    V::Tuple(inner) => {
                        let one = hash_v(x)?;
                        stays = stays && inner.hash().get() != -1;
                        one
                    }
                    V::None | V::Bool(_) | V::Float(_) | V::Big(_) | V::Bytes(_) => hash_v(x)?,
                    _ => {
                        stays = false;
                        hash_v(x)?
                    }
                });
            }
            let out = h.end();
            if stays {
                items.hash().set(out);
            }
            out
        }
        V::Slice(s) => {
            let mut h = TupleHash::new();
            for x in [&s.0, &s.1, &s.2] {
                h.add(hash_v(x)?);
            }
            h.end()
        }
        V::Frozen(s) => s.frozen_hash()?,
        V::Range(r) => r.hash()?,
        V::List(_) | V::Dict(_) | V::Set(_) | V::ByteArray(_) | V::Deque(_) => return Err(unhashable(&type_name(v))),
        V::View(view) if view.0 != 'v' => return Err(unhashable(&type_name(v))),
        V::Bound(b) => hash_v(&b.0)? ^ (identity(&b.1) >> 4) as i64,
        V::Class(c) if c.meta().is_none() => {
            let h = (c.address() >> 4) as i64;
            if h == -1 { -2 } else { h }
        }
        V::Inst(_) | V::Obj(_) | V::Class(_) => {
            if let V::Inst(i) = v {
                if i.kept_hash().get() != -1 {
                    return Ok(i.kept_hash().get());
                }
            }
            if let Some(h) = exact_hash(v)? {
                return Ok(h);
            }
            if let Some(out) = call_special(v, n::__hash__, &[])? {
                return match &out {
                    V::Int(i) => Ok(if *i == -1 { -2 } else { *i }),
                    V::Big(_) | V::Bool(_) => hash_v(&out),
                    _ => Err(type_error("__hash__ method should return an integer")),
                };
            }
            if !matches!(v, V::Class(_)) {
                if let Some(V::None) = class_of(v).lookup(n::__hash__) {
                    return Err(unhashable(&type_name(v)));
                }
            }
            match plain(v) {
                V::Inst(_) | V::Obj(_) | V::Class(_) => at(v),
                base => {
                    let h = hash_v(&base)?;
                    if let (V::Inst(i), V::Tuple(_)) = (v, &base) {
                        i.kept_hash().set(h);
                    }
                    return Ok(h);
                }
            }
        }
        _ => at(v),
    })
}

// Items

// operator.index()
pub fn index_number(v: &V) -> R<V> {
    match (v, plain(v)) {
        (V::Int(_) | V::Big(_), _) | (V::Inst(_), V::Int(_) | V::Big(_)) => Ok(v.clone()),
        (V::Bool(b), _) => Ok(V::Int(*b as i64)),
        _ => match index_value(v)? {
            Some(out) => Ok(out),
            None => Err(type_error(&format!("'{}' object cannot be interpreted as an integer", type_name(v)))),
        },
    }
}

// What __index__() of an object gives, which must be an int
pub fn index_value(v: &V) -> R<Option<V>> {
    let out = match call_special(v, n::__index__, &[])? {
        Some(out) => out,
        None => return Ok(None),
    };
    match (&out, plain(&out)) {
        (V::Int(_) | V::Big(_), _) => Ok(Some(out)),
        (V::Bool(_), _) | (V::Inst(_), V::Int(_) | V::Big(_)) => {
            deprecated(&format!("__index__ returned non-int (type {}).  The ability to return an instance of a strict subclass of int \
is deprecated, and may not be allowed in a future version of Python.", type_name(&out)))?;
            Ok(Some(pos_v(&plain(&out))?))
        }
        _ => Err(type_error(&format!("__index__ returned non-int (type {})", type_name(&out)))),
    }
}

pub fn index_of(v: &V) -> R<Option<i64>> {
    match v {
        V::Int(i) => Ok(Some(*i)),
        V::Bool(b) => Ok(Some(*b as i64)),
        V::Big(_) => Err(index_error("cannot fit 'int' into an index-sized integer")),
        V::Inst(_) | V::Obj(_) => {
            // An int is its own index, whatever its class says.
            match plain(v) {
                V::Inst(_) | V::Obj(_) => {}
                base => if let found @ Some(_) = index_of(&base)? {
                    return Ok(found);
                },
            }
            match index_value(v)? {
                Some(out) => index_of(&out),
                None => Ok(None),
            }
        }
        _ => Ok(None),
    }
}

// An int where one is needed, as for range()
#[inline]
pub fn to_index(v: &V) -> R<i64> {
    if let V::Int(i) = v {
        return Ok(*i);
    }
    match index_of(v)? {
        Some(i) => Ok(i),
        None => Err(type_error(&format!("'{}' object cannot be interpreted as an integer", type_name(v)))),
    }
}

pub fn slice_part(v: &V) -> R<Option<i64>> {
    match v {
        V::None => Ok(None),
        V::Big(b) => Ok(Some(if b.is_negative() { i64::MIN } else { i64::MAX })),
        _ => match index_of(v)? {
            Some(i) => Ok(Some(i)),
            None => Err(type_error("slice indices must be integers or None or have an __index__ method")),
        },
    }
}

pub fn slice_parts(s: &(V, V, V)) -> R<(Option<i64>, Option<i64>, i64)> {
    let step = match slice_part(&s.2)? {
        Some(i) => i,
        None => 1,
    };
    Ok((slice_part(&s.0)?, slice_part(&s.1)?, step))
}

// The index that a key is, for a list or a text
#[inline]
pub fn item_index(key: &V, kind: &str) -> R<i64> {
    if let V::Int(i) = key {
        return Ok(*i);
    }
    match index_of(key)? {
        Some(i) => Ok(i),
        None => Err(type_error(&if kind == "str" {
            format!("string indices must be integers, not '{}'", type_name(key))
        } else {
            format!("{} indices must be integers or slices, not {}", kind, type_name(key))
        })),
    }
}

fn bad_index(v: &V, key: &V) -> Exc {
    type_error(&format!("{} indices must be integers or slices, not {}", type_name(v), type_name(key)))
}

#[inline]
pub fn getitem(v: &V, key: &V) -> R<V> {
    match (v, key) {
        (V::List(l), V::Int(i)) => l.get(*i),
        (V::Tuple(t), V::Int(i)) => match t.get(place(*i, t.len())) {
            Some(v) => Ok(v.clone()),
            None => Err(index_error("tuple index out of range")),
        },
        (V::Dict(d), _) => d.get(key),
        (V::Obj(o), V::Int(i)) => match o.as_array() {
            Some(a) => a.get_item(*i),
            None => getitem_slow(v, key),
        },
        _ => getitem_slow(v, key),
    }
}

#[inline(never)]
fn getitem_slow(v: &V, key: &V) -> R<V> {
    match v {
        V::Deque(d) => match index_of(key)? {
            Some(i) => d.get(i),
            None => Err(type_error(&format!("sequence index must be integer, not '{}'", type_name(key)))),
        },
        V::List(l) => match key {
            V::Slice(s) => {
                let (a, b, step) = slice_parts(s)?;
                Ok(V::List(l.slice(a, b, step)?))
            }
            _ => match index_of(key)? {
                Some(i) => l.get(i),
                None => Err(bad_index(v, key)),
            },
        },
        V::Tuple(t) => match key {
            V::Slice(s) => {
                let (a, b, step) = slice_parts(s)?;
                let mut out = Vec::new();
                for i in slice_places(t.len(), a, b, step)? {
                    out.push(t[i].clone());
                }
                Ok(tuple(out))
            }
            _ => match index_of(key)? {
                Some(i) => match t.get(place(i, t.len())) {
                    Some(v) => Ok(v.clone()),
                    None => Err(index_error("tuple index out of range")),
                },
                None => Err(bad_index(v, key)),
            },
        },
        V::Str(text) => match key {
            V::Slice(s) => {
                let (a, b, step) = slice_parts(s)?;
                Ok(V::Str(text.slice(a, b, step)?))
            }
            _ => match index_of(key)? {
                Some(i) => Ok(V::Str(text.get(i)?)),
                None => Err(type_error(&format!("string indices must be integers, not '{}'", type_name(key)))),
            },
        },
        V::Bytes(_) | V::ByteArray(_) => {
            match key {
                V::Slice(s) => {
                    let (a, b, step) = slice_parts(s)?;
                    let out = with_bytes(v, |bytes| {
                        if step == 1 {
                            let len = bytes.len() as i64;
                            let (a, b) = (clamp(a, 0, len) as usize, clamp(b, len, len) as usize);
                            return Ok(if a < b { bytes[a..b].to_vec() } else { Vec::new() });
                        }
                        Ok(slice_places(bytes.len(), a, b, step)?.iter().map(|i| bytes[*i]).collect())
                    })?;
                    Ok(like_bytes(v, out))
                }
                _ => match index_of(key)? {
                    Some(i) => with_bytes(v, |bytes| match bytes.get(place(i, bytes.len())) {
                        Some(b) => Ok(V::Int(*b as i64)),
                        None => Err(index_error("index out of range")),
                    }),
                    None => Err(bad_index(v, key)),
                },
            }
        }
        V::Range(r) => match key {
            V::Slice(s) => {
                let (a, b, step) = slice_parts(s)?;
                Ok(r.slice(a, b, step)?.to_v())
            }
            _ => match index_of(key)? {
                Some(i) => Ok(V::Int(r.get(i)?)),
                None => Err(bad_index(v, key)),
            },
        },
        V::Inst(_) | V::Obj(_) => {
            if let Some(out) = call_special(v, n::__getitem__, &[key.clone()])? {
                return Ok(out);
            }
            match plain(v) {
                V::Inst(_) | V::Obj(_) => Err(type_error(&format!("'{}' object is not subscriptable", type_name(v)))),
                V::Dict(d) => match d.find(key)? {
                    Some(x) => Ok(x),
                    None => match call_special(v, n::__missing__, &[key.clone()])? {
                        Some(x) => Ok(x),
                        None => d.miss(key),
                    },
                },
                base => getitem(&base, key),
            }
        }
        V::Class(c) => {
            if let Some(out) = call_special(v, n::__getitem__, &[key.clone()])? {
                return Ok(out);
            }
            if let Some(f) = c.lookup(n::__class_getitem__) {
                if let V::ClassMethod(f) = &f {
                    return call(f, &[v.clone(), key.clone()], &[]);
                }
            }
            if c.id() == k::UNION {
                if matches!(key, V::Tuple(items) if items.is_empty()) {
                    return Err(type_error("Cannot take a Union of no types."));
                }
                return make_union(&if let V::Tuple(_) = key { key.clone() } else { tuple(vec![key.clone()]) });
            }
            // A class of the program inherits this from a builtin one.
            let id = if c.is_program() { c.layout() } else { c.id() };
            if (id == k::TYPE && !c.is_program()) || matches!(id, k::LIST | k::TUPLE | k::DICT | k::SET | k::FROZENSET | k::DEQUE | k::DEFAULTDICT
                | k::ORDERED_DICT | k::GENERATOR | k::COROUTINE | k::ASYNC_GENERATOR | k::MEMORYVIEW | k::SLICE | k::BASE_EXCEPTION_GROUP) {
                return Ok(generic_alias(v, key));
            }
            Err(type_error(&format!("type '{}' is not subscriptable", c.name().as_str())))
        }
        _ => Err(type_error(&format!("'{}' object is not subscriptable", type_name(v)))),
    }
}

// v[a:b:c]
pub fn getslice(v: &V, a: Option<i64>, b: Option<i64>, step: i64) -> R<V> {
    match v {
        V::List(l) => Ok(V::List(l.slice(a, b, step)?)),
        V::Str(s) => Ok(V::Str(s.slice(a, b, step)?)),
        _ => {
            let part = |i: Option<i64>| match i {
                Some(i) => V::Int(i),
                None => V::None,
            };
            getitem(v, &V::Slice(Rc::new((part(a), part(b), if step == 1 { V::None } else { V::Int(step) }))))
        }
    }
}

pub fn slice_of(a: V, b: V, c: V) -> V {
    V::Slice(Rc::new((a, b, c)))
}

#[inline]
pub fn setitem(v: &V, key: &V, x: &V) -> R<()> {
    match (v, key) {
        (V::List(l), V::Int(i)) => l.set(*i, x.clone()),
        (V::Dict(d), _) => d.set(key.clone(), x.clone()),
        (V::Obj(o), V::Int(i)) => match o.as_array() {
            Some(a) => a.set_item(*i, x),
            None => setitem_slow(v, key, x),
        },
        _ => setitem_slow(v, key, x),
    }
}

fn setitem_slow(v: &V, key: &V, x: &V) -> R<()> {
    match v {
        V::List(l) => match key {
            V::Slice(s) => {
                let (a, b, step) = slice_parts(s)?;
                let more = match each(x) {
                    Ok(items) => gather(items)?,
                    Err(_) => return Err(type_error("must assign iterable to extended slice")),
                };
                l.set_slice(a, b, step, more)
            }
            _ => match index_of(key)? {
                Some(i) => l.set(i, x.clone()),
                None => Err(bad_index(v, key)),
            },
        },
        V::Deque(d) => match index_of(key)? {
            Some(i) => d.set(i, x.clone()),
            None => Err(type_error(&format!("sequence index must be integer, not '{}'", type_name(key)))),
        },
        V::ByteArray(bytes) => match key {
            V::Slice(s) => {
                let (a, b, step) = slice_parts(s)?;
                let more: Vec<i64> = match x {
                    V::Bytes(_) | V::ByteArray(_) => bytes_of(x)?.iter().map(|b| *b as i64).collect(),
                    _ => {
                        let mut out = Vec::new();
                        for y in collect(x)? {
                            out.push(byte_of(&y)? as i64);
                        }
                        out
                    }
                };
                let items = List::of(bytes.borrow().iter().map(|b| *b as i64).collect());
                items.set_slice(a, b, step, more)?;
                *bytes.borrow_mut() = items.0.borrow().iter().map(|b| *b as u8).collect();
                Ok(())
            }
            _ => {
                let i = match index_of(key)? {
                    Some(i) => i,
                    None => return Err(type_error(&format!("bytearray indices must be integers or slices, not {}", type_name(key)))),
                };
                let b = byte_of(x)?;
                let mut bytes = bytes.borrow_mut();
                let at = place(i, bytes.len());
                match bytes.get_mut(at) {
                    Some(slot) => {
                        *slot = b;
                        Ok(())
                    }
                    None => Err(index_error("bytearray index out of range")),
                }
            }
        },
        V::Inst(_) | V::Obj(_) | V::Class(_) => {
            if call_special(v, n::__setitem__, &[key.clone(), x.clone()])?.is_some() {
                return Ok(());
            }
            match plain(v) {
                V::Inst(_) | V::Obj(_) | V::Class(_) => {
                    Err(type_error(&format!("'{}' object does not support item assignment", type_name(v))))
                }
                base => setitem(&base, key, x),
            }
        }
        _ => Err(type_error(&format!("'{}' object does not support item assignment", type_name(v)))),
    }
}

pub fn delitem(v: &V, key: &V) -> R<()> {
    match v {
        V::List(l) => match key {
            V::Slice(s) => {
                let (a, b, step) = slice_parts(s)?;
                l.delete_slice(a, b, step)
            }
            _ => match index_of(key)? {
                Some(i) => l.delete(i),
                None => Err(bad_index(v, key)),
            },
        },
        V::Dict(d) => d.delete(key),
        V::Deque(d) => d.delete(to_index(key)?),
        V::ByteArray(bytes) => {
            let items = List::of(bytes.borrow().iter().map(|b| *b as i64).collect());
            match key {
                V::Slice(s) => {
                    let (a, b, step) = slice_parts(s)?;
                    items.delete_slice(a, b, step)?;
                }
                _ => match index_of(key)? {
                    Some(i) => items.delete(i)?,
                    None => return Err(type_error(&format!("bytearray indices must be integers or slices, not {}", type_name(key)))),
                },
            }
            *bytes.borrow_mut() = items.0.borrow().iter().map(|b| *b as u8).collect();
            Ok(())
        }
        V::Inst(_) | V::Obj(_) => {
            if call_special(v, n::__delitem__, &[key.clone()])?.is_some() {
                return Ok(());
            }
            match plain(v) {
                V::Inst(_) | V::Obj(_) => {
                    Err(type_error(&format!("'{}' object does not support item deletion", type_name(v))))
                }
                base => delitem(&base, key),
            }
        }
        _ => Err(type_error(&format!("'{}' object does not support item deletion", type_name(v)))),
    }
}

// `x in v`
pub fn contains(v: &V, x: &V) -> R<bool> {
    match v {
        V::List(l) => l.contains(x),
        V::Tuple(t) => {
            for y in t.iter() {
                if eq(y, x)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        V::Dict(d) => d.contains(x),
        V::Deque(d) => d.contains(x),
        V::Set(s) | V::Frozen(s) => {
            if let V::Set(inner) = x {
                return s.contains(&V::Frozen(inner.clone()));
            }
            if let (V::Inst(_), V::Set(inner)) = (x, plain(x)) {
                if !has_special(x, n::__hash__) {
                    return s.contains(&V::Frozen(inner));
                }
            }
            s.contains(x)
        }
        V::Str(s) => match x {
            V::Str(part) => Ok(s.contains(part)),
            V::Inst(_) => match plain(x) {
                V::Str(part) => Ok(s.contains(&part)),
                _ => Err(type_error(&format!("'in <string>' requires string as left operand, not {}", type_name(x)))),
            },
            _ => Err(type_error(&format!("'in <string>' requires string as left operand, not {}", type_name(x)))),
        },
        V::Bytes(_) | V::ByteArray(_) => {
            match x {
                V::Int(_) | V::Bool(_) => {
                    let b = byte_of(x)?;
                    with_bytes(v, |bytes| Ok(bytes.contains(&b)))
                }
                V::Inst(_) | V::Obj(_) if has_special(x, n::__index__) => {
                    let b = byte_of(&V::Int(to_index(x)?))?;
                    with_bytes(v, |bytes| Ok(bytes.contains(&b)))
                }
                _ => {
                    let part = held_bytes(x)?;
                    with_bytes(v, |bytes| Ok(find_bytes(bytes, &part, 0).is_some()))
                }
            }
        }
        V::Range(r) => match x {
            V::Int(i) => Ok(r.contains(*i)),
            V::Bool(b) => Ok(r.contains(*b as i64)),
            V::Float(f) => Ok(*f == f.floor() && is_finite(*f) && r.contains(*f as i64)),
            _ => Ok(false),
        },
        V::View(view) if view.0 == 'k' => view.1.contains(x),
        V::View(view) if view.0 == 'i' => match x {
            V::Tuple(pair) if pair.len() == 2 => match view.1.find(&pair[0])? {
                Some(y) => eq(&y, &pair[1]),
                None => Ok(false),
            },
            _ => Ok(false),
        },
        V::Inst(_) | V::Obj(_) | V::Class(_) => {
            if let Some(out) = call_special(v, n::__contains__, &[x.clone()])? {
                return truth(&out);
            }
            match plain(v) {
                V::Inst(_) | V::Obj(_) | V::Class(_) => contains_by_steps(v, x),
                base if has_special(v, n::__iter__) => {
                    let _ = base;
                    contains_by_steps(v, x)
                }
                base => contains(&base, x),
            }
        }
        _ => contains_by_steps(v, x),
    }
}

fn contains_by_steps(v: &V, x: &V) -> R<bool> {
    let mut items = match each(v) {
        Ok(items) => items,
        Err(e) => return Err(if e.is(k::TYPE_ERROR) {
            type_error(&format!("argument of type '{}' is not a container or iterable", type_name(v)))
        } else {
            e
        }),
    };
    while let Some(y) = items.step()? {
        if eq(&y, x)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn find_bytes(bytes: &[u8], part: &[u8], from: usize) -> Option<usize> {
    if from > bytes.len() || part.len() > bytes.len() - from {
        return None;
    }
    let first = match part.first() {
        Some(b) => *b,
        None => return Some(from),
    };
    let mut i = from;
    let last = bytes.len() - part.len();
    while i <= last {
        let end = (i + 64).min(last + 1);
        // Many bytes at once, as long as none may be where the part starts
        if !bytes[i..end].contains(&first) {
            i = end;
            continue;
        }
        while i < end {
            if bytes[i] == first && &bytes[i..i + part.len()] == part {
                return Some(i);
            }
            i += 1;
        }
    }
    None
}

#[inline]
pub fn length(v: &V) -> R<i64> {
    match v {
        V::List(l) => Ok(l.len()),
        V::Str(s) => Ok(s.len()),
        V::Tuple(t) => Ok(t.len() as i64),
        V::Dict(d) => Ok(d.len()),
        V::Deque(d) => Ok(d.len()),
        V::Set(s) | V::Frozen(s) => Ok(s.len()),
        V::Bytes(b) => Ok(b.len() as i64),
        V::ByteArray(b) => Ok(b.borrow().len() as i64),
        V::Range(r) => Ok(r.len()),
        V::View(view) => Ok(view.1.len()),
        _ => {
            if let Some(out) = call_special(v, n::__len__, &[])? {
                let len = to_index(&out)?;
                return if len < 0 { Err(value_error("__len__() should return >= 0")) } else { Ok(len) };
            }
            match (v, plain(v)) {
                (V::Inst(_), base) if !matches!(base, V::Inst(_)) => length(&base),
                _ => Err(type_error(&format!("object of type '{}' has no len()", type_name(v)))),
            }
        }
    }
}

// float() of a number, and the numbers that math functions take
#[inline]
pub fn to_float(v: &V) -> R<f64> {
    if let V::Float(x) = v {
        return Ok(*x);
    }
    if let Some(x) = real(v)? {
        return Ok(x);
    }
    if let Some(out) = call_special(v, n::__float__, &[])? {
        return match out {
            V::Float(x) => Ok(x),
            other => Err(type_error(&format!("{}.__float__ returned non-float (type {})", type_name(v), type_name(&other)))),
        };
    }
    if let Some(out) = call_special(v, n::__index__, &[])? {
        return to_float(&out);
    }
    match (v, plain(v)) {
        (V::Inst(_), base) if !matches!(base, V::Inst(_)) => to_float(&base),
        _ => Err(type_error(&format!("must be real number, not {}", type_name(v)))),
    }
}

// How values are written

pub fn repr_v(v: &V, out: &mut String) -> R<()> {
    let at = |v: &V| format!("0x{:x}", identity(v));
    match v {
        V::None => out.push_str("None"),
        V::Property(p) if p.slot.is_some() => if let Some(slot) = &p.slot {
            out.push_str(&format!("<member '{}' of '{}' objects>", name_text(slot.name).as_str(), slot.class.as_str()));
        },
        V::Bool(b) => b.repr(out)?,
        V::Int(i) => i.repr(out)?,
        V::Float(x) => x.repr(out)?,
        V::Str(s) => s.repr(out)?,
        V::Big(b) => out.push_str(&b.text(10)),
        V::Complex(c) => out.push_str(&complex_text(c.0, c.1)),
        V::Bytes(b) => write_bytes_repr(b, out),
        V::ByteArray(b) => {
            out.push_str("bytearray(");
            write_bytes_repr(&b.borrow(), out);
            out.push(')');
        }
        V::Tuple(items) => {
            out.push('(');
            write_items(items, out)?;
            out.push_str(if items.len() == 1 { ",)" } else { ")" });
        }
        V::List(l) => l.repr(out)?,
        V::Dict(d) => d.repr(out)?,
        V::Deque(d) => d.repr("deque", out)?,
        V::Set(s) => s.repr(out)?,
        V::Frozen(s) => {
            if s.is_empty() {
                out.push_str("frozenset()");
            } else {
                out.push_str("frozenset(");
                s.repr(out)?;
                out.push(')');
            }
        }
        V::Range(r) => r.repr(out)?,
        V::Slice(s) => {
            out.push_str("slice(");
            write_items(&[s.0.clone(), s.1.clone(), s.2.clone()], out)?;
            out.push(')');
        }
        V::View(view) => {
            if enter(identity(v)) {
                out.push_str("...");
                return Ok(());
            }
            if view.1.kind() == k::ORDERED_DICT {
                out.push('o');
            }
            out.push_str(match view.0 {
                'k' => "dict_keys([",
                'v' => "dict_values([",
                _ => "dict_items([",
            });
            let done = write_items(&collect(v)?, out);
            leave();
            done?;
            out.push_str("])");
        }
        V::Func(f) => out.push_str(&(if f.is_builtin() {
            format!("<built-in function {}>", f.name().as_str())
        } else {
            format!("<function {} at {}>", f.qualname().as_str(), at(v))
        })),
        V::Bound(b) => {
            let name = match &b.0 {
                V::Func(f) if f.is_builtin() => {
                    out.push_str(&format!("<built-in method {} of {} object at {}>", f.name().as_str(), type_name(&b.1), at(&b.1)));
                    return Ok(());
                }
                V::Func(f) => f.qualname().as_str().to_string(),
                other => repr(other)?.as_str().to_string(),
            };
            out.push_str(&format!("<bound method {} of ", name));
            repr_v(&b.1, out)?;
            out.push('>');
        }
        V::Class(c) => {
            if let Some(V::Str(s)) = call_special(v, n::__repr__, &[])? {
                out.push_str(s.as_str());
                return Ok(());
            }
            let module = c.module();
            out.push_str(&(if module.is("builtins") {
                format!("<class '{}'>", c.name().as_str())
            } else {
                format!("<class '{}.{}'>", module.as_str(), c.qualname().as_str())
            }));
        }
        V::Inst(_) | V::Obj(_) => {
            if let Some(text) = call_special(v, n::__repr__, &[])? {
                return match text {
                    V::Str(s) => {
                        out.push_str(s.as_str());
                        Ok(())
                    }
                    other => match plain(&other) {
                        V::Str(s) => {
                            out.push_str(s.as_str());
                            Ok(())
                        }
                        _ => Err(type_error(&format!("__repr__ returned non-string (type {})", type_name(&other)))),
                    },
                };
            }
            if class_of(v).is_builtin(k::MODULE) {
                out.push_str(&format!("<module {}>", repr(&getattr(v, n::__name__)?)?.as_str()));
                return Ok(());
            }
            repr_plain(v, out)?;
        }
        V::Iter(it) => it.repr(out)?,
        V::Module(m) => out.push_str(&format!("<module '{}'>", m.name.as_str())),
        V::NotImplemented => out.push_str("NotImplemented"),
        V::Ellipsis => out.push_str("Ellipsis"),
        V::Super(s) => out.push_str(&format!("<super: <class '{}'>, <{} object>>", s.0.name().as_str(), type_name(&s.1))),
        V::File(f) => out.push_str(&f.describe()),
        _ => out.push_str(&format!("<{} object at {}>", type_name(v), at(v))),
    }
    Ok(())
}

// Whether repr() of a builtin value gives the name of its class
pub fn names_class(v: &V) -> bool {
    match v {
        V::Set(_) | V::Frozen(_) | V::ByteArray(_) | V::Deque(_) => true,
        V::Dict(d) => d.kind() != k::DICT,
        _ => false,
    }
}

// repr() of an object whose class has none of its own
pub fn repr_plain(v: &V, out: &mut String) -> R<()> {
    let class = class_of(v);
    if class.is_builtin(k::BASE_EXCEPTION) {
        out.push_str(class.name().as_str());
        let args = getattr(v, n::args)?;
        return match &args {
            V::Tuple(items) => {
                out.push('(');
                write_items(items, out)?;
                out.push(')');
                Ok(())
            }
            _ => repr_v(&args, out),
        };
    }
    match plain(v) {
        V::Inst(_) | V::Obj(_) => {
            let module = class.module();
            let module = if module.as_str() == "builtins" { String::new() } else { format!("{}.", module.as_str()) };
            out.push_str(&format!("<{}{} object at 0x{:x}>", module, class.qualname().as_str(), identity(v)));
            Ok(())
        }
        // These say which class they are of.
        base if class.is_program() && names_class(&base) => {
            let text = repr(&base)?;
            let text = text.as_str();
            let name = class.name();
            if text.starts_with('{') {
                out.push_str(&format!("{}({})", name.as_str(), text));
            } else {
                match text.find('(') {
                    Some(i) => out.push_str(&format!("{}{}", name.as_str(), &text[i..])),
                    None => out.push_str(text),
                }
            }
            Ok(())
        }
        base => repr_v(&base, out),
    }
}

pub fn show_v(v: &V, out: &mut String) -> R<()> {
    match v {
        V::Str(s) => out.push_str(s.as_str()),
        V::Inst(_) | V::Obj(_) => {
            if let Some(text) = decimal_text(v) {
                out.push_str(text.as_str());
                return Ok(());
            }
            if let Some(text) = call_special(v, n::__str__, &[])? {
                return match plain(&text) {
                    V::Str(s) => {
                        out.push_str(s.as_str());
                        Ok(())
                    }
                    other => Err(type_error(&format!("__str__ returned non-string (type {})", type_name(&other)))),
                };
            }
            return show_plain(v, out);
        }
        _ => repr_v(v, out)?,
    }
    Ok(())
}

// str() of an object whose class has no __str__ of its own
pub fn show_plain(v: &V, out: &mut String) -> R<()> {
    let class = class_of(v);
    if class.is_builtin(k::BASE_EXCEPTION) {
        if class.is_builtin(k::OS_ERROR) {
            if let V::Inst(i) = v {
                if let (Some(code), Some(text)) = (i.get(n::errno), i.get(n::strerror)) {
                    out.push_str(&format!("[Errno {}] {}", str_of(&code)?.as_str(), str_of(&text)?.as_str()));
                    match i.get(n::filename) {
                        Some(V::None) | None => {}
                        Some(name) => {
                            out.push_str(": ");
                            repr_v(&name, out)?;
                            match i.get(intern("filename2")) {
                                Some(V::None) | None => {}
                                Some(name) => {
                                    out.push_str(" -> ");
                                    repr_v(&name, out)?;
                                }
                            }
                        }
                    }
                    return Ok(());
                }
            }
        }
        if class.is_builtin(k::SYNTAX_ERROR) {
            if let V::Inst(i) = v {
                if let (Some(V::Str(file)), Some(V::Int(line))) = (i.get(n::filename), i.get(intern("lineno"))) {
                    show_v(&i.get(intern("msg")).unwrap_or(V::None), out)?;
                    let name = file.as_str().rsplit('/').next().unwrap_or("");
                    out.push_str(&format!(" ({}, line {})", name, line));
                    return Ok(());
                }
            }
        }
        let decoding = class.is_builtin(k::UNICODE_DECODE_ERROR);
        if decoding || class.is_builtin(k::UNICODE_ENCODE_ERROR) || class.is_builtin(k::UNICODE_TRANSLATE_ERROR) {
            if let V::Inst(i) = v {
                if let Some(text) = unicode_error_text(i, decoding)? {
                    out.push_str(&text);
                    return Ok(());
                }
            }
        }
        if let V::Tuple(items) = getattr(v, n::args)? {
            if items.is_empty() {
                return Ok(());
            }
            if items.len() == 1 {
                return if class.is_builtin(k::KEY_ERROR) { repr_v(&items[0], out) } else { show_v(&items[0], out) };
            }
            return repr_v(&V::Tuple(items), out);
        }
        return Ok(());
    }
    let is_text = matches!(plain(v), V::Str(_));
    if !is_text && has_special(v, n::__repr__) {
        return repr_v(v, out);
    }
    match plain(v) {
        V::Str(s) => {
            out.push_str(s.as_str());
            Ok(())
        }
        _ => repr_v(v, out),
    }
}
