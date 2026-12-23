// What the module `decimal` consists of: the classes, contexts and exceptions around the numbers.

use crate::coef::*;
use crate::*;
use std::cell::{Cell, RefCell};
use std::cmp::Ordering;
use std::rc::Rc;

// A context, which its flags and traps also are a part of
#[derive(Clone)]
pub struct Ctx(Rc<Settings>);

pub struct Settings {
    par: Cell<Par>,
    capitals: Cell<bool>,
    flags: Cell<u32>,
    traps: Cell<u32>,
}

// The flags of a context, or its traps
struct Signals {
    of: Ctx,
    traps: bool,
}

struct State {
    decimal: Class,
    context: Class,
    signals: Class,
    tuple: Class,
    // Those of SIGNALS, and then those of CONDITIONS
    errors: Vec<Class>,
    // For each name the number of the method plus one
    decimal_names: Vec<u8>,
    context_names: Vec<u8>,
    // DefaultContext, BasicContext and ExtendedContext
    templates: Vec<Ctx>,
    now: RefCell<(Ctx, V)>,
    last: RefCell<Last>,
}

// The last results, so that the memory of those that are gone serves again
struct Last {
    results: [Rc<Dec>; LAST],
    at: usize,
}

const LAST: usize = 16;

thread_local! {
    static STATE: Cell<Option<&'static State>> = const { Cell::new(None) };
}

// In the order in which a trap is looked for
const SIGNALS: [(&str, u32); 9] = [
    ("InvalidOperation", ANY_INVALID), ("FloatOperation", FLOAT_USED), ("DivisionByZero", DIVIDED_BY_ZERO),
    ("Overflow", OVERFLOWED), ("Underflow", UNDERFLOWED), ("Subnormal", SUBNORMAL), ("Inexact", INEXACT),
    ("Rounded", ROUNDED), ("Clamped", CLAMPED),
];

const CONDITIONS: [(&str, u32); 4] = [
    ("ConversionSyntax", BAD_SYNTAX), ("DivisionImpossible", DIVISION_IMPOSSIBLE), ("DivisionUndefined", DIVISION_UNDEFINED),
    ("InvalidContext", INVALID_CONTEXT),
];

// The zeros of the scripts that have digits of their own
const DIGIT_ZEROS: [u32; 76] = [
    0x660, 0x6f0, 0x7c0, 0x966, 0x9e6, 0xa66, 0xae6, 0xb66, 0xbe6, 0xc66, 0xce6, 0xd66, 0xde6, 0xe50, 0xed0, 0xf20, 0x1040,
    0x1090, 0x17e0, 0x1810, 0x1946, 0x19d0, 0x1a80, 0x1a90, 0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0,
    0xa9f0, 0xaa50, 0xabf0, 0xff10, 0x104a0, 0x10d30, 0x10d40, 0x11066, 0x110f0, 0x11136, 0x111d0, 0x112f0, 0x11450, 0x114d0,
    0x11650, 0x116c0, 0x116d0, 0x116da, 0x11730, 0x118e0, 0x11950, 0x11bf0, 0x11c50, 0x11d50, 0x11da0, 0x11de0, 0x11f50,
    0x16130, 0x16a60, 0x16ac0, 0x16b50, 0x16d70, 0x1ccf0, 0x1d7ce, 0x1d7d8, 0x1d7e2, 0x1d7ec, 0x1d7f6, 0x1e140, 0x1e2f0,
    0x1e4f0, 0x1e5f1, 0x1e950, 0x1fbf0,
];

const DEFAULT: Par = Par { prec: 28, emin: -999_999, emax: 999_999, round: R_HALF_EVEN, clamp: false };
const USUAL_TRAPS: u32 = ANY_INVALID | DIVIDED_BY_ZERO | OVERFLOWED;

#[inline]
fn state() -> &'static State {
    match STATE.with(|s| s.get()) {
        Some(state) => state,
        None => start(),
    }
}

#[inline(never)]
fn start() -> &'static State {
    let state: &'static State = Box::leak(Box::new(make_state()));
    STATE.with(|s| s.set(Some(state)));
    state
}

pub(crate) fn new_class(name: &str, module: &str, bases: Vec<Class>) -> Class {
    let attrs = Names::of(vec![(n::__module__, V::Str(Str::new(module)))]);
    match build_class(&Str::new(name), bases, attrs, None) {
        Ok(class) => class,
        Err(_) => builtin_class(k::OBJECT),
    }
}

fn make_state() -> State {
    let decimal = new_class("Decimal", "decimal", Vec::new());
    let context = new_class("Context", "decimal", Vec::new());
    let signals = new_class("SignalDict", "abc", Vec::new());
    let shape = new_class("DecimalTuple", "decimal", vec![builtin_class(k::TUPLE)]);
    let mut decimal_names = Vec::new();
    let mut context_names = Vec::new();
    install(&decimal, &METHODS, &mut decimal_names, call_decimal);
    install(&context, &METHODS[..SHARED], &mut context_names, call_context);
    install(&context, &CONTEXT_METHODS, &mut context_names, call_context);
    install(&signals, &SIGNAL_METHODS, &mut Vec::new(), call_own);
    install(&shape, &TUPLE_METHODS, &mut Vec::new(), call_own);
    decimal.set_make(Rc::new(|args: &[V], kw: &[Kw]| new_decimal(args, kw)));
    context.set_make(Rc::new(|args: &[V], kw: &[Kw]| Ok(V::Obj(Rc::new(new_context(args, kw)?)))));
    let getter = |f: fn(&V) -> R<V>| property(&native("get", Rc::new(move |args: &[V], _kw: &[Kw]| f(&args[0]))), &V::None, &V::None);
    decimal.set(n::real, getter(|v| Ok(plain(v))));
    decimal.set(n::imag, getter(|_| Ok(give(Dec::of_int(0)))));
    decimal.set(n::__new__, V::Static(Rc::new(whole_function("__new__", |c| subclass_new(c)))));
    decimal.set(intern("from_float"), V::ClassMethod(Rc::new(whole_function("from_float", |c| from_number(c)))));
    decimal.set(intern("from_number"), V::ClassMethod(Rc::new(whole_function("from_number", |c| from_number(c)))));
    context.set(n::__new__, V::Static(Rc::new(whole_function("__new__", |c| {
        let made = V::Obj(Rc::new(new_context(&c.all[1..], c.kw)?));
        Ok(match &c.all[0] {
            V::Class(class) if !class.same(&state().context) => V::Inst(Instance::new(class, made)),
            _ => made,
        })
    }))));
    for name in SETTINGS {
        let set = native(name, Rc::new(move |args: &[V], _kw: &[Kw]| {
            set_setting(&context_of(&args[0])?, name, &args[1])?;
            Ok(V::None)
        }));
        let del = native(name, Rc::new(|_args: &[V], _kw: &[Kw]| {
            Err(raise(k::ATTRIBUTE_ERROR, "context attributes cannot be deleted"))
        }));
        let get = native(name, Rc::new(move |args: &[V], _kw: &[Kw]| get_setting(&context_of(&args[0])?, name)));
        context.set(intern(name), property(&get, &set, &del));
    }
    for (i, name) in ["sign", "digits", "exponent"].iter().enumerate() {
        let get = native(name, Rc::new(move |args: &[V], _kw: &[Kw]| getitem(&plain(&args[0]), &V::Int(i as i64))));
        shape.set(intern(name), property(&get, &V::None, &V::None));
    }
    shape.set(intern("_fields"), tuple(vec![V::Str(Str::new("sign")), V::Str(Str::new("digits")), V::Str(Str::new("exponent"))]));
    shape.set(n::__new__, V::Static(Rc::new(whole_function("__new__", |c| {
        check(c, &["sign", "digits", "exponent"], 3)?;
        let part = |i, name| c.arg(i, name).map(|v| v.clone()).unwrap_or(V::None);
        Ok(match &c.all[0] {
            V::Class(class) => V::Inst(Instance::new(class, tuple(vec![part(1, "sign"), part(2, "digits"), part(3, "exponent")]))),
            _ => V::None,
        })
    }))));
    let base = new_class("DecimalException", "decimal", vec![builtin_class(k::ARITHMETIC_ERROR)]);
    let simple = |name: &str| new_class(name, "decimal", vec![base.clone()]);
    let more = |name: &str, bases: Vec<Class>| new_class(name, "decimal", bases);
    let (invalid, inexact, rounded, subnormal) = (simple("InvalidOperation"), simple("Inexact"), simple("Rounded"), simple("Subnormal"));
    let errors = vec![
        invalid.clone(),
        more("FloatOperation", vec![base.clone(), builtin_class(k::TYPE_ERROR)]),
        more("DivisionByZero", vec![base.clone(), builtin_class(k::ZERO_DIVISION_ERROR)]),
        more("Overflow", vec![inexact.clone(), rounded.clone()]),
        more("Underflow", vec![inexact.clone(), rounded.clone(), subnormal.clone()]),
        subnormal,
        inexact,
        rounded,
        simple("Clamped"),
        more("ConversionSyntax", vec![invalid.clone()]),
        more("DivisionImpossible", vec![invalid.clone()]),
        more("DivisionUndefined", vec![invalid.clone(), builtin_class(k::ZERO_DIVISION_ERROR)]),
        more("InvalidContext", vec![invalid.clone()]),
        base,
    ];
    let basic = Par { prec: 9, round: R_HALF_UP, ..DEFAULT };
    let templates = vec![
        new_settings(DEFAULT, USUAL_TRAPS),
        new_settings(basic, USUAL_TRAPS | CLAMPED | UNDERFLOWED),
        new_settings(Par { prec: 9, ..DEFAULT }, 0),
    ];
    let first = new_settings(DEFAULT, USUAL_TRAPS);
    let now = RefCell::new((first.clone(), V::Obj(Rc::new(first))));
    let last = RefCell::new(Last { results: std::array::from_fn(|_| Rc::new(Dec::of_int(0))), at: 0 });
    State { decimal, context, signals, tuple: shape, errors, decimal_names, context_names, templates, now, last }
}

