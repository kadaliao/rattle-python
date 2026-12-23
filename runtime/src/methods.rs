// The methods of the builtin types, for dynamic values.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const OBJECT_NAMES: &[u32] = &[
    n::__init__, n::__new__, n::__repr__, n::__str__, n::__eq__, n::__ne__, n::__lt__, n::__le__, n::__gt__, n::__ge__,
    n::__hash__, n::__setattr__, n::__delattr__, n::__getattribute__, n::__format__, n::__init_subclass__, n::__dir__,
    n::__reduce__, n::__reduce_ex__, n::__sizeof__, n::__getstate__,
];
const NUMBER_NAMES: &[u32] = &[
    n::__new__, n::__add__, n::__radd__, n::__sub__, n::__rsub__, n::__mul__, n::__rmul__, n::__truediv__, n::__rtruediv__,
    n::__floordiv__, n::__rfloordiv__, n::__mod__, n::__rmod__, n::__pow__, n::__rpow__, n::__divmod__, n::__rdivmod__,
    n::__neg__, n::__pos__, n::__abs__, n::__bool__, n::__int__, n::__float__, n::__round__, n::__trunc__, n::__floor__,
    n::__ceil__, n::conjugate, n::as_integer_ratio, n::is_integer,
];
const INT_NAMES: &[u32] = &[
    n::__and__, n::__rand__, n::__or__, n::__ror__, n::__xor__, n::__rxor__, n::__lshift__, n::__rlshift__, n::__rshift__,
    n::__rrshift__, n::__invert__, n::__index__, n::bit_length, n::bit_count, n::to_bytes, n::from_bytes,
];
const SEQUENCE_NAMES: &[u32] = &[
    n::__new__, n::__len__, n::__getitem__, n::__contains__, n::__iter__, n::__add__, n::__mul__, n::__rmul__, n::count, n::index,
];
const STR_NAMES: &[u32] = &[
    n::__str__, n::__repr__, n::__format__, n::__mod__, n::capitalize, n::casefold, n::center, n::encode, n::endswith, n::expandtabs, n::find, n::format,
    n::format_map, n::isalnum, n::isalpha, n::isascii, n::isdecimal, n::isdigit, n::isidentifier, n::islower,
    n::isnumeric, n::isprintable, n::isspace, n::istitle, n::isupper, n::join, n::ljust, n::lower, n::lstrip,
    n::maketrans, n::partition, n::removeprefix, n::removesuffix, n::replace, n::rfind, n::rindex, n::rjust,
    n::rpartition, n::rsplit, n::rstrip, n::split, n::splitlines, n::startswith, n::strip, n::swapcase, n::title,
    n::translate, n::upper, n::zfill,
];
const BYTES_NAMES: &[u32] = &[
    n::center, n::endswith, n::find, n::isalnum, n::isalpha, n::isdigit, n::islower, n::isspace, n::isupper, n::join,
    n::ljust, n::lower, n::lstrip, n::partition, n::replace, n::rfind, n::rindex, n::rjust, n::rpartition, n::rstrip,
    n::split, n::splitlines, n::startswith, n::strip, n::title, n::translate, n::upper, n::zfill, n::decode, n::hex, n::expandtabs,
    n::fromhex, n::removeprefix, n::removesuffix, n::rsplit, n::__mod__, n::__rmod__, n::capitalize, n::isascii, n::istitle, n::swapcase,
    n::maketrans, n::__buffer__,
];
const BYTE_ARRAY_NAMES: &[u32] = &[
    n::__init__,    n::__new__, n::__len__, n::__getitem__, n::__contains__, n::__iter__, n::__add__, n::__mul__, n::__rmul__, n::count, n::index,
    n::__setitem__, n::__delitem__, n::__iadd__, n::__imul__, n::append, n::clear, n::copy, n::extend, n::insert, n::pop, n::remove, n::reverse,
];
const LIST_NAMES: &[u32] = &[
    n::__init__,    n::__setitem__, n::__delitem__, n::__iadd__, n::__imul__, n::__reversed__, n::append, n::clear, n::copy, n::extend,
    n::insert, n::pop, n::remove, n::reverse, n::sort,
];
const DICT_NAMES: &[u32] = &[
    n::__init__,    n::__new__, n::__len__, n::__getitem__, n::__contains__, n::__iter__, n::__setitem__, n::__delitem__, n::__or__, n::__ior__,
    n::__reversed__, n::clear, n::copy, n::fromkeys, n::get, n::items, n::keys, n::pop, n::popitem, n::setdefault,
    n::update, n::values,
];
const FROZEN_NAMES: &[u32] = &[
    n::__new__, n::__len__, n::__contains__, n::__iter__, n::__and__, n::__or__, n::__sub__, n::__xor__, n::__rand__, n::__ror__,
    n::__rsub__, n::__rxor__, n::copy, n::difference, n::intersection, n::isdisjoint, n::issubset, n::issuperset,
    n::symmetric_difference, n::union,
];
const SET_NAMES: &[u32] = &[
    n::__init__,    n::__iand__, n::__ior__, n::__isub__, n::__ixor__, n::add, n::clear, n::difference_update, n::discard,
    n::intersection_update, n::pop, n::remove, n::symmetric_difference_update, n::update,
];
const ITER_NAMES: &[u32] = &[n::__iter__, n::__next__, n::__length_hint__, n::__setstate__];
const GENERATOR_NAMES: &[u32] = &[n::__iter__, n::__next__, n::send, n::throw, n::close];
const COROUTINE_NAMES: &[u32] = &[n::send, n::throw, n::close, n::__await__];
const ASYNC_NAMES: &[u32] = &[n::__aiter__, n::__anext__, n::asend, n::athrow, n::aclose];
const MEMORY_NAMES: &[u32] = &[
    n::__enter__, n::__exit__, n::__len__, n::__getitem__, n::__setitem__, n::__iter__, n::__contains__, n::tobytes, n::tolist, n::release,
    n::toreadonly, n::cast, n::hex, n::count, n::index, n::__buffer__,
];
const CODE_NAMES: &[u32] = &[n::replace];
// `_run` is what runs the code of a text.
const CODE_PARTS: [&str; 14] = [
    "co_name", "co_qualname", "co_nlocals", "co_varnames", "co_argcount", "co_posonlyargcount", "co_kwonlyargcount", "co_flags",
    "co_filename", "co_firstlineno", "co_consts", "co_names", "co_freevars", "_run",
];
const EXCEPTION_NAMES: &[u32] = &[n::__new__, n::with_traceback, n::add_note, n::__setstate__];
const FILE_NAMES: &[u32] = &[
    n::__iter__, n::__next__, n::__enter__, n::__exit__, n::read, n::readline, n::readlines, n::write, n::writelines,
    n::flush, n::close, n::fileno, n::isatty, n::getvalue, n::tell, n::seek, n::truncate, n::readable, n::writable, n::seekable, n::readinto, n::detach,
    n::__getstate__, n::__setstate__,
];
// What all the files of the runtime have, and what each kind has besides
const OPEN_NAMES: &[u32] = &[
    n::__iter__, n::__next__, n::__enter__, n::__exit__, n::read, n::readline, n::readlines, n::write, n::writelines,
    n::flush, n::close, n::fileno, n::isatty, n::tell, n::seek, n::truncate, n::readable, n::writable, n::seekable,
];
const TEXT_FILE_NAMES: &[u32] = &[n::detach, n::reconfigure];
const STRING_IO_NAMES: &[u32] = &[n::detach, n::getvalue, n::__getstate__, n::__setstate__];
const BYTES_IO_NAMES: &[u32] = &[
    n::detach, n::getvalue, n::getbuffer, n::read1, n::readinto, n::readinto1, n::__getstate__, n::__setstate__,
];
const BUFFERED_NAMES: &[u32] = &[n::detach, n::read1, n::readinto, n::readinto1, n::peek];
const RAW_FILE_NAMES: &[u32] = &[n::readall, n::readinto];
const MEMBER_NAMES: &[u32] = &[n::__get__, n::__set__, n::__delete__];
const PROPERTY_NAMES: &[u32] = &[n::__set_name__, n::getter, n::setter, n::deleter, n::__get__, n::__set__, n::__delete__];
const TYPE_NAMES: &[u32] = &[n::__call__, n::__new__, n::__instancecheck__, n::__subclasscheck__, n::__prepare__, n::__or__, n::__ror__, n::__setattr__,
    n::__delattr__, n::__repr__, n::__getattribute__, n::__init__, n::__init_subclass__, n::__hash__, n::__eq__];
const VIEW_NAMES: &[u32] = &[
    n::__len__, n::__contains__, n::__iter__, n::__and__, n::__or__, n::__sub__, n::__xor__, n::isdisjoint, n::__reversed__,
];
const DEQUE_NAMES: &[u32] = &[
    n::append, n::appendleft, n::clear, n::copy, n::count, n::extend, n::extendleft, n::index, n::insert, n::pop, n::popleft,
    n::remove, n::reverse, n::rotate, n::maxlen, n::__reversed__, n::__copy__,
];
const NONE_NAMES: &[u32] = &[];

// Methods that these classes have of their own, though all of them do the same here
const OWN_NAMES: &[u32] = &[n::__repr__, n::__eq__, n::__hash__];

fn names_of(id: u32) -> [&'static [u32]; 3] {
    let own = match id {
        k::INT | k::FLOAT | k::COMPLEX | k::BYTES | k::BYTEARRAY | k::LIST | k::TUPLE | k::DICT | k::SET | k::FROZENSET | k::RANGE
        | k::DEQUE | k::DEFAULTDICT | k::ORDERED_DICT => OWN_NAMES,
        k::BASE_EXCEPTION => &OWN_NAMES[..2],
        id if has_no_hash(id) => &OWN_NAMES[1..],
        _ => NONE_NAMES,
    };
    let [a, b] = more_names(id);
    [a, b, own]
}

