// Formats: format(), f-strings, str.format() and `%`.

use crate::*;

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

// Python writes an exponent with a sign and at least two digits.
fn with_exponent(digits: &str) -> String {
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
    out
}

// A float as Python writes it
pub fn float_text(x: f64) -> String {
    if x != x {
        return "nan".to_string();
    }
    if !is_finite(x) {
        return if x > 0.0 { "inf".to_string() } else { "-inf".to_string() };
    }
    let size = x.abs();
    if size >= 1e-4 && size < 1e16 {
        let mut out = Vec::new();
        push_float(&mut out, x);
        if let Ok(text) = String::from_utf8(out) {
            return text;
        }
    }
    if size != 0.0 && (size >= 1e16 || size < 1e-4) {
        return with_exponent(&shortest_digits(x));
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

// The parts of a format such as `>8,.2f`
struct Spec {
    fill: char,
    align: char,
    sign: char,
    alternate: bool,
    zero: bool,
    width: i64,
    group: char,
    precision: Option<usize>,
    kind: char,
}

fn read_spec(spec: &str, of: &str) -> R<Spec> {
    let c: Vec<char> = spec.chars().collect();
    let n = c.len();
    let mut out = Spec {
        fill: ' ', align: ' ', sign: '-', alternate: false, zero: false, width: 0, group: ' ', precision: None, kind: ' ',
    };
    let is_align = |c: char| c == '<' || c == '>' || c == '^' || c == '=';
    let mut i = 0;
    if n >= 2 && is_align(c[1]) {
        out.fill = c[0];
        out.align = c[1];
        i = 2;
    } else if n >= 1 && is_align(c[0]) {
        out.align = c[0];
        i = 1;
    }
    if i < n && (c[i] == '+' || c[i] == '-' || c[i] == ' ') {
        out.sign = c[i];
        i += 1;
    }
    if i < n && c[i] == 'z' {
        i += 1;
    }
    if i < n && c[i] == '#' {
        out.alternate = true;
        i += 1;
    }
    if i < n && c[i] == '0' {
        out.zero = true;
        i += 1;
    }
    while i < n && c[i].is_ascii_digit() {
        out.width = out.width * 10 + (c[i] as i64 - '0' as i64);
        if out.width > 1 << 31 {
            return Err(value_error("Too many decimal digits in format string"));
        }
        i += 1;
    }
    if i < n && (c[i] == ',' || c[i] == '_') {
        out.group = c[i];
        i += 1;
    }
    if i < n && c[i] == '.' {
        i += 1;
        let mut p = 0usize;
        let from = i;
        while i < n && c[i].is_ascii_digit() {
            p = p * 10 + (c[i] as usize - '0' as usize);
            if p > 1 << 31 {
                return Err(value_error("Too many decimal digits in format string"));
            }
            i += 1;
        }
        if i == from {
            return Err(value_error("Format specifier missing precision"));
        }
        out.precision = Some(p);
    }
    if i < n {
        out.kind = c[i];
        i += 1;
    }
    if i < n {
        return Err(value_error(&format!("Invalid format specifier '{}' for object of type '{}'", spec, of)));
    }
    Ok(out)
}

fn grouped(digits: &str, mark: char, every: usize) -> String {
    let c: Vec<char> = digits.chars().collect();
    let mut end = 0;
    while end < c.len() && c[end] != '.' && c[end] != '%' && c[end] != 'e' {
        end += 1;
    }
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if i > 0 && i < end && (end - i) % every == 0 {
            out.push(mark);
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

// Puts a number together: `digits` has no sign.
fn lay_out_number(negative: bool, prefix: &str, digits: &str, spec: &Spec, every: usize) -> Str {
    let sign = if negative { "-" } else if spec.sign == '+' { "+" } else if spec.sign == ' ' { " " } else { "" };
    let mut digits = digits.to_string();
    let align = if spec.align != ' ' { spec.align } else if spec.zero { '=' } else { '>' };
    let fill = if spec.zero && spec.fill == ' ' && spec.align == ' ' { '0' } else { spec.fill };
    if spec.group != ' ' {
        if align == '=' && fill == '0' {
            // The zeros have separators too.
            let extra = sign.len() as i64 + prefix.len() as i64;
            loop {
                let next = grouped(&digits, spec.group, every);
                if next.chars().count() as i64 + extra >= spec.width {
                    break;
                }
                digits.insert(0, '0');
            }
            let full = grouped(&digits, spec.group, every);
            return Str::from(format!("{}{}{}", sign, prefix, full));
        }
        digits = grouped(&digits, spec.group, every);
    }
    let len = (sign.len() + prefix.len()) as i64 + digits.chars().count() as i64;
    let room = spec.width - len;
    let mut out = String::new();
    if align == '=' {
        out.push_str(sign);
        out.push_str(prefix);
        fill_with(&mut out, fill, room);
        out.push_str(&digits);
        return Str::from(out);
    }
    let left = if room <= 0 || align == '<' { 0 } else if align == '>' { room } else { room / 2 };
    fill_with(&mut out, fill, left);
    out.push_str(sign);
    out.push_str(prefix);
    out.push_str(&digits);
    fill_with(&mut out, fill, room - left);
    Str::from(out)
}

fn bad_kind(kind: char, of: &str) -> Exc {
    value_error(&format!("Unknown format code '{}' for object of type '{}'", kind, of))
}

pub fn format_int(v: i64, spec: &str) -> R<Str> {
    if spec.is_empty() {
        return Ok(int_text(v));
    }
    let spec = read_spec(spec, "int")?;
    match spec.kind {
        ' ' | 'd' | 'n' if spec.precision.is_none() => {
            return Ok(lay_out_number(v < 0, "", int_text(v).as_str().trim_start_matches('-'), &spec, 3));
        }
        _ => {}
    }
    format_big_spec(&Big::from_i64(v), &spec)
}

pub fn format_big(v: &Big, spec: &str) -> R<Str> {
    format_big_spec(v, &read_spec(spec, "int")?)
}

fn format_big_spec(v: &Big, spec: &Spec) -> R<Str> {
    let negative = v.is_negative();
    match spec.kind {
        'e' | 'E' | 'f' | 'F' | 'g' | 'G' | '%' => {
            return match v.to_f64() {
                Some(x) => format_float_spec(x, spec),
                None => Err(raise(k::OVERFLOW_ERROR, "int too large to convert to float")),
            };
        }
        _ => {}
    }
    if spec.precision.is_some() {
        return Err(value_error("Precision not allowed in integer format specifier"));
    }
    if spec.kind == 'c' {
        let c = match v.to_i64() {
            Some(code) => chr(code)?,
            None => return Err(raise(k::OVERFLOW_ERROR, "%c arg not in range(0x110000)")),
        };
        return Ok(lay_out_text(c.as_str(), spec, '<'));
    }
    let (radix, prefix) = match spec.kind {
        ' ' | 'd' | 'n' => (10, ""),
        'x' => (16, "0x"),
        'X' => (16, "0X"),
        'b' => (2, "0b"),
        'o' => (8, "0o"),
        other => return Err(bad_kind(other, "int")),
    };
    let mut digits = v.text(radix).trim_start_matches('-').to_string();
    if spec.kind == 'X' {
        digits = digits.to_uppercase();
    }
    let prefix = if spec.alternate { prefix } else { "" };
    Ok(lay_out_number(negative, prefix, &digits, spec, if radix == 10 { 3 } else { 4 }))
}

pub fn format_float(v: f64, spec: &str) -> R<Str> {
    if spec.is_empty() {
        return Ok(Str::from(float_text(v)));
    }
    format_float_spec(v, &read_spec(spec, "float")?)
}

fn format_float_spec(v: f64, spec: &Spec) -> R<Str> {
    let negative = v < 0.0 || (v == 0.0 && v.to_bits() != 0);
    let size = v.abs();
    if !is_finite(v) {
        let text = if v != v { "nan" } else { "inf" };
        let text = if spec.kind.is_ascii_uppercase() { text.to_uppercase() } else { text.to_string() };
        let text = if spec.kind == '%' { format!("{}%", text) } else { text };
        let plain = Spec { zero: false, group: ' ', fill: if spec.zero { ' ' } else { spec.fill }, ..copy_spec(spec) };
        return Ok(lay_out_number(negative, "", &text, &plain, 3));
    }
    let places = match spec.precision {
        Some(p) => p,
        None => 6,
    };
    let digits = match spec.kind {
        'f' | 'F' => {
            let text = format!("{:.*}", places, size);
            if spec.alternate && places == 0 { format!("{}.", text) } else { text }
        }
        '%' => format!("{:.*}%", places, size * 100.0),
        'e' => with_exponent(&format!("{:.*e}", places, size)),
        'E' => with_exponent(&format!("{:.*e}", places, size)).to_uppercase(),
        'g' | 'n' => general(size, places, spec.alternate, false),
        'G' => general(size, places, spec.alternate, false).to_uppercase(),
        ' ' => match spec.precision {
            Some(p) => general(size, p, spec.alternate, true),
            None => float_text(size),
        },
        other => return Err(bad_kind(other, "float")),
    };
    Ok(lay_out_number(negative, "", &digits, spec, 3))
}

fn copy_spec(s: &Spec) -> Spec {
    Spec {
        fill: s.fill, align: s.align, sign: s.sign, alternate: s.alternate, zero: s.zero, width: s.width, group: s.group,
        precision: s.precision, kind: s.kind,
    }
}

// The `g` format: so many digits in all, and an exponent only for very large or small numbers
fn general(x: f64, precision: usize, keep_zeros: bool, plain: bool) -> String {
    let p = if precision == 0 { 1 } else { precision };
    let scientific = format!("{:.*e}", p - 1, x);
    let exponent = match scientific.split('e').nth(1) {
        Some(e) => match e.parse::<i64>() {
            Ok(e) => e,
            Err(_) => 0,
        },
        None => 0,
    };
    let limit = if plain && p > 1 { p as i64 - 1 } else { p as i64 };
    if x != 0.0 && (exponent < -4 || exponent >= limit) {
        let mut parts = scientific.split('e');
        let digits = match parts.next() {
            Some(d) => d.to_string(),
            None => String::new(),
        };
        let digits = if keep_zeros { digits } else { without_zeros(&digits) };
        return with_exponent(&format!("{}e{}", digits, exponent));
    }
    let text = format!("{:.*}", (p as i64 - 1 - exponent) as usize, x);
    if keep_zeros {
        return text;
    }
    let text = without_zeros(&text);
    if plain && !text.contains('.') { format!("{}.0", text) } else { text }
}

fn without_zeros(digits: &str) -> String {
    if !digits.contains('.') {
        return digits.to_string();
    }
    digits.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn lay_out_text(text: &str, spec: &Spec, default: char) -> Str {
    let align = if spec.align != ' ' { spec.align } else { default };
    let fill = if spec.zero && spec.fill == ' ' { '0' } else { spec.fill };
    let room = spec.width - text.chars().count() as i64;
    if room <= 0 {
        return Str::new(text);
    }
    let left = if align == '<' { 0 } else if align == '>' { room } else { room / 2 };
    let mut out = String::new();
    fill_with(&mut out, fill, left);
    out.push_str(text);
    fill_with(&mut out, fill, room - left);
    Str::from(out)
}

pub fn format_str(v: &Str, spec: &str) -> R<Str> {
    if spec.is_empty() {
        return Ok(v.clone());
    }
    let spec = read_spec(spec, "str")?;
    if spec.kind != ' ' && spec.kind != 's' {
        return Err(bad_kind(spec.kind, "str"));
    }
    if spec.align == '=' {
        return Err(value_error("'=' alignment not allowed in string format specifier"));
    }
    let body: String = match spec.precision {
        Some(p) => v.as_str().chars().take(p).collect(),
        None => v.as_str().to_string(),
    };
    Ok(lay_out_text(&body, &spec, '<'))
}

pub fn complex_text(re: f64, im: f64) -> String {
    let part = |x: f64| {
        let text = float_text(x);
        match text.strip_suffix(".0") {
            Some(s) => s.to_string(),
            None => text,
        }
    };
    if re == 0.0 && re.to_bits() == 0 {
        return format!("{}j", part(im));
    }
    let im = part(im);
    let sign = if im.starts_with('-') { "" } else { "+" };
    format!("({}{}{}j)", part(re), sign, im)
}

// format(v, spec)
pub fn format_v(v: &V, spec: &str) -> R<Str> {
    match v {
        V::Str(s) => format_str(s, spec),
        V::Int(i) => format_int(*i, spec),
        V::Float(x) => format_float(*x, spec),
        V::Big(b) => format_big(b, spec),
        V::Bool(b) => if spec.is_empty() { str_of(v) } else { format_int(*b as i64, spec) },
        V::Complex(c) => {
            if spec.is_empty() {
                return str_of(v);
            }
            let re = format_float(c.0, spec)?;
            let im = format_float(c.1, spec)?;
            let sign = if im.as_str().starts_with('-') || im.as_str().starts_with('+') { "" } else { "+" };
            Ok(Str::from(format!("{}{}{}j", re.as_str(), sign, im.as_str())))
        }
        V::Inst(_) | V::Obj(_) | V::Class(_) => {
            if let Some(out) = decimal_format(v, spec) {
                return out;
            }
            if let Some(out) = call_special(v, n::__format__, &[V::Str(Str::new(spec))])? {
                return match out {
                    V::Str(s) => Ok(s),
                    other => Err(type_error(&format!("__format__ must return a str, not {}", type_name(&other)))),
                };
            }
            if let Some(base) = payload(v) {
                if !matches!(base, V::None) {
                    return format_v(&base, spec);
                }
            }
            plain_format(v, spec)
        }
        _ => plain_format(v, spec),
    }
}

fn plain_format(v: &V, spec: &str) -> R<Str> {
    if spec.is_empty() {
        return str_of(v);
    }
    Err(type_error(&format!("unsupported format string passed to {}.__format__", type_name(v))))
}

// The value of an f-string's `{v!r:spec}`
pub fn convert(v: &V, how: char) -> R<V> {
    Ok(V::Str(match how {
        'r' => repr(v)?,
        's' => str_of(v)?,
        _ => Str::from(escape_text(repr(v)?.as_str())),
    }))
}

// str.format(*args, **kw)
pub fn format_text(text: &str, args: &[V], kw: &[Kw]) -> R<Str> {
    let mut next = 0;
    let out = fill_fields(text, args, kw, &mut next, 2)?;
    Ok(Str::from(out))
}

fn fill_fields(text: &str, args: &[V], kw: &[Kw], next: &mut i64, depth: i64) -> R<String> {
    if depth < 0 {
        return Err(value_error("Max string recursion exceeded"));
    }
    let c: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '{' {
            if i + 1 < c.len() && c[i + 1] == '{' {
                out.push('{');
                i += 2;
                continue;
            }
            // The field runs to its closing brace, and its format may have fields of its own.
            let mut level = 1;
            let mut j = i + 1;
            while j < c.len() {
                if c[j] == '{' {
                    level += 1;
                } else if c[j] == '}' {
                    level -= 1;
                    if level == 0 {
                        break;
                    }
                }
                j += 1;
            }
            if j >= c.len() {
                return Err(value_error(if i + 1 >= c.len() { "Single '{' encountered in format string" } else { "expected '}' before end of string" }));
            }
            let field: String = c[i + 1..j].iter().collect();
            out.push_str(&fill_field(&field, args, kw, next, depth)?);
            i = j + 1;
        } else if c[i] == '}' {
            if i + 1 < c.len() && c[i + 1] == '}' {
                out.push('}');
                i += 2;
                continue;
            }
            return Err(value_error("Single '}' encountered in format string"));
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    Ok(out)
}

fn fill_field(field: &str, args: &[V], kw: &[Kw], next: &mut i64, depth: i64) -> R<String> {
    let c: Vec<char> = field.chars().collect();
    let mut i = 0;
    let mut name = String::new();
    let mut inside = false;
    while i < c.len() && (inside || (c[i] != '!' && c[i] != ':')) {
        if c[i] == '[' {
            inside = true;
        } else if c[i] == ']' {
            inside = false;
        }
        name.push(c[i]);
        i += 1;
    }
    let mut how = ' ';
    if i < c.len() && c[i] == '!' {
        if i + 1 >= c.len() {
            return Err(value_error("end of string while looking for conversion specifier"));
        }
        how = c[i + 1];
        i += 2;
    }
    let spec: String = if i < c.len() && c[i] == ':' { c[i + 1..].iter().collect() } else { String::new() };
    let n: Vec<char> = name.chars().collect();
    let mut at = 0;
    while at < n.len() && n[at] != '.' && n[at] != '[' {
        at += 1;
    }
    let first: String = n[..at].iter().collect();
    let mut v = if first.is_empty() || first.chars().all(|c| c.is_ascii_digit()) {
        let place = if first.is_empty() {
            *next += 1;
            *next - 1
        } else {
            match first.parse::<i64>() {
                Ok(i) => i,
                Err(_) => return Err(value_error("Too many decimal digits in format string")),
            }
        };
        match args.get(place as usize) {
            Some(v) => v.clone(),
            None => return Err(raise(k::INDEX_ERROR, &format!("Replacement index {} out of range for positional args tuple", place))),
        }
    } else {
        match kw.iter().find(|(k, _)| k.is(&first)) {
            Some((_, v)) => v.clone(),
            None => return Err(raise(k::KEY_ERROR, &first)),
        }
    };
    while at < n.len() {
        let mut part = String::new();
        if n[at] == '.' {
            at += 1;
            while at < n.len() && n[at] != '.' && n[at] != '[' {
                part.push(n[at]);
                at += 1;
            }
            v = getattr(&v, intern(&part))?;
        } else {
            at += 1;
            while at < n.len() && n[at] != ']' {
                part.push(n[at]);
                at += 1;
            }
            at += 1;
            let key = match part.parse::<i64>() {
                Ok(i) => V::Int(i),
                Err(_) => V::Str(Str::new(&part)),
            };
            v = getitem(&v, &key)?;
        }
    }
    if how != ' ' {
        v = convert(&v, how)?;
    }
    let spec = if spec.contains('{') { fill_fields(&spec, args, kw, next, depth - 1)? } else { spec };
    Ok(format_v(&v, &spec)?.as_str().to_string())
}

// `text % args`
pub fn percent(text: &str, args: &V) -> R<Str> {
    let c = text.as_bytes();
    let items: &[V] = match args {
        V::Tuple(items) => items,
        other => std::slice::from_ref(other),
    };
    let is_map = match args {
        V::Dict(_) | V::List(_) | V::Bytes(_) | V::Range(_) => true,
        V::Inst(_) | V::Obj(_) => class_of(args).lookup(n::__getitem__).is_some(),
        _ => false,
    };
    let mut used = 0;
    let mut named = false;
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] != b'%' {
            let start = i;
            while i < c.len() && c[i] != b'%' {
                i += 1;
            }
            out.push_str(&text[start..i]);
            continue;
        }
        i += 1;
        let mut key = None;
        if i < c.len() && c[i] == b'(' {
            let mut level = 1;
            i += 1;
            let start = i;
            while i < c.len() {
                if c[i] == b'(' {
                    level += 1;
                } else if c[i] == b')' {
                    level -= 1;
                    if level == 0 {
                        break;
                    }
                }
                i += 1;
            }
            named = true;
            key = Some(&text[start..i]);
            i += 1;
        }
        let mut spec = Spec {
            fill: ' ', align: ' ', sign: '-', alternate: false, zero: false, width: 0, group: ' ', precision: None, kind: ' ',
        };
        let mut left = false;
        while i < c.len() && matches!(c[i], b'-' | b'+' | b' ' | b'#' | b'0') {
            match c[i] {
                b'-' => left = true,
                b'+' => spec.sign = '+',
                b' ' => if spec.sign != '+' {
                    spec.sign = ' ';
                },
                b'#' => spec.alternate = true,
                _ => spec.zero = true,
            }
            i += 1;
        }
        let mut take = || -> R<V> {
            used += 1;
            match items.get(used - 1) {
                Some(v) => Ok(v.clone()),
                None => Err(type_error("not enough arguments for format string")),
            }
        };
        if i < c.len() && c[i] == b'*' {
            spec.width = to_index(&take()?)?;
            if spec.width < 0 {
                left = true;
                spec.width = -spec.width;
            }
            i += 1;
        }
        while i < c.len() && c[i].is_ascii_digit() {
            spec.width = spec.width * 10 + (c[i] - b'0') as i64;
            i += 1;
        }
        if i < c.len() && c[i] == b'.' {
            i += 1;
            let mut p = 0;
            if i < c.len() && c[i] == b'*' {
                p = to_index(&take()?)?;
                i += 1;
            }
            while i < c.len() && c[i].is_ascii_digit() {
                p = p * 10 + (c[i] - b'0') as i64;
                i += 1;
            }
            spec.precision = Some(if p < 0 { 0 } else { p as usize });
        }
        while i < c.len() && matches!(c[i], b'l' | b'h' | b'L') {
            i += 1;
        }
        let kind = match text.get(i..) {
            Some(rest) => match rest.chars().next() {
                Some(kind) => kind,
                None => return Err(value_error("incomplete format")),
            },
            None => return Err(value_error("incomplete format")),
        };
        i += kind.len_utf8();
        if kind == '%' {
            out.push('%');
            continue;
        }
        let v = match &key {
            Some(name) => {
                if !is_map {
                    return Err(type_error("format requires a mapping"));
                }
                getitem(args, &V::Str(Str::new(name)))?
            }
            None => take()?,
        };
        if left {
            spec.align = '<';
            spec.zero = false;
        }
        if spec.width == 0 && spec.precision.is_none() {
            match (kind, &v) {
                ('s', _) => {
                    show_v(&v, &mut out)?;
                    continue;
                }
                ('d' | 'i', V::Int(whole)) if spec.sign == '-' => {
                    out.push_str(int_text(*whole).as_str());
                    continue;
                }
                _ => {}
            }
        }
        let shown = match kind {
            's' | 'r' | 'a' => {
                let body = match kind {
                    's' => str_of(&v)?,
                    'r' => repr(&v)?,
                    _ => Str::from(escape_text(repr(&v)?.as_str())),
                };
                spec.zero = false;
                let body: String = match spec.precision {
                    Some(p) => body.as_str().chars().take(p).collect(),
                    None => body.as_str().to_string(),
                };
                lay_out_text(&body, &spec, '>')
            }
            'c' => {
                let body = match &v {
                    V::Str(s) if s.len() == 1 => s.clone(),
                    V::Str(_) => return Err(type_error("%c requires an int or a unicode character, not a string of length 0 or more")),
                    other => chr(to_index(other)?)?,
                };
                lay_out_text(body.as_str(), &spec, '>')
            }
            'd' | 'i' | 'u' | 'x' | 'X' | 'o' => {
                let whole = match &v {
                    V::Int(_) | V::Big(_) => v.clone(),
                    V::Bool(b) => V::Int(*b as i64),
                    V::Float(x) if matches!(kind, 'd' | 'i' | 'u') => float_int_v(*x)?,
                    other => match call_special(other, if matches!(kind, 'd' | 'i' | 'u') { n::__int__ } else { n::__index__ }, &[])? {
                        Some(v) => v,
                        None => return Err(type_error(&format!("%{} format: {} is required, not {}", kind,
                            if matches!(kind, 'd' | 'i' | 'u') { "a real number" } else { "an integer" }, type_name(other)))),
                    },
                };
                spec.kind = if matches!(kind, 'd' | 'i' | 'u') { 'd' } else { kind };
                let digits = spec.precision.take();
                match digits {
                    Some(p) => {
                        let big = big_of(&whole)?;
                        let radix = match spec.kind {
                            'd' => 10,
                            'o' => 8,
                            _ => 16,
                        };
                        let mut text = big.text(radix).trim_start_matches('-').to_string();
                        if spec.kind == 'X' {
                            text = text.to_uppercase();
                        }
                        while text.len() < p {
                            text.insert(0, '0');
                        }
                        lay_out_number(big.is_negative(), "", &text, &spec, 3)
                    }
                    None => format_big_spec(&big_of(&whole)?, &spec)?,
                }
            }
            'e' | 'E' | 'f' | 'F' | 'g' | 'G' => {
                spec.kind = kind;
                format_float_spec(to_float(&v)?, &spec)?
            }
            other => {
                return Err(value_error(&format!("unsupported format character '{}' (0x{:x}) at index {}", other, other as u32, text[..i].chars().count() - 1)));
            }
        };
        out.push_str(shown.as_str());
    }
    if !named && used < items.len() && !is_map {
        return Err(type_error("not all arguments converted during string formatting"));
    }
    Ok(Str::from(out))
}
