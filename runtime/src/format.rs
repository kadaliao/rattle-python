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
    // No minus before what rounds to zero
    unsigned_zero: bool,
    alternate: bool,
    zero: bool,
    width: i64,
    group: char,
    precision: Option<usize>,
    kind: char,
}

// How messages show a character of a format
fn shown_code(c: char) -> String {
    if c > ' ' && (c as u32) < 128 { c.to_string() } else { format!("\\x{:x}", c as u32) }
}

fn read_spec(spec: &str, of: &str, default: char) -> R<Spec> {
    let c: Vec<char> = spec.chars().collect();
    let n = c.len();
    let mut out = Spec {
        fill: ' ', align: ' ', sign: if default == 's' { 's' } else { '-' }, unsigned_zero: false, alternate: false, zero: false, width: 0,
        group: ' ', precision: None, kind: ' ',
    };
    let is_align = |c: char| c == '<' || c == '>' || c == '^' || c == '=';
    let mut i = 0;
    let mut filled = false;
    if n >= 2 && is_align(c[1]) {
        out.fill = c[0];
        out.align = c[1];
        filled = true;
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
        out.unsigned_zero = true;
        i += 1;
    }
    if i < n && c[i] == '#' {
        out.alternate = true;
        i += 1;
    }
    if !filled && i < n && c[i] == '0' {
        out.fill = '0';
        out.zero = out.align == ' ' && default != 's';
        i += 1;
    }
    while i < n && c[i].is_ascii_digit() {
        out.width = out.width.saturating_mul(10).saturating_add(c[i] as i64 - '0' as i64);
        if out.width == i64::MAX {
            return Err(value_error("Too many decimal digits in format string"));
        }
        i += 1;
    }
    if i < n && c[i] == ',' {
        out.group = ',';
        i += 1;
    }
    if i < n && c[i] == '_' {
        if out.group == ',' {
            return Err(value_error("Cannot specify both ',' and '_'."));
        }
        out.group = '_';
        i += 1;
        if i < n && c[i] == ',' {
            return Err(value_error("Cannot specify both ',' and '_'."));
        }
    }
    if i < n && c[i] == '.' {
        i += 1;
        let mut p = 0usize;
        let from = i;
        while i < n && c[i].is_ascii_digit() {
            p = p.saturating_mul(10).saturating_add(c[i] as usize - '0' as usize);
            if p > i64::MAX as usize {
                return Err(value_error("Too many decimal digits in format string"));
            }
            i += 1;
        }
        if i == from {
            return Err(value_error("Format specifier missing precision"));
        }
        out.precision = Some(p);
    }
    if i + 1 < n {
        return Err(value_error(&format!("Invalid format specifier '{}' for object of type '{}'", spec, of)));
    }
    if i < n && c[i] != '\0' {
        out.kind = c[i];
    }
    let kind = if out.kind == ' ' { default } else { out.kind };
    if out.group != ' ' {
        let fits = matches!(kind, 'd' | 'e' | 'f' | 'g' | 'E' | 'G' | '%' | 'F' | ' ') || out.group == '_' && matches!(kind, 'b' | 'o' | 'x' | 'X');
        if !fits {
            return Err(value_error(&format!("Cannot specify '{}' with '{}'.", out.group, shown_code(kind))));
        }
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
    value_error(&format!("Unknown format code '{}' for object of type '{}'", shown_code(kind), of))
}

pub fn format_int(v: i64, spec: &str) -> R<Str> {
    if spec.is_empty() {
        return Ok(int_text(v));
    }
    format_int_as(v, spec, "int")
}

fn format_int_as(v: i64, spec: &str, of: &str) -> R<Str> {
    let spec = read_spec(spec, of, 'd')?;
    match spec.kind {
        ' ' | 'd' | 'n' if spec.precision.is_none() && !spec.unsigned_zero => {
            return Ok(lay_out_number(v < 0, "", int_text(v).as_str().trim_start_matches('-'), &spec, 3));
        }
        _ => {}
    }
    format_big_spec(&Big::from_i64(v), &spec, of)
}

pub fn format_big(v: &Big, spec: &str) -> R<Str> {
    format_big_spec(v, &read_spec(spec, "int", 'd')?, "int")
}

fn format_big_spec(v: &Big, spec: &Spec, of: &str) -> R<Str> {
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
    if !matches!(spec.kind, ' ' | 'd' | 'n' | 'x' | 'X' | 'b' | 'o' | 'c') {
        return Err(bad_kind(spec.kind, of));
    }
    if spec.precision.is_some() {
        return Err(value_error("Precision not allowed in integer format specifier"));
    }
    if spec.unsigned_zero {
        return Err(value_error("Negative zero coercion (z) not allowed in integer format specifier"));
    }
    if spec.kind == 'c' {
        if spec.sign != '-' {
            return Err(value_error("Sign not allowed with integer format specifier 'c'"));
        }
        if spec.alternate {
            return Err(value_error("Alternate form (#) not allowed with integer format specifier 'c'"));
        }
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
        other => return Err(bad_kind(other, of)),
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
    format_float_spec(v, &read_spec(spec, "float", ' ')?)
}

fn format_float_spec(v: f64, spec: &Spec) -> R<Str> {
    let digits = float_digits(v.abs(), spec)?;
    let mut negative = v < 0.0 || (v == 0.0 && v.to_bits() != 0);
    if spec.unsigned_zero && negative && !digits.contains(|c: char| c != '0' && c != '.' && c != '%') {
        negative = false;
    }
    if !is_finite(v) {
        return Ok(lay_out_number(negative, "", &digits, &Spec { group: ' ', ..copy_spec(spec) }, 3));
    }
    Ok(lay_out_number(negative, "", &digits, spec, 3))
}

// The digits of a number that isn't negative
fn float_digits(size: f64, spec: &Spec) -> R<String> {
    if !is_finite(size) {
        let text = if size != size { "nan" } else { "inf" };
        return Ok(match spec.kind {
            'E' | 'F' | 'G' => text.to_uppercase(),
            '%' => format!("{}%", text),
            ' ' | 'e' | 'f' | 'g' | 'n' => text.to_string(),
            other => return Err(bad_kind(other, "float")),
        });
    }
    if spec.precision.map_or(false, |p| p > i32::MAX as usize) {
        return Err(value_error("precision too big"));
    }
    let places = spec.precision.unwrap_or(6);
    let whole = |text: String| if spec.alternate && places == 0 { format!("{}.", text) } else { text };
    let exponent = |text: String| if spec.alternate && places == 0 { text.replacen('e', ".e", 1) } else { text };
    Ok(match spec.kind {
        'f' | 'F' => whole(format!("{:.*}", places, size)),
        '%' => format!("{}%", whole(format!("{:.*}", places, size * 100.0))),
        'e' => with_exponent(&exponent(format!("{:.*e}", places, size))),
        'E' => with_exponent(&exponent(format!("{:.*e}", places, size))).to_uppercase(),
        'g' | 'n' => general(size, places, spec.alternate, false),
        'G' => general(size, places, spec.alternate, false).to_uppercase(),
        ' ' => match spec.precision {
            Some(p) => general(size, p, spec.alternate, true),
            None => float_text(size),
        },
        other => return Err(bad_kind(other, "float")),
    })
}

fn format_complex(re: f64, im: f64, text: &str) -> R<Str> {
    let spec = read_spec(text, "complex", ' ')?;
    if !matches!(spec.kind, ' ' | 'e' | 'E' | 'f' | 'F' | 'g' | 'G' | 'n') {
        return Err(bad_kind(spec.kind, "complex"));
    }
    if spec.fill == '0' {
        return Err(value_error("Zero padding is not allowed in complex format specifier"));
    }
    if spec.align == '=' {
        return Err(value_error("'=' alignment flag is not allowed in complex format specifier"));
    }
    let of = |v: f64, sign: char| -> R<Str> {
        let kind = if spec.kind == ' ' && spec.precision.is_some() { 'g' } else { spec.kind };
        let one = Spec { fill: ' ', align: ' ', sign, width: 0, kind, ..copy_spec(&spec) };
        if kind == ' ' {
            // Like str(), which leaves out `.0`
            let digits = float_digits(v.abs(), &one)?;
            let negative = v < 0.0 || (v == 0.0 && v.to_bits() != 0);
            return Ok(lay_out_number(negative, "", digits.strip_suffix(".0").unwrap_or(&digits), &one, 3));
        }
        format_float_spec(v, &one)
    };
    let body = if spec.kind == ' ' && re == 0.0 && re.to_bits() == 0 {
        format!("{}j", of(im, spec.sign)?.as_str())
    } else {
        let both = format!("{}{}j", of(re, spec.sign)?.as_str(), of(im, '+')?.as_str());
        if spec.kind == ' ' { format!("({})", both) } else { both }
    };
    Ok(lay_out_text(&body, &spec, '>'))
}

fn copy_spec(s: &Spec) -> Spec {
    Spec {
        fill: s.fill, align: s.align, sign: s.sign, unsigned_zero: s.unsigned_zero, alternate: s.alternate, zero: s.zero, width: s.width,
        group: s.group, precision: s.precision, kind: s.kind,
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
    let limit = if plain { p as i64 - 1 } else { p as i64 };
    if exponent < -4 || exponent >= limit {
        let mut parts = scientific.split('e');
        let digits = match parts.next() {
            Some(d) => d.to_string(),
            None => String::new(),
        };
        let digits = if !keep_zeros {
            without_zeros(&digits)
        } else if digits.contains('.') {
            digits
        } else {
            format!("{}.", digits)
        };
        return with_exponent(&format!("{}e{}", digits, exponent));
    }
    let text = format!("{:.*}", (p as i64 - 1 - exponent) as usize, x);
    if keep_zeros {
        return if text.contains('.') { text } else { format!("{}.", text) };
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
    let spec = read_spec(spec, "str", 's')?;
    if spec.kind != ' ' && spec.kind != 's' {
        return Err(bad_kind(spec.kind, "str"));
    }
    if spec.sign != 's' {
        return Err(value_error(if spec.sign == ' ' {
            "Space not allowed in string format specifier"
        } else {
            "Sign not allowed in string format specifier"
        }));
    }
    if spec.unsigned_zero {
        return Err(value_error("Negative zero coercion (z) not allowed in string format specifier"));
    }
    if spec.alternate {
        return Err(value_error("Alternate form (#) not allowed in string format specifier"));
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
        V::Bool(b) => if spec.is_empty() { str_of(v) } else { format_int_as(*b as i64, spec, "bool") },
        V::Complex(c) => {
            if spec.is_empty() {
                return str_of(v);
            }
            format_complex(c.0, c.1, spec)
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
    let out = fill_fields(text, &Given::Args(args, kw), &mut next, 2)?;
    Ok(Str::from(out))
}

// str.format_map(names)
pub fn format_from(text: &str, names: &V) -> R<Str> {
    let mut next = 0;
    let out = fill_fields(text, &Given::Names(names), &mut next, 2)?;
    Ok(Str::from(out))
}

// Where the fields of a format come from
enum Given<'a> {
    Args(&'a [V], &'a [Kw]),
    Names(&'a V),
}

// `next` is the number of the next field without one, or -1 after a field that has its number.
fn fill_fields(text: &str, given: &Given, next: &mut i64, depth: i64) -> R<String> {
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
            out.push_str(&fill_field(&field, given, next, depth)?);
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

fn fill_field(field: &str, given: &Given, next: &mut i64, depth: i64) -> R<String> {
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
            if *next < 0 {
                return Err(value_error("cannot switch from manual field specification to automatic field numbering"));
            }
            *next += 1;
            *next - 1
        } else {
            if *next > 0 {
                return Err(value_error("cannot switch from automatic field numbering to manual field specification"));
            }
            *next = -1;
            match first.parse::<i64>() {
                Ok(i) => i,
                Err(_) => return Err(value_error("Too many decimal digits in format string")),
            }
        };
        match given {
            Given::Names(_) => return Err(value_error("Format string contains positional fields")),
            Given::Args(args, _) => match args.get(place as usize) {
                Some(v) => v.clone(),
                None => return Err(raise(k::INDEX_ERROR, &format!("Replacement index {} out of range for positional args tuple", place))),
            },
        }
    } else {
        match given {
            Given::Names(names) => getitem(names, &V::Str(Str::new(&first)))?,
            Given::Args(_, kw) => match kw.iter().find(|(k, _)| k.is(&first)) {
                Some((_, v)) => v.clone(),
                None => return Err(raise(k::KEY_ERROR, &first)),
            },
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
    let spec = if spec.contains('{') { fill_fields(&spec, given, next, depth - 1)? } else { spec };
    Ok(format_v(&v, &spec)?.as_str().to_string())
}

// `text % args`
pub fn percent(text: &str, args: &V) -> R<Str> {
    percent_of(text, args, false)
}

// The text that a value has in the format of a bytes object, with a character for each byte
fn byte_text(v: &V) -> R<String> {
    let bytes = if is_buffer(v) {
        bytes_of(v)?
    } else {
        match call_special(v, n::__bytes__, &[])? {
            Some(out) => bytes_of(&out)?,
            None => return Err(type_error(&format!(
                "%b requires a bytes-like object, or an object that implements __bytes__, not '{}'", type_name(v)))),
        }
    };
    Ok(bytes.iter().map(|b| *b as char).collect())
}

// `raw` is for the format of a bytes object, which `text` is with a character for each byte.
pub fn percent_of(text: &str, args: &V, raw: bool) -> R<Str> {
    let c = text.as_bytes();
    let items: &[V] = match args {
        V::Tuple(items) => items,
        other => std::slice::from_ref(other),
    };
    let is_map = match args {
        V::Bytes(_) => !raw,
        V::Dict(_) | V::List(_) | V::Range(_) => true,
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
            fill: ' ', align: ' ', sign: '-', unsigned_zero: false, alternate: false, zero: false, width: 0, group: ' ', precision: None,
            kind: ' ',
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
                getitem(args, &if raw { V::Bytes(std::rc::Rc::new(name.chars().map(|c| c as u32 as u8).collect())) } else { V::Str(Str::new(name)) })?
            }
            None => take()?,
        };
        if left {
            spec.align = '<';
            spec.zero = false;
        }
        if spec.width == 0 && spec.precision.is_none() {
            match (kind, &v) {
                ('s', _) if !raw => {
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
            's' | 'b' if raw => {
                spec.zero = false;
                let body: String = match spec.precision {
                    Some(p) => byte_text(&v)?.chars().take(p).collect(),
                    None => byte_text(&v)?,
                };
                lay_out_text(&body, &spec, '>')
            }
            'c' if raw => {
                let body = match &v {
                    V::Bytes(_) | V::ByteArray(_) if bytes_of(&v)?.len() == 1 => byte_text(&v)?,
                    V::Int(i) => if *i < 0 || *i > 255 {
                        return Err(raise(k::OVERFLOW_ERROR, "%c arg not in range(256)"));
                    } else {
                        String::from(*i as u8 as char)
                    },
                    V::Big(_) => return Err(raise(k::OVERFLOW_ERROR, "%c arg not in range(256)")),
                    _ => return Err(type_error(&format!("%c requires an integer in range(256) or a single byte, not {}", type_name(&v)))),
                };
                lay_out_text(&body, &spec, '>')
            }
            'r' if raw => lay_out_text(&escape_text(repr(&v)?.as_str()), &spec, '>'),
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
                    other => {
                        let real = matches!(kind, 'd' | 'i' | 'u');
                        let found = match plain(other) {
                            base @ (V::Int(_) | V::Big(_)) => Some(base),
                            _ => match if real { call_special(other, n::__int__, &[])? } else { None } {
                                Some(v) => Some(v),
                                None => index_value(other)?,
                            },
                        };
                        match found {
                            Some(v) => v,
                            None => return Err(type_error(&format!("%{} format: {} is required, not {}", kind,
                                if real { "a real number" } else { "an integer" }, type_name(other)))),
                        }
                    }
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
                    None => format_big_spec(&big_of(&whole)?, &spec, "int")?,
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
        return Err(type_error(if raw { "not all arguments converted during bytes formatting" } else { "not all arguments converted during string formatting" }));
    }
    Ok(Str::from(out))
}