// The classes whose objects can't be keys: __hash__ is None there.
fn has_no_hash(id: u32) -> bool {
    matches!(id, k::LIST | k::DICT | k::SET | k::BYTEARRAY | k::DEQUE | k::DEFAULTDICT | k::ORDERED_DICT) || id == k::DICT_KEYS || id == k::DICT_KEYS + 2
}

fn is_generator(kind: u32) -> bool {
    matches!(kind, k::GENERATOR | k::COROUTINE | k::ASYNC_GENERATOR)
}

fn more_names(id: u32) -> [&'static [u32]; 2] {
    match id {
        k::OBJECT => [OBJECT_NAMES, NONE_NAMES],
        k::INT => [NUMBER_NAMES, INT_NAMES],
        k::FLOAT | k::COMPLEX => [NUMBER_NAMES, &[n::hex, n::fromhex]],
        k::STR => [SEQUENCE_NAMES, STR_NAMES],
        k::BYTES => [SEQUENCE_NAMES, BYTES_NAMES],
        k::BYTEARRAY => [BYTES_NAMES, BYTE_ARRAY_NAMES],
        k::LIST => [SEQUENCE_NAMES, LIST_NAMES],
        k::TUPLE => [SEQUENCE_NAMES, NONE_NAMES],
        k::RANGE => [SEQUENCE_NAMES, &[n::__reversed__]],
        k::DICT => [DICT_NAMES, NONE_NAMES],
        k::DEFAULTDICT => [DICT_NAMES, &[n::__missing__, n::default_factory, n::__copy__]],
        k::ORDERED_DICT => [DICT_NAMES, &[n::move_to_end]],
        k::DEQUE => [SEQUENCE_NAMES, DEQUE_NAMES],
        k::FROZENSET => [FROZEN_NAMES, NONE_NAMES],
        k::SET => [FROZEN_NAMES, SET_NAMES],
        k::ITERATOR | k::ENUMERATE..=k::REVERSED => [ITER_NAMES, NONE_NAMES],
        k::GENERATOR => [GENERATOR_NAMES, NONE_NAMES],
        k::COROUTINE => [COROUTINE_NAMES, NONE_NAMES],
        k::ASYNC_GENERATOR => [ASYNC_NAMES, NONE_NAMES],
        k::BASE_EXCEPTION => [EXCEPTION_NAMES, NONE_NAMES],
        k::FUNCTION | k::METHOD => [&[n::__call__, n::__get__], NONE_NAMES],
        k::BUILTIN_FUNCTION => [&[n::__call__], NONE_NAMES],
        k::CODE => [CODE_NAMES, NONE_NAMES],
        k::MEMORYVIEW => [MEMORY_NAMES, NONE_NAMES],
        k::FILE => [OPEN_NAMES, TEXT_FILE_NAMES],
        k::STRING_IO => [OPEN_NAMES, STRING_IO_NAMES],
        k::BYTES_IO => [OPEN_NAMES, BYTES_IO_NAMES],
        k::BINARY_FILE | k::BUFFERED_RANDOM => [OPEN_NAMES, BUFFERED_NAMES],
        k::BUFFERED_WRITER => [OPEN_NAMES, &BUFFERED_NAMES[..4]],
        k::FILE_IO => [OPEN_NAMES, RAW_FILE_NAMES],
        k::IO_BASE..=k::BINARY_FILE => [FILE_NAMES, NONE_NAMES],
        k::PROPERTY => [PROPERTY_NAMES, NONE_NAMES],
        k::MEMBER => [MEMBER_NAMES, NONE_NAMES],
        k::TYPE => [TYPE_NAMES, NONE_NAMES],
        k::SLICE => [&[n::index], NONE_NAMES],
        id if id >= k::DICT_KEYS && id < k::DICT_KEYS + 3 => [VIEW_NAMES, NONE_NAMES],
        _ => [NONE_NAMES, NONE_NAMES],
    }
}

pub fn builtin_names(id: u32) -> Vec<u32> {
    if id >= BUILTIN_CLASSES.len() as u32 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for list in names_of(id) {
        out.extend_from_slice(list);
    }
    out
}

// A method of a builtin class, as a function that takes the object first
pub fn builtin_class_attr(c: &Class, name: u32) -> Option<V> {
    let id = c.id();
    let known = names_of(id).iter().any(|list| list.contains(&name));
    if !known {
        return None;
    }
    if name == n::__hash__ && has_no_hash(id) {
        return Some(V::None);
    }
    builtin_function(id, name)
}

thread_local! {
    static FUNCTIONS: Cell<Option<&'static Dict<i64, V>>> = const { Cell::new(None) };
}

// Each is made once, so that `is` can compare them.
fn builtin_function(id: u32, name: u32) -> Option<V> {
    let all = FUNCTIONS.with(|slot| match slot.get() {
        Some(all) => all,
        None => {
            let all: &'static Dict<i64, V> = Box::leak(Box::new(Dict::new()));
            slot.set(Some(all));
            all
        }
    });
    let key = (id as i64) << 32 | name as i64;
    if let Ok(Some(f)) = all.find(&key) {
        return Some(f);
    }
    let f = make_builtin_function(id, name);
    if all.set(key, f.clone()).is_err() {
        return None;
    }
    Some(f)
}

fn make_builtin_function(id: u32, name: u32) -> V {
    let text = name_text(name);
    let f = native_method(text.as_str(), Rc::new(move |args: &[V], kw: &[Kw]| {
        if args.is_empty() && !is_static(id, name) {
            return Err(type_error(&format!(
                "unbound method {}.{}() needs an argument", builtin_class(id).name().as_str(), name_text(name).as_str())));
        }
        if id == k::OBJECT && name == n::__str__ {
            return Ok(V::Str(repr(&args[0])?));
        }
        match builtin_method(id, name, args, kw)? {
            Some(out) => Ok(out),
            None => Err(no_attribute(builtin_class(id).name().as_str(), name_text(name).as_str())),
        }
    }));
    if name == n::__new__ || name == n::maketrans {
        V::Static(Rc::new(f))
    } else if is_static(id, name) || name == n::__init_subclass__ || name == n::__prepare__ {
        V::ClassMethod(Rc::new(f))
    } else {
        f
    }
}

// Methods that belong to the class
fn is_static(id: u32, name: u32) -> bool {
    matches!((id, name), (k::DICT | k::ORDERED_DICT | k::DEFAULTDICT, n::fromkeys) | (k::INT, n::from_bytes) | (_, n::maketrans) | (_, n::fromhex))
}

pub fn at<'a>(args: &'a [V], i: usize) -> R<&'a V> {
    match args.get(i) {
        Some(v) => Ok(v),
        None => Err(type_error(&format!("expected at least {} argument{}, got {}", i + 1, if i == 0 { "" } else { "s" }, args.len()))),
    }
}

fn text_at(args: &[V], i: usize) -> R<Str> {
    let v = at(args, i)?;
    match plain(v) {
        V::Str(s) => Ok(s),
        _ => Err(type_error(&format!("must be str, not {}", type_name(v)))),
    }
}

fn text_or_none(args: &[V], i: usize) -> R<Option<Str>> {
    match args.get(i) {
        None | Some(V::None) => Ok(None),
        Some(_) => Ok(Some(text_at(args, i)?)),
    }
}

fn int_or(args: &[V], i: usize, default: i64) -> R<i64> {
    match args.get(i) {
        None => Ok(default),
        Some(v) => to_index(v),
    }
}

fn part(args: &[V], i: usize) -> R<Option<i64>> {
    match args.get(i) {
        None => Ok(None),
        Some(v) => slice_part(v),
    }
}

pub fn keyword(kw: &[Kw], name: &str) -> Option<V> {
    match kw.iter().find(|(k, _)| k.is(name)) {
        Some((_, v)) => Some(v.clone()),
        None => None,
    }
}

fn strs(items: List<Str>) -> V {
    V::List(List::of(items.0.borrow().iter().map(|s| V::Str(s.clone())).collect()))
}

// Calls a method of the builtin class `id`. `all` starts with the object. None means that there is no such method.
// How many arguments the methods of the builtin types take at most
fn most_args(me: &V, name: u32) -> usize {
    match name {
        n::pop => match me {
            V::List(_) | V::ByteArray(_) => 1,
            V::Set(_) | V::Deque(_) => 0,
            _ => 2,
        },
        n::popitem => if let V::Dict(d) = me { (d.kind() == k::ORDERED_DICT) as usize } else { 0 },
        n::popleft => 0,
        n::appendleft | n::extendleft | n::rotate => 1,
        n::count => if let V::List(_) | V::Tuple(_) | V::Range(_) | V::Deque(_) = me { 1 } else { 3 },
        n::to_bytes | n::translate if !matches!(me, V::Str(_)) => 2,
        n::hex if !matches!(me, V::Float(_)) => 2,
        n::__len__ | n::__iter__ | n::__repr__ | n::__str__ | n::__bool__ | n::__int__ | n::__float__ | n::__index__ | n::__neg__ | n::__pos__
        | n::__abs__ | n::__invert__ | n::__hash__ | n::__reversed__ | n::__ceil__ | n::__floor__ | n::__trunc__ | n::conjugate
        | n::bit_length | n::bit_count | n::as_integer_ratio | n::is_integer | n::hex => 0,
        n::__add__ | n::__radd__ | n::__sub__ | n::__rsub__ | n::__mul__ | n::__rmul__ | n::__truediv__ | n::__rtruediv__ | n::__floordiv__
        | n::__rfloordiv__ | n::__mod__ | n::__rmod__ | n::__divmod__ | n::__rdivmod__ | n::__and__ | n::__rand__ | n::__or__ | n::__ror__
        | n::__xor__ | n::__rxor__ | n::__lshift__ | n::__rlshift__ | n::__rshift__ | n::__rrshift__ | n::__iadd__ | n::__imul__ | n::__ior__
        | n::__iand__ | n::__isub__ | n::__ixor__ | n::__eq__ | n::__ne__ | n::__lt__ | n::__le__ | n::__gt__ | n::__ge__ | n::__contains__
        | n::__getitem__ | n::__delitem__ | n::__format__ | n::__round__ | n::translate => 1,
        n::__setitem__ | n::__pow__ | n::__rpow__ => 2,
        n::upper | n::lower | n::capitalize | n::casefold | n::title | n::swapcase | n::isalnum | n::isalpha | n::isascii | n::isdecimal
        | n::isdigit | n::isidentifier | n::islower | n::isnumeric | n::isprintable | n::isspace | n::istitle | n::isupper
        | n::keys | n::values | n::items | n::clear | n::copy | n::reverse | n::sort => 0,
        n::append | n::extend | n::remove | n::add | n::discard | n::join | n::strip | n::lstrip | n::rstrip | n::partition
        | n::rpartition | n::zfill | n::removeprefix | n::removesuffix | n::format_map | n::splitlines
        | n::expandtabs | n::isdisjoint | n::issubset | n::issuperset | n::symmetric_difference | n::symmetric_difference_update => 1,
        n::insert | n::get | n::setdefault | n::split | n::rsplit | n::ljust | n::rjust | n::center | n::encode | n::decode => 2,
        n::index | n::find | n::rfind | n::rindex | n::startswith | n::endswith | n::replace => 3,
        _ => usize::MAX,
    }
}

