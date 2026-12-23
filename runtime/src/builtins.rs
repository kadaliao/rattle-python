// The builtin functions: first those for values of a known type, and then those for dynamic ones.

use crate::*;
use std::cell::RefCell;
use std::cell::Cell;
use std::rc::Rc;

// min() and max(). Of equal items the first one wins.
pub fn best<T: Value, I: Steps<Item = T>>(items: I, largest: bool) -> R<Option<T>> {
    let mut items = items;
    let mut out = match items.step()? {
        Some(x) => x,
        None => return Ok(None),
    };
    while let Some(x) = items.step()? {
        if if largest { out.less(&x)? } else { x.less(&out)? } {
            out = x;
        }
    }
    Ok(Some(out))
}

pub fn best_by<T: Value, K: Value, I: Steps<Item = T>, F: Fn(&T) -> R<K>>(items: I, key: F, largest: bool) -> R<Option<T>> {
    let mut items = items;
    let mut out = match items.step()? {
        Some(x) => x,
        None => return Ok(None),
    };
    let mut top = key(&out)?;
    while let Some(x) = items.step()? {
        let k = key(&x)?;
        if if largest { top.less(&k)? } else { k.less(&top)? } {
            out = x;
            top = k;
        }
    }
    Ok(Some(out))
}

pub fn some_best<T>(v: Option<T>, largest: bool) -> R<T> {
    match v {
        Some(v) => Ok(v),
        None => Err(value_error(if largest { "max() iterable argument is empty" } else { "min() iterable argument is empty" })),
    }
}

pub fn sum_ints<I: Steps<Item = i64>>(items: I, from: i64) -> R<i64> {
    let mut items = items;
    let mut out = from;
    while let Some(x) = items.step()? {
        out = add(out, x)?;
    }
    Ok(out)
}

pub fn sum_bools<I: Steps<Item = bool>>(items: I, from: i64) -> R<i64> {
    let mut items = items;
    let mut out = from;
    while let Some(x) = items.step()? {
        out = add(out, x as i64)?;
    }
    Ok(out)
}

// The sum of floats, which is the int `from` when there are none
pub fn sum_floats<I: Steps<Item = f64>>(items: I, from: Num) -> R<Num> {
    let mut items = items;
    let mut sum = FloatSum::new(from.float());
    let mut any = false;
    while let Some(x) = items.step()? {
        sum.add(x);
        any = true;
    }
    Ok(if any { Num::F(sum.value()) } else { from })
}

// The sum of values of any type. As in CPython, floats that follow ints or the start add up with a correction,
// until something comes that isn't a number.
pub struct Sum {
    out: V,
    floats: Option<FloatSum>,
    // Whether only ints came until now
    ints: bool,
}

impl Sum {
    pub fn new(from: V) -> R<Sum> {
        let floats = match &from {
            V::Str(_) => return Err(type_error("sum() can't sum strings [use ''.join(seq) instead]")),
            V::Bytes(_) => return Err(type_error("sum() can't sum bytes [use b''.join(seq) instead]")),
            V::ByteArray(_) => return Err(type_error("sum() can't sum bytearray [use b''.join(seq) instead]")),
            V::Float(x) => Some(FloatSum::new(*x)),
            _ => None,
        };
        let ints = matches!(from, V::Int(_));
        Ok(Sum { out: from, floats, ints })
    }

    pub fn add(&mut self, x: &V) -> R<()> {
        if let Some(sum) = &mut self.floats {
            match x {
                V::Float(y) => {
                    sum.add(*y);
                    return Ok(());
                }
                V::Int(y) => {
                    sum.add(*y as f64);
                    return Ok(());
                }
                _ => self.out = V::Float(sum.value()),
            }
            self.floats = None;
        }
        self.out = add_v(&self.out, x)?;
        if self.ints && !matches!(x, V::Int(_) | V::Bool(_)) {
            self.ints = false;
            if let V::Float(y) = &self.out {
                self.floats = Some(FloatSum::new(*y));
            }
        }
        Ok(())
    }

    pub fn value(self) -> V {
        match self.floats {
            Some(sum) => V::Float(sum.value()),
            None => self.out,
        }
    }
}

pub fn sum_v<I: Steps<Item = V>>(items: I, from: V) -> R<V> {
    let mut items = items;
    let mut sum = Sum::new(from)?;
    while let Some(x) = items.step()? {
        sum.add(&x)?;
    }
    Ok(sum.value())
}