fn new_settings(par: Par, traps: u32) -> Ctx {
    Ctx(Rc::new(Settings { par: Cell::new(par), capitals: Cell::new(true), flags: Cell::new(0), traps: Cell::new(traps) }))
}

// Methods

// A call of a method: its name, and the arguments after the object itself
pub(crate) struct Call<'a> {
    pub name: &'static str,
    pub all: &'a [V],
    pub kw: &'a [Kw],
}

impl Call<'_> {
    pub(crate) fn arg(&self, i: usize, name: &str) -> Option<&V> {
        if i < self.all.len() {
            return Some(&self.all[i]);
        }
        match self.kw.iter().find(|x| x.0.is(name)) {
            Some(x) => Some(&x.1),
            None => None,
        }
    }

    // One that isn't None
    pub(crate) fn given(&self, i: usize, name: &str) -> Option<&V> {
        match self.arg(i, name) {
            Some(V::None) => None,
            other => other,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Do {
    One(fn(&Dec, &Par, &mut u32) -> Dec),
    Two(fn(&Dec, &Dec, &Par, &mut u32) -> Dec),
    Test(fn(&Dec, &Par) -> bool),
    Own(fn(&Call) -> R<V>),
}

pub(crate) type Caller = fn(Do, &Call) -> R<V>;

static METHOD: Sig = Sig { name: "method", params: &[("self", '/', false), ("args", '*', false), ("kw", '2', false)], plain: -1, file: "", line: 0, flags: 0 };

// A function that sees its arguments as they come, and that classes of the program take as a method.
pub(crate) fn plain_function(name: &str, code: Rc<dyn Fn(&[V], &[Kw]) -> R<V>>) -> V {
    function(&METHOD, Vec::new(), vec![(n::__name__, V::Str(Str::new(name)))], Rc::new(move |args: &[&V]| {
        let mut all = vec![args[0].clone()];
        all.extend(collect(args[1])?);
        let mut kw = Vec::new();
        if let V::Dict(d) = args[2] {
            for (name, v) in d.pairs() {
                if let V::Str(name) = name {
                    kw.push((name, v));
                }
            }
        }
        code(&all, &kw)
    }))
}

pub(crate) fn whole_function(name: &'static str, code: fn(&Call) -> R<V>) -> V {
    plain_function(name, Rc::new(move |all: &[V], kw: &[Kw]| code(&Call { name, all, kw })))
}

pub(crate) fn install(class: &Class, methods: &'static [(&'static str, Do)], names: &mut Vec<u8>, run: Caller) {
    let from = names.iter().filter(|x| **x > 0).count();
    for (i, (name, what)) in methods.iter().enumerate() {
        let (name, what) = (*name, *what);
        let id = intern(name);
        class.set(id, plain_function(name, Rc::new(move |all: &[V], kw: &[Kw]| run(what, &Call { name, all, kw }))));
        if names.len() <= id as usize {
            names.resize(id as usize + 1, 0);
        }
        names[id as usize] = (from + i + 1) as u8;
    }
}

#[inline]
pub(crate) fn method_at(names: &Vec<u8>, name: u32) -> Option<usize> {
    match names.get(name as usize) {
        Some(0) | None => None,
        Some(i) => Some(*i as usize - 1),
    }
}

// Whether the arguments fit the parameters, of which some first ones are necessary.
#[inline]
pub(crate) fn check(c: &Call, params: &[&str], least: usize) -> R<()> {
    if c.kw.is_empty() && c.all.len() > least && c.all.len() <= params.len() + 1 {
        return Ok(());
    }
    check_slow(c, params, least)
}

#[inline(never)]
fn check_slow(c: &Call, params: &[&str], least: usize) -> R<()> {
    let placed = c.all.len() - 1;
    let given = placed + c.kw.len();
    if params.is_empty() && given > 0 {
        return Err(type_error(&format!("{}.{}() takes no arguments ({} given)", class_of(&c.all[0]).name().as_str(), c.name, given)));
    }
    if given > params.len() {
        return Err(type_error(&format!(
            "{}() takes at most {} argument{} ({} given)", c.name, params.len(), if params.len() == 1 { "" } else { "s" }, given)));
    }
    for (name, _) in c.kw.iter() {
        match params.iter().position(|p| name.is(p)) {
            None => return Err(type_error(&format!("{}() got an unexpected keyword argument '{}'", c.name, name.as_str()))),
            Some(i) if i < placed => {
                return Err(type_error(&format!("argument for {}() given by name ('{}') and position ({})", c.name, name.as_str(), i + 1)));
            }
            _ => {}
        }
    }
    let mut i = placed;
    while i < least {
        if c.arg(i + 1, params[i]).is_none() {
            return Err(type_error(&format!("{}() missing required argument '{}' (pos {})", c.name, params[i], i + 1)));
        }
        i += 1;
    }
    Ok(())
}

fn missing_argument() -> Exc {
    type_error("an argument is missing")
}

// Makes an object of a number, in the place of one of the last results if nothing uses that any more.
#[inline]
fn give(d: Dec) -> V {
    if let Coef::Large(_) = d.coef {
        return V::Obj(Rc::new(d));
    }
    let mut last = state().last.borrow_mut();
    let last = &mut *last;
    last.at = (last.at + 1) % LAST;
    let place = &mut last.results[last.at];
    match Rc::get_mut(place) {
        Some(old) => *old = d,
        None => *place = Rc::new(d),
    }
    V::Obj(place.clone())
}

#[inline]
fn done(c: &Ctx, d: Dec, st: u32) -> R<V> {
    if st != 0 {
        c.note(st)?;
    }
    Ok(give(d))
}

// The context that an argument says, or else the current one
#[inline]
fn context_at(c: &Call, i: usize) -> R<Ctx> {
    match c.given(i, "context") {
        None => Ok(current()),
        Some(v) => context_of(v),
    }
}

fn context_of(v: &V) -> R<Ctx> {
    if let V::Obj(o) = plain(v) {
        if let Some(c) = o.context() {
            return Ok(c.clone());
        }
    }
    Err(type_error("optional argument must be a context"))
}

#[inline]
fn current() -> Ctx {
    state().now.borrow().0.clone()
}

#[inline]
fn decimal_in(v: &V) -> Option<&Dec> {
    match v {
        V::Obj(o) => o.decimal(),
        _ => None,
    }
}

// A number that is an operand, if it can be one
fn number(v: &V) -> Option<Dec> {
    match v {
        V::Obj(o) => match o.decimal() {
            Some(d) => Some(d.clone()),
            None => None,
        },
        V::Int(i) => Some(Dec::of_int(*i)),
        V::Bool(b) => Some(Dec::of_int(*b as i64)),
        V::Big(b) => Some(dec_of_big(b)),
        V::Inst(i) => match i.base() {
            V::Inst(_) | V::None => None,
            base => number(&base),
        },
        _ => None,
    }
}

fn operand(v: Option<&V>) -> R<Dec> {
    let v = match v {
        Some(v) => v,
        None => return Err(missing_argument()),
    };
    match number(v) {
        Some(d) => Ok(d),
        None => Err(type_error(&format!("conversion from {} to Decimal is not supported", type_name(v)))),
    }
}

fn call_decimal(what: Do, c: &Call) -> R<V> {
    let own;
    let d = match decimal_in(&c.all[0]) {
        Some(d) => d,
        None => {
            own = operand(c.all.get(0))?;
            &own
        }
    };
    let mut st = 0;
    match what {
        Do::Own(f) => f(c),
        Do::One(f) => {
            check(c, &["context"], 0)?;
            let ctx = context_at(c, 1)?;
            let out = f(d, &ctx.par(), &mut st);
            done(&ctx, out, st)
        }
        Do::Two(f) => {
            check(c, &["other", "context"], 1)?;
            let ctx = context_at(c, 2)?;
            let out = f(d, &operand(c.arg(1, "other"))?, &ctx.par(), &mut st);
            done(&ctx, out, st)
        }
        Do::Test(f) => {
            check(c, &["context"], 0)?;
            Ok(V::Bool(f(d, &context_at(c, 1)?.par())))
        }
    }
}

// The same as a method of a context, which gets the numbers as arguments
fn call_context(what: Do, c: &Call) -> R<V> {
    let ctx = match c.all.get(0) {
        Some(v) => context_of(v)?,
        None => return Err(missing_argument()),
    };
    let mut st = 0;
    match what {
        Do::Own(f) => f(c),
        Do::One(f) => {
            check(c, &["a"], 1)?;
            let out = f(&operand(c.arg(1, "a"))?, &ctx.par(), &mut st);
            done(&ctx, out, st)
        }
        Do::Two(f) => {
            check(c, &["a", "b"], 2)?;
            let (a, b) = (operand(c.arg(1, "a"))?, operand(c.arg(2, "b"))?);
            let out = f(&a, &b, &ctx.par(), &mut st);
            done(&ctx, out, st)
        }
        Do::Test(f) => {
            check(c, &["a"], 1)?;
            Ok(V::Bool(f(&operand(c.arg(1, "a"))?, &ctx.par())))
        }
    }
}

pub(crate) fn call_own(what: Do, c: &Call) -> R<V> {
    match what {
        Do::Own(f) => f(c),
        _ => Ok(V::NotImplemented),
    }
}

fn is_context(v: &V) -> bool {
    matches!(plain(v), V::Obj(o) if o.context().is_some())
}

// For methods that decimals and contexts share: the context, and where the first number is
fn shared(c: &Call, params: &[&str], least: usize) -> R<(Ctx, usize)> {
    if is_context(&c.all[0]) {
        let mut own = vec!["a"];
        own.extend_from_slice(&params[..params.len() - 1]);
        check(c, &own, least + 1)?;
        return Ok((context_of(&c.all[0])?, 1));
    }
    check(c, params, least)?;
    Ok((context_at(c, params.len())?, 0))
}

// How many of METHODS a context has too
const SHARED: usize = 51;

