// An expression as text, written the way CPython writes annotations that `from __future__ import annotations` keeps

use crate::ast::*;

// How tightly the operators bind
const TUPLE: u32 = 0;
const TEST: u32 = 1;
const OR: u32 = 2;
const AND: u32 = 3;
const NOT: u32 = 4;
const CMP: u32 = 5;
const EXPR: u32 = 6;
const XOR: u32 = 7;
const BAND: u32 = 8;
const SHIFT: u32 = 9;
const ARITH: u32 = 10;
const TERM: u32 = 11;
const FACTOR: u32 = 12;
const POWER: u32 = 13;
const AWAIT: u32 = 14;
const ATOM: u32 = 15;

pub fn written(e: &Expr) -> String {
    let mut out = String::new();
    put(e, TEST, &mut out);
    out
}

// Whether a text starts with `from __future__ import annotations`
pub fn keeps_hints(body: &[Stmt]) -> bool {
    body.iter().any(|s| match &s.k {
        St::From(0, path, names) => path.as_str() == "__future__" && names.iter().any(|(n, _)| n.is("annotations")),
        _ => false,
    })
}

fn put_all(items: &[Expr], out: &mut String) {
    for (i, x) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        put(x, TEST, out);
    }
}

fn joined(items: &[Expr], word: &str, own: u32, out: &mut String) {
    for (i, x) in items.iter().enumerate() {
        if i > 0 {
            out.push_str(word);
        }
        put(x, own + 1, out);
    }
}

fn level(e: &Expr) -> u32 {
    match &e.k {
        Ex::Tuple(items) if !items.is_empty() => TUPLE,
        Ex::Lambda(_) | Ex::IfExp(_, _, _) => TEST,
        Ex::Walrus(_, _) => TUPLE,
        Ex::Or(_) => OR,
        Ex::And(_) => AND,
        Ex::Un("not", _) => NOT,
        Ex::Un(_, _) => FACTOR,
        Ex::Int(i) if *i < 0 => FACTOR,
        Ex::Float(x) if *x < 0.0 => FACTOR,
        Ex::Cmp(_, _) => CMP,
        Ex::Bin(_, op, _) => match *op {
            "|" => EXPR,
            "^" => XOR,
            "&" => BAND,
            "<<" | ">>" => SHIFT,
            "+" | "-" => ARITH,
            "**" => POWER,
            _ => TERM,
        },
        Ex::Await(_) => AWAIT,
        _ => ATOM,
    }
}

fn put(e: &Expr, around: u32, out: &mut String) {
    let own = level(e);
    if around > own {
        out.push('(');
        put_bare(e, own, out);
        out.push(')');
    } else {
        put_bare(e, own, out);
    }
}