pub fn any<T: Value, I: Steps<Item = T>>(items: I) -> R<bool> {
    let mut items = items;
    while let Some(x) = items.step()? {
        if x.truth()? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn all<T: Value, I: Steps<Item = T>>(items: I) -> R<bool> {
    let mut items = items;
    while let Some(x) = items.step()? {
        if !x.truth()? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn sorted<T: Value, I: Steps<Item = T>>(items: I, reverse: bool) -> R<List<T>> {
    Ok(List::of(T::sort(gather(items)?, reverse)?))
}

pub fn sorted_by<T: Value, K: Value, I: Steps<Item = T>, F: Fn(&T) -> R<K>>(items: I, key: F, reverse: bool) -> R<List<T>> {
    let out = to_list(items)?;
    out.sort_by(key, reverse)?;
    Ok(out)
}

// Joins the texts that an iterator gives.
pub fn join_steps<I: Steps<Item = Str>>(sep: &Str, items: I) -> R<Str> {
    let mut items = items;
    let mut out = String::new();
    let mut first = true;
    while let Some(x) = items.step()? {
        if !first {
            out.push_str(sep.as_str());
        }
        first = false;
        out.push_str(x.as_str());
    }
    Ok(Str::from(out))
}

// print(*items)
pub fn spread<T: Value, I: Steps<Item = T>>(items: I, sep: &str, out: &mut String) -> R<()> {
    let mut items = items;
    let mut first = true;
    while let Some(x) = items.step()? {
        if !first {
            out.push_str(sep);
        }
        first = false;
        x.show(out)?;
    }
    Ok(())
}

// The builtin functions on dynamic values, with the arguments as the program gave them

fn too_few(name: &str, want: usize, got: usize) -> Exc {
    type_error(&format!("{}() takes at least {} argument{} ({} given)", name, want, if want == 1 { "" } else { "s" }, got))
}

fn arg<'a>(name: &str, args: &'a [V], i: usize) -> R<&'a V> {
    match args.get(i) {
        Some(v) => Ok(v),
        None => Err(too_few(name, i + 1, args.len())),
    }
}

fn flag(kw: &[Kw], name: &str) -> R<bool> {
    match keyword(kw, name) {
        Some(v) => truth(&v),
        None => Ok(false),
    }
}

pub fn b_print(args: &[V], kw: &[Kw]) -> R<V> {
    let text_of = |name: &str, default: &str| -> R<Str> {
        match keyword(kw, name) {
            None | Some(V::None) => Ok(Str::new(default)),
            Some(v) => match plain(&v) {
                V::Str(s) => Ok(s),
                _ => Err(type_error(&format!("{} must be None or a string, not {}", name, type_name(&v)))),
            },
        }
    };
    let (sep, end) = (text_of("sep", " ")?, text_of("end", "\n")?);
    let file = match keyword(kw, "file") {
        None | Some(V::None) => print_target(),
        Some(f) => Some(f),
    };
    if let Some(file @ (V::Inst(_) | V::Obj(_))) = &file {
        // Such an object gets each part on its own.
        let mut first = true;
        for v in args.iter() {
            if !first {
                write_to(file, sep.as_str())?;
            }
            first = false;
            let mut out = String::new();
            show_v(v, &mut out)?;
            write_to(file, &out)?;
        }
        write_to(file, end.as_str())?;
        if flag(kw, "flush")? {
            call_method(n::flush, &[file.clone()], &[])?;
        }
        return Ok(V::None);
    }
    let mut out = String::new();
    let mut first = true;
    for v in args.iter() {
        if !first {
            out.push_str(sep.as_str());
        }
        first = false;
        show_v(v, &mut out)?;
    }
    out.push_str(end.as_str());
    match file {
        Some(f) => write_to(&f, &out)?,
        None => print_text(&out)?,
    }
    if flag(kw, "flush")? {
        flush_output();
    }
    Ok(V::None)
}

pub fn b_len(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Int(length(arg("len", args, 0)?)?))
}

pub fn b_repr(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Str(repr(arg("repr", args, 0)?)?))
}

pub fn b_ascii(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Str(Str::from(escape_text(repr(arg("ascii", args, 0)?)?.as_str()))))
}

pub fn b_isinstance(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Bool(isinstance(arg("isinstance", args, 0)?, arg("isinstance", args, 1)?)?))
}

pub fn b_issubclass(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Bool(issubclass(arg("issubclass", args, 0)?, arg("issubclass", args, 1)?)?))
}

fn min_max(args: &[V], kw: &[Kw], largest: bool) -> R<V> {
    let name = if largest { "max" } else { "min" };
    let items = if args.len() == 1 { each(&args[0])? } else { each(&tuple(args.to_vec()))? };
    if args.is_empty() {
        return Err(type_error(&format!("{} expected at least 1 argument, got 0", name)));
    }
    if args.len() > 1 && keyword(kw, "default").is_some() {
        return Err(type_error(&format!("Cannot specify a default for {}() with multiple positional arguments", name)));
    }
    let found = match keyword(kw, "key") {
        None | Some(V::None) => best(items, largest)?,
        Some(f) => best_by(items, |x| call(&f, &[x.clone()], &[]), largest)?,
    };
    match (found, keyword(kw, "default")) {
        (Some(v), _) => Ok(v),
        (None, Some(v)) => Ok(v),
        (None, None) => some_best(None, largest),
    }
}

pub fn b_min(args: &[V], kw: &[Kw]) -> R<V> {
    min_max(args, kw, false)
}

pub fn b_max(args: &[V], kw: &[Kw]) -> R<V> {
    min_max(args, kw, true)
}

pub fn b_sum(args: &[V], kw: &[Kw]) -> R<V> {
    let from = match args.get(1) {
        Some(v) => v.clone(),
        None => match keyword(kw, "start") {
            Some(v) => v,
            None => V::Int(0),
        },
    };
    sum_v(each(arg("sum", args, 0)?)?, from)
}

pub fn b_any(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Bool(any(each(arg("any", args, 0)?)?)?))
}

pub fn b_all(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Bool(all(each(arg("all", args, 0)?)?)?))
}

pub fn b_sorted(args: &[V], kw: &[Kw]) -> R<V> {
    let out = List::of(collect(arg("sorted", args, 0)?)?);
    sort_v(&out, kw)?;
    Ok(V::List(out))
}

pub fn b_abs(args: &[V], _kw: &[Kw]) -> R<V> {
    abs_v(arg("abs", args, 0)?)
}

pub fn b_round(args: &[V], kw: &[Kw]) -> R<V> {
    match keyword(kw, "ndigits") {
        Some(d) => round_v(arg("round", args, 0)?, Some(&d)),
        None => round_v(arg("round", args, 0)?, args.get(1)),
    }
}

pub fn b_pow(args: &[V], kw: &[Kw]) -> R<V> {
    let m = match args.get(2) {
        Some(m) => m.clone(),
        None => match keyword(kw, "mod") {
            Some(m) => m,
            None => V::None,
        },
    };
    power_mod(arg("pow", args, 0)?, arg("pow", args, 1)?, &m)
}

pub fn b_divmod(args: &[V], _kw: &[Kw]) -> R<V> {
    divmod_v(arg("divmod", args, 0)?, arg("divmod", args, 1)?)
}

pub fn b_enumerate(args: &[V], kw: &[Kw]) -> R<V> {
    let items = match args.get(0).cloned().or_else(|| keyword(kw, "iterable")) {
        Some(items) => items,
        None => return Err(type_error("enumerate() missing required argument 'iterable' (pos 1)")),
    };
    let from = match args.get(1).cloned().or_else(|| keyword(kw, "start")) {
        Some(from) => match plain(&from) {
            V::Int(i) if i < i64::MAX / 2 => i,
            from @ (V::Int(_) | V::Big(_)) => return Ok(V::Iter(Iter::new(Counted { items: each(&items)?, at: from }))),
            _ => to_index(&from)?,
        },
        None => 0,
    };
    Ok(V::Iter(enumerate_v(each(&items)?, from)))
}