const METHODS: [(&str, Do); 92] = [
    ("exp", Do::One(dec_exp)),
    ("ln", Do::One(dec_ln)),
    ("log10", Do::One(dec_log10)),
    ("logb", Do::One(dec_logb)),
    ("logical_invert", Do::One(|a, p, st| dec_logical(a, a, '~', p, st))),
    ("next_minus", Do::One(|a, p, st| dec_step(a, false, p, st))),
    ("next_plus", Do::One(|a, p, st| dec_step(a, true, p, st))),
    ("normalize", Do::One(dec_reduce)),
    ("sqrt", Do::One(dec_sqrt)),
    ("canonical", Do::One(|a, _, _| a.clone())),
    ("copy_abs", Do::One(|a, _, _| a.magnitude())),
    ("copy_negate", Do::One(|a, _, _| a.negated())),
    ("compare", Do::Two(dec_compare)),
    ("compare_signal", Do::Two(dec_compare_signal)),
    ("compare_total", Do::Two(|a, b, _, _| dec_compare_total(a, b))),
    ("compare_total_mag", Do::Two(|a, b, _, _| dec_compare_total(&a.magnitude(), &b.magnitude()))),
    ("copy_sign", Do::Two(|a, b, _, _| Dec { neg: b.neg, ..a.clone() })),
    ("logical_and", Do::Two(|a, b, p, st| dec_logical(a, b, '&', p, st))),
    ("logical_or", Do::Two(|a, b, p, st| dec_logical(a, b, '|', p, st))),
    ("logical_xor", Do::Two(|a, b, p, st| dec_logical(a, b, '^', p, st))),
    ("max", Do::Two(|a, b, p, st| dec_extreme(a, b, true, false, p, st))),
    ("max_mag", Do::Two(|a, b, p, st| dec_extreme(a, b, true, true, p, st))),
    ("min", Do::Two(|a, b, p, st| dec_extreme(a, b, false, false, p, st))),
    ("min_mag", Do::Two(|a, b, p, st| dec_extreme(a, b, false, true, p, st))),
    ("next_toward", Do::Two(dec_toward)),
    ("remainder_near", Do::Two(dec_rem_near)),
    ("rotate", Do::Two(|a, b, p, st| dec_move(a, b, true, p, st))),
    ("shift", Do::Two(|a, b, p, st| dec_move(a, b, false, p, st))),
    ("scaleb", Do::Two(dec_scaleb)),
    ("is_canonical", Do::Test(|_, _| true)),
    ("is_finite", Do::Test(|a, _| a.kind == FINITE)),
    ("is_infinite", Do::Test(|a, _| a.kind == INFINITE)),
    ("is_nan", Do::Test(|a, _| a.is_nan())),
    ("is_qnan", Do::Test(|a, _| a.kind == QUIET)),
    ("is_snan", Do::Test(|a, _| a.kind == SIGNALING)),
    ("is_signed", Do::Test(|a, _| a.neg)),
    ("is_zero", Do::Test(|a, _| a.is_zero())),
    ("is_normal", Do::Test(|a, p| a.kind == FINITE && !a.coef.is_zero() && a.adjusted() >= p.emin)),
    ("is_subnormal", Do::Test(|a, p| a.kind == FINITE && !a.coef.is_zero() && a.adjusted() < p.emin)),
    ("quantize", Do::Own(|c| {
        let (ctx, at) = match &c.all[0] {
            V::Obj(o) if o.context().is_none() && c.all.len() == 2 && c.kw.is_empty() => (current(), 0),
            _ => shared_quantize(c)?,
        };
        let mut p = ctx.par();
        if at == 0 {
            if let Some(v) = c.given(2, "rounding") {
                p.round = rounding(v)?;
            }
        }
        let mut st = 0;
        let (a, b) = (c.arg(at, "a"), c.arg(at + 1, if at == 0 { "exp" } else { "b" }));
        let out = match (a.and_then(decimal_in), b.and_then(decimal_in)) {
            (Some(a), Some(b)) => dec_quantize(a, b, &p, &mut st),
            _ => dec_quantize(&operand(a)?, &operand(b)?, &p, &mut st),
        };
        done(&ctx, out, st)
    })),
    ("to_integral", Do::Own(|c| to_whole(c, true))),
    ("to_integral_value", Do::Own(|c| to_whole(c, true))),
    ("to_integral_exact", Do::Own(|c| to_whole(c, false))),
    ("fma", Do::Own(|c| {
        let (ctx, at) = if is_context(&c.all[0]) {
            check(c, &["a", "b", "c"], 3)?;
            (context_of(&c.all[0])?, 1)
        } else {
            check(c, &["other", "third", "context"], 2)?;
            (context_at(c, 3)?, 0)
        };
        let names = if at == 0 { ["", "other", "third"] } else { ["a", "b", "c"] };
        let part = |i: usize| operand(c.arg(at + i, names[i]));
        let mut st = 0;
        let out = dec_fma(&part(0)?, &part(1)?, &part(2)?, &ctx.par(), &mut st);
        done(&ctx, out, st)
    })),
    ("same_quantum", Do::Own(|c| {
        let (_, at) = shared(c, if is_context(&c.all[0]) { &["b", ""] } else { &["other", "context"] }, 1)?;
        let (a, b) = (operand(c.arg(at, "a"))?, operand(c.arg(at + 1, if at == 0 { "other" } else { "b" }))?);
        Ok(V::Bool(if a.is_nan() || b.is_nan() { a.is_nan() && b.is_nan() } else { a.kind == b.kind && a.exp == b.exp }))
    })),
    ("number_class", Do::Own(|c| {
        let (ctx, at) = shared(c, &["context"], 0)?;
        Ok(V::Str(Str::new(dec_class_name(&operand(c.arg(at, "a"))?, &ctx.par()))))
    })),
    ("to_eng_string", Do::Own(|c| {
        let (ctx, at) = shared(c, &["context"], 0)?;
        Ok(V::Str(dec_text(&operand(c.arg(at, "a"))?, true, ctx.0.capitals.get())))
    })),
    ("radix", Do::Own(|_| Ok(give(Dec::of_int(10))))),
    ("__copy__", Do::Own(copy)),
    ("__deepcopy__", Do::Own(copy)),
    ("__reduce__", Do::Own(|c| {
        if is_context(&c.all[0]) {
            return reduce_context(&context_of(&c.all[0])?);
        }
        Ok(tuple(vec![V::Class(class_of(&c.all[0])), tuple(vec![V::Str(text_of(&operand(c.all.get(0))?))])]))
    })),
    // From here on for decimals only
    ("conjugate", Do::Own(|c| Ok(plain(&c.all[0])))),
    ("adjusted", Do::Own(|c| {
        check(c, &[], 0)?;
        let d = operand(c.all.get(0))?;
        Ok(V::Int(if d.kind == FINITE { d.adjusted() } else { 0 }))
    })),
    ("as_tuple", Do::Own(|c| {
        check(c, &[], 0)?;
        Ok(as_tuple(&operand(c.all.get(0))?))
    })),
    ("as_integer_ratio", Do::Own(|c| {
        check(c, &[], 0)?;
        as_ratio(&operand(c.all.get(0))?)
    })),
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
    ("__pow__", Do::Own(|c| raise_to(c, false))),
    ("__rpow__", Do::Own(|c| raise_to(c, true))),
    ("__divmod__", Do::Own(|c| both(c, false))),
    ("__rdivmod__", Do::Own(|c| both(c, true))),
    ("__eq__", Do::Own(|c| order("==", c))),
    ("__ne__", Do::Own(|c| order("!=", c))),
    ("__lt__", Do::Own(|c| order("<", c))),
    ("__le__", Do::Own(|c| order("<=", c))),
    ("__gt__", Do::Own(|c| order(">", c))),
    ("__ge__", Do::Own(|c| order(">=", c))),
    ("__neg__", Do::One(|a, p, st| dec_plus(a, !a.neg, p, st))),
    ("__pos__", Do::One(|a, p, st| dec_plus(a, a.neg, p, st))),
    ("__abs__", Do::One(|a, p, st| dec_plus(a, false, p, st))),
    ("__bool__", Do::Own(|c| Ok(V::Bool(!operand(c.all.get(0))?.is_zero())))),
    ("__hash__", Do::Own(|c| match decimal_hash(&plain(&c.all[0]))? {
        Some(h) => Ok(V::Int(h)),
        None => Ok(V::NotImplemented),
    })),
    ("__int__", Do::Own(|c| to_int(c, R_DOWN))),
    ("__trunc__", Do::Own(|c| to_int(c, R_DOWN))),
    ("__floor__", Do::Own(|c| to_int(c, R_FLOOR))),
    ("__ceil__", Do::Own(|c| to_int(c, R_CEILING))),
    ("__round__", Do::Own(|c| {
        check(c, &["ndigits"], 0)?;
        let digits = match c.all.get(1) {
            None => return to_int(c, R_HALF_EVEN),
            Some(V::Int(i)) => *i,
            Some(V::Bool(b)) => *b as i64,
            Some(V::Big(_)) => return Err(raise(k::OVERFLOW_ERROR, "Python int too large to convert to C ssize_t")),
            Some(_) => return Err(type_error("optional arg must be an integer")),
        };
        let ctx = current();
        let unit = Dec::new(false, ONE, if digits == i64::MIN { i64::MAX } else { -digits });
        let mut st = 0;
        let out = dec_quantize(&operand(c.all.get(0))?, &unit, &ctx.par(), &mut st);
        done(&ctx, out, st)
    })),
    ("__float__", Do::Own(|c| Ok(V::Float(float_of(&operand(c.all.get(0))?)?)))),
    ("__complex__", Do::Own(|c| Ok(complex(float_of(&operand(c.all.get(0))?)?, 0.0)))),
    ("__str__", Do::Own(|c| Ok(V::Str(text_of(&operand(c.all.get(0))?))))),
    ("__repr__", Do::Own(|c| Ok(V::Str(Str::from(format!("Decimal('{}')", text_of(&operand(c.all.get(0))?).as_str())))))),
    ("__format__", Do::Own(|c| {
        check(c, &["fmt", "override"], 1)?;
        match &c.all[1] {
            V::Str(spec) => Ok(V::Str(dec_format(&operand(c.all.get(0))?, spec.as_str(), &current())?)),
            _ => Err(type_error("format arg must be str")),
        }
    })),
];

