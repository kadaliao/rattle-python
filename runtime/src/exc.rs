// Exceptions. Everything that can fail returns a Result, and `?` passes an exception on.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};

pub type R<T> = Result<T, Exc>;

enum Raised {
    // One that the runtime raises only becomes an object when the program looks at it.
    Fresh(u32, Option<V>),
    Object(V),
}

pub struct Exc(Rc<RefCell<Raised>>);

impl Clone for Exc {
    fn clone(&self) -> Exc {
        Exc(self.0.clone())
    }
}

// The builtin classes, with the base of each. A class's place here is its number.
pub const BUILTIN_CLASSES: [(&str, u32); 128] = [
    ("object", 0), ("type", 0), ("int", 0), ("bool", 2), ("float", 0), ("complex", 0), ("str", 0), ("bytes", 0),
    ("bytearray", 0), ("list", 0), ("tuple", 0), ("dict", 0), ("set", 0), ("frozenset", 0), ("range", 0), ("slice", 0),
    ("function", 0), ("method", 0), ("generator", 0), ("NoneType", 0), ("NotImplementedType", 0), ("ellipsis", 0),
    ("module", 0), ("property", 0), ("staticmethod", 0), ("classmethod", 0), ("super", 0), ("dict_keys", 0),
    ("dict_values", 0), ("dict_items", 0), ("BaseException", 0), ("Exception", 30), ("ArithmeticError", 31),
    ("AssertionError", 31), ("AttributeError", 31), ("BufferError", 31), ("EOFError", 31), ("FloatingPointError", 32),
    ("GeneratorExit", 30), ("ImportError", 31), ("ModuleNotFoundError", 39), ("LookupError", 31), ("IndexError", 41),
    ("KeyError", 41), ("KeyboardInterrupt", 30), ("MemoryError", 31), ("NameError", 31), ("UnboundLocalError", 46),
    ("OSError", 31), ("FileNotFoundError", 48), ("FileExistsError", 48), ("PermissionError", 48), ("IsADirectoryError", 48),
    ("NotADirectoryError", 48), ("TimeoutError", 48), ("OverflowError", 32), ("ReferenceError", 31), ("RuntimeError", 31),
    ("NotImplementedError", 57), ("RecursionError", 57), ("StopIteration", 31), ("StopAsyncIteration", 31),
    ("SyntaxError", 31), ("SystemError", 31), ("SystemExit", 30), ("TypeError", 31), ("ValueError", 31),
    ("UnicodeError", 66), ("UnicodeDecodeError", 67), ("UnicodeEncodeError", 67), ("ZeroDivisionError", 32),
    ("Warning", 31), ("DeprecationWarning", 71), ("UserWarning", 71), ("RuntimeWarning", 71), ("FutureWarning", 71),
    ("PendingDeprecationWarning", 71), ("ImportWarning", 71), ("ResourceWarning", 71), ("SyntaxWarning", 71),
    ("UnicodeWarning", 71), ("BytesWarning", 71), ("ConnectionError", 48), ("BrokenPipeError", 82),
    ("ChildProcessError", 48), ("InterruptedError", 48), ("ProcessLookupError", 48), ("BlockingIOError", 48),
    ("IndentationError", 62), ("UnicodeTranslateError", 67), ("BaseExceptionGroup", 30), ("ExceptionGroup", 31),
    ("iterator", 0), ("IOBase", 0), ("TextIOBase", 93), ("BufferedIOBase", 93), ("TextIOWrapper", 94), ("StringIO", 94),
    ("BytesIO", 95), ("BufferedReader", 95),
    ("deque", 0), ("defaultdict", 11), ("OrderedDict", 11), ("memoryview", 0),
    ("coroutine", 0), ("async_generator", 0), ("code", 0), ("builtin_function_or_method", 0),
    ("GenericAlias", 0), ("Union", 0), ("traceback", 0), ("frame", 0),
    ("ConnectionRefusedError", 82), ("ConnectionResetError", 82), ("ConnectionAbortedError", 82),
    ("EncodingWarning", 71),
    ("enumerate", 0), ("zip", 0), ("map", 0), ("filter", 0), ("reversed", 0),
    ("BufferedWriter", 95), ("BufferedRandom", 95), ("FileIO", 93), ("TabError", 88), ("PythonFinalizationError", 57),
    ("member_descriptor", 0), ("_IncompleteInputError", 62),
];