fn put_bare(e: &Expr, own: u32, out: &mut String) {
    match &e.k {
        Ex::Int(i) => out.push_str(&format!("{}", i)),
        Ex::Big(digits, base) => out.push_str(&decimal(digits, *base)),
        Ex::Float(x) => out.push_str(&float(*x)),
        Ex::Imag(x) => {
            let text = float(*x);
            out.push_str(text.strip_suffix(".0").unwrap_or(&text));
            out.push('j');
        }
        Ex::Str(s) => put_text(s.as_str(), false, out),
        Ex::Bytes(all) => {
            let mut text = String::new();
            for b in all.iter() {
                text.push(*b as char);
            }
            out.push('b');
            put_text(&text, true, out);
        }
        Ex::FStr(parts) => {
            let mut text = String::new();
            put_parts(parts, &mut text);
            out.push('f');
            put_text(&text, false, out);
        }
        Ex::Bool(b) => out.push_str(if *b { "True" } else { "False" }),
        Ex::None => out.push_str("None"),
        Ex::Ellipsis => out.push_str("..."),
        Ex::Name(n) => put_name(*n, out),
        Ex::List(items) => {
            out.push('[');
            put_all(items, out);
            out.push(']');
        }
        Ex::Tuple(items) => {
            if items.is_empty() {
                out.push_str("()");
            }
            put_all(items, out);
            if items.len() == 1 {
                out.push(',');
            }
        }
        Ex::Set(items) => {
            out.push('{');
            put_all(items, out);
            out.push('}');
        }
        Ex::Dict(items) => {
            out.push('{');
            for (i, (key, value)) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                match key {
                    Some(key) => {
                        put(key, TEST, out);
                        out.push_str(": ");
                        put(value, TEST, out);
                    }
                    None => {
                        out.push_str("**");
                        put(value, EXPR, out);
                    }
                }
            }
            out.push('}');
        }
        Ex::Bin(a, op, b) => {
            // `**` groups from the right, and the others from the left.
            put(a, if *op == "**" { own + 1 } else { own }, out);
            out.push(' ');
            out.push_str(op);
            out.push(' ');
            put(b, if *op == "**" { own } else { own + 1 }, out);
        }
        Ex::Un(op, x) => {
            out.push_str(op);
            if *op == "not" {
                out.push(' ');
            }
            put(x, own, out);
        }
        Ex::And(items) => joined(items, " and ", AND, out),
        Ex::Or(items) => joined(items, " or ", OR, out),
        Ex::Cmp(a, more) => {
            put(a, CMP + 1, out);
            for (op, x) in more.iter() {
                out.push(' ');
                out.push_str(op);
                out.push(' ');
                put(x, CMP + 1, out);
            }
        }
        Ex::Call(f, args) => {
            put(f, ATOM, out);
            if let [Arg { kind: ArgKind::Pos, value }] = args.as_slice() {
                if matches!(value.k, Ex::Comp(CompKind::Gen, _, _, _)) {
                    put(value, TEST, out);
                    return;
                }
            }
            out.push('(');
            let mut first = true;
            // Those with names come after the others.
            for named in [false, true].iter() {
                for a in args.iter() {
                    if matches!(a.kind, ArgKind::Kw(_) | ArgKind::DStar) != *named {
                        continue;
                    }
                    if !first {
                        out.push_str(", ");
                    }
                    first = false;
                    match a.kind {
                        ArgKind::Kw(n) => {
                            put_name(n, out);
                            out.push('=');
                        }
                        ArgKind::DStar => out.push_str("**"),
                        ArgKind::Star => out.push('*'),
                        ArgKind::Pos => {}
                    }
                    put(&a.value, if a.kind == ArgKind::Star { EXPR } else { TEST }, out);
                }
            }
            out.push(')');
        }
        Ex::Star(x) => {
            out.push('*');
            put(x, EXPR, out);
        }
        Ex::Attr(x, n) => {
            put(x, ATOM, out);
            out.push_str(if matches!(x.k, Ex::Int(_) | Ex::Big(_, _)) { " ." } else { "." });
            put_name(*n, out);
        }
        Ex::Index(x, key) => {
            put(x, ATOM, out);
            out.push('[');
            put(key, TUPLE, out);
            out.push(']');
        }
        Ex::Slice(from, to, step) => {
            if let Some(x) = from {
                put(x, TEST, out);
            }
            out.push(':');
            if let Some(x) = to {
                put(x, TEST, out);
            }
            if let Some(x) = step {
                out.push(':');
                put(x, TEST, out);
            }
        }
        Ex::Lambda(def) => {
            out.push_str(if def.params.is_empty() { "lambda" } else { "lambda " });
            put_params(&def.params, out);
            out.push_str(": ");
            if let Some(Stmt { k: St::Return(Some(x)), .. }) = def.body.first() {
                put(x, TEST, out);
            }
        }
        Ex::IfExp(test, a, b) => {
            put(a, TEST + 1, out);
            out.push_str(" if ");
            put(test, TEST + 1, out);
            out.push_str(" else ");
            put(b, TEST, out);
        }
        Ex::Comp(kind, item, value, fors) => {
            let (open, close) = match kind {
                CompKind::List => ('[', ']'),
                CompKind::Gen => ('(', ')'),
                _ => ('{', '}'),
            };
            out.push(open);
            put(item, TEST, out);
            if let Some(value) = value {
                out.push_str(": ");
                put(value, TEST, out);
            }
            for f in fors.iter() {
                out.push_str(if f.is_async { " async for " } else { " for " });
                put(&f.target, TUPLE, out);
                out.push_str(" in ");
                put(&f.iter, TEST + 1, out);
                for test in f.ifs.iter() {
                    out.push_str(" if ");
                    put(test, TEST + 1, out);
                }
            }
            out.push(close);
        }
        Ex::Yield(x) => {
            out.push_str("(yield");
            if let Some(x) = x {
                out.push(' ');
                put(x, TEST, out);
            }
            out.push(')');
        }
        Ex::YieldFrom(x) => {
            out.push_str("(yield from ");
            put(x, TEST, out);
            out.push(')');
        }
        Ex::Await(x) => {
            out.push_str("await ");
            put(x, ATOM, out);
        }
        Ex::Walrus(n, x) => {
            put_name(*n, out);
            out.push_str(" := ");
            put(x, ATOM, out);
        }
    }
}