pub fn b_zip(args: &[V], kw: &[Kw]) -> R<V> {
    let mut items = Vec::new();
    for v in args.iter() {
        items.push(each(v)?);
    }
    Ok(V::Iter(zip_all(items, flag(kw, "strict")?)))
}

pub fn b_map(args: &[V], _kw: &[Kw]) -> R<V> {
    let f = arg("map", args, 0)?;
    arg("map", args, 1)?;
    let mut items = Vec::new();
    for v in args[1..].iter() {
        items.push(each(v)?);
    }
    Ok(V::Iter(map(f, items)))
}

pub fn b_filter(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Iter(filter(arg("filter", args, 0)?, each(arg("filter", args, 1)?)?)))
}

pub fn b_reversed(args: &[V], _kw: &[Kw]) -> R<V> {
    reversed(arg("reversed", args, 0)?)
}

pub fn b_iter(args: &[V], _kw: &[Kw]) -> R<V> {
    match args.get(1) {
        Some(_) if !truth(&b_callable(&[args[0].clone()], &[])?)? => Err(type_error("iter(v, w): v must be callable")),
        Some(stop) => Ok(iter_until(&args[0], stop)),
        None => iter(arg("iter", args, 0)?),
    }
}

pub fn b_next(args: &[V], _kw: &[Kw]) -> R<V> {
    let it = arg("next", args, 0)?;
    match args.get(1) {
        Some(default) => match next(it)? {
            Some(v) => Ok(v),
            None => Ok(default.clone()),
        },
        None => next_or_stop(it),
    }
}

pub fn b_getattr(args: &[V], _kw: &[Kw]) -> R<V> {
    let (v, name) = (arg("getattr", args, 0)?, attr_name(arg("getattr", args, 1)?)?);
    match args.get(2) {
        Some(default) => match getattr_or(v, name, None)? {
            Some(out) => Ok(out),
            None => Ok(default.clone()),
        },
        None => getattr(v, name),
    }
}

pub fn b_hasattr(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Bool(hasattr(arg("hasattr", args, 0)?, attr_name(arg("hasattr", args, 1)?)?)?))
}

pub fn b_setattr(args: &[V], _kw: &[Kw]) -> R<V> {
    setattr(arg("setattr", args, 0)?, attr_name(arg("setattr", args, 1)?)?, arg("setattr", args, 2)?)?;
    Ok(V::None)
}

pub fn b_delattr(args: &[V], _kw: &[Kw]) -> R<V> {
    delattr(arg("delattr", args, 0)?, attr_name(arg("delattr", args, 1)?)?)?;
    Ok(V::None)
}

pub fn b_aiter(args: &[V], _kw: &[Kw]) -> R<V> {
    async_iter(arg("aiter", args, 0)?)
}

pub fn b_anext(args: &[V], _kw: &[Kw]) -> R<V> {
    let v = arg("anext", args, 0)?;
    let own = match v {
        V::Iter(it) => it.0.run_async(n::__anext__, &[])?,
        _ => call_special(v, n::__anext__, &[])?,
    };
    let step = match own {
        Some(step) => step,
        None => return Err(type_error(&format!("'{}' object is not an async iterator", type_name(v)))),
    };
    Ok(match args.get(1) {
        Some(other) => async_next_or(step, other.clone()),
        None => step,
    })
}

pub fn b_callable(args: &[V], _kw: &[Kw]) -> R<V> {
    let v = arg("callable", args, 0)?;
    Ok(V::Bool(match v {
        V::Func(_) | V::Bound(_) | V::Class(_) => true,
        V::Inst(_) | V::Obj(_) => has_special(v, n::__call__),
        _ => false,
    }))
}

pub fn b_id(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Int(id(arg("id", args, 0)?)))
}

pub fn b_hash(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Int(hash_v(arg("hash", args, 0)?)?))
}

pub fn b_ord(args: &[V], _kw: &[Kw]) -> R<V> {
    let v = arg("ord", args, 0)?;
    match plain(v) {
        V::Str(s) => Ok(V::Int(s.ord()?)),
        base @ (V::Bytes(_) | V::ByteArray(_)) => {
            let bytes = bytes_of(&base)?;
            if bytes.len() != 1 {
                return Err(type_error(&format!("ord() expected a character, but string of length {} found", bytes.len())));
            }
            Ok(V::Int(bytes[0] as i64))
        }
        _ => Err(type_error(&format!("ord() expected string of length 1, but {} found", type_name(v)))),
    }
}

pub fn b_chr(args: &[V], _kw: &[Kw]) -> R<V> {
    Ok(V::Str(chr(to_index(arg("chr", args, 0)?)?)?))
}

fn radix_text(name: &str, args: &[V], spec: &str) -> R<V> {
    Ok(V::Str(format_big(&big_of(arg(name, args, 0)?)?, spec)?))
}

pub fn b_hex(args: &[V], _kw: &[Kw]) -> R<V> {
    radix_text("hex", args, "#x")
}

pub fn b_oct(args: &[V], _kw: &[Kw]) -> R<V> {
    radix_text("oct", args, "#o")
}

pub fn b_bin(args: &[V], _kw: &[Kw]) -> R<V> {
    radix_text("bin", args, "#b")
}

pub fn b_format(args: &[V], _kw: &[Kw]) -> R<V> {
    let spec = match args.get(1) {
        Some(v) => match plain(v) {
            V::Str(s) => s,
            _ => return Err(type_error(&format!("format() argument 2 must be str, not {}", type_name(v)))),
        },
        None => Str::new(""),
    };
    Ok(V::Str(format_v(arg("format", args, 0)?, spec.as_str())?))
}

pub fn b_dir(args: &[V], _kw: &[Kw]) -> R<V> {
    dir(arg("dir", args, 0)?)
}

pub fn b_vars(args: &[V], _kw: &[Kw]) -> R<V> {
    match getattr_or(arg("vars", args, 0)?, n::__dict__, None)? {
        Some(d) => Ok(d),
        None => Err(type_error("vars() argument must have __dict__ attribute")),
    }
}

pub fn b_input(args: &[V], _kw: &[Kw]) -> R<V> {
    let prompt = match args.get(0) {
        Some(v) => str_of(v)?,
        None => Str::new(""),
    };
    Ok(V::Str(input(prompt.as_str())?))
}