// The arguments that a method of the builtin types takes by name
fn named_args(me: &V, name: u32) -> Option<&'static [&'static str]> {
    Some(match name {
        n::split | n::rsplit => &["sep", "maxsplit"],
        n::splitlines => &["keepends"],
        n::encode | n::decode => &["encoding", "errors"],
        n::expandtabs => &["tabsize"],
        n::sort => &["key", "reverse"],
        n::to_bytes => &["length", "byteorder", "signed"],
        n::hex => &["sep", "bytes_per_sep"],
        n::translate if !matches!(me, V::Str(_)) => &["delete"],
        n::replace if matches!(me, V::Str(_)) => &["count"],
        n::pop | n::popitem | n::setdefault | n::move_to_end => match me {
            V::Dict(d) if d.kind() == k::ORDERED_DICT => &["key", "default", "last"],
            _ => &[],
        },
        n::update if matches!(me, V::Dict(_)) => return None,
        n::format | n::__init__ | n::__new__ | n::__init_subclass__ | n::__reduce_ex__ | n::__setattr__ => return None,
        _ => &[],
    })
}

#[cold]
#[inline(never)]
fn too_many(me: &V, name: u32, count: usize) -> Exc {
    let (most, text) = (most_args(me, name), name_text(name).as_str().to_string());
    type_error(&if text.starts_with("__") {
        format!("expected {} argument{}, got {}", most, if most == 1 { "" } else { "s" }, count)
    } else {
        match most {
            0 => format!("{}.{}() takes no arguments ({} given)", type_name(me), text, count),
            1 if name == n::rotate => format!("rotate expected at most 1 argument, got {}", count),
            1 => format!("{}.{}() takes exactly one argument ({} given)", type_name(me), text, count),
            2 if name == n::insert => format!("insert expected 2 arguments, got {}", count),
            _ => format!("{} expected at most {} arguments, got {}", text, most, count),
        }
    })
}

#[inline(never)]
fn check_named(me: &V, name: u32, kw: &[Kw]) -> R<()> {
    let known = match named_args(me, name) {
        Some(known) => known,
        None => return Ok(()),
    };
    let text = name_text(name);
    for (own, _) in kw.iter() {
        if known.is_empty() {
            return Err(type_error(&if text.as_str().starts_with("__") {
                format!("wrapper {}() takes no keyword arguments", text.as_str())
            } else {
                format!("{}.{}() takes no keyword arguments", type_name(me), text.as_str())
            }));
        }
        if !known.contains(&own.as_str()) {
            return Err(type_error(&format!("{}() got an unexpected keyword argument '{}'", text.as_str(), own.as_str())));
        }
    }
    Ok(())
}

fn is_plain_kind(me: &V) -> bool {
    matches!(me, V::Str(_) | V::List(_) | V::Dict(_) | V::Set(_) | V::Frozen(_) | V::Tuple(_) | V::Bytes(_) | V::ByteArray(_) | V::Int(_)
        | V::Big(_) | V::Bool(_) | V::Float(_) | V::Complex(_) | V::Range(_) | V::Deque(_))
}

// Methods that need the instance around the builtin object
fn instance_method(i: &Rc<Instance>, name: u32, args: &[V]) -> R<Option<V>> {
    let V::Property(p) = i.base() else { return Ok(None) };
    // A copy has the class of the property.
    let (get, set, del) = (p.get.clone(), p.set.clone(), p.del.clone());
    let or = |old: V| -> R<V> {
        Ok(match at(args, 0)? {
            V::None => old,
            f => f.clone(),
        })
    };
    let mut parts = match name {
        n::getter => vec![or(get)?, set, del],
        n::setter => vec![get, or(set)?, del],
        n::deleter => vec![get, set, or(del)?],
        _ => return Ok(None),
    };
    // The text that the program gave stays.
    if let Some(doc) = &*p.doc.borrow() {
        parts.push(doc.clone());
    }
    let made = call(&V::Class(i.class()), &parts, &[])?;
    if let (V::Property(q), name @ Some(_)) = (plain(&made), p.name.borrow().clone()) {
        *q.name.borrow_mut() = name;
    }
    Ok(Some(made))
}