// The variable of a type parameter has the name of that in the middle.
fn put_name(n: Sym, out: &mut String) {
    let text = n.text();
    match text.strip_prefix("type%") {
        Some(rest) => out.push_str(rest.split('%').next().unwrap_or("")),
        None => out.push_str(text.as_str()),
    }
}

fn put_params(params: &[Param], out: &mut String) {
    let mut star = false;
    for (i, p) in params.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        match p.kind {
            ParamKind::VarPos => {
                star = true;
                out.push('*');
            }
            ParamKind::KwOnly if !star => {
                star = true;
                out.push_str("*, ");
            }
            ParamKind::VarKw => out.push_str("**"),
            _ => {}
        }
        put_name(p.name, out);
        if let Some(x) = &p.default {
            out.push('=');
            put(x, TEST, out);
        }
        if p.kind == ParamKind::PosOnly && !params.iter().skip(i + 1).any(|x| x.kind == ParamKind::PosOnly) {
            out.push_str(", /");
        }
    }
}

// What stands between the quotes of an f-string
fn put_parts(parts: &[FPart], out: &mut String) {
    for part in parts.iter() {
        match part {
            FPart::Lit(text) => {
                for c in text.chars() {
                    out.push(c);
                    if c == '{' || c == '}' {
                        out.push(c);
                    }
                }
            }
            FPart::Value(x, how, spec) => {
                let mut text = String::new();
                put(x, TEST + 1, &mut text);
                out.push_str(if text.starts_with('{') { "{ " } else { "{" });
                out.push_str(&text);
                if *how != ' ' {
                    out.push('!');
                    out.push(*how);
                }
                if !spec.is_empty() {
                    out.push(':');
                    put_parts(spec, out);
                }
                out.push('}');
            }
        }
    }
}

// A text in quotes, or bytes, with a character for each
fn put_text(text: &str, bytes: bool, out: &mut String) {
    let quote = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
    out.push(quote);
    for c in text.chars() {
        let code = c as u32;
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ if c == quote => {
                out.push('\\');
                out.push(c);
            }
            _ if code < 32 || code >= 127 && (bytes || code <= 160 || code == 173) => out.push_str(&format!("\\x{:02x}", code)),
            _ => out.push(c),
        }
    }
    out.push(quote);
}

fn float(x: f64) -> String {
    if x - x != 0.0 {
        return "1e309".to_string();
    }
    let short = format!("{:e}", x);
    let (digits, power) = match short.split_once('e') {
        Some((digits, power)) => (digits, power.parse::<i64>().unwrap_or(0)),
        None => (short.as_str(), 0),
    };
    if power < -4 || power >= 16 {
        return format!("{}e{}{:02}", digits, if power < 0 { '-' } else { '+' }, power.abs());
    }
    let text = format!("{}", x);
    if text.contains('.') { text } else { format!("{}.0", text) }
}

// The digits of a long number in base 10
fn decimal(digits: &str, base: u32) -> String {
    // From the lowest one, nine digits each
    let mut parts: Vec<u64> = vec![0];
    for c in digits.chars() {
        let mut more = match c.to_digit(base) {
            Some(d) => d as u64,
            None => continue,
        };
        for part in parts.iter_mut() {
            let sum = (*part).wrapping_mul(base as u64).wrapping_add(more);
            *part = sum % 1_000_000_000;
            more = sum / 1_000_000_000;
        }
        if more > 0 {
            parts.push(more);
        }
    }
    let mut out = String::new();
    for (i, part) in parts.iter().rev().enumerate() {
        out.push_str(&if i == 0 { format!("{}", part) } else { format!("{:09}", part) });
    }
    out
}