// The file objects and paths that os.open() gave numbers to
pub fn open_files() -> V {
    thread_local! {
        static FILES: Cell<Option<&'static V>> = const { Cell::new(None) };
    }
    FILES.with(|slot| match slot.get() {
        Some(all) => all.clone(),
        None => {
            let all: &'static V = Box::leak(Box::new(V::Dict(Dict::new())));
            slot.set(Some(all));
            all.clone()
        }
    })
}

pub fn b_open(args: &[V], kw: &[Kw]) -> R<V> {
    let named = keyword(kw, "buffering");
    let raw = match (args.get(2), &named) {
        (Some(v), _) | (None, Some(v)) => to_index(v)? == 0,
        _ => false,
    };
    match open_any(args, kw)? {
        V::File(f) if raw => {
            if !f.is_binary() {
                return Err(value_error("can't have unbuffered text I/O"));
            }
            Ok(V::File(f.unbuffered()))
        }
        file => Ok(file),
    }
}

fn open_any(args: &[V], kw: &[Kw]) -> R<V> {
    let part = |i: usize, name: &str| -> R<Option<Str>> {
        let named = keyword(kw, name);
        match (args.get(i), &named) {
            (Some(V::None), _) | (None, None | Some(V::None)) => Ok(None),
            (Some(v), _) | (None, Some(v)) => Ok(Some(str_of(v)?)),
        }
    };
    let mode = match part(1, "mode")? {
        Some(mode) => mode,
        None => Str::new("r"),
    };
    let file = match keyword(kw, "file") {
        Some(v) => v,
        None => arg("open", args, 0)?.clone(),
    };
    let given = file.clone();
    let named = |v: V| {
        if let (V::File(f), false) = (&v, matches!(given, V::Str(_))) {
            f.rename(given.clone());
        }
        Ok(v)
    };
    let file = match keyword(kw, "opener") {
        Some(opener) if !matches!(opener, V::None) => {
            // O_RDWR, O_WRONLY or O_RDONLY, with O_CREAT and O_TRUNC, O_APPEND or O_EXCL
            let first = if mode.as_str().contains('w') { 0o1101 } else if mode.as_str().contains('a') { 0o2101 } else if mode.as_str().contains('x') { 0o301 } else { 0 };
            let flags = if mode.as_str().contains('+') { (first & !3) | 2 } else { first };
            call(&opener, &[file, V::Int(flags)], &[])?
        }
        _ => file,
    };
    if let V::Int(fd) = file {
        // The number belongs to a file that os.open() made: what is open under the name goes on from here.
        if fd < 0 || fd > 2 {
            let shared = match keyword(kw, "closefd").or(args.get(6).cloned()) {
                Some(v) => !truth(&v)?,
                None => false,
            };
            let found = match open_files() {
                V::Dict(all) => if shared { all.find(&file)? } else { all.take(&file)? },
                _ => None,
            };
            let parts = match found.or(Some(file_numbered(fd))) {
                Some(V::Tuple(parts)) if parts.len() == 2 => parts,
                _ => return Err(raise_value(&new_exception(&builtin_class(k::OS_ERROR), &[V::Int(9), V::Str(Str::new("Bad file descriptor"))]))),
            };
            call_method(if shared { n::flush } else { n::close }, &[parts[0].clone()], &[])?;
            let mut how = mode.as_str().to_string();
            if how.contains('w') || how.contains('x') {
                how = how.replace('w', "r").replace('x', "r").replace('+', "");
                how.push('+');
            }
            if !path_exists(&parts[1])? {
                // The program has removed the file already, as those for temporary files do.
                return memory_file(how.contains('b'));
            }
            let file = open(&parts[1], &how, part(3, "encoding")?, part(4, "errors")?, part(5, "newline")?)?;
            if let (V::File(f), false) = (&file, shared) {
                f.set_number(fd);
            }
            return named(file);
        }
    }
    named(open(&file, mode.as_str(), part(3, "encoding")?, part(4, "errors")?, part(5, "newline")?)?)
}

pub fn b_exit(args: &[V], _kw: &[Kw]) -> R<V> {
    Err(raise_value(&new_exception(&builtin_class(k::SYSTEM_EXIT), args)))
}

pub fn b_breakpoint(args: &[V], kw: &[Kw]) -> R<V> {
    if let Ok(sys) = import_by_name(&V::Str(Str::new("sys"))) {
        return match getattr(&sys, intern("breakpointhook")) {
            Ok(hook) => call(&hook, args, kw),
            Err(e) if e.is(k::ATTRIBUTE_ERROR) => Err(raise(k::RUNTIME_ERROR, "lost sys.breakpointhook")),
            Err(e) => Err(e),
        };
    }
    Err(raise(k::RUNTIME_ERROR, "a compiled program has no debugger for breakpoint()"))
}

type Plain = fn(&[V], &[Kw]) -> R<V>;

pub const FUNCTIONS: &[(&str, Plain)] = &[
    ("print", b_print), ("len", b_len), ("repr", b_repr), ("ascii", b_ascii), ("isinstance", b_isinstance),
    ("issubclass", b_issubclass), ("min", b_min), ("max", b_max), ("sum", b_sum), ("any", b_any), ("all", b_all),
    ("sorted", b_sorted), ("abs", b_abs), ("round", b_round), ("pow", b_pow), ("divmod", b_divmod),
    ("enumerate", b_enumerate), ("zip", b_zip), ("map", b_map), ("filter", b_filter), ("reversed", b_reversed),
    ("iter", b_iter), ("next", b_next), ("getattr", b_getattr), ("hasattr", b_hasattr), ("setattr", b_setattr),
    ("delattr", b_delattr), ("callable", b_callable), ("aiter", b_aiter), ("anext", b_anext), ("id", b_id), ("hash", b_hash), ("ord", b_ord), ("chr", b_chr),
    ("hex", b_hex), ("oct", b_oct), ("bin", b_bin), ("format", b_format), ("dir", b_dir), ("vars", b_vars),
    ("input", b_input), ("open", b_open), ("exit", b_exit), ("breakpoint", b_breakpoint), ("__import__", b___import__),
];