pub fn builtin_method(id: u32, name: u32, all: &[V], kw: &[Kw]) -> R<Option<V>> {
    if is_static(id, name) {
        // The class may come first, or an object of it.
        let args = match all.get(0) {
            Some(V::Class(_)) => &all[1..],
            Some(V::Int(_) | V::Float(_) | V::Dict(_)) if name != n::maketrans && all.len() > 1 => &all[1..],
            Some(V::Bytes(_)) if name == n::fromhex => &all[1..],
            _ => all,
        };
        // Another class than the one that has the method makes the object itself.
        return Ok(Some(match all.get(0) {
            Some(V::Class(c)) if c.id() != id || matches!(id, k::ORDERED_DICT | k::DEFAULTDICT) => match (id, name) {
                (_, n::fromkeys) => {
                    let default = args.get(1).cloned().or_else(|| keyword(kw, "value")).unwrap_or(V::None);
                    let out = call(&all[0], &[], &[])?;
                    for x in collect(at(args, 0)?)? {
                        setitem(&out, &x, &default)?;
                    }
                    out
                }
                (k::STR, _) | (_, n::maketrans) => static_method(id, name, args, kw)?,
                _ => call(&all[0], &[static_method(id, name, args, kw)?], &[])?,
            },
            _ => static_method(id, name, args, kw)?,
        }));
    }
    if let V::Class(c) = &all[0] {
        if id == k::TYPE || (id == k::OBJECT && !matches!(name, n::__new__ | n::__init_subclass__)) {
            return type_method(c, name, all, kw);
        }
    }
    match (id, name) {
        (k::FUNCTION | k::METHOD | k::BUILTIN_FUNCTION, n::__call__) => return Ok(Some(call(&all[0], &all[1..], kw)?)),
        (k::FUNCTION | k::METHOD, n::__get__) => return Ok(Some(call(&getattr(&all[0], name)?, &all[1..], kw)?)),
        (k::BYTES | k::BYTEARRAY | k::MEMORYVIEW, n::__buffer__) => return Ok(Some(view(&all[0])?)),
        _ => {}
    }
    if let (k::MEMORYVIEW, V::Obj(o)) = (id, &all[0]) {
        return with_refs(all, |all| o.call(name, all, kw));
    }
    if let (k::PROPERTY, V::Inst(i)) = (id, &all[0]) {
        if let Some(out) = instance_method(i, name, &all[1..])? {
            return Ok(Some(out));
        }
    }
    let me = plain(&all[0]);
    let args = &all[1..];
    if !args.is_empty() && args.len() > most_args(&me, name) && is_plain_kind(&me) && hasattr(&me, name)? {
        return Err(too_many(&me, name, args.len()));
    }
    if !kw.is_empty() && is_plain_kind(&me) && hasattr(&me, name)? {
        check_named(&me, name, kw)?;
    }
    match &me {
        V::Str(s) => if let Some(out) = str_method(s, name, args, kw)? {
            return Ok(Some(out));
        },
        V::List(l) => if let Some(out) = list_method(l, name, args, kw)? {
            return Ok(Some(out));
        },
        V::Dict(d) => if let Some(out) = dict_method(&all[0], d, name, args, kw)? {
            return Ok(Some(out));
        },
        // A copy has the class of the deque.
        V::Deque(d) if matches!((name, &all[0]), (n::copy | n::__copy__, V::Inst(_))) => {
            let mut parts = vec![all[0].clone()];
            if let Some(most) = d.most {
                parts.push(V::Int(most as i64));
            }
            return Ok(Some(call(&V::Class(class_of(&all[0])), &parts, &[])?));
        }
        V::Deque(d) => if let Some(out) = Deque::call(d, name, args, kw)? {
            return Ok(Some(out));
        },
        V::Set(s) | V::Frozen(s) => if let Some(out) = set_method(&me, s, name, args)? {
            return Ok(Some(out));
        },
        V::Tuple(items) => match name {
            n::count => {
                let mut count = 0;
                for x in items.iter() {
                    if eq(x, at(args, 0)?)? {
                        count += 1;
                    }
                }
                return Ok(Some(V::Int(count)));
            }
            n::index => {
                let list = List::of(items.to_vec());
                return match list.index(at(args, 0)?, part(args, 1)?, part(args, 2)?) {
                    Ok(i) => Ok(Some(V::Int(i))),
                    Err(e) => if e.is(k::VALUE_ERROR) { Err(value_error("tuple.index(x): x not in tuple")) } else { Err(e) },
                };
            }
            _ => {}
        },
        V::Bytes(_) | V::ByteArray(_) => if let Some(out) = bytes_method(&me, name, args, kw)? {
            return Ok(Some(out));
        },
        V::Iter(it) => match name {
            n::__iter__ | n::__await__ => return Ok(Some(me.clone())),
            n::__next__ => return Ok(Some(it.take()?)),
            n::__length_hint__ if !is_generator(it.0.kind()) => return Ok(Some(match it.0.left()? {
                Some(count) => V::Int(count),
                None => V::NotImplemented,
            })),
            // An iterator over an object with only __getitem__() has where it is as its state.
            n::__setstate__ if !is_generator(it.0.kind()) => {
                it.0.jump(to_index(at(args, 0)?)?)?;
                return Ok(Some(V::None));
            }
            n::__aiter__ if it.0.kind() == k::ASYNC_GENERATOR => return Ok(Some(me.clone())),
            n::__anext__ | n::asend | n::athrow | n::aclose => if let Some(out) = it.0.run_async(name, args)? {
                return Ok(Some(out));
            },
            n::send | n::throw if is_generator(it.0.kind()) => {
                let step = if name == n::send {
                    it.0.send(at(args, 0)?.clone())?
                } else {
                    it.0.throw(thrown(args)?)?
                };
                return match step {
                    Some(v) => Ok(Some(v)),
                    None => Err(match it.0.result() {
                        V::None => raise(k::STOP_ITERATION, ""),
                        v => raise_with(k::STOP_ITERATION, v),
                    }),
                };
            }
            n::close if is_generator(it.0.kind()) => {
                drop(it.0.result());
                it.0.close()?;
                return Ok(Some(it.0.result()));
            }
            _ => {}
        },
        V::File(f) => if let Some(out) = f.method(name, args)? {
            return Ok(Some(out));
        },
        V::Range(r) => match name {
            n::count => return Ok(Some(V::Int(contains(&me, at(args, 0)?)? as i64))),
            n::index => {
                let x = at(args, 0)?;
                if !contains(&me, x)? {
                    return Err(value_error(&format!("{} is not in range", repr(x)?.as_str())));
                }
                return Ok(Some(V::Int((to_index(x)? - r.start) / r.step)));
            }
            _ => {}
        },
        V::View(_) => if name == n::isdisjoint {
            let other = at(args, 0)?;
            for x in collect(&me)? {
                if contains(other, &x)? {
                    return Ok(Some(V::Bool(false)));
                }
            }
            return Ok(Some(V::Bool(true)));
        },
        V::Slice(s) => if name_text(name).is("indices") {
            let len = to_index(at(args, 0)?)?;
            let step = match slice_part(&s.2)? {
                Some(i) => i,
                None => 1,
            };
            let (first, count) = slice_span(len as usize, slice_part(&s.0)?, slice_part(&s.1)?, step)?;
            let last = if count > 0 { first + count * step } else { first };
            let stop = if step > 0 && last > len { len } else if step < 0 && last < -1 { -1 } else { last };
            return Ok(Some(tuple(vec![V::Int(first), V::Int(stop), V::Int(step)])));
        },
        V::Int(_) | V::Bool(_) | V::Big(_) | V::Float(_) | V::Complex(_) => {
            if let Some(out) = number_method(&me, name, args, kw)? {
                return Ok(Some(out));
            }
        }
        V::Property(p) => {
            let f = match args.get(0) {
                Some(f) => f.clone(),
                None => V::None,
            };
            let copy = |get: &V, set: &V, del: &V| V::Property(Rc::new(Property {
                get: get.clone(), set: set.clone(), del: del.clone(), doc: RefCell::new(p.doc.borrow().clone()),
                name: RefCell::new(p.name.borrow().clone()), slot: None,
            }));
            match name {
                // None leaves the function as it is.
                n::getter => return Ok(Some(copy(if let V::None = f { &p.get } else { &f }, &p.set, &p.del))),
                n::setter => return Ok(Some(copy(&p.get, if let V::None = f { &p.set } else { &f }, &p.del))),
                n::deleter => return Ok(Some(copy(&p.get, &p.set, if let V::None = f { &p.del } else { &f }))),
                n::__get__ => return Ok(Some(if let V::None = f { all[0].clone() } else { bind_attr(&me, &f)? })),
                n::__set__ => {
                    set_property(p, &f, at(args, 1)?)?;
                    return Ok(Some(V::None));
                }
                n::__delete__ => {
                    delete_property(p, &f)?;
                    return Ok(Some(V::None));
                }
                n::__set_name__ => {
                    if args.len() != 2 {
                        return Err(type_error(&format!("__set_name__() takes 2 positional arguments but {} were given", args.len())));
                    }
                    *p.name.borrow_mut() = Some(args[1].clone());
                    return Ok(Some(V::None));
                }
                _ => {}
            }
        }
        V::Inst(i) if i.class().is_builtin(k::CODE) && name == n::replace => {
            let out = Instance::new(&i.class(), V::None);
            for name in CODE_PARTS.iter() {
                if let Some(v) = i.get(intern(name)) {
                    out.set(intern(name), v);
                }
            }
            for (name, v) in kw.iter() {
                out.set(intern_str(name), v.clone());
            }
            return Ok(Some(V::Inst(out)));
        }
        V::Inst(i) if i.class().is_builtin(k::BASE_EXCEPTION) => match name {
            n::with_traceback => {
                set_checked(&me, n::__traceback__, at(args, 0)?)?;
                return Ok(Some(me.clone()));
            }
            n::__setstate__ => match at(args, 0)? {
                V::None => return Ok(Some(V::None)),
                V::Dict(state) => {
                    for (name, x) in state.pairs() {
                        setattr(&me, intern_str(&str_of(&name)?), &x)?;
                    }
                    return Ok(Some(V::None));
                }
                _ => return Err(type_error("state is not a dictionary")),
            },
            n::add_note => {
                if !matches!(plain(at(args, 0)?), V::Str(_)) {
                    return Err(type_error(&format!("note must be a str, not '{}'", type_name(&args[0]))));
                }
                if let Some(x) = i.get(n::__notes__) {
                    if !matches!(x, V::List(_)) {
                        return Err(type_error("Cannot add note: __notes__ is not a list"));
                    }
                }
                if i.get(n::__notes__).is_none() {
                    i.set(n::__notes__, V::List(List::new()));
                }
                if let Some(V::List(l)) = i.get(n::__notes__) {
                    l.append(at(args, 0)?.clone());
                }
                return Ok(Some(V::None));
            }
            _ => {}
        },
        _ => {}
    }
    shared_method(&all[0], &me, name, args, kw)
}

pub fn property(get: &V, set: &V, del: &V) -> V {
    V::Property(Rc::new(Property { get: get.clone(), set: set.clone(), del: del.clone(), doc: RefCell::new(None), name: RefCell::new(None), slot: None }))
}

fn type_method(c: &Class, name: u32, all: &[V], kw: &[Kw]) -> R<Option<V>> {
    let args = &all[1..];
    Ok(Some(match name {
        n::__call__ => construct_plain(c, args, kw)?,
        n::__new__ => type_new(c, at(args, 0)?, at(args, 1)?, at(args, 2)?, kw)?,
        n::__init__ | n::__init_subclass__ => V::None,
        n::__prepare__ => V::Dict(Dict::new()),
        n::__instancecheck__ => V::Bool(is_instance(at(args, 0)?, c)),
        n::__subclasscheck__ => match at(args, 0)? {
            V::Class(other) => V::Bool(other.is_a(c)),
            _ => return Err(type_error("issubclass() arg 1 must be a class")),
        },
        n::__or__ => binary(Op::Or, &all[0], at(args, 0)?)?,
        n::__repr__ | n::__str__ => V::Str(repr(&all[0])?),
        n::__hash__ => V::Int(Value::hash(c)?),
        n::__eq__ => V::Bool(same(&all[0], at(args, 0)?)),
        n::__ne__ => V::Bool(!same(&all[0], at(args, 0)?)),
        n::__setattr__ => {
            set_checked(&all[0], attr_name(at(args, 0)?)?, at(args, 1)?)?;
            V::None
        }
        n::__delattr__ => {
            delete_checked(&all[0], attr_name(at(args, 0)?)?)?;
            V::None
        }
        n::__getattribute__ => getattr(&all[0], attr_name(at(args, 0)?)?)?,
        _ => return Ok(None),
    }))
}

pub fn attr_name(v: &V) -> R<u32> {
    match plain(v) {
        V::Str(s) => Ok(intern_str(&s)),
        _ => Err(type_error(&format!("attribute name must be string, not '{}'", type_name(v)))),
    }
}