// The numbers of the classes that the runtime itself names.
#[allow(dead_code)]
pub mod k {
    pub const OBJECT: u32 = 0;
    pub const TYPE: u32 = 1;
    pub const INT: u32 = 2;
    pub const BOOL: u32 = 3;
    pub const FLOAT: u32 = 4;
    pub const COMPLEX: u32 = 5;
    pub const STR: u32 = 6;
    pub const BYTES: u32 = 7;
    pub const BYTEARRAY: u32 = 8;
    pub const LIST: u32 = 9;
    pub const TUPLE: u32 = 10;
    pub const DICT: u32 = 11;
    pub const SET: u32 = 12;
    pub const FROZENSET: u32 = 13;
    pub const RANGE: u32 = 14;
    pub const SLICE: u32 = 15;
    pub const FUNCTION: u32 = 16;
    pub const METHOD: u32 = 17;
    pub const GENERATOR: u32 = 18;
    pub const NONE: u32 = 19;
    pub const NOT_IMPLEMENTED: u32 = 20;
    pub const ELLIPSIS: u32 = 21;
    pub const MODULE: u32 = 22;
    pub const PROPERTY: u32 = 23;
    pub const STATICMETHOD: u32 = 24;
    pub const CLASSMETHOD: u32 = 25;
    pub const SUPER: u32 = 26;
    pub const DICT_KEYS: u32 = 27;
    pub const BASE_EXCEPTION: u32 = 30;
    pub const EXCEPTION: u32 = 31;
    pub const ARITHMETIC_ERROR: u32 = 32;
    pub const ASSERTION_ERROR: u32 = 33;
    pub const ATTRIBUTE_ERROR: u32 = 34;
    pub const EOF_ERROR: u32 = 36;
    pub const GENERATOR_EXIT: u32 = 38;
    pub const IMPORT_ERROR: u32 = 39;
    pub const MODULE_NOT_FOUND_ERROR: u32 = 40;
    pub const BUFFER_ERROR: u32 = 35;
    pub const LOOKUP_ERROR: u32 = 41;
    pub const INDEX_ERROR: u32 = 42;
    pub const KEY_ERROR: u32 = 43;
    pub const MEMORY_ERROR: u32 = 45;
    pub const NAME_ERROR: u32 = 46;
    pub const UNBOUND_LOCAL_ERROR: u32 = 47;
    pub const OS_ERROR: u32 = 48;
    pub const FILE_NOT_FOUND_ERROR: u32 = 49;
    pub const FILE_EXISTS_ERROR: u32 = 50;
    pub const PERMISSION_ERROR: u32 = 51;
    pub const IS_A_DIRECTORY_ERROR: u32 = 52;
    pub const NOT_A_DIRECTORY_ERROR: u32 = 53;
    pub const OVERFLOW_ERROR: u32 = 55;
    pub const RUNTIME_ERROR: u32 = 57;
    pub const NOT_IMPLEMENTED_ERROR: u32 = 58;
    pub const RECURSION_ERROR: u32 = 59;
    pub const STOP_ITERATION: u32 = 60;
    pub const STOP_ASYNC_ITERATION: u32 = 61;
    pub const SYNTAX_ERROR: u32 = 62;
    pub const INDENTATION_ERROR: u32 = 88;
    pub const SYSTEM_ERROR: u32 = 63;
    pub const SYSTEM_EXIT: u32 = 64;
    pub const TYPE_ERROR: u32 = 65;
    pub const VALUE_ERROR: u32 = 66;
    pub const UNICODE_DECODE_ERROR: u32 = 68;
    pub const UNICODE_ENCODE_ERROR: u32 = 69;
    pub const UNICODE_TRANSLATE_ERROR: u32 = 89;
    pub const MEMBER: u32 = 126;
    pub const BLOCKING_IO_ERROR: u32 = 87;
    pub const ZERO_DIVISION_ERROR: u32 = 70;
    pub const BASE_EXCEPTION_GROUP: u32 = 90;
    pub const ITERATOR: u32 = 92;
    pub const DEPRECATION_WARNING: u32 = 72;
    pub const IO_BASE: u32 = 93;
    pub const FILE: u32 = 96;
    pub const STRING_IO: u32 = 97;
    pub const BYTES_IO: u32 = 98;
    pub const BINARY_FILE: u32 = 99;
    pub const DEQUE: u32 = 100;
    pub const DEFAULTDICT: u32 = 101;
    pub const ORDERED_DICT: u32 = 102;
    pub const MEMORYVIEW: u32 = 103;
    pub const COROUTINE: u32 = 104;
    pub const ASYNC_GENERATOR: u32 = 105;
    pub const CODE: u32 = 106;
    pub const BUILTIN_FUNCTION: u32 = 107;
    pub const GENERIC_ALIAS: u32 = 108;
    pub const UNION: u32 = 109;
    pub const TRACEBACK: u32 = 110;
    pub const FRAME: u32 = 111;
    pub const ENUMERATE: u32 = 116;
    pub const ZIP: u32 = 117;
    pub const MAP: u32 = 118;
    pub const FILTER: u32 = 119;
    pub const REVERSED: u32 = 120;
    pub const BUFFERED_WRITER: u32 = 121;
    pub const BUFFERED_RANDOM: u32 = 122;
    pub const FILE_IO: u32 = 123;
    pub const INCOMPLETE_INPUT_ERROR: u32 = 127;
    pub const TIMEOUT_ERROR: u32 = 54;
    pub const BROKEN_PIPE_ERROR: u32 = 83;
    pub const CONNECTION_REFUSED_ERROR: u32 = 112;
    pub const CONNECTION_RESET_ERROR: u32 = 113;
    pub const CONNECTION_ABORTED_ERROR: u32 = 114;
}