const CONTEXT_METHODS: [(&str, Do); 23] = [
    ("divmod", Do::Own(|c| {
        check(c, &["a", "b"], 2)?;
        let ctx = context_of(&c.all[0])?;
        divide_both(&ctx, &operand(c.arg(1, "a"))?, &operand(c.arg(2, "b"))?)
    })),
    ("power", Do::Own(|c| {
        check(c, &["a", "b", "modulo"], 2)?;
        let ctx = context_of(&c.all[0])?;
        let modulo = match c.given(3, "modulo") {
            Some(v) => Some(operand(Some(v))?),
            None => None,
        };
        power(&ctx, &operand(c.arg(1, "a"))?, &operand(c.arg(2, "b"))?, modulo)
    })),
    ("add", Do::Two(dec_add)),
    ("subtract", Do::Two(dec_sub)),
    ("multiply", Do::Two(dec_mul)),
    ("divide", Do::Two(dec_div)),
    ("divide_int", Do::Two(dec_divint)),
    ("remainder", Do::Two(dec_rem)),
    ("abs", Do::One(|a, p, st| dec_plus(a, false, p, st))),
    ("minus", Do::One(|a, p, st| dec_plus(a, !a.neg, p, st))),
    ("plus", Do::One(|a, p, st| dec_plus(a, a.neg, p, st))),
    ("copy", Do::Own(copy)),
    ("_apply", Do::Own(|c| {
        check(c, &["a"], 1)?;
        rounded_from(&context_of(&c.all[0])?, &give(operand(c.arg(1, "a"))?))
    })),
    ("create_decimal", Do::Own(|c| {
        check(c, &["num"], 0)?;
        let ctx = context_of(&c.all[0])?;
        match c.arg(1, "num") {
            None => Ok(give(Dec::of_int(0))),
            Some(v) => rounded_from(&ctx, v),
        }
    })),
    ("create_decimal_from_float", Do::Own(|c| {
        check(c, &["f"], 1)?;
        let ctx = context_of(&c.all[0])?;
        let d = float_or_int(c.arg(1, "f"))?;
        let mut st = 0;
        let out = finish(d, &ctx.par(), &mut st);
        done(&ctx, out, st)
    })),
    ("copy_decimal", Do::One(|a, _, _| a.clone())),
    ("to_sci_string", Do::Own(|c| {
        check(c, &["a"], 1)?;
        let ctx = context_of(&c.all[0])?;
        Ok(V::Str(dec_text(&operand(c.arg(1, "a"))?, false, ctx.0.capitals.get())))
    })),
    ("Etiny", Do::Own(|c| Ok(V::Int(context_of(&c.all[0])?.par().tiny())))),
    ("Etop", Do::Own(|c| Ok(V::Int(context_of(&c.all[0])?.par().top())))),
    ("clear_flags", Do::Own(|c| {
        context_of(&c.all[0])?.0.flags.set(0);
        Ok(V::None)
    })),
    ("clear_traps", Do::Own(|c| {
        context_of(&c.all[0])?.0.traps.set(0);
        Ok(V::None)
    })),
    ("__repr__", Do::Own(|c| Ok(V::Str(Str::from(context_text(&context_of(&c.all[0])?)))))),
    ("__str__", Do::Own(|c| Ok(V::Str(Str::from(context_text(&context_of(&c.all[0])?)))))),
];

fn copy(c: &Call) -> R<V> {
    match is_context(&c.all[0]) {
        true => Ok(V::Obj(Rc::new(context_of(&c.all[0])?.copy()))),
        false => Ok(plain(&c.all[0])),
    }
}

fn shared_quantize(c: &Call) -> R<(Ctx, usize)> {
    if is_context(&c.all[0]) {
        check(c, &["a", "b"], 2)?;
        return Ok((context_of(&c.all[0])?, 1));
    }
    check(c, &["exp", "rounding", "context"], 1)?;
    Ok((context_at(c, 3)?, 0))
}

fn to_whole(c: &Call, quiet: bool) -> R<V> {
    let (ctx, at) = if is_context(&c.all[0]) {
        check(c, &["a"], 1)?;
        (context_of(&c.all[0])?, 1)
    } else {
        check(c, &["rounding", "context"], 0)?;
        (context_at(c, 2)?, 0)
    };
    let mut p = ctx.par();
    if at == 0 {
        if let Some(v) = c.given(1, "rounding") {
            p.round = rounding(v)?;
        }
    }
    let mut st = 0;
    let out = dec_to_whole(&operand(c.arg(at, "a"))?, quiet, &p, &mut st);
    done(&ctx, out, st)
}

fn rounding(v: &V) -> R<u8> {
    if let V::Str(s) = plain(v) {
        if let Some(i) = ROUNDINGS.iter().position(|r| s.is(r)) {
            return Ok(i as u8);
        }
    }
    Err(type_error("valid values for rounding are:\n  [ROUND_CEILING, ROUND_FLOOR, ROUND_UP, ROUND_DOWN,\n   \
ROUND_HALF_UP, ROUND_HALF_DOWN, ROUND_HALF_EVEN,\n   ROUND_05UP]"))
}

fn text_of(d: &Dec) -> Str {
    dec_text(d, false, state().now.borrow().0.0.capitals.get())
}

fn float_of(d: &Dec) -> R<f64> {
    if d.kind == SIGNALING {
        return Err(value_error("cannot convert signaling NaN to float"));
    }
    Ok(dec_to_float(d))
}

fn to_int(c: &Call, round: u8) -> R<V> {
    let d = operand(c.all.get(0))?;
    match d.kind {
        FINITE => dec_to_int(&d, round),
        INFINITE => Err(raise(k::OVERFLOW_ERROR, "cannot convert Infinity to integer")),
        _ => Err(value_error("cannot convert NaN to integer")),
    }
}

fn as_tuple(d: &Dec) -> V {
    let mut digits = Vec::new();
    if d.kind == FINITE || (d.is_nan() && !d.coef.is_zero()) {
        d.coef.write(&mut digits);
    } else if d.kind == INFINITE {
        digits.push(b'0');
    }
    let digits = digits.iter().map(|c| V::Int((*c - b'0') as i64)).collect();
    let exp = match d.kind {
        FINITE => V::Int(d.exp),
        INFINITE => V::Str(Str::new("F")),
        QUIET => V::Str(Str::new("n")),
        _ => V::Str(Str::new("N")),
    };
    V::Inst(Instance::new(&state().tuple, tuple(vec![V::Int(d.neg as i64), tuple(digits), exp])))
}

fn as_ratio(d: &Dec) -> R<V> {
    if d.is_nan() {
        return Err(value_error("cannot convert NaN to integer ratio"));
    }
    if d.kind == INFINITE {
        return Err(raise(k::OVERFLOW_ERROR, "cannot convert Infinity to integer ratio"));
    }
    if d.exp >= 0 || d.is_zero() {
        return Ok(pair(dec_to_int(d, R_DOWN)?, V::Int(1)));
    }
    // The denominator only has the prime factors 2 and 5.
    let (coef, zeros) = d.coef.strip(-d.exp);
    let (mut top, mut twos, mut fives) = (coef, -d.exp - zeros, -d.exp - zeros);
    while twos > 0 && top.last_digit() % 2 == 0 {
        top = top.divmod(&Coef::Small(2)).0;
        twos -= 1;
    }
    while fives > 0 && top.last_digit() % 5 == 0 {
        top = top.divmod(&Coef::Small(5)).0;
        fives -= 1;
    }
    if twos > MOST_DIGITS || fives > MOST_DIGITS {
        return Err(raise(k::MEMORY_ERROR, ""));
    }
    let bottom = Coef::Small(5).power(fives as u64).to_big().shl(twos as usize);
    let top = top.to_big();
    Ok(pair((if d.neg { top.neg() } else { top }).into_v(), bottom.into_v()))
}

fn divide_both(ctx: &Ctx, a: &Dec, b: &Dec) -> R<V> {
    let mut st = 0;
    let (q, r) = dec_divmod(a, b, &ctx.par(), &mut st);
    if st != 0 {
        ctx.note(st)?;
    }
    Ok(pair(give(q), give(r)))
}

fn both(c: &Call, swapped: bool) -> R<V> {
    let (a, b) = match (c.all.get(0).and_then(number), c.all.get(1).and_then(number)) {
        (Some(a), Some(b)) => (a, b),
        _ => return Ok(V::NotImplemented),
    };
    let (a, b) = if swapped { (b, a) } else { (a, b) };
    divide_both(&current(), &a, &b)
}

fn power(ctx: &Ctx, a: &Dec, b: &Dec, modulo: Option<Dec>) -> R<V> {
    let mut st = 0;
    let out = match modulo {
        Some(m) => dec_pow_mod(a, b, &m, &ctx.par(), &mut st),
        None => dec_pow(a, b, &ctx.par(), &mut st),
    };
    done(ctx, out, st)
}

fn raise_to(c: &Call, swapped: bool) -> R<V> {
    check(c, &["value", "mod"], 1)?;
    let modulo = match c.given(2, "mod") {
        None => return operate(Op::Pow, c, swapped),
        Some(m) => number(m),
    };
    match (number(&c.all[0]), number(&c.all[1]), modulo) {
        (Some(a), Some(b), Some(m)) if swapped => power(&current(), &b, &a, Some(m)),
        (Some(a), Some(b), Some(m)) => power(&current(), &a, &b, Some(m)),
        _ => Ok(V::NotImplemented),
    }
}

// Operators