// What all types have: the methods with underscores, on the builtin value `me` of the object `v`
fn shared_method(v: &V, me: &V, name: u32, args: &[V], kw: &[Kw]) -> R<Option<V>> {
    let object = matches!(me, V::Inst(_) | V::Obj(_));
    let binary_op = |op: Op, back: bool| -> R<Option<V>> {
        let other = plain(at(args, 0)?);
        if object {
            return Ok(Some(V::NotImplemented));
        }
        let mut out = if back { binary_builtin(op, &other, me)? } else { binary_builtin(op, me, &other)? };
        if let (None, Op::Mul, V::Inst(_) | V::Obj(_), V::Str(_) | V::Bytes(_) | V::ByteArray(_) | V::List(_) | V::Tuple(_)) = (&out, op, &other, me) {
            out = match index_value(&other)? {
                Some(n) => binary_builtin(op, me, &n)?,
                None => return Err(type_error(&format!("'{}' object cannot be interpreted as an integer", type_name(&other)))),
            };
        }
        Ok(Some(match out {
            Some(v) => v,
            None => V::NotImplemented,
        }))
    };
    let order = |op: &str| -> R<Option<V>> {
        let other = plain(at(args, 0)?);
        if object {
            return Ok(Some(V::NotImplemented));
        }
        Ok(Some(match compare(op, me, &other) {
            Ok(b) => V::Bool(b),
            Err(e) => if e.is(k::TYPE_ERROR) { V::NotImplemented } else { return Err(e) },
        }))
    };
    Ok(Some(match name {
        n::__init__ => {
            builtin_init(v, args, kw, true)?;
            V::None
        }
        n::__new__ => match v {
            V::Class(c) => if c.is_program() { new_object(c, args, kw)? } else { construct_builtin(c.id(), args, kw)? },
            _ => return Err(type_error("object.__new__(X): X is not a type object")),
        },
        n::__init_subclass__ => V::None,
        n::__reduce__ => reduce_plain(v)?,
        n::__getstate__ => plain_state(v)?,
        n::__reduce_ex__ => {
            // An object may have a function of its own for this.
            let own = if let V::Inst(i) = v { i.get(n::__reduce__) } else { None };
            match own {
                Some(f) => call(&f, &[], &[])?,
                None => match call_special(v, n::__reduce__, &[])? {
                    Some(out) => out,
                    None => reduce_plain(v)?,
                },
            }
        }
        n::__repr__ => {
            let mut out = String::new();
            repr_plain(if object || is_exception(v) || names_class(me) { v } else { me }, &mut out)?;
            V::Str(Str::from(out))
        }
        n::__str__ => {
            let mut out = String::new();
            show_plain(if matches!(me, V::Str(_)) { me } else { v }, &mut out)?;
            V::Str(Str::from(out))
        }
        n::__eq__ | n::__ne__ => {
            let other = plain(at(args, 0)?);
            let equal = if object { same(me, &other) } else { !matches!(other, V::Inst(_) | V::Obj(_)) && eq(me, &other)? };
            if !equal && (object || class_id(me) != class_id(&other)) {
                V::NotImplemented
            } else {
                V::Bool(equal == (name == n::__eq__))
            }
        }
        n::__lt__ => return order("<"),
        n::__le__ => return order("<="),
        n::__gt__ => return order(">"),
        n::__ge__ => return order(">="),
        n::__hash__ => V::Int(if object {
            let h = (identity(me) >> 4) as i64;
            if h == -1 { -2 } else { h }
        } else {
            hash_v(me)?
        }),
        n::__setattr__ => {
            set_checked(v, attr_name(at(args, 0)?)?, at(args, 1)?)?;
            V::None
        }
        n::__delattr__ => {
            delete_checked(v, attr_name(at(args, 0)?)?)?;
            V::None
        }
        n::__getattribute__ => plain_getattr(v, attr_name(at(args, 0)?)?)?,
        n::__format__ => {
            let spec = text_at(args, 0)?;
            if object {
                if !spec.is_empty() {
                    return Err(type_error(&format!("unsupported format string passed to {}.__format__", type_name(v))));
                }
                V::Str(str_of(v)?)
            } else if spec.is_empty() {
                V::Str(str_of(v)?)
            } else {
                V::Str(format_v(me, spec.as_str())?)
            }
        }
        n::__dir__ => own_dir(v)?,
        n::__sizeof__ => V::Int(64),
        n::__setstate__ => V::None,
        n::__len__ if !object => V::Int(length(me)?),
        n::__getitem__ if !object => match me {
            V::Dict(d) if matches!(v, V::Inst(_)) => match d.find(at(args, 0)?)? {
                Some(x) => x,
                None => match call_special(v, n::__missing__, &[at(args, 0)?.clone()])? {
                    Some(x) => x,
                    None => return Err(no_key(at(args, 0)?)),
                },
            },
            _ => getitem(me, at(args, 0)?)?,
        },
        n::__setitem__ if !object => {
            setitem(me, at(args, 0)?, at(args, 1)?)?;
            V::None
        }
        n::__delitem__ if !object => {
            delitem(me, at(args, 0)?)?;
            V::None
        }
        n::__contains__ if !object => V::Bool(contains(me, at(args, 0)?)?),
        n::__iter__ if !object => iter(me)?,
        n::__reversed__ if !object => reversed(me)?,
        n::__bool__ if !object => V::Bool(truth(me)?),
        n::__neg__ if !object => neg_v(me)?,
        n::__pos__ if !object => pos_v(me)?,
        n::__abs__ if !object => abs_v(me)?,
        n::__invert__ if !object => invert_v(me)?,
        n::__int__ | n::__trunc__ if !object => construct_builtin(k::INT, &[me.clone()], &[])?,
        n::__index__ if matches!(me, V::Int(_) | V::Big(_) | V::Bool(_)) => pos_v(me)?,
        n::__float__ if !object => V::Float(to_float(me)?),
        n::__divmod__ if !object => divmod_v(me, at(args, 0)?)?,
        n::__rdivmod__ if !object => divmod_v(at(args, 0)?, me)?,
        n::__iadd__ | n::__imul__ | n::__iand__ | n::__ior__ | n::__isub__ | n::__ixor__ if !object => {
            let op = match name {
                n::__iadd__ => Op::Add,
                n::__imul__ => Op::Mul,
                n::__iand__ => Op::And,
                n::__ior__ => Op::Or,
                n::__isub__ => Op::Sub,
                _ => Op::Xor,
            };
            let mut copy = me.clone();
            in_place(op, &mut copy, at(args, 0)?)?;
            v.clone()
        }
        n::__add__ => return binary_op(Op::Add, false),
        n::__radd__ => return binary_op(Op::Add, true),
        n::__sub__ => return binary_op(Op::Sub, false),
        n::__rsub__ => return binary_op(Op::Sub, true),
        n::__mul__ => return binary_op(Op::Mul, false),
        n::__rmul__ => return binary_op(Op::Mul, true),
        n::__truediv__ => return binary_op(Op::Div, false),
        n::__rtruediv__ => return binary_op(Op::Div, true),
        n::__floordiv__ => return binary_op(Op::FloorDiv, false),
        n::__rfloordiv__ => return binary_op(Op::FloorDiv, true),
        n::__mod__ => return binary_op(Op::Mod, false),
        n::__rmod__ => return binary_op(Op::Mod, true),
        n::__pow__ => return binary_op(Op::Pow, false),
        n::__rpow__ => return binary_op(Op::Pow, true),
        n::__and__ => return binary_op(Op::And, false),
        n::__rand__ => return binary_op(Op::And, true),
        n::__or__ => return binary_op(Op::Or, false),
        n::__ror__ => return binary_op(Op::Or, true),
        n::__xor__ => return binary_op(Op::Xor, false),
        n::__rxor__ => return binary_op(Op::Xor, true),
        n::__lshift__ => return binary_op(Op::Shl, false),
        n::__rlshift__ => return binary_op(Op::Shl, true),
        n::__rshift__ => return binary_op(Op::Shr, false),
        n::__rrshift__ => return binary_op(Op::Shr, true),
        _ => return Ok(None),
    }))
}

// object.__getattribute__: the usual way, without the class's own hooks
fn plain_getattr(v: &V, name: u32) -> R<V> {
    match v {
        // The class's own attributes come before those of the classes above it.
        V::Inst(i) => {
            if let Some(own) = i.get(name) {
                return Ok(own);
            }
            if let Some(found) = i.class().lookup(name) {
                return crate::class::bind_attr(&found, v);
            }
        }
        // An object of a class that the compiler made has its methods in the classes of its MRO.
        V::Obj(o) => {
            if let Some(own) = o.get(name)? {
                return Ok(own);
            }
            if let Some(found) = o.class().lookup(name) {
                return crate::class::bind_attr(&found, v);
            }
        }
        _ => {}
    }
    let class = class_of(v);
    getattr(&V::Super(Rc::new((class.clone(), v.clone()))), name).or_else(|_| match class.own(name) {
        Some(f) => match &f {
            V::Func(_) => Ok(V::Bound(Rc::new((f.clone(), v.clone())))),
            V::Property(p) => call(&p.get, &[v.clone()], &[]),
            _ => Ok(f),
        },
        None => Err(no_attribute(&type_name(v), name_text(name).as_str())),
    })
}