// Whether a builtin class is, or comes from, another.
pub fn builtin_is(class: u32, other: u32) -> bool {
    let mut at = class;
    loop {
        if at == other {
            return true;
        }
        if at == 0 || at as usize >= BUILTIN_CLASSES.len() {
            return false;
        }
        at = BUILTIN_CLASSES[at as usize].1;
    }
}

#[cold]
#[inline(never)]
pub fn raise(class: u32, message: &str) -> Exc {
    let arg = if message.is_empty() { None } else { Some(V::Str(Str::new(message))) };
    made(Raised::Fresh(class, arg))
}

#[cold]
#[inline(never)]
pub fn raise_with(class: u32, arg: V) -> Exc {
    made(Raised::Fresh(class, Some(arg)))
}

#[cold]
#[inline(never)]
pub fn type_error(message: &str) -> Exc {
    raise(k::TYPE_ERROR, message)
}

#[cold]
#[inline(never)]
pub fn value_error(message: &str) -> Exc {
    raise(k::VALUE_ERROR, message)
}

#[cold]
#[inline(never)]
pub fn too_big() -> Exc {
    raise(k::OVERFLOW_ERROR, "integer overflow: an int of the compiled program needs more than 64 bits (compile it with --big-ints)")
}

#[cold]
#[inline(never)]
pub fn zero_division(message: &str) -> Exc {
    raise(k::ZERO_DIVISION_ERROR, message)
}

// `raise v`: a class is called first.
pub fn raise_value(v: &V) -> Exc {
    let v = match v {
        V::Class(_) => match call(v, &[], &[]) {
            Ok(v) => v,
            Err(e) => return e,
        },
        _ => v.clone(),
    };
    if !is_exception(&v) {
        return type_error("exceptions must derive from BaseException");
    }
    made(Raised::Object(v))
}

thread_local! {
    static TRACE: Cell<Option<&'static V>> = const { Cell::new(None) };
}

// The traceback of all exceptions: a program doesn't keep track of its calls, so this says nothing.
pub fn traceback() -> V {
    if let Some(v) = TRACE.with(|slot| slot.get()) {
        return v.clone();
    }
    let new = |class: u32, attrs: Vec<(&str, V)>| {
        let i = Instance::new(&builtin_class(class), V::None);
        for (name, v) in attrs {
            i.set(intern(name), v);
        }
        V::Inst(i)
    };
    let code = new(k::CODE, vec![
        ("co_name", V::Str(Str::new("<module>"))), ("co_qualname", V::Str(Str::new("<module>"))), ("co_filename", V::Str(Str::new("<unknown>"))),
        ("co_firstlineno", V::Int(1)), ("co_flags", V::Int(0)),
    ]);
    let frame = new(k::FRAME, vec![
        ("f_code", code), ("f_globals", V::Dict(Dict::new())), ("f_locals", V::Dict(Dict::new())), ("f_builtins", V::Dict(Dict::new())),
        ("f_lineno", V::Int(1)), ("f_lasti", V::Int(0)), ("f_back", V::None),
    ]);
    let trace = new(k::TRACEBACK, vec![
        ("tb_frame", frame), ("tb_lineno", V::Int(1)), ("tb_lasti", V::Int(0)), ("tb_next", V::None),
    ]);
    let kept: &'static V = Box::leak(Box::new(trace));
    TRACE.with(|slot| slot.set(Some(kept)));
    kept.clone()
}