#[inline]
fn apply(op: Op, a: &Dec, b: &Dec) -> R<Option<V>> {
    let now = state().now.borrow();
    let p = now.0.par();
    let mut st = 0;
    let out = match op {
        Op::Add => dec_add(a, b, &p, &mut st),
        Op::Sub => dec_sub(a, b, &p, &mut st),
        Op::Mul => dec_mul(a, b, &p, &mut st),
        Op::Div => dec_div(a, b, &p, &mut st),
        Op::FloorDiv => dec_divint(a, b, &p, &mut st),
        Op::Mod => dec_rem(a, b, &p, &mut st),
        Op::Pow => dec_pow(a, b, &p, &mut st),
        _ => return Ok(None),
    };
    if st != 0 {
        now.0.note(st)?;
    }
    Ok(Some(give(out)))
}

// The operators of ops.rs come here first when an operand is an object.
#[inline]
pub fn decimal_binary(op: Op, a: &V, b: &V) -> R<Option<V>> {
    match (a, b) {
        (V::Obj(x), V::Obj(y)) => match (x.decimal(), y.decimal()) {
            (Some(x), Some(y)) => apply(op, x, y),
            _ => Ok(None),
        },
        (V::Obj(x), V::Int(i)) => match x.decimal() {
            Some(x) => apply(op, x, &Dec::of_int(*i)),
            None => Ok(None),
        },
        (V::Int(i), V::Obj(x)) => match x.decimal() {
            Some(x) => apply(op, &Dec::of_int(*i), x),
            None => Ok(None),
        },
        _ => Ok(None),
    }
}

fn operate(op: Op, c: &Call, swapped: bool) -> R<V> {
    let (a, b) = match (c.all.get(0).and_then(number), c.all.get(1).and_then(number)) {
        (Some(a), Some(b)) => (a, b),
        _ => return Ok(V::NotImplemented),
    };
    let out = if swapped { apply(op, &b, &a)? } else { apply(op, &a, &b)? };
    Ok(out.unwrap_or(V::NotImplemented))
}

pub(crate) fn holds(op: &str, order: Ordering) -> bool {
    match op {
        "==" => order == Ordering::Equal,
        "!=" => order != Ordering::Equal,
        "<" => order == Ordering::Less,
        "<=" => order != Ordering::Greater,
        ">" => order == Ordering::Greater,
        _ => order != Ordering::Less,
    }
}

#[inline]
fn compare_two(op: &str, a: &Dec, b: &Dec) -> R<bool> {
    if a.is_nan() || b.is_nan() {
        let equality = op == "==" || op == "!=";
        if !equality || a.kind == SIGNALING || b.kind == SIGNALING {
            current().note(INVALID)?;
        }
        return Ok(op == "!=");
    }
    Ok(holds(op, dec_order(a, b)))
}

// The comparisons of ops.rs, in the same way as decimal_binary
#[inline]
pub fn decimal_order(op: &str, a: &V, b: &V) -> R<Option<bool>> {
    Ok(match (a, b) {
        (V::Obj(x), V::Obj(y)) => match (x.decimal(), y.decimal()) {
            (Some(x), Some(y)) => Some(compare_two(op, x, y)?),
            _ => None,
        },
        (V::Obj(x), V::Int(i)) => match x.decimal() {
            Some(x) => Some(compare_two(op, x, &Dec::of_int(*i))?),
            None => None,
        },
        (V::Int(i), V::Obj(x)) => match x.decimal() {
            Some(x) => Some(compare_two(op, &Dec::of_int(*i), x)?),
            None => None,
        },
        _ => None,
    })
}

fn order(op: &str, c: &Call) -> R<V> {
    check(c, &["value"], 1)?;
    let (a, other) = (operand(c.all.get(0))?, &c.all[1]);
    if let Some(b) = number(other) {
        return Ok(V::Bool(compare_two(op, &a, &b)?));
    }
    let equality = op == "==" || op == "!=";
    match plain(other) {
        V::Float(x) => {
            if equality {
                current().add_flags(FLOAT_USED);
            } else {
                current().note(FLOAT_USED)?;
            }
            Ok(V::Bool(compare_two(op, &a, &dec_of_float(x))?))
        }
        V::Complex(z) if equality && z.1 == 0.0 => {
            current().add_flags(FLOAT_USED);
            Ok(V::Bool(compare_two(op, &a, &dec_of_float(z.0))?))
        }
        V::Inst(_) | V::Obj(_) => {
            let (top, bottom) = match (getattr_or(other, n::numerator, None)?, getattr_or(other, n::denominator, None)?) {
                (Some(top), Some(bottom)) => (number(&top), number(&bottom)),
                _ => return Ok(V::NotImplemented),
            };
            match (top, bottom) {
                (Some(top), Some(bottom)) if a.kind == FINITE => {
                    let scaled = Dec::new(a.neg, a.coef.mul(&bottom.coef), a.exp);
                    Ok(V::Bool(compare_two(op, &scaled, &top)?))
                }
                (Some(top), Some(_)) => Ok(V::Bool(compare_two(op, &a, &top)?)),
                _ => Ok(V::NotImplemented),
            }
        }
        _ => Ok(V::NotImplemented),
    }
}

impl Object for Dec {
    fn class(&self) -> Class {
        state().decimal.clone()
    }
    fn address(&self) -> usize {
        address(self)
    }
    fn get(&self, _name: u32) -> R<Option<V>> {
        Ok(None)
    }
    fn set(&self, _name: u32, _v: &V) -> R<bool> {
        Ok(false)
    }
    fn call(&self, name: u32, all: &[&V], kw: &[Kw]) -> R<Option<V>> {
        match method_at(&state().decimal_names, name) {
            Some(i) => Ok(Some(with_values(all, |all| call_decimal(METHODS[i].1, &Call { name: METHODS[i].0, all, kw }))?)),
            None => Ok(None),
        }
    }
    fn give(&self) {}
    fn fields(&self) -> Vec<u32> {
        Vec::new()
    }
    fn decimal(&self) -> Option<&Dec> {
        Some(self)
    }
}

// Making decimals

fn new_decimal(args: &[V], kw: &[Kw]) -> R<V> {
    if kw.is_empty() && args.len() == 1 {
        return exact_from(&args[0], None);
    }
    let mut all = vec![V::None];
    all.extend_from_slice(args);
    let c = Call { name: "Decimal", all: &all, kw };
    check(&c, &["value", "context"], 0)?;
    let ctx = context_at(&c, 2)?;
    match c.arg(1, "value") {
        Some(v) => exact_from(v, Some(ctx)),
        None => Ok(give(Dec::of_int(0))),
    }
}

// Decimal.__new__(class, ...)
fn subclass_new(c: &Call) -> R<V> {
    let made = new_decimal(&c.all[1..], c.kw)?;
    match &c.all[0] {
        V::Class(class) if !class.same(&state().decimal) => Ok(V::Inst(Instance::new(class, made))),
        _ => Ok(made),
    }
}

fn float_or_int(v: Option<&V>) -> R<Dec> {
    match v.map(plain) {
        Some(V::Float(x)) => Ok(dec_of_float(x)),
        Some(v) if matches!(v, V::Int(_) | V::Bool(_) | V::Big(_)) => operand(Some(&v)),
        _ => Err(type_error("argument must be int or float")),
    }
}

// Decimal.from_float(x) and Decimal.from_number(x), which make an object of the class
fn from_number(c: &Call) -> R<V> {
    let any = c.name == "from_number";
    check(c, &[if any { "number" } else { "f" }], 1)?;
    let v = c.arg(1, if any { "number" } else { "f" });
    let d = match v.map(plain) {
        Some(V::Obj(o)) if any && o.decimal().is_some() => operand(v)?,
        Some(v) if any && !matches!(v, V::Float(_) | V::Int(_) | V::Bool(_) | V::Big(_)) => {
            let mut text = String::new();
            repr_v(&v, &mut text)?;
            return Err(type_error(&format!("Cannot convert {} to Decimal", text)));
        }
        _ => float_or_int(v)?,
    };
    match &c.all[0] {
        V::Class(class) if !class.same(&state().decimal) => construct(class, &[give(d)], &[]),
        _ => Ok(give(d)),
    }
}

// Decimal(v)
fn exact_from(v: &V, ctx: Option<Ctx>) -> R<V> {
    let d = match v {
        V::Str(s) => {
            let mut st = 0;
            let d = read(s.as_str(), true, &WIDEST, &mut st);
            if st & (INEXACT | ROUNDED | CLAMPED) != 0 {
                st |= INVALID;
            }
            st &= ERRORS;
            if st != 0 {
                ctx.unwrap_or_else(current).note(st)?;
                return Ok(give(Dec::nan()));
            }
            d
        }
        V::Obj(o) if o.decimal().is_some() => return Ok(v.clone()),
        V::Int(_) | V::Bool(_) | V::Big(_) => operand(Some(v))?,
        V::Float(x) => {
            ctx.unwrap_or_else(current).note(FLOAT_USED)?;
            dec_of_float(*x)
        }
        V::Tuple(_) | V::List(_) => {
            let mut st = 0;
            let d = finish(from_parts(v)?, &WIDEST, &mut st);
            if st & (INEXACT | ROUNDED | CLAMPED) != 0 {
                ctx.unwrap_or_else(current).note(INVALID)?;
                return Ok(give(Dec::nan()));
            }
            d
        }
        V::Inst(i) if !matches!(i.base(), V::None | V::Inst(_)) => return exact_from(&i.base(), ctx),
        _ => return Err(type_error(&format!("conversion from {} to Decimal is not supported", type_name(v)))),
    };
    Ok(give(d))
}

// context.create_decimal(v)
fn rounded_from(ctx: &Ctx, v: &V) -> R<V> {
    let p = ctx.par();
    let mut st = 0;
    let d = match v {
        V::Str(s) => {
            let d = read(s.as_str(), false, &p, &mut st);
            return done(ctx, d, st);
        }
        V::Float(x) => {
            ctx.note(FLOAT_USED)?;
            dec_of_float(*x)
        }
        V::Tuple(_) | V::List(_) => from_parts(v)?,
        V::Inst(i) if !matches!(i.base(), V::None | V::Inst(_)) => return rounded_from(ctx, &i.base()),
        _ => operand(Some(v))?,
    };
    if d.is_nan() && d.coef.digits() > p.prec - p.clamp as i64 && !d.coef.is_zero() {
        return done(ctx, Dec::nan(), BAD_SYNTAX);
    }
    let out = finish(d, &p, &mut st);
    done(ctx, out, st)
}