fn static_method(id: u32, name: u32, args: &[V], kw: &[Kw]) -> R<V> {
    match (id, name) {
        (k::DICT, _) => {
            let default = match args.get(1) {
                Some(v) => v.clone(),
                None => V::None,
            };
            let out = Dict::new();
            for x in collect(at(args, 0)?)? {
                out.set(x, default.clone())?;
            }
            Ok(V::Dict(out))
        }
        (k::INT, _) => {
            let mut bytes = match at(args, 0)? {
                v @ (V::Bytes(_) | V::ByteArray(_)) => bytes_of(v)?,
                v => {
                    let mut out = Vec::new();
                    for x in collect(v)? {
                        out.push(to_index(&x)? as u8);
                    }
                    out
                }
            };
            let order = match args.get(1) {
                Some(v) => str_of(v)?,
                None => match keyword(kw, "byteorder") {
                    Some(v) => str_of(&v)?,
                    None => Str::new("big"),
                },
            };
            if order.is("big") {
                bytes.reverse();
            }
            let signed = match keyword(kw, "signed") {
                Some(v) => truth(&v)?,
                None => false,
            };
            Ok(Big::from_bytes(&bytes, signed).into_v())
        }
        (k::STR, _) => {
            let out = Dict::new();
            if args.is_empty() || args.len() > 3 {
                let (least, most) = if args.is_empty() { ("least", "1 argument") } else { ("most", "3 arguments") };
                return Err(type_error(&format!("maketrans expected at {} {}, got {}", least, most, args.len())));
            }
            if args.len() == 1 {
                let V::Dict(d) = plain(&args[0]) else {
                    return Err(type_error("if you give only one argument to maketrans it must be a dict"));
                };
                for (key, v) in d.pairs() {
                    out.set(match plain(&key) {
                        V::Str(s) if s.len() == 1 => V::Int(s.ord()?),
                        V::Str(_) => return Err(value_error("string keys in translate table must be of length 1")),
                        V::Int(_) | V::Bool(_) => key.clone(),
                        _ => return Err(type_error("keys in translate table must be strings or integers")),
                    }, v)?;
                }
                return Ok(V::Dict(out));
            }
            let (from, to) = (text_at(args, 0)?, text_at(args, 1)?);
            if from.len() != to.len() {
                return Err(value_error("the first two maketrans arguments must have equal length"));
            }
            let to: Vec<char> = to.as_str().chars().collect();
            let mut i = 0;
            for c in from.as_str().chars() {
                out.set(V::Int(c as i64), V::Int(to[i] as i64))?;
                i += 1;
            }
            if args.len() > 2 {
                for c in text_at(args, 2)?.as_str().chars() {
                    out.set(V::Int(c as i64), V::None)?;
                }
            }
            Ok(V::Dict(out))
        }
        (k::FLOAT, _) => parse_hex_float(text_at(args, 0)?.as_str()),
        (_, n::maketrans) => byte_table(args),
        _ => {
            let out = from_hex(at(args, 0)?)?;
            Ok(if id == k::BYTEARRAY { V::ByteArray(Rc::new(RefCell::new(out))) } else { V::Bytes(Rc::new(out)) })
        }
    }
}

fn parse_hex_float(text: &str) -> R<V> {
    let bad = || value_error("invalid hexadecimal floating-point string");
    let large = || raise(k::OVERFLOW_ERROR, "hexadecimal value too large to represent as a float");
    let text = text.trim().to_lowercase();
    let (negative, rest) = match (text.strip_prefix('-'), text.strip_prefix('+')) {
        (Some(rest), _) => (true, rest),
        (_, Some(rest)) => (false, rest),
        _ => (false, text.as_str()),
    };
    let signed = |x: f64| Ok(V::Float(if negative { -x } else { x }));
    match rest {
        "inf" | "infinity" => return signed(f64::INFINITY),
        "nan" => return signed(f64::NAN),
        _ => {}
    }
    let rest = rest.strip_prefix("0x").unwrap_or(rest);
    let (digits, power) = match rest.split_once('p') {
        Some((digits, power)) => (digits, Some(power)),
        None => (rest, None),
    };
    let mut e: i64 = 0;
    if let Some(power) = power {
        let (below, count) = match (power.strip_prefix('-'), power.strip_prefix('+')) {
            (Some(count), _) => (true, count),
            (_, Some(count)) => (false, count),
            _ => (false, power),
        };
        if count.is_empty() || !count.bytes().all(|c| c.is_ascii_digit()) {
            return Err(bad());
        }
        let count = std::cmp::min(count.parse::<i64>().unwrap_or(1 << 40), 1 << 40);
        e = if below { -count } else { count };
    }
    // The first bits, of which the last stands for all those after it, times two to the power of e
    let mut bits: u64 = 0;
    let mut after = false;
    let mut any = false;
    for c in digits.chars() {
        if c == '.' && !after {
            after = true;
            continue;
        }
        let digit = match c.to_digit(16) {
            Some(digit) => digit as u64,
            None => return Err(bad()),
        };
        any = true;
        if bits >> 58 == 0 {
            bits = bits << 4 | digit;
            if after {
                e -= 4;
            }
        } else {
            bits |= (digit != 0) as u64;
            if !after {
                e += 4;
            }
        }
    }
    if !any {
        return Err(bad());
    }
    if bits == 0 {
        return signed(0.0);
    }
    let count = 64 - bits.leading_zeros() as i64;
    let top = count + e;
    if top > 1024 {
        return Err(large());
    }
    // A number close to zero has fewer bits.
    let kept = std::cmp::min(53, top + 1074);
    if kept < 0 {
        return signed(0.0);
    }
    if count > kept {
        let gone = (count - kept) as u32;
        let wide = bits as u128;
        let (whole, rest, half) = (wide >> gone, wide & ((1u128 << gone) - 1), 1u128 << (gone - 1));
        bits = (whole + (rest > half || rest == half && whole & 1 == 1) as u128) as u64;
        e += gone as i64;
    }
    let out = ldexp(bits as f64, e).map_err(|_| large())?;
    if out.is_infinite() { Err(large()) } else { signed(out) }
}

fn number_method(v: &V, name: u32, args: &[V], kw: &[Kw]) -> R<Option<V>> {
    let whole = matches!(v, V::Int(_) | V::Bool(_) | V::Big(_));
    Ok(Some(match name {
        n::conjugate => match v {
            V::Complex(c) => complex(c.0, -c.1),
            _ => pos_v(v)?,
        },
        n::is_integer => match v {
            V::Float(x) => V::Bool(is_finite(*x) && *x == x.floor()),
            _ => V::Bool(true),
        },
        n::as_integer_ratio => match v {
            V::Float(x) => {
                if !is_finite(*x) {
                    return Err(if *x != *x {
                        value_error("cannot convert NaN to integer ratio")
                    } else {
                        raise(k::OVERFLOW_ERROR, "cannot convert Infinity to integer ratio")
                    });
                }
                let (mut m, mut e) = frexp(*x);
                while m != m.floor() {
                    m *= 2.0;
                    e -= 1;
                }
                let top = Big::from_f64(m);
                let one = Big::from_i64(1);
                if e >= 0 {
                    pair(top.shl(e as usize).into_v(), V::Int(1))
                } else {
                    pair(top.into_v(), one.shl((-e) as usize).into_v())
                }
            }
            _ => pair(pos_v(v)?, V::Int(1)),
        },
        n::hex if matches!(v, V::Float(_)) => {
            let x = to_float(v)?;
            if !is_finite(x) {
                return Ok(Some(V::Str(Str::from(float_text(x)))));
            }
            let bits = x.abs().to_bits();
            let e = (bits >> 52) as i64;
            let sign = if x < 0.0 || (x == 0.0 && x.to_bits() != 0) { "-" } else { "" };
            let text = if bits == 0 {
                format!("{}0x0.0p+0", sign)
            } else {
                let power = if e == 0 { -1022 } else { e - 1023 };
                format!("{}0x{}.{:013x}p{}{}", sign, if e == 0 { 0 } else { 1 }, bits & ((1 << 52) - 1),
                    if power < 0 { "-" } else { "+" }, power.abs())
            };
            V::Str(Str::from(text))
        }
        n::bit_length if whole => V::Int(big_of(v)?.bit_length() as i64),
        n::bit_count if whole => V::Int(big_of(v)?.bit_count()),
        n::to_bytes if whole => {
            let count = match args.get(0) {
                Some(v) => to_index(v)?,
                None => match keyword(kw, "length") {
                    Some(v) => to_index(&v)?,
                    None => 1,
                },
            };
            let order = match args.get(1) {
                Some(v) => str_of(v)?,
                None => match keyword(kw, "byteorder") {
                    Some(v) => str_of(&v)?,
                    None => Str::new("big"),
                },
            };
            let signed = match keyword(kw, "signed") {
                Some(v) => truth(&v)?,
                None => false,
            };
            let big = big_of(v)?;
            if big.is_negative() && !signed {
                return Err(raise(k::OVERFLOW_ERROR, "can't convert negative int to unsigned"));
            }
            let bits = if big.is_negative() { big.add(&Big::from_i64(1)).bit_length() } else { big.bit_length() };
            if bits as i64 + signed as i64 > count * 8 {
                return Err(raise(k::OVERFLOW_ERROR, "int too big to convert"));
            }
            let mut out = big.bytes(count as usize);
            if order.is("big") {
                out.reverse();
            }
            V::Bytes(Rc::new(out))
        }
        n::__round__ => round_v(v, args.get(0))?,
        n::__floor__ | n::__ceil__ | n::__trunc__ => match v {
            V::Float(x) => float_int_v(match name {
                n::__floor__ => x.floor(),
                n::__ceil__ => x.ceil(),
                _ => *x,
            })?,
            _ => pos_v(v)?,
        },
        _ => return Ok(None),
    }))
}

pub fn round_v(v: &V, digits: Option<&V>) -> R<V> {
    let digits = match digits {
        None | Some(V::None) => None,
        Some(d) => Some(to_index(d)?),
    };
    match (v, digits) {
        (V::Float(x), None) => float_int_v(if is_finite(*x) { half_even(*x) } else { *x }),
        (V::Float(x), Some(d)) => Ok(V::Float(round_to(*x, d)?)),
        (V::Int(i), Some(d)) => Ok(V::Int(round_int(*i, d)?)),
        (V::Int(_) | V::Bool(_), _) => pos_v(v),
        (V::Big(b), Some(d)) if d < 0 => {
            let unit = Big::from_i64(10).power((-d) as u64);
            let (q, r) = b.divmod(&unit);
            let twice = r.add(&r);
            let up = match twice.compare(&unit) {
                std::cmp::Ordering::Greater => true,
                std::cmp::Ordering::Equal => !q.bits(&Big::from_i64(1), '&').is_zero(),
                std::cmp::Ordering::Less => false,
            };
            Ok((if up { q.add(&Big::from_i64(1)) } else { q }).mul(&unit).into_v())
        }
        (V::Big(_), _) => Ok(v.clone()),
        _ => {
            let args: Vec<V> = digits.iter().map(|d| V::Int(*d)).collect();
            match call_special(v, n::__round__, &args)? {
                Some(out) => Ok(out),
                None => match (v, plain(v)) {
                    (V::Inst(_), base) if !matches!(base, V::Inst(_)) => round_v(&base, args.get(0)),
                    _ => Err(type_error(&format!("type {} doesn't define __round__ method", type_name(v)))),
                },
            }
        }
    }
}