// The exceptions that handlers are at work on, the newest last, in programs that ask for them
thread_local! {
    static HANDLED: Cell<Option<&'static RefCell<Vec<Exc>>>> = const { Cell::new(None) };
}

fn handled() -> &'static RefCell<Vec<Exc>> {
    HANDLED.with(|slot| match slot.get() {
        Some(all) => all,
        None => {
            let all: &'static RefCell<Vec<Exc>> = Box::leak(Box::new(RefCell::new(Vec::new())));
            slot.set(Some(all));
            all
        }
    })
}

pub struct Handling(Exc);

// The exception is the one at hand until the result goes away.
pub fn handling(e: &Exc) -> Handling {
    handled().borrow_mut().push(e.clone());
    Handling(e.clone())
}

impl Drop for Handling {
    fn drop(&mut self) {
        let mut all = handled().borrow_mut();
        let mut i = all.len();
        while i > 0 {
            i -= 1;
            if Rc::ptr_eq(&all[i].0, &self.0.0) {
                all.remove(i);
                return;
            }
        }
    }
}

// How many exceptions handlers are at work on, or None in a program that doesn't ask
#[inline]
pub fn handled_count() -> Option<usize> {
    match HANDLED.with(|slot| slot.get()) {
        Some(all) => Some(all.borrow().len()),
        None => None,
    }
}

// A generator that stops takes those that it handles with it, and brings them back when it goes on.
pub fn put_handled_away(count: usize) -> Vec<Exc> {
    let mut out = Vec::new();
    let mut all = handled().borrow_mut();
    while all.len() > count {
        if let Some(e) = all.pop() {
            out.push(e);
        }
    }
    out
}

pub fn bring_handled_back(mut away: Vec<Exc>) {
    let mut all = handled().borrow_mut();
    while let Some(e) = away.pop() {
        all.push(e);
    }
}

// sys.exception()
pub fn current_exception() -> V {
    let last = match handled().borrow().last() {
        Some(e) => e.clone(),
        None => return V::None,
    };
    last.value()
}

pub fn raise_from(v: &V, cause: &V) -> Exc {
    let e = raise_value(v);
    let cause = match cause {
        V::Class(_) => match call(cause, &[], &[]) {
            Ok(v) => v,
            Err(e) => return e,
        },
        _ => cause.clone(),
    };
    if let V::Inst(i) = e.value() {
        i.set(n::__cause__, cause);
        i.set(n::__suppress_context__, V::Bool(true));
    }
    e
}

pub fn is_exception(v: &V) -> bool {
    match v {
        V::Inst(i) => i.class().is_builtin(k::BASE_EXCEPTION),
        _ => false,
    }
}

thread_local! {
    // The statement that runs, and the one where the last exception came up, in programs compiled with --trace
    static AT: Cell<&'static str> = const { Cell::new("") };
    static RAISED_AT: Cell<&'static str> = const { Cell::new("") };
}

pub fn at_line(place: &'static str) {
    AT.with(|at| at.set(place));
}

fn made(raised: Raised) -> Exc {
    let place = AT.with(|at| at.get());
    if !place.is_empty() {
        RAISED_AT.with(|at| at.set(place));
    }
    if let Raised::Object(V::Inst(i)) = &raised {
        i.mark_raised();
    }
    let out = Exc(Rc::new(RefCell::new(raised)));
    let last = HANDLED.with(|slot| match slot.get() {
        Some(all) => all.borrow().last().map(|e| e.clone()),
        None => None,
    });
    if let Some(before) = last {
        // It comes up while another one is handled.
        let before = before.value();
        if let (V::Inst(new), V::Inst(old)) = (&out.value(), &before) {
            if !Rc::ptr_eq(new, old) && new.get(n::__context__).is_none() {
                // The old one may have come up while this one was handled, and the chain must not go round.
                let mut at = old.clone();
                let mut steps = 0;
                while let Some(V::Inst(next)) = at.get(n::__context__) {
                    steps += 1;
                    if steps > 100_000 {
                        break;
                    }
                    if Rc::ptr_eq(&next, new) {
                        drop(at.take(n::__context__));
                        break;
                    }
                    if Rc::ptr_eq(&next, old) {
                        break;
                    }
                    at = next;
                }
                new.set(n::__context__, before.clone());
            }
        }
    }
    out
}