// How many arguments the builtin functions take, at least and at most, and which by name
fn arity(name: &str) -> (usize, usize, &'static [&'static str]) {
    const MANY: usize = usize::MAX;
    match name {
        "print" => (0, MANY, &["sep", "end", "file", "flush"]),
        "min" | "max" => (1, MANY, &["key", "default"]),
        "sum" => (1, 2, &["start"]),
        "sorted" => (1, 1, &["key", "reverse"]),
        "round" => (1, 2, &["ndigits", "number"]),
        "pow" => (2, 3, &["base", "exp", "mod"]),
        "isinstance" | "issubclass" | "divmod" | "hasattr" | "delattr" => (2, 2, &[]),
        "iter" | "next" | "anext" | "format" => (1, 2, &[]),
        "getattr" => (2, 3, &[]),
        "setattr" => (3, 3, &[]),
        "dir" | "vars" | "input" => (0, 1, &[]),
        "len" | "repr" | "ascii" | "any" | "all" | "abs" | "callable" | "aiter" | "id" | "hash" | "ord" | "chr" | "hex" | "oct" | "bin" => (1, 1, &[]),
        _ => (0, MANY, &["*"]),
    }
}

// The function as a value, which looks at how many arguments it gets
fn checked(name: &'static str, f: Plain) -> V {
    let (least, most, named) = arity(name);
    native(name, Rc::new(move |args: &[V], kw: &[Kw]| {
        let count = args.len();
        if count > most || count + kw.len() < least {
            return Err(type_error(&if least == 1 && most == 1 {
                format!("{}() takes exactly one argument ({} given)", name, count)
            } else if least == most {
                format!("{} expected {} arguments, got {}", name, least, count)
            } else {
                let (word, limit) = if count > most { ("most", most) } else { ("least", least) };
                format!("{} expected at {} {} argument{}, got {}", name, word, limit, if limit == 1 { "" } else { "s" }, count)
            }));
        }
        if !kw.is_empty() && named != ["*"] {
            for (own, _) in kw.iter() {
                if named.is_empty() {
                    return Err(type_error(&format!("{}() takes no keyword arguments", name)));
                }
                if !named.contains(&own.as_str()) {
                    return Err(type_error(&format!("{}() got an unexpected keyword argument '{}'", name, own.as_str())));
                }
            }
        }
        f(args, kw)
    }))
}

// Refuses arguments that a builtin class doesn't take.
pub fn check_class_args(id: u32, args: &[V], kw: &[Kw]) -> R<()> {
    let (most, named): (usize, &[&str]) = match id {
        k::BOOL | k::FLOAT | k::LIST | k::TUPLE | k::SET | k::FROZENSET | k::REVERSED => (1, &[]),
        k::INT => (2, &["base"]),
        k::COMPLEX => (2, &["real", "imag"]),
        k::STR => (3, &["object", "encoding", "errors"]),
        k::BYTES | k::BYTEARRAY => (3, &["source", "encoding", "errors"]),
        k::DICT => (1, &["*"]),
        k::RANGE | k::SLICE => (3, &[]),
        k::FILTER => (2, &[]),
        k::MAP => (usize::MAX, &[]),
        k::ZIP => (usize::MAX, &["strict"]),
        k::ENUMERATE => (2, &["iterable", "start"]),
        k::MEMORYVIEW => (1, &["object"]),
        _ => return Ok(()),
    };
    if args.len() <= most && (kw.is_empty() || named == ["*"]) {
        return Ok(());
    }
    let class = builtin_class(id).name();
    let class = class.as_str();
    if args.len() > most {
        return Err(type_error(&if matches!(id, k::INT | k::COMPLEX | k::BYTES | k::BYTEARRAY | k::ENUMERATE | k::MEMORYVIEW) {
            format!("{}() takes at most {} argument{} ({} given)", class, most, if most == 1 { "" } else { "s" }, args.len())
        } else {
            format!("{} expected at most {} argument{}, got {}", class, most, if most == 1 { "" } else { "s" }, args.len())
        }));
    }
    for (own, _) in kw.iter() {
        if named.is_empty() {
            return Err(type_error(&format!("{}() takes no keyword arguments", class)));
        }
        if !named.contains(&own.as_str()) {
            return Err(type_error(&format!("{}() got an unexpected keyword argument '{}'", class, own.as_str())));
        }
    }
    Ok(())
}

fn option_text(class: &str, name: &str, v: Option<V>, default: &str) -> R<Str> {
    match v {
        None => Ok(Str::new(default)),
        Some(v) => match plain(&v) {
            V::Str(s) => Ok(s),
            _ => Err(type_error(&format!("{}() argument '{}' must be str, not {}", class, name, type_name(&v)))),
        },
    }
}

// What bytes(...) and bytearray(...) hold
fn new_bytes(id: u32, args: &[V], kw: &[Kw]) -> R<Vec<u8>> {
    let class = if id == k::BYTES { "bytes" } else { "bytearray" };
    let first = args.get(0).cloned().or_else(|| keyword(kw, "source"));
    let encoding = args.get(1).cloned().or_else(|| keyword(kw, "encoding"));
    let errors = args.get(2).cloned().or_else(|| keyword(kw, "errors"));
    let given = encoding.is_some() || errors.is_some();
    let what = if encoding.is_some() { "encoding" } else { "errors" };
    let v = match first {
        Some(v) => v,
        None if given => return Err(type_error(&format!("{} without a string argument", what))),
        None => return Ok(Vec::new()),
    };
    if let V::Str(s) = plain(&v) {
        if encoding.is_none() {
            return Err(type_error("string argument without an encoding"));
        }
        let encoding = option_text(class, "encoding", encoding, "utf-8")?;
        let errors = option_text(class, "errors", errors, "strict")?;
        return encode(&s, encoding.as_str(), errors.as_str());
    }
    if given {
        return Err(type_error(&format!("{} without a string argument", what)));
    }
    let zeros = |count: i64| if count < 0 { Err(value_error("negative count")) } else { Ok(vec![0u8; count as usize]) };
    match plain(&v) {
        V::Int(count) => return zeros(count),
        V::Big(_) => return Err(raise(k::OVERFLOW_ERROR, "cannot fit 'int' into an index-sized integer")),
        V::Bytes(_) | V::ByteArray(_) => if id == k::BYTES {
            if let V::Inst(_) = v {
                if let Some(out) = call_special(&v, n::__bytes__, &[])? {
                    if let V::Bytes(b) = plain(&out) {
                        return Ok((*b).clone());
                    }
                }
            }
        },
        _ => if id == k::BYTES {
            if let Some(out) = call_special(&v, n::__bytes__, &[])? {
                return match plain(&out) {
                    V::Bytes(b) => Ok((*b).clone()),
                    _ => Err(type_error(&format!("__bytes__ returned non-bytes (type {})", type_name(&out)))),
                };
            }
        },
    }
    if is_buffer(&v) {
        return bytes_of(&plain(&v));
    }
    if has_special(&v, n::__index__) {
        return zeros(to_index(&v)?);
    }
    match bytes_from(&v, if id == k::BYTES { "cannot convert" } else { "cannot convert" }) {
        Err(e) if e.is(k::TYPE_ERROR) && !has_special(&v, n::__iter__) && !matches!(v, V::List(_) | V::Tuple(_) | V::Set(_) | V::Frozen(_) | V::Dict(_) | V::Iter(_)) => {
            Err(type_error(&format!("cannot convert '{}' object to {}", type_name(&v), class)))
        }
        Err(e) if id == k::BYTES && e.is(k::VALUE_ERROR) => Err(value_error("bytes must be in range(0, 256)")),
        out => out,
    }
}

