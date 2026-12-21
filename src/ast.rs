// The syntax tree of the Python subset.

use std::rc::Rc;

pub enum FPart {
    Lit(String),
    // expression, conversion ('r', 's' or ' '), format spec
    Expr(Expr, char, String),
}

pub struct Comp {
    pub target: Expr,
    pub iter: Expr,
    pub ifs: Vec<Expr>,
}

pub enum Expr {
    Int(i64),
    Float(f64),
    Str(Rc<String>),
    FStr(Vec<FPart>),
    Bool(bool),
    None,
    Name(String),
    List(Vec<Expr>),
    Tuple(Vec<Expr>),
    Dict(Vec<(Expr, Expr)>),
    BinOp(Box<Expr>, String, Box<Expr>),
    Unary(String, Box<Expr>),
    Not(Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    Compare(Box<Expr>, Vec<(String, Expr)>),
    Call(Box<Expr>, Vec<Expr>, Vec<(String, Expr)>),
    Star(Box<Expr>),
    Attr(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Slice(Box<Expr>, Option<Box<Expr>>, Option<Box<Expr>>, Option<Box<Expr>>),
    Lambda(Rc<FuncDef>),
    IfExp(Box<Expr>, Box<Expr>, Box<Expr>),
    ListComp(Box<Expr>, Vec<Comp>),
    DictComp(Box<Expr>, Box<Expr>, Vec<Comp>),
}

pub struct Param {
    pub name: String,
    pub typ: Option<Expr>,
    pub default: Option<Expr>,
}

pub struct FuncDef {
    pub name: String,
    pub params: Vec<Param>,
    pub vararg: Option<String>,
    pub kwarg: Option<String>,
    pub returns: Option<Expr>,
    pub body: Vec<Stmt>,
}

pub struct Handler {
    pub typ: Option<Expr>,
    pub name: Option<String>,
    pub body: Vec<Stmt>,
}

pub struct Stmt {
    pub line: usize,
    pub kind: Kind,
}

pub enum Kind {
    Expr(Expr),
    Assign(Vec<Expr>, Expr),
    // name, annotation, value
    Annotated(Expr, Expr, Option<Expr>),
    AugAssign(Expr, String, Expr),
    If(Expr, Vec<Stmt>, Vec<Stmt>),
    While(Expr, Vec<Stmt>, Vec<Stmt>),
    For(Expr, Expr, Vec<Stmt>, Vec<Stmt>),
    Def(Rc<FuncDef>),
    Class(String, Vec<Expr>, Vec<Stmt>),
    Return(Option<Expr>),
    Break,
    Continue,
    Pass,
    Global(Vec<String>),
    Nonlocal(Vec<String>),
    Try(Vec<Stmt>, Vec<Handler>, Vec<Stmt>, Vec<Stmt>),
    Raise(Option<Expr>),
    Assert(Expr, Option<Expr>),
    Del(Vec<Expr>),
    Import(String),
}