// Reads text and rounds the number. `loose` takes spaces around it and underscores.
fn read(text: &str, loose: bool, p: &Par, st: &mut u32) -> Dec {
    let text = if loose { text.trim_matches(is_space) } else { text };
    let bytes = text.as_bytes();
    let found = if bytes.is_ascii() && !(loose && bytes.iter().any(|c| *c == b'_')) {
        dec_parse(bytes)
    } else {
        let mut plain = Vec::with_capacity(bytes.len());
        for c in text.chars() {
            if c == '_' && loose {
                continue;
            }
            plain.push(if c.is_ascii() {
                c as u8
            } else {
                match digit_value(c) {
                    Some(d) => b'0' + d,
                    None => 0,
                }
            });
        }
        dec_parse(&plain)
    };
    match found {
        Some(d) if d.is_nan() && !d.coef.is_zero() && d.coef.digits() > p.prec - p.clamp as i64 => {}
        Some(d) => return finish(d, p, st),
        None => {}
    }
    *st |= BAD_SYNTAX;
    Dec::nan()
}

// The value of a digit of another script
pub(crate) fn digit_value(c: char) -> Option<u8> {
    if c.is_ascii() {
        return c.to_digit(10).map(|d| d as u8);
    }
    let at = DIGIT_ZEROS.partition_point(|zero| *zero <= c as u32);
    let zero = DIGIT_ZEROS.get(at.wrapping_sub(1))?;
    let value = c as u32 - zero;
    if value < 10 { Some(value as u8) } else { None }
}

// Decimal((sign, digits, exponent))
fn from_parts(v: &V) -> R<Dec> {
    let parts = collect(v)?;
    if parts.len() != 3 {
        return Err(value_error("argument must be a sequence of length 3"));
    }
    let neg = match plain(&parts[0]) {
        V::Int(0) | V::Bool(false) => false,
        V::Int(1) | V::Bool(true) => true,
        _ => return Err(value_error("sign must be an integer with the value 0 or 1")),
    };
    let (kind, exp) = match plain(&parts[2]) {
        V::Str(s) => (if s.is("F") {
            INFINITE
        } else if s.is("n") {
            QUIET
        } else if s.is("N") {
            SIGNALING
        } else {
            return Err(value_error("string argument in the third position must be 'F', 'n' or 'N'"));
        }, 0),
        V::Int(i) => (FINITE, i),
        V::Bool(b) => (FINITE, b as i64),
        V::Big(_) => return Err(raise(k::OVERFLOW_ERROR, "Python int too large to convert to C ssize_t")),
        _ => return Err(value_error("exponent must be an integer")),
    };
    let digits = match plain(&parts[1]) {
        V::Tuple(items) => items.to_vec(),
        list @ V::List(_) => collect(&list)?,
        _ => return Err(value_error("coefficient must be a tuple of digits")),
    };
    let mut text = Vec::with_capacity(digits.len());
    for d in digits.iter() {
        match plain(d) {
            V::Int(i) if i >= 0 && i <= 9 => text.push(b'0' + i as u8),
            V::Bool(b) => text.push(b'0' + b as u8),
            _ => return Err(value_error("coefficient must be a tuple of digits")),
        }
    }
    // Far beyond the range all exponents are the same.
    let far = 3 * MOST_PREC;
    let exp = if exp > far { far } else if exp < -far { -far } else { exp };
    Ok(Dec { kind, neg, exp, coef: if kind == INFINITE { ZERO } else { Coef::parse(&text) } })
}

// Formatting

struct Spec {
    fill: char,
    align: char,
    sign: char,
    no_negative_zero: bool,
    point: bool,
    zeros: bool,
    width: i64,
    comma: Option<char>,
    prec: Option<i64>,
    kind: char,
}

fn read_spec(text: &str, capitals: bool) -> Option<Spec> {
    let mut spec = Spec {
        fill: ' ', align: '>', sign: '-', no_negative_zero: false, point: false, zeros: false, width: 0, comma: None, prec: None,
        kind: if capitals { 'G' } else { 'g' },
    };
    let is_align = |c: u8| matches!(c, b'<' | b'>' | b'=' | b'^');
    let first = first_char(text);
    let size = first.len_utf8();
    let mut chars = text.as_bytes();
    let mut aligned = false;
    if chars.len() > size && is_align(chars[size]) {
        spec.fill = first;
        chars = &chars[size..];
        aligned = true;
    }
    let at = |i: usize| if i < chars.len() { chars[i] } else { 0 };
    let mut i = 0;
    if is_align(at(0)) {
        spec.align = at(0) as char;
        aligned = true;
        i = 1;
    }
    if matches!(at(i), b'+' | b'-' | b' ') {
        spec.sign = at(i) as char;
        i += 1;
    }
    if at(i) == b'z' {
        spec.no_negative_zero = true;
        i += 1;
    }
    if at(i) == b'#' {
        spec.point = true;
        i += 1;
    }
    if at(i) == b'0' {
        if aligned {
            return None;
        }
        spec.zeros = true;
        spec.fill = '0';
        spec.align = '=';
        i += 1;
    }
    let count = |i: &mut usize| {
        let from = *i;
        let mut value = 0i64;
        while at(*i).is_ascii_digit() {
            value = value.saturating_mul(10).saturating_add((at(*i) - b'0') as i64);
            *i += 1;
        }
        if *i == from || value > i32::MAX as i64 { None } else { Some(value) }
    };
    if at(i).is_ascii_digit() {
        spec.width = count(&mut i)?;
    }
    if matches!(at(i), b',' | b'_') {
        spec.comma = Some(at(i) as char);
        i += 1;
    }
    if at(i) == b'.' {
        i += 1;
        spec.prec = Some(count(&mut i)?);
    }
    if matches!(at(i), b'e' | b'E' | b'f' | b'F' | b'g' | b'G' | b'n' | b'%') {
        if at(i) == b'n' && spec.comma.is_some() {
            return None;
        }
        spec.kind = if at(i) == b'n' { 'g' } else { at(i) as char };
        i += 1;
    }
    if i < chars.len() {
        return None;
    }
    if matches!(spec.kind, 'g' | 'G') && spec.prec == Some(0) {
        spec.prec = Some(1);
    }
    Some(spec)
}

// Puts the sign in front of some text, and pads both to the width. `len` is how long the text is.
fn pad(spec: &Spec, sign: &str, len: usize, add_text: impl FnOnce(&mut Builder)) -> Str {
    let have = (sign.len() + len) as i64;
    let missing = if spec.width > have { (spec.width - have) as usize } else { 0 };
    let (before, between) = match spec.align {
        '<' => (0, 0),
        '=' => (0, missing),
        '^' => (missing / 2, 0),
        _ => (missing, 0),
    };
    let mut out = Builder::new();
    out.fill(spec.fill, before);
    out.add(sign.as_bytes());
    out.fill(spec.fill, between);
    add_text(&mut out);
    out.fill(spec.fill, missing - before - between);
    out.end()
}

// Digits with some zeros after them, with more zeros in front up to a width, and with separators
fn group(digits: &[u8], after: usize, comma: Option<char>, width: i64) -> Vec<u8> {
    let count = digits.len() + after;
    let mut out: Vec<u8> = Vec::new();
    let (mut i, mut run) = (0, 0);
    while i < count || (out.len() as i64) < width {
        if run == 3 {
            if let Some(c) = comma {
                out.push(c as u8);
            }
            run = 0;
        }
        out.push(if i >= after && i < count { digits[count - 1 - i] } else { b'0' });
        i += 1;
        run += 1;
    }
    out.reverse();
    out
}

// Rounds to some number of digits, or adds zeros up to that.
fn to_digits(d: &Dec, count: i64, round: u8) -> Option<Dec> {
    if d.coef.is_zero() {
        return Some(d.clone());
    }
    let out = rescale(d, d.adjusted() + 1 - count, round)?.0;
    if out.adjusted() == d.adjusted() {
        return Some(out);
    }
    Some(rescale(&out, out.adjusted() + 1 - count, round)?.0)
}