impl Exc {
    // The exception as an object.
    pub fn value(&self) -> V {
        let made = match &*self.0.borrow() {
            Raised::Object(v) => return v.clone(),
            Raised::Fresh(class, arg) => {
                let args: Vec<V> = arg.iter().map(|v| v.clone()).collect();
                let made = new_exception(&builtin_class(*class), &args);
                if let V::Inst(i) = &made {
                    i.mark_raised();
                    if let [V::Str(message)] = &args[..] {
                        name_exception(i, *class, message.as_str());
                    }
                }
                made
            }
        };
        *self.0.borrow_mut() = Raised::Object(made.clone());
        made
    }

    pub fn is(&self, class: u32) -> bool {
        match &*self.0.borrow() {
            Raised::Fresh(c, _) => builtin_is(*c, class),
            Raised::Object(V::Inst(i)) => i.class().is_builtin(class),
            Raised::Object(_) => false,
        }
    }

    // Whether `except class` catches it. The class may be a tuple of classes.
    pub fn matches(&self, class: &V) -> R<bool> {
        match class {
            V::Class(c) => {
                if c.id() < BUILTIN_CLASSES.len() as u32 {
                    return Ok(self.is(c.id()));
                }
                match &*self.0.borrow() {
                    Raised::Object(V::Inst(i)) => Ok(i.class().is_a(c)),
                    _ => Ok(false),
                }
            }
            V::Tuple(items) => {
                for c in items.iter() {
                    if self.matches(c)? {
                        return Ok(true);
                    }
                }
                Ok(false)
            }
            _ => Err(type_error("catching classes that do not inherit from BaseException is not allowed")),
        }
    }

    // The last line of a traceback.
    pub fn describe(&self) -> String {
        let v = self.value();
        let class = class_of(&v);
        let mut name = class.name().as_str().to_string();
        if class.id() >= BUILTIN_CLASSES.len() as u32 {
            let module = class.module();
            if !module.is("__main__") && !module.is("") {
                name = format!("{}.{}", module.as_str(), name);
            }
        }
        let mut out = match str_of(&v) {
            Ok(s) if s.is_empty() => name,
            Ok(s) => format!("{}: {}", name, s.as_str()),
            Err(_) => format!("{}: <exception str() failed>", name),
        };
        if let V::Inst(i) = &v {
            if let Some(notes) = i.get(n::__notes__) {
                if let Ok(items) = collect(&notes) {
                    for x in items.iter() {
                        if let Ok(s) = str_of(x) {
                            out.push('\n');
                            out.push_str(s.as_str());
                        }
                    }
                }
            }
        }
        out
    }

    // The exit code of a program that this ends: SystemExit carries its own.
    pub fn finish(&self) -> i32 {
        flush_output();
        if !self.is(k::SYSTEM_EXIT) {
            eprintln!("Traceback (most recent call last):");
            let place = RAISED_AT.with(|at| at.get());
            if !place.is_empty() {
                eprintln!("  {}", place);
            }
            eprintln!("{}", self.describe());
            return 1;
        }
        let code = match self.value() {
            V::Inst(i) => match i.get(n::args) {
                Some(V::Tuple(args)) => match args.get(0) {
                    Some(v) => v.clone(),
                    None => V::None,
                },
                _ => V::None,
            },
            _ => V::None,
        };
        match code {
            V::None => 0,
            V::Int(i) => (i & 255) as i32,
            V::Bool(b) => b as i32,
            other => {
                if let Ok(s) = str_of(&other) {
                    eprintln!("{}", s.as_str());
                }
                1
            }
        }
    }
}

// The address that the stack must not grow past. Only one thread runs the program.
static STACK_END: AtomicUsize = AtomicUsize::new(0);

