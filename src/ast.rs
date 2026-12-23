// The syntax tree of Python.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

// A name. Equal names have equal numbers.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Sym(pub u32);

struct Names {
    texts: Vec<Rc<String>>,
    numbers: HashMap<String, u32>,
}

thread_local! {
    static NAMES: RefCell<Option<Names>> = const { RefCell::new(None) };
}

pub fn sym(text: &str) -> Sym {
    NAMES.with(|names| {
        let mut names = names.borrow_mut();
        if names.is_none() {
            *names = Some(Names { texts: Vec::new(), numbers: HashMap::new() });
        }
        match names.as_mut() {
            Some(names) => {
                if let Some(i) = names.numbers.get(text) {
                    return Sym(*i);
                }
                let i = names.texts.len() as u32;
                names.texts.push(Rc::new(text.to_string()));
                names.numbers.insert(text.to_string(), i);
                Sym(i)
            }
            None => Sym(0),
        }
    })
}

impl Sym {
    pub fn text(self) -> Rc<String> {
        NAMES.with(|names| match &*names.borrow() {
            Some(names) => names.texts[self.0 as usize].clone(),
            None => Rc::new(String::new()),
        })
    }

    pub fn is(self, text: &str) -> bool {
        self.text().as_str() == text
    }
}

// A part of an f-string: text, or a value with its conversion ('r', 's', 'a' or ' ') and its format.
pub enum FPart {
    Lit(String),
    Value(Expr, char, Vec<FPart>),
}

// `for target in iter if .. if ..` of a comprehension
pub struct For {
    pub target: Expr,
    pub iter: Expr,
    pub ifs: Vec<Expr>,
    pub is_async: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum CompKind {
    List,
    Set,
    Dict,
    Gen,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ArgKind {
    Pos,
    Star,
    Kw(Sym),
    DStar,
}

pub struct Arg {
    pub kind: ArgKind,
    pub value: Expr,
}

pub struct Expr {
    pub line: usize,
    // Each expression of the program has a number of its own.
    pub id: usize,
    pub k: Ex,
}

pub enum Ex {
    Int(i64),
    // The digits of an int that has more than 64 bits, and their base.
    Big(String, u32),
    Float(f64),
    Imag(f64),
    Str(Rc<String>),
    Bytes(Rc<Vec<u8>>),
    FStr(Vec<FPart>),
    Bool(bool),
    None,
    Ellipsis,
    Name(Sym),
    List(Vec<Expr>),
    Tuple(Vec<Expr>),
    Set(Vec<Expr>),
    // `**x` has no key.
    Dict(Vec<(Option<Expr>, Expr)>),
    Bin(Box<Expr>, &'static str, Box<Expr>),
    Un(&'static str, Box<Expr>),
    And(Vec<Expr>),
    Or(Vec<Expr>),
    Cmp(Box<Expr>, Vec<(&'static str, Expr)>),
    Call(Box<Expr>, Vec<Arg>),
    Star(Box<Expr>),
    Attr(Box<Expr>, Sym),
    Index(Box<Expr>, Box<Expr>),
    Slice(Option<Box<Expr>>, Option<Box<Expr>>, Option<Box<Expr>>),
    Lambda(Rc<Def>),
    IfExp(Box<Expr>, Box<Expr>, Box<Expr>),
    // The item (a dict's has a value too), and the loops
    Comp(CompKind, Rc<Expr>, Option<Box<Expr>>, Rc<Vec<For>>),
    Yield(Option<Box<Expr>>),
    YieldFrom(Box<Expr>),
    Await(Box<Expr>),
    Walrus(Sym, Box<Expr>),
}

#[derive(Clone, Copy, PartialEq)]
pub enum ParamKind {
    PosOnly,
    Normal,
    VarPos,
    KwOnly,
    VarKw,
}

pub struct Param {
    pub name: Sym,
    pub kind: ParamKind,
    pub default: Option<Expr>,
    pub typ: Option<Expr>,
}

pub struct Def {
    pub name: Sym,
    pub line: usize,
    pub id: usize,
    pub params: Vec<Param>,
    pub returns: Option<Expr>,
    pub decorators: Vec<Expr>,
    pub body: Vec<Stmt>,
    pub is_async: bool,
    // The variables of the type parameters
    pub types: Vec<Expr>,
}

pub struct Class {
    pub name: Sym,
    #[allow(dead_code)]
    pub line: usize,
    pub id: usize,
    // The bases, and keywords such as metaclass=
    pub bases: Vec<Arg>,
    pub decorators: Vec<Expr>,
    pub body: Vec<Stmt>,
}

pub struct Handler {
    pub line: usize,
    pub typ: Option<Expr>,
    pub name: Option<Sym>,
    pub body: Vec<Stmt>,
}

pub enum Pattern {
    // `_`, or a name to bind
    Any(Option<Sym>),
    Value(Expr),
    // The items, of which one may be `*rest`
    Seq(Vec<Pattern>),
    Rest(Option<Sym>),
    Map(Vec<(Expr, Pattern)>, Option<Sym>),
    Class(Expr, Vec<Pattern>, Vec<(Sym, Pattern)>),
    Or(Vec<Pattern>),
    As(Box<Pattern>, Sym),
}

pub struct Case {
    pub line: usize,
    pub pattern: Pattern,
    pub guard: Option<Expr>,
    pub body: Vec<Stmt>,
}

pub struct Stmt {
    pub line: usize,
    pub k: St,
}

pub enum St {
    Expr(Expr),
    Assign(Vec<Expr>, Expr),
    Annotated(Expr, Expr, Option<Expr>),
    Aug(Expr, &'static str, Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    While(Expr, Vec<Stmt>, Vec<Stmt>),
    For(Expr, Expr, Vec<Stmt>, Vec<Stmt>, bool),
    Def(Rc<Def>),
    Class(Rc<Class>),
    Return(Option<Expr>),
    Break,
    Continue,
    Pass,
    Global(Vec<Sym>),
    Nonlocal(Vec<Sym>),
    Try(Vec<Stmt>, Vec<Handler>, Vec<Stmt>, Vec<Stmt>),
    Raise(Option<Expr>, Option<Expr>),
    Assert(Expr, Option<Expr>),
    Del(Vec<Expr>),
    // The path of each module, and its other name
    Import(Vec<(String, Option<Sym>)>),
    // The dots, the module, and the names. No names stand for `*`.
    From(usize, String, Vec<(Sym, Option<Sym>)>),
    With(Vec<(Expr, Option<Expr>)>, Vec<Stmt>, bool),
    Match(Expr, Vec<Case>),
}