// A builtin by its name, as a value
thread_local! {
    // Each function is made once, so that `is` can compare them.
    static MADE: Cell<Option<&'static Dict<Str, V>>> = const { Cell::new(None) };
}

pub fn builtin(name: &str) -> R<V> {
    let made = MADE.with(|slot| match slot.get() {
        Some(made) => made,
        None => {
            let made: &'static Dict<Str, V> = Box::leak(Box::new(Dict::new()));
            slot.set(Some(made));
            made
        }
    });
    let key = Str::new(name);
    if let Some(f) = made.find(&key)? {
        return Ok(f);
    }
    for (own, f) in FUNCTIONS.iter() {
        // These are classes, whose objects the functions make.
        if *own == name && !matches!(name, "enumerate" | "zip" | "map" | "filter" | "reversed") {
            let f = checked(own, *f);
            made.set(key, f.clone())?;
            return Ok(f);
        }
    }
    let mut id = 0;
    for (own, _) in BUILTIN_CLASSES.iter() {
        if *own == name {
            if name.ends_with("ExceptionGroup") {
                // lib/_groups.py has these two.
                for module in ["builtins", "_groups"] {
                    if let Some(c) = all_classes().find(&tuple(vec![V::Str(Str::new(module)), V::Str(key.clone())]))? {
                        return Ok(c);
                    }
                }
            }
            return Ok(V::Class(builtin_class(id)));
        }
        id += 1;
    }
    match name {
        "Ellipsis" => Ok(V::Ellipsis),
        "NotImplemented" => Ok(V::NotImplemented),
        "None" => Ok(V::None),
        "True" | "__debug__" => Ok(V::Bool(true)),
        "False" => Ok(V::Bool(false)),
        _ => Err(undefined(name)),
    }
}

// The names of the builtins module
pub fn builtins_module_names() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = FUNCTIONS.iter().map(|(name, _)| *name).collect();
    let mut id = 0;
    for (name, _) in BUILTIN_CLASSES.iter() {
        let class = builtin_class(id);
        if class.module().is("builtins") && !matches!(*name, "NoneType" | "NotImplementedType" | "ellipsis" | "async_generator"
            | "builtin_function_or_method" | "code" | "coroutine" | "dict_items" | "dict_keys" | "dict_values" | "frame" | "function"
            | "generator" | "iterator" | "method" | "module" | "traceback") {
            out.push(name);
        }
        id += 1;
    }
    out.extend(["Ellipsis", "NotImplemented", "None", "True", "False", "__debug__"]);
    out
}

// int(v) and int(text, base)
pub fn to_int_v(v: &V) -> R<V> {
    match v {
        V::Int(_) | V::Big(_) => Ok(v.clone()),
        V::Bool(b) => Ok(V::Int(*b as i64)),
        V::Float(x) => float_int_v(*x),
        V::Str(s) => parse_int(s, 10),
        V::Bytes(_) | V::ByteArray(_) => parse_int(&decode(&bytes_of(v)?, "latin-1", "strict")?, 10),
        _ => {
            if let (V::Inst(_), base @ (V::Int(_) | V::Big(_)), false) = (v, plain(v), has_special(v, n::__int__)) {
                return Ok(base);
            }
            if let Some(out) = call_special(v, n::__int__, &[])? {
                return match (&out, plain(&out)) {
                    (V::Int(_) | V::Big(_), _) => Ok(out),
                    (V::Bool(_), _) | (V::Inst(_), V::Int(_) | V::Big(_)) => {
                        deprecated(&format!("__int__ returned non-int (type {}).  The ability to return an instance of a strict subclass of int \
is deprecated, and may not be allowed in a future version of Python.", type_name(&out)))?;
                        pos_v(&plain(&out))
                    }
                    _ => Err(type_error(&format!("__int__ returned non-int (type {})", type_name(&out)))),
                };
            }
            if let Some(out) = index_value(v)? {
                return Ok(out);
            }
            if let Some(out) = call_special(v, n::__trunc__, &[])? {
                deprecated("The delegation of int() to __trunc__ is deprecated.")?;
                return match plain(&out) {
                    base @ (V::Int(_) | V::Big(_)) => Ok(base),
                    base @ V::Bool(_) => pos_v(&base),
                    _ => match index_value(&out)? {
                        Some(out) => Ok(out),
                        None => Err(type_error(&format!("__trunc__ returned non-Integral (type {})", type_name(&out)))),
                    },
                };
            }
            match (v, plain(v)) {
                (V::Inst(_), base) if !matches!(base, V::Inst(_)) => to_int_v(&base),
                _ => Err(type_error(&format!(
                    "int() argument must be a string, a bytes-like object or a real number, not '{}'", type_name(v)))),
            }
        }
    }
}

// float(v)
pub fn to_float_v(v: &V) -> R<f64> {
    match v {
        V::Str(s) => s.to_float(),
        V::Bytes(_) | V::ByteArray(_) => decode(&bytes_of(v)?, "latin-1", "strict")?.to_float(),
        V::None | V::List(_) | V::Tuple(_) | V::Dict(_) | V::Set(_) | V::Class(_) | V::Func(_) | V::Complex(_) => {
            Err(type_error(&format!("float() argument must be a string or a real number, not '{}'", type_name(v))))
        }
        _ => match plain(v) {
            V::Str(s) => s.to_float(),
            _ => to_float(v),
        },
    }
}