fn dec_format(d: &Dec, spec: &str, ctx: &Ctx) -> R<Str> {
    let capitals = ctx.0.capitals.get();
    if spec.is_empty() {
        return Ok(dec_text(d, false, capitals));
    }
    let spec = match read_spec(spec, capitals) {
        Some(spec) => spec,
        None => return Err(value_error("invalid format string")),
    };
    let sign_of = |neg: bool| if neg { "-" } else if spec.sign == '-' { "" } else if spec.sign == '+' { "+" } else { " " };
    if d.kind != FINITE {
        let body = dec_text(&d.magnitude(), false, true);
        let percent: &[u8] = if spec.kind == '%' { b"%" } else { b"" };
        let spec = Spec { fill: if spec.zeros { ' ' } else { spec.fill }, align: if spec.zeros { '>' } else { spec.align }, ..spec };
        return Ok(pad(&spec, sign_of(d.neg), body.as_bytes().len() + percent.len(), |out| {
            out.add(body.as_bytes());
            out.add(percent);
        }));
    }
    let exp = if spec.kind == '%' { d.exp + 2 } else { d.exp };
    let d = Dec { exp, ..d.clone() };
    let round = ctx.par().round;
    let fixed = matches!(spec.kind, 'f' | 'F' | '%');
    let scientific = matches!(spec.kind, 'e' | 'E');
    let shaped = match spec.prec {
        Some(prec) if scientific => to_digits(&d, prec + 1, round),
        Some(prec) if fixed => rescale(&d, -prec, round).map(|x| x.0),
        Some(prec) if d.coef.digits() > prec => to_digits(&d, prec, round),
        _ => Some(d),
    };
    let mut d = match shaped {
        Some(d) => d,
        None => return Err(raise(k::MEMORY_ERROR, "")),
    };
    if d.is_zero() && d.exp > 0 && fixed {
        d.exp = 0;
    }
    if d.is_zero() && spec.no_negative_zero {
        d.neg = false;
    }
    let len = d.coef.digits();
    let left = d.exp + len;
    let point = if scientific {
        match spec.prec {
            Some(prec) if d.is_zero() => 1 - prec,
            _ => 1,
        }
    } else if fixed || (d.exp <= 0 && left > -6) {
        left
    } else {
        1
    };
    if point > MOST_DIGITS || point < -MOST_DIGITS {
        return Err(raise(k::MEMORY_ERROR, ""));
    }
    let exp = left - point;
    let mut tail = Builder::new();
    if exp != 0 || scientific {
        add_exponent(&mut tail, if matches!(spec.kind, 'E' | 'G') { b"E" } else { b"e" }, exp);
    }
    if spec.kind == '%' {
        tail.add(b"%");
    }
    let (tail, sign) = (tail.end(), sign_of(d.neg));
    let tail = tail.as_bytes();
    // How many zeros come between the point and the digits, or between the digits and the point
    let (before, after) = (if point < 0 { -point as usize } else { 0 }, if point > len { (point - len) as usize } else { 0 });
    let split = if point < 0 { 0 } else if point > len { len as usize } else { point as usize };
    let part = before + len as usize - split;
    let dot = if part > 0 || spec.point { 1 } else { 0 };
    let end = dot + part + tail.len();
    Ok(d.coef.with_digits(|digits| {
        let (whole, part) = (if split == 0 { b"0" } else { &digits[..split] }, &digits[split..]);
        let add_end = |out: &mut Builder| {
            out.add(if dot > 0 { b"." } else { b"" });
            out.fill('0', before);
            out.add(part);
            out.add(tail);
        };
        if spec.comma.is_none() && !spec.zeros {
            return pad(&spec, sign, whole.len() + after + end, |out| {
                out.add(whole);
                out.fill('0', after);
                add_end(out);
            });
        }
        let width = if spec.zeros { spec.width - end as i64 - sign.len() as i64 } else { 0 };
        let whole = group(whole, after, spec.comma, width);
        pad(&spec, sign, whole.len() + end, |out| {
            out.add(&whole);
            add_end(out);
        })
    }))
}

// str(), format() and hash()

pub fn decimal_hash(v: &V) -> R<Option<i64>> {
    match decimal_in(v) {
        None => Ok(None),
        Some(d) if d.kind == SIGNALING => Err(type_error("Cannot hash a signaling NaN value")),
        Some(d) if d.kind == QUIET => Ok(Some((address(d) >> 4) as i64)),
        Some(d) => Ok(Some(dec_hash(d))),
    }
}

pub fn decimal_text(v: &V) -> Option<Str> {
    Some(text_of(decimal_in(v)?))
}

pub fn decimal_format(v: &V, spec: &str) -> Option<R<Str>> {
    Some(dec_format(decimal_in(v)?, spec, &current()))
}

// Contexts

impl Ctx {
    #[inline]
    pub fn par(&self) -> Par {
        self.0.par.get()
    }

    #[inline]
    fn add_flags(&self, st: u32) {
        self.0.flags.set(self.0.flags.get() | st);
    }

    // Sets flags, and raises the exception of one that is trapped.
    #[inline]
    fn note(&self, st: u32) -> R<()> {
        self.add_flags(st);
        if st & (self.0.traps.get() | NO_MEMORY) != 0 {
            return Err(self.trapped(st));
        }
        Ok(())
    }

    #[cold]
    #[inline(never)]
    fn trapped(&self, st: u32) -> Exc {
        if st & NO_MEMORY != 0 {
            return raise(k::MEMORY_ERROR, "");
        }
        let st = st & self.0.traps.get();
        let state = state();
        let mut first = None;
        let mut list = Vec::new();
        if st & INVALID != 0 {
            list.push(V::Class(state.errors[0].clone()));
        }
        for (i, (_, bit)) in CONDITIONS.iter().enumerate() {
            if st & bit != 0 {
                list.push(V::Class(state.errors[SIGNALS.len() + i].clone()));
            }
        }
        for (i, (_, bits)) in SIGNALS.iter().enumerate() {
            if st & bits != 0 {
                let class = &state.errors[i];
                if first.is_none() {
                    first = Some(class);
                }
                if i > 0 {
                    list.push(V::Class(class.clone()));
                }
            }
        }
        match first {
            Some(class) => raise_value(&new_exception(class, &[V::List(List::of(list))])),
            None => raise(k::SYSTEM_ERROR, "an unknown signal"),
        }
    }

    fn copy(&self) -> Ctx {
        Ctx(Rc::new(Settings {
            par: Cell::new(self.par()), capitals: Cell::new(self.0.capitals.get()), flags: Cell::new(self.0.flags.get()),
            traps: Cell::new(self.0.traps.get()),
        }))
    }
}

impl Object for Ctx {
    fn class(&self) -> Class {
        state().context.clone()
    }
    fn address(&self) -> usize {
        address(&*self.0)
    }
    fn get(&self, _name: u32) -> R<Option<V>> {
        Ok(None)
    }
    fn set(&self, _name: u32, _v: &V) -> R<bool> {
        Ok(false)
    }
    fn call(&self, name: u32, all: &[&V], kw: &[Kw]) -> R<Option<V>> {
        match method_at(&state().context_names, name) {
            Some(i) => {
                let (name, what) = if i < SHARED { METHODS[i] } else { CONTEXT_METHODS[i - SHARED] };
                Ok(Some(with_values(all, |all| call_context(what, &Call { name, all, kw }))?))
            }
            None => Ok(None),
        }
    }
    fn give(&self) {}
    fn fields(&self) -> Vec<u32> {
        Vec::new()
    }
    fn context(&self) -> Option<&Ctx> {
        Some(self)
    }
}

const SETTINGS: [&str; 8] = ["prec", "rounding", "Emin", "Emax", "capitals", "clamp", "flags", "traps"];

fn new_context(args: &[V], kw: &[Kw]) -> R<Ctx> {
    let mut all = vec![V::None];
    all.extend_from_slice(args);
    let c = Call { name: "Context", all: &all, kw };
    check(&c, &SETTINGS, 0)?;
    let ctx = state().templates[0].copy();
    ctx.0.flags.set(0);
    for (i, name) in SETTINGS.iter().enumerate() {
        if let Some(v) = c.given(i + 1, name) {
            match v {
                V::List(l) => {
                    let mut bits = 0;
                    for class in collect(&V::List(l.clone()))? {
                        bits |= signal_bits(&class)?;
                    }
                    if i >= 6 {
                        (if i == 6 { &ctx.0.flags } else { &ctx.0.traps }).set(bits);
                        continue;
                    }
                }
                _ => {}
            }
            set_setting(&ctx, name, v)?;
        }
    }
    Ok(ctx)
}

fn get_setting(c: &Ctx, name: &str) -> R<V> {
    let p = c.par();
    Ok(match name {
        "prec" => V::Int(p.prec),
        "Emin" => V::Int(p.emin),
        "Emax" => V::Int(p.emax),
        "rounding" => V::Str(Str::new(ROUNDINGS[p.round as usize])),
        "capitals" => V::Int(c.0.capitals.get() as i64),
        "clamp" => V::Int(p.clamp as i64),
        _ => V::Obj(Rc::new(Signals { of: c.clone(), traps: name == "traps" })),
    })
}

fn set_setting(c: &Ctx, name: &str, v: &V) -> R<()> {
    let whole = || match plain(v) {
        V::Int(i) => Ok(i),
        V::Bool(b) => Ok(b as i64),
        V::Big(_) => Err(raise(k::OVERFLOW_ERROR, "Python int too large to convert to C ssize_t")),
        _ => Err(type_error("an integer is required")),
    };
    let mut p = c.par();
    match name {
        "prec" => {
            p.prec = whole()?;
            if p.prec < 1 || p.prec > MOST_PREC {
                return Err(value_error("valid range for prec is [1, MAX_PREC]"));
            }
        }
        "Emin" => {
            p.emin = whole()?;
            if p.emin > 0 || p.emin < -MOST_PREC {
                return Err(value_error("valid range for Emin is [MIN_EMIN, 0]"));
            }
        }
        "Emax" => {
            p.emax = whole()?;
            if p.emax < 0 || p.emax > MOST_PREC {
                return Err(value_error("valid range for Emax is [0, MAX_EMAX]"));
            }
        }
        "rounding" => p.round = rounding(v)?,
        "clamp" => p.clamp = match whole()? {
            0 => false,
            1 => true,
            _ => return Err(value_error("valid values for clamp are 0 or 1")),
        },
        "capitals" => match whole()? {
            0 => c.0.capitals.set(false),
            1 => c.0.capitals.set(true),
            _ => return Err(value_error("valid values for capitals are 0 or 1")),
        },
        "flags" => c.0.flags.set(signals_of(v)?),
        _ => c.0.traps.set(signals_of(v)?),
    }
    c.0.par.set(p);
    Ok(())
}

fn signal_bits(class: &V) -> R<u32> {
    if let V::Class(class) = class {
        for (i, (_, bits)) in SIGNALS.iter().enumerate() {
            if class.same(&state().errors[i]) {
                return Ok(*bits);
            }
        }
    }
    Err(raise(k::KEY_ERROR, "valid values for signals are:\n  [InvalidOperation, FloatOperation, DivisionByZero,\n   \
Overflow, Underflow, Subnormal, Inexact, Rounded,\n   Clamped]"))
}