fn starts(s: &Str, args: &[V], ends: bool) -> R<V> {
    let (from, to) = (part(args, 1)?, part(args, 2)?);
    let one = |p: &V| -> R<bool> {
        match plain(p) {
            V::Str(p) => Ok(if ends { s.ends(&p, from, to) } else { s.starts(&p, from, to) }),
            _ => Err(type_error(&format!(
                "{} first arg must be str or a tuple of str, not {}", if ends { "endswith" } else { "startswith" }, type_name(p)))),
        }
    };
    if let V::Tuple(items) = at(args, 0)? {
        for p in items.iter() {
            if one(p)? {
                return Ok(V::Bool(true));
            }
        }
        return Ok(V::Bool(false));
    }
    Ok(V::Bool(one(at(args, 0)?)?))
}

fn str_method(s: &Str, name: u32, args: &[V], kw: &[Kw]) -> R<Option<V>> {
    let text = |s: Str| -> R<Option<V>> { Ok(Some(V::Str(s))) };
    let is = |b: bool| -> R<Option<V>> { Ok(Some(V::Bool(b))) };
    match name {
        n::join => {
            let items = collect(at(args, 0)?)?;
            text(join(s, &items)?)
        }
        n::split | n::rsplit => {
            let sep = match args.get(0) {
                Some(_) => text_or_none(args, 0)?,
                None => match keyword(kw, "sep") {
                    Some(V::Str(s)) => Some(s),
                    _ => None,
                },
            };
            let max = match args.get(1) {
                Some(v) => to_index(v)?,
                None => match keyword(kw, "maxsplit") {
                    Some(v) => to_index(&v)?,
                    None => -1,
                },
            };
            Ok(Some(strs(if name == n::split { s.split(sep.as_ref(), max)? } else { s.rsplit(sep.as_ref(), max)? })))
        }
        n::strip => text(s.strip(text_or_none(args, 0)?.as_ref(), true, true)),
        n::lstrip => text(s.strip(text_or_none(args, 0)?.as_ref(), true, false)),
        n::rstrip => text(s.strip(text_or_none(args, 0)?.as_ref(), false, true)),
        n::startswith => Ok(Some(starts(s, args, false)?)),
        n::endswith => Ok(Some(starts(s, args, true)?)),
        n::replace => {
            let count = match args.get(2) {
                Some(v) => to_index(v)?,
                None => match keyword(kw, "count") {
                    Some(v) => to_index(&v)?,
                    None => -1,
                },
            };
            text(s.replace(&text_at(args, 0)?, &text_at(args, 1)?, count))
        }
        n::find => Ok(Some(V::Int(s.find(&text_at(args, 0)?, part(args, 1)?, part(args, 2)?)))),
        n::rfind => Ok(Some(V::Int(s.rfind(&text_at(args, 0)?, part(args, 1)?, part(args, 2)?)))),
        n::index => Ok(Some(V::Int(s.index(&text_at(args, 0)?, part(args, 1)?, part(args, 2)?)?))),
        n::rindex => Ok(Some(V::Int(s.rindex(&text_at(args, 0)?, part(args, 1)?, part(args, 2)?)?))),
        n::count => Ok(Some(V::Int(s.count(&text_at(args, 0)?, part(args, 1)?, part(args, 2)?)))),
        n::format => text(format_text(s.as_str(), args, kw)?),
        n::format_map => {
            text(format_from(s.as_str(), at(args, 0)?)?)
        }
        n::upper => text(s.upper()),
        n::lower => text(s.lower()),
        n::casefold => text(s.casefold()),
        n::swapcase => text(s.swapcase()),
        n::capitalize => text(s.capitalize()),
        n::title => text(s.title()),
        n::center | n::ljust | n::rjust => {
            let fill = text_or_none(args, 1)?;
            text(s.pad(to_index(at(args, 0)?)?, fill.as_ref(), if name == n::center { '^' } else if name == n::ljust { '<' } else { '>' })?)
        }
        n::zfill => text(s.zfill(to_index(at(args, 0)?)?)),
        n::expandtabs => text(s.expandtabs(match keyword(kw, "tabsize") {
            Some(v) => to_index(&v)?,
            None => int_or(args, 0, 8)?,
        })),
        n::splitlines => Ok(Some(strs(s.splitlines(match args.get(0) {
            Some(v) => truth(v)?,
            None => match keyword(kw, "keepends") {
                Some(v) => truth(&v)?,
                None => false,
            },
        })))),
        n::partition => Ok(Some(s.partition(&text_at(args, 0)?, false)?.to_v())),
        n::rpartition => Ok(Some(s.partition(&text_at(args, 0)?, true)?.to_v())),
        n::removeprefix => text(s.removeprefix(&text_at(args, 0)?)),
        n::removesuffix => text(s.removesuffix(&text_at(args, 0)?)),
        n::isdigit => is(s.all_are(is_digit)),
        n::isdecimal => is(s.all_are(|c| c.is_ascii_digit() || (c as u32 > 127 && c.is_numeric() && decimal_digit(c)))),
        n::isnumeric => is(s.all_are(|c| c.is_numeric())),
        n::isalpha => is(s.all_are(|c| c.is_alphabetic())),
        n::isalnum => is(s.all_are(|c| c.is_alphanumeric())),
        n::isspace => is(s.all_are(is_space)),
        n::isprintable => is(s.is_empty() || s.all_are(is_printable)),
        n::isascii => is(s.is_ascii()),
        n::isupper => is(s.is_case(true)),
        n::islower => is(s.is_case(false)),
        n::istitle => is(s.istitle()),
        n::isidentifier => is(s.isidentifier()),
        n::encode => {
            let encoding = match args.get(0) {
                Some(v) => str_of(v)?,
                None => match keyword(kw, "encoding") {
                    Some(v) => str_of(&v)?,
                    None => Str::new("utf-8"),
                },
            };
            let errors = match args.get(1) {
                Some(v) => str_of(v)?,
                None => match keyword(kw, "errors") {
                    Some(v) => str_of(&v)?,
                    None => Str::new("strict"),
                },
            };
            Ok(Some(V::Bytes(Rc::new(encode(s, encoding.as_str(), errors.as_str())?))))
        }
        n::translate => {
            let table = at(args, 0)?;
            let mut out = String::new();
            for c in s.as_str().chars() {
                let found = match table {
                    V::Dict(d) => d.find(&V::Int(c as i64))?,
                    _ => match getitem(table, &V::Int(c as i64)) {
                        Ok(v) => Some(v),
                        Err(e) => if e.is(k::LOOKUP_ERROR) { None } else { return Err(e) },
                    },
                };
                match found {
                    None => out.push(c),
                    Some(V::None) => {}
                    Some(V::Str(s)) => out.push_str(s.as_str()),
                    Some(v) => out.push_str(chr(to_index(&v)?)?.as_str()),
                }
            }
            text(Str::from(out))
        }
        _ => Ok(None),
    }
}

fn is_digit(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '²' | '³' | '¹' | '⁰'..='⁹' | '₀'..='₉') || (c as u32 > 127 && c.is_numeric() && decimal_digit(c))
}

// Whether a character is a digit of another script, which come in tens
fn decimal_digit(c: char) -> bool {
    let code = c as u32;
    matches!(code, 0x660..=0x669 | 0x6f0..=0x6f9 | 0x7c0..=0x7c9 | 0x966..=0x96f | 0x9e6..=0x9ef | 0xa66..=0xa6f | 0xe50..=0xe59
        | 0xff10..=0xff19 | 0x1d7ce..=0x1d7ff)
}

pub fn join(sep: &Str, items: &Vec<V>) -> R<Str> {
    let sep = sep.as_bytes();
    let mut size = 0;
    for x in items.iter() {
        if let V::Str(s) = x {
            size += s.as_bytes().len() + sep.len();
        }
    }
    let mut out = Builder::sized(size.saturating_sub(sep.len()));
    let mut i = 0;
    for x in items.iter() {
        if i > 0 {
            out.add(sep);
        }
        match x {
            V::Str(s) => out.add(s.as_bytes()),
            _ => match plain(x) {
                V::Str(s) => out.add(s.as_bytes()),
                _ => return Err(type_error(&format!("sequence item {}: expected str instance, {} found", i, type_name(x)))),
            },
        }
        i += 1;
    }
    Ok(out.end())
}

pub fn join_list(sep: &Str, items: &List<V>) -> R<Str> {
    join(sep, &items.0.borrow())
}

pub fn sort_v(l: &List<V>, kw: &[Kw]) -> R<()> {
    let reverse = match keyword(kw, "reverse") {
        Some(v) => truth(&v)?,
        None => false,
    };
    match keyword(kw, "key") {
        Some(V::None) | None => sort_plain(l, reverse),
        Some(f) => {
            // Keys that are all of one simple type sort faster.
            l.sort_by(|x| call(&f, &[x.clone()], &[]), reverse)
        }
    }
}

fn sort_plain(l: &List<V>, reverse: bool) -> R<()> {
    if l.0.borrow().iter().all(|v| matches!(v, V::Int(_))) {
        let mut ints: Vec<i64> = Vec::with_capacity(l.0.borrow().len());
        for v in l.0.borrow().iter() {
            if let V::Int(i) = v {
                ints.push(*i);
            }
        }
        ints.sort_unstable();
        if reverse {
            ints.reverse();
        }
        *l.0.borrow_mut() = ints.iter().map(|i| V::Int(*i)).collect();
        return Ok(());
    }
    l.sort(reverse)
}