fn parse_complex(s: &Str) -> R<V> {
    let bad = || value_error("complex() arg is a malformed string");
    let text = s.strip(None, true, true).as_str().to_lowercase();
    let text = match text.strip_prefix('(') {
        Some(rest) => match rest.strip_suffix(')') {
            Some(inner) => inner.trim().to_string(),
            None => return Err(bad()),
        },
        None => text,
    };
    let number = |t: &str| -> R<f64> {
        match Str::new(t).to_float() {
            Ok(x) => Ok(x),
            Err(_) => Err(bad()),
        }
    };
    let body = match text.strip_suffix('j') {
        Some(b) => b,
        None => return Ok(complex(number(&text)?, 0.0)),
    };
    // The sign that starts the imaginary part isn't the first one, nor one of an exponent.
    let c: Vec<char> = body.chars().collect();
    let mut cut = 0;
    let mut i = c.len();
    while i > 1 {
        i -= 1;
        if (c[i] == '+' || c[i] == '-') && c[i - 1] != 'e' {
            cut = i;
            break;
        }
    }
    let re: String = c[..cut].iter().collect();
    let im: String = c[cut..].iter().collect();
    let im = match im.as_str() {
        "" | "+" => 1.0,
        "-" => -1.0,
        t => number(t)?,
    };
    Ok(complex(if re.is_empty() { 0.0 } else { number(&re)? }, im))
}