// The bits that a dict with all of the signals sets
fn signals_of(v: &V) -> R<u32> {
    if let V::Obj(o) = v {
        if let Some(bits) = o.signals() {
            return Ok(bits);
        }
    }
    let pairs = match plain(v) {
        V::Dict(d) => d.pairs(),
        _ => return Err(type_error("argument must be a signal dict")),
    };
    let mut bits = 0;
    if pairs.len() != SIGNALS.len() {
        return Err(raise(k::KEY_ERROR, "invalid signal dict"));
    }
    for (class, on) in pairs.iter() {
        let own = match signal_bits(class) {
            Ok(own) => own,
            Err(_) => return Err(raise(k::KEY_ERROR, "invalid signal dict")),
        };
        if truth(on)? {
            bits |= own;
        }
    }
    Ok(bits)
}

fn list_of(bits: u32) -> V {
    let all = SIGNALS.iter().enumerate().filter(|x| bits & x.1.1 != 0);
    V::List(List::of(all.map(|x| V::Class(state().errors[x.0].clone())).collect()))
}

fn reduce_context(c: &Ctx) -> R<V> {
    let mut parts = Vec::new();
    for name in &SETTINGS[..6] {
        parts.push(get_setting(c, name)?);
    }
    parts.push(list_of(c.0.flags.get()));
    parts.push(list_of(c.0.traps.get()));
    Ok(pair(V::Class(state().context.clone()), tuple(parts)))
}

// The names of signals, in the order of their bits
fn signal_names(bits: u32) -> String {
    let mut out: Vec<&str> = Vec::new();
    for i in 0..16 {
        let bit = bits & (1 << i);
        if let Some((name, _)) = SIGNALS.iter().find(|x| x.1 & bit != 0) {
            if !out.contains(name) {
                out.push(*name);
            }
        }
    }
    out.join(", ")
}

fn context_text(c: &Ctx) -> String {
    let p = c.par();
    format!(
        "Context(prec={}, rounding={}, Emin={}, Emax={}, capitals={}, clamp={}, flags=[{}], traps=[{}])", p.prec,
        ROUNDINGS[p.round as usize], p.emin, p.emax, c.0.capitals.get() as u8, p.clamp as u8, signal_names(c.0.flags.get()),
        signal_names(c.0.traps.get()))
}

// context.flags and context.traps

impl Signals {
    fn bits(&self) -> &Cell<u32> {
        if self.traps { &self.of.0.traps } else { &self.of.0.flags }
    }
}

impl Object for Signals {
    fn class(&self) -> Class {
        state().signals.clone()
    }
    fn address(&self) -> usize {
        address(self.bits())
    }
    fn get(&self, _name: u32) -> R<Option<V>> {
        Ok(None)
    }
    fn set(&self, _name: u32, _v: &V) -> R<bool> {
        Ok(false)
    }
    fn call(&self, name: u32, all: &[&V], kw: &[Kw]) -> R<Option<V>> {
        let name = name_text(name);
        match SIGNAL_METHODS.iter().find(|x| name.is(x.0)) {
            Some((name, what)) => Ok(Some(with_values(all, |all| call_own(*what, &Call { name, all, kw }))?)),
            None => Ok(None),
        }
    }
    fn give(&self) {}
    fn fields(&self) -> Vec<u32> {
        Vec::new()
    }
    fn signals(&self) -> Option<u32> {
        Some(self.bits().get())
    }
    fn set_signals(&self, bits: u32) {
        self.bits().set(bits);
    }
}

fn bits_of(c: &Call) -> u32 {
    match &c.all[0] {
        V::Obj(o) => o.signals().unwrap_or(0),
        _ => 0,
    }
}

fn signals_dict(c: &Call) -> R<V> {
    let (bits, out) = (bits_of(c), Dict::new());
    for (i, (_, own)) in SIGNALS.iter().enumerate() {
        out.set(V::Class(state().errors[i].clone()), V::Bool(bits & own != 0))?;
    }
    Ok(V::Dict(out))
}

// Methods that a usual dict with the same items has
fn as_dict(c: &Call) -> R<V> {
    let mut all = vec![signals_dict(c)?];
    all.extend_from_slice(&c.all[1..]);
    call_method(intern(c.name), &all, c.kw)
}

fn set_signal(c: &Call, class: &V, on: &V) -> R<()> {
    let (own, bits) = (signal_bits(class)?, bits_of(c));
    if let V::Obj(o) = &c.all[0] {
        o.set_signals(if truth(on)? { bits | own } else { bits & !own });
    }
    Ok(())
}

fn no_deletion(_c: &Call) -> R<V> {
    Err(value_error("signal keys cannot be deleted"))
}

fn signals_equal(c: &Call) -> R<Option<bool>> {
    check(c, &["other"], 1)?;
    match signals_of(&c.all[1]) {
        Ok(bits) => {
            let known = |bits: u32| SIGNALS.iter().map(|x| bits & x.1 != 0).collect::<Vec<bool>>();
            Ok(Some(known(bits) == known(bits_of(c))))
        }
        Err(_) => Ok(None),
    }
}

const SIGNAL_METHODS: [(&str, Do); 19] = [
    ("__getitem__", Do::Own(|c| {
        check(c, &["key"], 1)?;
        Ok(V::Bool(bits_of(c) & signal_bits(&c.all[1])? != 0))
    })),
    ("__setitem__", Do::Own(|c| {
        check(c, &["key", "value"], 2)?;
        set_signal(c, &c.all[1], &c.all[2])?;
        Ok(V::None)
    })),
    ("__delitem__", Do::Own(no_deletion)),
    ("pop", Do::Own(no_deletion)),
    ("popitem", Do::Own(no_deletion)),
    ("clear", Do::Own(no_deletion)),
    ("__len__", Do::Own(|_| Ok(V::Int(SIGNALS.len() as i64)))),
    ("__iter__", Do::Own(|c| iter(&signals_dict(c)?))),
    ("__contains__", Do::Own(|c| {
        check(c, &["key"], 1)?;
        Ok(V::Bool(signal_bits(&c.all[1]).is_ok()))
    })),
    ("keys", Do::Own(as_dict)),
    ("values", Do::Own(as_dict)),
    ("items", Do::Own(as_dict)),
    ("get", Do::Own(as_dict)),
    ("copy", Do::Own(signals_dict)),
    ("update", Do::Own(|c| {
        check(c, &["other"], 1)?;
        let other = match &c.all[1] {
            V::Obj(o) if o.signals().is_some() => signals_dict(&Call { name: c.name, all: &c.all[1..], kw: &[] })?,
            other => other.clone(),
        };
        if let V::Dict(d) = plain(&other) {
            for (class, on) in d.pairs() {
                set_signal(c, &class, &on)?;
            }
        }
        Ok(V::None)
    })),
    ("setdefault", Do::Own(|c| {
        check(c, &["key", "default"], 1)?;
        Ok(V::Bool(bits_of(c) & signal_bits(&c.all[1])? != 0))
    })),
    ("__eq__", Do::Own(|c| Ok(match signals_equal(c)? {
        Some(same) => V::Bool(same),
        None => V::NotImplemented,
    }))),
    ("__ne__", Do::Own(|c| Ok(match signals_equal(c)? {
        Some(same) => V::Bool(!same),
        None => V::NotImplemented,
    }))),
    ("__repr__", Do::Own(|c| {
        let bits = bits_of(c);
        let items: Vec<String> = SIGNALS.iter().map(|(name, own)| {
            format!("<class 'decimal.{}'>:{}", name, if bits & own != 0 { "True" } else { "False" })
        }).collect();
        Ok(V::Str(Str::from(format!("{{{}}}", items.join(", ")))))
    })),
];

const TUPLE_METHODS: [(&str, Do); 3] = [
    ("__repr__", Do::Own(|c| {
        let parts = collect(&plain(&c.all[0]))?;
        let mut out = String::from("DecimalTuple(");
        for (i, name) in ["sign=", ", digits=", ", exponent="].iter().enumerate() {
            out.push_str(name);
            if let Some(v) = parts.get(i) {
                repr_v(v, &mut out)?;
            }
        }
        out.push(')');
        Ok(V::Str(Str::from(out)))
    })),
    ("_asdict", Do::Own(|c| {
        let out = Dict::new();
        for (name, v) in ["sign", "digits", "exponent"].iter().zip(collect(&plain(&c.all[0]))?) {
            out.set(V::Str(Str::new(name)), v)?;
        }
        Ok(V::Dict(out))
    })),
    ("_replace", Do::Own(|c| {
        let mut parts = collect(&plain(&c.all[0]))?;
        for (name, v) in c.kw.iter() {
            match ["sign", "digits", "exponent"].iter().position(|x| name.is(x)) {
                Some(i) if i < parts.len() => parts[i] = v.clone(),
                _ => return Err(type_error(&format!("Got unexpected field names: ['{}']", name.as_str()))),
            }
        }
        Ok(V::Inst(Instance::new(&class_of(&c.all[0]), tuple(parts))))
    })),
];

// What lib/decimal.py takes from here

// A class or a context by its name
pub fn decimal_part(name: &Str) -> R<V> {
    let state = state();
    let name = name.as_str();
    let templates = ["DefaultContext", "BasicContext", "ExtendedContext"];
    if let Some(i) = templates.iter().position(|x| *x == name) {
        return Ok(V::Obj(Rc::new(state.templates[i].clone())));
    }
    for class in [&state.decimal, &state.context, &state.tuple].into_iter().chain(state.errors.iter()) {
        if class.name().is(name) {
            return Ok(V::Class(class.clone()));
        }
    }
    Err(raise(k::ATTRIBUTE_ERROR, name))
}

pub fn decimal_getcontext() -> V {
    state().now.borrow().1.clone()
}

pub fn decimal_setcontext(v: &V) -> R<()> {
    let ctx = match context_of(v) {
        Ok(ctx) => ctx,
        Err(_) => return Err(type_error("argument must be a context")),
    };
    let next = if state().templates.iter().any(|t| Rc::ptr_eq(&t.0, &ctx.0)) {
        let own = ctx.copy();
        own.0.flags.set(0);
        (own.clone(), V::Obj(Rc::new(own)))
    } else {
        (ctx, v.clone())
    };
    let old = state().now.replace(next);
    drop(old);
    Ok(())
}