// Notes where the stack is, and how much of it the program's calls may take.
pub fn limit_stack(bytes: usize) {
    let here = 0u8;
    STACK_END.store(address(&here).saturating_sub(bytes), Ordering::Relaxed);
}

// Whether calls are nested so deeply that no more may follow
#[inline]
pub fn is_deep() -> bool {
    let here = 0u8;
    address(&here) < STACK_END.load(Ordering::Relaxed)
}

#[cold]
#[inline(never)]
pub fn too_deep() -> Exc {
    raise(k::RECURSION_ERROR, "maximum recursion depth exceeded")
}

// The exception that `raise` without a value raises again.
pub fn no_exception() -> Exc {
    // A function that a handler calls raises the exception that the handler is at.
    if handled_count().is_some() {
        if let Some(e) = handled().borrow().last() {
            return e.clone();
        }
    }
    raise(k::RUNTIME_ERROR, "No active exception to reraise")
}

pub fn assertion(message: Option<V>) -> Exc {
    match message {
        Some(v) => raise_with(k::ASSERTION_ERROR, v),
        None => raise(k::ASSERTION_ERROR, ""),
    }
}

// A local variable that may not have a value yet
#[inline]
pub fn bound<'a, T>(v: &'a Option<T>, name: &str) -> R<&'a T> {
    match v {
        Some(v) => Ok(v),
        None => Err(unbound(name)),
    }
}

#[cold]
#[inline(never)]
pub fn unbound(name: &str) -> Exc {
    raise(k::UNBOUND_LOCAL_ERROR, &format!("cannot access local variable '{}' where it is not associated with a value", name))
}

#[cold]
#[inline(never)]
pub fn undefined(name: &str) -> Exc {
    // A name that is read from another module comes with that one's.
    if let Some((module, name)) = name.split_once('\0') {
        return raise(k::ATTRIBUTE_ERROR, &format!("module '{}' has no attribute '{}'", module, name));
    }
    if let Some((module, name)) = name.split_once('\u{1}') {
        return raise(k::IMPORT_ERROR, &format!("cannot import name '{}' from '{}' (unknown location)", name, module));
    }
    raise(k::NAME_ERROR, &format!("name '{}' is not defined", name))
}

thread_local! {
    // What shows a warning, once the program looks at warnings
    static WARN: Cell<Option<&'static V>> = const { Cell::new(None) };
}

pub fn hook_warnings(f: &V) {
    let kept: &'static V = Box::leak(Box::new(f.clone()));
    WARN.with(|w| w.set(Some(kept)));
}

// Warns that a use of the builtins is deprecated.
#[cold]
#[inline(never)]
pub fn deprecated(text: &str) -> R<()> {
    match WARN.with(|w| w.get()) {
        Some(f) => {
            call(f, &[V::Str(Str::new(text)), V::Class(builtin_class(k::DEPRECATION_WARNING))], &[])?;
            Ok(())
        }
        None => Ok(()),
    }
}

#[cold]
#[inline(never)]
pub fn no_attribute(class: &str, name: &str) -> Exc {
    raise(k::ATTRIBUTE_ERROR, &format!("'{}' object has no attribute '{}'", class, name))
}

// `value.name`, or `value.name()`, where the value may be None
#[inline]
pub fn some<'a, T>(v: &'a Option<T>, name: &str) -> R<&'a T> {
    match v {
        Some(v) => Ok(v),
        None => Err(no_attribute("NoneType", name)),
    }
}

// An operand that may be None
#[inline]
pub fn operand<'a, T>(v: &'a Option<T>, what: &str) -> R<&'a T> {
    match v {
        Some(v) => Ok(v),
        None => Err(bad_none(what)),
    }
}

// What `<` and the like compare, which None can't be
#[inline]
pub fn known_order<'a, T>(v: &'a Option<T>, op: &str, a: &str, b: &str) -> R<&'a T> {
    match v {
        Some(v) => Ok(v),
        None => Err(no_order(op, a, b)),
    }
}

pub fn known_index(v: &Option<i64>) -> R<i64> {
    match v {
        Some(i) => Ok(*i),
        None => Err(type_error("'NoneType' object cannot be interpreted as an integer")),
    }
}

#[cold]
#[inline(never)]
fn bad_none(what: &str) -> Exc {
    type_error(&format!("unsupported operand for {}: 'NoneType'", what))
}