// Makes an object of a builtin class.
pub fn construct_builtin(id: u32, args: &[V], kw: &[Kw]) -> R<V> {
    let first = args.get(0);
    if builtin_is(id, k::BASE_EXCEPTION) {
        let class = builtin_class(id);
        check_exception_args(&class, args)?;
        let e = new_exception(&class, args);
        if let V::Inst(i) = &e {
            set_keywords(i, kw)?;
        }
        return Ok(e);
    }
    check_class_args(id, args, kw)?;
    Ok(match id {
        k::OBJECT => {
            if !args.is_empty() || !kw.is_empty() {
                return Err(type_error("object() takes no arguments"));
            }
            V::Inst(Instance::new(&builtin_class(k::OBJECT), V::None))
        }
        k::TYPE => {
            if args.len() == 1 {
                return Ok(V::Class(class_of(&args[0])));
            }
            if args.len() != 3 {
                return Err(type_error("type() takes 1 or 3 arguments"));
            }
            make_from_type(args, kw)?
        }
        k::INT => match (first, args.get(1), keyword(kw, "base")) {
            (None, _, Some(_)) => return Err(type_error("int() missing string argument")),
            (None, _, _) => V::Int(0),
            (Some(v), None, None) => to_int_v(v)?,
            (Some(v), base, named) => {
                let base = match (base, &named) {
                    (Some(b), _) => to_index(b)?,
                    (None, Some(b)) => to_index(b)?,
                    _ => 10,
                };
                match plain(v) {
                    V::Str(s) => parse_int(&s, base)?,
                    b @ (V::Bytes(_) | V::ByteArray(_)) => parse_int(&decode(&bytes_of(&b)?, "latin-1", "strict")?, base)?,
                    _ => return Err(type_error("int() can't convert non-string with explicit base")),
                }
            }
        },
        k::BOOL => V::Bool(match first {
            Some(v) => truth(v)?,
            None => false,
        }),
        k::FLOAT => V::Float(match first {
            Some(v) => to_float_v(v)?,
            None => 0.0,
        }),
        k::COMPLEX => {
            // The last of the three is whether it is a complex number, for the sign of a zero.
            let part = |v: Option<&V>, name: &str| -> R<(f64, f64, bool)> {
                let named = keyword(kw, name);
                let v = match (v, &named) {
                    (Some(v), _) => v,
                    (None, Some(v)) => v,
                    _ => return Ok((0.0, 0.0, false)),
                };
                match plain(v) {
                    V::Complex(c) => Ok((c.0, c.1, true)),
                    V::Inst(_) | V::Obj(_) => match call_special(v, n::__complex__, &[])? {
                        Some(V::Complex(c)) => Ok((c.0, c.1, true)),
                        _ => Ok((to_float(v)?, 0.0, false)),
                    },
                    other => Ok((to_float(&other)?, 0.0, false)),
                }
            };
            if let Some(V::Str(s)) = first {
                return parse_complex(s);
            }
            let (a, b) = (part(first, "real")?, part(args.get(1), "imag")?);
            complex(if b.2 { a.0 - b.1 } else { a.0 }, if a.2 { a.1 + b.0 } else { b.0 })
        }
        k::STR => {
            let first = first.cloned().or_else(|| keyword(kw, "object"));
            let errors = args.get(2).cloned().or_else(|| keyword(kw, "errors"));
            let encoding = args.get(1).cloned().or_else(|| keyword(kw, "encoding"));
            match first {
                None => V::Str(Str::new("")),
                Some(v) => if encoding.is_none() && errors.is_none() {
                    V::Str(str_of(&v)?)
                } else {
                    let (encoding, errors) = (option_text("str", "encoding", encoding, "utf-8")?, option_text("str", "errors", errors, "strict")?);
                    if let V::Str(_) = plain(&v) {
                        return Err(type_error("decoding str is not supported"));
                    }
                    if !is_buffer(&v) {
                        return Err(type_error(&format!("decoding to str: need a bytes-like object, {} found", type_name(&v))));
                    }
                    V::Str(decode(&bytes_of(&v)?, encoding.as_str(), errors.as_str())?)
                },
            }
        }
        k::BYTES | k::BYTEARRAY => {
            let bytes = new_bytes(id, args, kw)?;
            if id == k::BYTES { V::Bytes(Rc::new(bytes)) } else { V::ByteArray(Rc::new(RefCell::new(bytes))) }
        }
        k::LIST => V::List(List::of(match first {
            Some(v) => collect_items(v)?,
            None => Vec::new(),
        })),
        k::TUPLE => match first {
            Some(V::Tuple(t)) => V::Tuple(t.clone()),
            Some(v) => tuple(collect_items(v)?),
            None => tuple(Vec::new()),
        },
        k::DICT => {
            let d = Dict::new();
            update_dict(&d, args, kw)?;
            V::Dict(d)
        }
        k::DEFAULTDICT => {
            let factory = first.cloned().unwrap_or(V::None);
            if !matches!(factory, V::None) && !truth(&b_callable(&[factory.clone()], &[])?)? {
                return Err(type_error("first argument must be callable or None"));
            }
            let d = Dict::new();
            set_factory(&d, &factory);
            update_dict(&d, if args.is_empty() { args } else { &args[1..] }, kw)?;
            V::Dict(d)
        }
        k::MEMORYVIEW => view(arg("memoryview", args, 0)?)?,
        k::ORDERED_DICT => {
            if args.len() > 1 {
                return Err(type_error(&format!("OrderedDict expected at most 1 argument, got {}", args.len())));
            }
            let d = Dict::new();
            d.set_ordered();
            update_dict(&d, args, kw)?;
            V::Dict(d)
        }
        k::DEQUE => V::Deque(Deque::make(args, kw)?),
        k::SET => V::Set(match first {
            Some(v) => match plain(v) {
                V::Set(s) | V::Frozen(s) => s.copy()?,
                _ => to_set(each(v)?)?,
            },
            None => Set::new(),
        }),
        k::FROZENSET => match first {
            Some(V::Frozen(s)) => V::Frozen(s.clone()),
            Some(v) => V::Frozen(match plain(v) {
                V::Set(s) | V::Frozen(s) => s.copy()?,
                _ => to_set(each(v)?)?,
            }),
            None => V::Frozen(Set::new()),
        },
        k::RANGE => {
            let (a, b, c) = match args.len() {
                1 => (0, to_index(&args[0])?, 1),
                2 => (to_index(&args[0])?, to_index(&args[1])?, 1),
                3 => (to_index(&args[0])?, to_index(&args[1])?, to_index(&args[2])?),
                other => return Err(type_error(&format!("range expected at least 1 argument, got {}", other))),
            };
            Range::new(a, b, c)?.to_v()
        }
        k::SLICE => match args.len() {
            1 => slice_of(V::None, args[0].clone(), V::None),
            2 => slice_of(args[0].clone(), args[1].clone(), V::None),
            3 => slice_of(args[0].clone(), args[1].clone(), args[2].clone()),
            other => return Err(type_error(&format!("slice expected at least 1 argument, got {}", other))),
        },
        k::PROPERTY => {
            let get = |i: usize, name: &str| match args.get(i) {
                Some(v) => v.clone(),
                None => match keyword(kw, name) {
                    Some(v) => v,
                    None => V::None,
                },
            };
            let made = property(&get(0, "fget"), &get(1, "fset"), &get(2, "fdel"));
            let doc = get(3, "doc");
            if let (V::Property(p), true) = (&made, !matches!(doc, V::None)) {
                *p.doc.borrow_mut() = Some(doc);
            }
            made
        }
        k::STATICMETHOD => V::Static(Rc::new(arg("staticmethod", args, 0)?.clone())),
        k::CLASSMETHOD => V::ClassMethod(Rc::new(arg("classmethod", args, 0)?.clone())),
        k::SUPER => match (arg("super", args, 0)?, args.get(1)) {
            (V::Class(c), Some(v)) => V::Super(Rc::new((c.clone(), v.clone()))),
            _ => return Err(type_error("super() needs a class and an object")),
        },
        k::NONE | k::ELLIPSIS | k::NOT_IMPLEMENTED => {
            if !args.is_empty() || !kw.is_empty() {
                return Err(type_error(&format!("{} takes no arguments", if id == k::ELLIPSIS { "EllipsisType".to_string() } else { builtin_class(id).name().as_str().to_string() })));
            }
            match id {
                k::NONE => V::None,
                k::ELLIPSIS => V::Ellipsis,
                _ => V::NotImplemented,
            }
        }
        k::STRING_IO | k::BYTES_IO => {
            new_memory(args, kw, id == k::BYTES_IO)?
        }
        k::FILE => return text_view(args, kw),
        k::BINARY_FILE | k::BUFFERED_WRITER | k::BUFFERED_RANDOM | k::FILE_IO => match written_in_python(id) {
            Some(class) => return construct(&class, args, kw),
            None => return Err(type_error(&format!("cannot create '{}' instances", builtin_class(id).name().as_str()))),
        },
        k::MODULE => module(str_of(arg("module", args, 0)?)?.as_str(), Vec::new()),
        k::ENUMERATE => b_enumerate(args, kw)?,
        k::ZIP => b_zip(args, kw)?,
        k::MAP => b_map(args, kw)?,
        k::FILTER => b_filter(args, kw)?,
        k::REVERSED => b_reversed(args, kw)?,
        k::GENERIC_ALIAS => generic_alias(arg("GenericAlias", args, 0)?, arg("GenericAlias", args, 1)?),
        k::METHOD => V::Bound(Rc::new((arg("method", args, 0)?.clone(), arg("method", args, 1)?.clone()))),
        _ => return Err(type_error(&format!("cannot create '{}' instances", builtin_class(id).name().as_str()))),
    })
}

// The items of a value, as its own __iter__ gives them
fn collect_items(v: &V) -> R<Vec<V>> {
    match v {
        V::Inst(_) | V::Obj(_) => gather(each(v)?),
        _ => collect(v),
    }
}

// type(name, bases, ns)
fn make_from_type(args: &[V], kw: &[Kw]) -> R<V> {
    let bases = collect(&args[1])?;
    let name = str_of(&args[0])?;
    let ns = Dict::new();
    update_dict(&ns, &[args[2].clone()], &[])?;
    make_class(name.as_str(), &bases, &V::Dict(ns), kw)
}

// Gives a module that the program has already: a compiled program can't load others.
#[allow(non_snake_case)]
pub fn b___import__(args: &[V], kw: &[Kw]) -> R<V> {
    let wanted = args.get(3).cloned().or(keyword(kw, "fromlist"));
    let name = str_of(arg("__import__", args, 0)?)?;
    let last = import_by_name(&V::Str(name.clone()))?;
    // Without a list of names, it gives the package around.
    match (name.as_str().split_once('.'), wanted) {
        (Some((first, _)), None | Some(V::None)) => import_by_name(&V::Str(Str::new(first))),
        _ => Ok(last),
    }
}