fn list_method(l: &List<V>, name: u32, args: &[V], kw: &[Kw]) -> R<Option<V>> {
    match name {
        n::append => l.append(at(args, 0)?.clone()),
        n::pop => return Ok(Some(match args.get(0) {
            Some(i) => l.pop_at(to_index(i)?)?,
            None => l.pop()?,
        })),
        n::extend => {
            let more = collect(at(args, 0)?)?;
            l.0.borrow_mut().extend(more);
        }
        n::insert => l.insert(to_index(at(args, 0)?)?, at(args, 1)?.clone()),
        n::remove => l.remove(at(args, 0)?)?,
        n::index => return Ok(Some(V::Int(l.index(at(args, 0)?, part(args, 1)?, part(args, 2)?)?))),
        n::count => return Ok(Some(V::Int(l.count(at(args, 0)?)?))),
        n::sort => sort_v(l, kw)?,
        n::reverse => l.reverse(),
        n::clear => l.clear(),
        n::copy => return Ok(Some(V::List(l.copy()))),
        _ => return Ok(None),
    }
    Ok(Some(V::None))
}

// dict.update(), also for dict(...)
pub fn update_dict(d: &Dict<V, V>, args: &[V], kw: &[Kw]) -> R<()> {
    if let Some(v) = args.get(0) {
        match plain(v) {
            V::Dict(other) => if !other.same(d) {
                d.update(&other)?;
            },
            _ => {
                let has_keys = match v {
                    V::Inst(_) | V::Obj(_) | V::Module(_) => hasattr(v, n::keys)?,
                    _ => false,
                };
                if has_keys {
                    for key in collect(&call_method(n::keys, &[v.clone()], &[])?)? {
                        let x = getitem(v, &key)?;
                        d.set(key, x)?;
                    }
                } else {
                    let mut items = each(v)?;
                    let mut i = 0;
                    while let Some(x) = items.step()? {
                        let pair = match &x {
                            V::Tuple(_) | V::List(_) | V::Str(_) | V::Inst(_) => collect(&x)?,
                            _ => return Err(type_error(&format!("cannot convert dictionary update sequence element #{} to a sequence", i))),
                        };
                        if pair.len() != 2 {
                            return Err(value_error(&format!(
                                "dictionary update sequence element #{} has length {}; 2 is required", i, pair.len())));
                        }
                        d.set(pair[0].clone(), pair[1].clone())?;
                        i += 1;
                    }
                }
            }
        }
    }
    for (name, v) in kw.iter() {
        d.set(V::Str(name.clone()), v.clone())?;
    }
    Ok(())
}

fn dict_method(v: &V, d: &Dict<V, V>, name: u32, args: &[V], kw: &[Kw]) -> R<Option<V>> {
    let default = |i: usize| match args.get(i) {
        Some(v) => v.clone(),
        None => V::None,
    };
    if !kw.is_empty() && d.kind() == k::ORDERED_DICT && matches!(name, n::pop | n::setdefault) {
        let mut args = args.to_vec();
        for (i, own) in ["key", "default"].iter().enumerate() {
            if let Some(v) = keyword(kw, own) {
                if args.len() != i {
                    return Err(type_error(&format!("argument for {}() given by name ('{}') and position ({})", name_text(name).as_str(), own, i + 1)));
                }
                args.push(v);
            }
        }
        return dict_method(v, d, name, &args, &[]);
    }
    Ok(Some(match name {
        n::get => match d.find(at(args, 0)?)? {
            Some(v) => v,
            None => default(1),
        },
        n::keys => V::View(Rc::new(('k', d.clone()))),
        n::values => V::View(Rc::new(('v', d.clone()))),
        n::items => V::View(Rc::new(('i', d.clone()))),
        n::pop => match d.take(at(args, 0)?)? {
            Some(v) => v,
            None => match args.get(1) {
                Some(v) => v.clone(),
                None => return Err(no_key(&args[0])),
            },
        },
        n::setdefault => d.set_default(at(args, 0)?.clone(), default(1))?,
        n::update => {
            if args.len() > 1 {
                return Err(type_error(&format!("update expected at most 1 argument, got {}", args.len())));
            }
            update_dict(d, args, kw)?;
            V::None
        }
        n::popitem => {
            let last = match args.get(0) {
                Some(v) => truth(v)?,
                None => match keyword(kw, "last") {
                    Some(v) => truth(&v)?,
                    None => true,
                },
            };
            let (k, v) = d.popitem(last)?;
            pair(k, v)
        }
        n::clear => {
            d.clear();
            V::None
        }
        n::copy | n::__copy__ => match v {
            V::Inst(i) if d.kind() != k::DICT => {
                let class = V::Class(i.class());
                match d.factory() {
                    Some(f) => call(&class, &[f, v.clone()], &[])?,
                    None => {
                        let out = call(&class, &[], &[])?;
                        let keys = d.key_list();
                        for key in keys.iter() {
                            let x = getitem(v, key)?;
                            if d.len() as usize != keys.len() {
                                return Err(raise(k::RUNTIME_ERROR, "OrderedDict mutated during iteration"));
                            }
                            setitem(&out, key, &x)?;
                        }
                        out
                    }
                }
            }
            _ => V::Dict(d.copy()),
        },
        n::move_to_end => {
            let last = match args.get(1) {
                Some(v) => truth(v)?,
                None => match keyword(kw, "last") {
                    Some(v) => truth(&v)?,
                    None => true,
                },
            };
            d.move_to_end(at(args, 0)?, last)?;
            V::None
        }
        n::__missing__ => d.miss(at(args, 0)?)?,
        _ => return Ok(None),
    }))
}

pub fn as_set(v: &V) -> R<Set<V>> {
    match plain(v) {
        V::Set(s) | V::Frozen(s) => Ok(s),
        _ => to_set(each(v)?),
    }
}

fn set_method(me: &V, s: &Set<V>, name: u32, args: &[V]) -> R<Option<V>> {
    let like = |out: Set<V>| if let V::Frozen(_) = me { V::Frozen(out) } else { V::Set(out) };
    let frozen = |v: &V| match v {
        V::Set(inner) => V::Frozen(inner.clone()),
        V::Inst(_) => match plain(v) {
            V::Set(inner) if !has_special(v, n::__hash__) => V::Frozen(inner),
            _ => v.clone(),
        },
        _ => v.clone(),
    };
    match name {
        n::add => s.add(at(args, 0)?.clone())?,
        n::remove => s.remove(&frozen(at(args, 0)?))?,
        n::discard => {
            s.discard(&frozen(at(args, 0)?))?;
        }
        n::pop => return Ok(Some(s.pop()?)),
        n::clear => s.clear(),
        n::copy => return Ok(Some(if let V::Frozen(_) = me { me.clone() } else { V::Set(s.copy()?) })),
        n::update => for v in args.iter() {
            match plain(v) {
                V::Set(other) | V::Frozen(other) => s.update(&other)?,
                _ => {
                    let mut items = each(v)?;
                    while let Some(x) = items.step()? {
                        s.add(x)?;
                    }
                }
            }
        },
        n::union => {
            let out = s.copy()?;
            for v in args.iter() {
                out.update(&as_set(v)?)?;
            }
            return Ok(Some(like(out)));
        }
        n::intersection | n::intersection_update => {
            let mut out = s.copy()?;
            for v in args.iter() {
                out = out.intersection(&as_set(v)?)?;
            }
            if name == n::intersection {
                return Ok(Some(like(out)));
            }
            s.take_over(&out);
        }
        n::difference | n::difference_update => {
            let mut out = s.copy()?;
            for v in args.iter() {
                out = out.difference(&as_set(v)?)?;
            }
            if name == n::difference {
                return Ok(Some(like(out)));
            }
            s.take_over(&out);
        }
        n::symmetric_difference => return Ok(Some(like(s.symmetric_difference(&as_set(at(args, 0)?)?)?))),
        n::symmetric_difference_update => s.symmetric_update(&as_set(at(args, 0)?)?)?,
        n::issubset => return Ok(Some(V::Bool(s.is_subset(&as_set(at(args, 0)?)?)?))),
        n::issuperset => return Ok(Some(V::Bool(as_set(at(args, 0)?)?.is_subset(s)?))),
        n::isdisjoint => return Ok(Some(V::Bool(s.is_disjoint(&as_set(at(args, 0)?)?)?))),
        _ => return Ok(None),
    }
    Ok(Some(V::None))
}

// Attributes of builtin values that aren't methods
pub fn builtin_data(v: &V, name: u32) -> R<Option<V>> {
    Ok(match (v, name) {
        (V::Complex(c), n::real) => Some(V::Float(c.0)),
        (V::Complex(c), n::imag) => Some(V::Float(c.1)),
        (V::Int(_) | V::Bool(_) | V::Big(_), n::real | n::numerator) => Some(pos_v(v)?),
        (V::Int(_) | V::Bool(_) | V::Big(_), n::imag) => Some(V::Int(0)),
        (V::Int(_) | V::Bool(_) | V::Big(_), n::denominator) => Some(V::Int(1)),
        (V::Float(_), n::real) => Some(v.clone()),
        (V::Float(_), n::imag) => Some(V::Float(0.0)),
        (V::Range(r), n::start) => Some(V::Int(r.start)),
        (V::Range(r), n::stop) => Some(V::Int(r.stop)),
        (V::Range(r), n::step) => Some(V::Int(r.step)),
        (V::Slice(s), n::start) => Some(s.0.clone()),
        (V::Slice(s), n::stop) => Some(s.1.clone()),
        (V::Slice(s), n::step) => Some(s.2.clone()),
        (V::File(f), _) => f.data(name),
        (V::Iter(it), _) if is_generator(it.0.kind()) => gen_part(it, name_text(name).as_str()),
        (V::Dict(d), n::default_factory) => d.factory(),
        (V::Deque(d), n::maxlen) => Some(match d.most {
            Some(n) => V::Int(n as i64),
            None => V::None,
        }),
        _ => None,
    })
}
