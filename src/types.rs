// The types that the compiler finds for the values of a program, and the tables that it keeps.
//
// A type grows until it covers all values that reach a variable. What no narrower type covers is
// `Dyn`: a value that carries its type with it when the program runs.

use crate::ast::*;
use std::collections::HashMap;
use std::rc::Rc;

// The type of the items of a container, which all variables that share the container agree on.
pub type Slot = usize;

#[derive(Clone, PartialEq)]
pub enum Ty {
    // No value yet
    Bot,
    None,
    Bool,
    Int,
    Float,
    // An int or a float
    Num,
    Str,
    Dyn,
    Range,
    List(Slot),
    Set(Slot),
    Dict(Slot, Slot),
    Iter(Slot),
    // A tuple of any length whose items have one type, and a frozenset
    Row(Slot),
    Frozen(Slot),
    Tuple(Rc<Vec<Ty>>),
    // An object of a class of the program, or of one below it
    Inst(usize),
    // None, or a value of the type
    Opt(Rc<Ty>),
    // One function, class or module of the program, which takes no room
    Func(usize),
    Class(usize),
    Module(usize),
    // A function of the runtime, or one of its classes, by its place in a table
    Native(usize),
    // A method with its object, as in `add = items.append`. Only variables have this type.
    Method(Rc<Ty>, Sym),
}

pub enum Link {
    To(Slot),
    Is(Ty),
}

pub struct Var {
    pub name: Sym,
    pub unit: usize,
    pub ty: Ty,
    // Whether it is kept with the globals of the program
    pub global: bool,
    pub captured: bool,
    // Whether functions that share it keep it in a cell
    pub shared: bool,
    pub param: bool,
    // Whether it may be read before it has a value
    pub flagged: bool,
    pub sets: usize,
    pub looped: bool,
    pub first_set: usize,
    // For a name of a module: whether a statement sets it that is not in another one, like `if` or `try`
    pub firm: bool,
    // Whether the unit reads it before it may have its value, which for a module's name of a builtin is the builtin
    pub early: bool,
    pub first_use: usize,
    // The function or class that its only `def` or `class` gives it
    pub def: Option<usize>,
    pub class: Option<usize>,
    // Whether a comprehension has it
    pub comp: bool,
    // For a global: whether it has its value before any function runs
    pub sure: bool,
    // For a global: the literal that it always is
    pub literal: Option<String>,
    pub used: bool,
    // For a global of the library: whether anything reads it. Otherwise, the program goes without it.
    pub wanted: bool,
}

#[derive(Clone, Copy, PartialEq)]
pub enum UnitKind {
    Module,
    Def,
    Lambda,
    Gen,
}

pub struct Unit {
    pub kind: UnitKind,
    pub name: Sym,
    pub qual: String,
    pub module: usize,
    pub parent: Option<usize>,
    pub def: Rc<Def>,
    // For a generator expression
    pub fors: Option<Rc<Vec<For>>>,
    pub item: Option<Rc<Expr>>,
    pub expr_id: usize,
    pub names: HashMap<Sym, usize>,
    pub outside: Vec<Sym>,
    // The comprehension variables around it
    pub around: Vec<(Sym, usize)>,
    pub params: Vec<usize>,
    pub locals: Vec<usize>,
    // The variables of the functions around it that it uses, itself or through a function in it
    pub captures: Vec<usize>,
    // Those that it is given when it runs, once the types are known
    pub given: Vec<usize>,
    // The same as this pass finds them, for the next one
    pub needs: Vec<usize>,
    // The class whose body has it
    pub class: Option<usize>,
    pub is_gen: bool,
    // An async generator
    pub is_agen: bool,
    // Whether another one runs its body as a part of its own, and whether it is made as an object
    pub direct: bool,
    pub made: bool,
    // Whether it has something to do when it stops halfway
    pub tidy: bool,
    pub reached: bool,
    // Whether the program uses it as a value
    pub as_value: bool,
    pub ret: Ty,
    pub yields: Slot,
    pub falls: bool,
    // The variables that hold the defaults of parameters
    pub defaults: Vec<Option<usize>>,
    // The variable that holds the function as a value
    pub value: Option<usize>,
    pub uses_g: bool,
    // The units that it calls, and whether one of them may lead back to it
    pub calls: Vec<usize>,
    pub recursive: bool,
}

#[derive(Clone, PartialEq)]
pub enum Member {
    Method(usize),
    Static(usize),
    ClassMethod(usize),
    Property(usize, Option<usize>),
    Var(usize),
}

pub struct Field {
    pub name: Sym,
    pub ty: Ty,
}

pub struct ClassInfo {
    pub name: Sym,
    pub qual: String,
    pub module: usize,
    pub def: Rc<Class>,
    pub unit: usize,
    // Whether its objects are structs. The classes that come from each other share one struct,
    // that of `family`.
    pub fixed: bool,
    pub family: usize,
    pub base: Option<usize>,
    pub below: Vec<usize>,
    pub members: Vec<(Sym, Member)>,
    pub names: HashMap<Sym, usize>,
    // The variable that holds the class as a value
    pub value: usize,
    pub fields: Vec<Field>,
    // Whether objects of the family become dynamic values
    pub escapes: bool,
    pub needs_value: bool,
    pub as_value: bool,
    pub made: bool,
    // Whether its statement is in the program, and not left out as one that nothing reads
    pub stated: bool,
    // Whether it only stands for the classes below it, which the program uses together
    pub mixed: bool,
    // The class that stands for the objects of this one and of none below it
    pub only: Option<usize>,
}

// A class of the program by its module and name
pub type ClassKey = (usize, Sym);

pub struct Module {
    pub name: String,
    pub file: String,
    pub unit: usize,
    pub body: Rc<Def>,
    pub package: bool,
    pub scanned: bool,
    // The packages and modules in it that the program imports
    pub parts: Vec<(Sym, usize)>,
    pub used: bool,
    // Whether it comes with the compiler
    pub library: bool,
    pub as_value: bool,
    // Whether it looks at the annotations of functions and classes, which are texts otherwise
    pub hints: bool,
    // Whether it looks at them and has them as texts because of `from __future__ import annotations`
    pub hint_texts: bool,
    // Whether it may ask classes for their annotations
    pub asks_hints: bool,
    // Whether the program sets names in the dict that globals() gives
    pub open: bool,
    // Whether it puts another object in its place, in sys.modules
    pub replaced: bool,
}

pub fn is_copy(t: &Ty) -> bool {
    match t {
        Ty::Bot | Ty::None | Ty::Bool | Ty::Int | Ty::Float | Ty::Num | Ty::Range => true,
        Ty::Func(_) | Ty::Class(_) | Ty::Module(_) | Ty::Native(_) => true,
        Ty::Tuple(items) => items.iter().all(|x| is_copy(x)),
        Ty::Opt(x) => is_copy(x),
        _ => false,
    }
}

// Whether all values of a type are the same, so that it needs no variable
pub fn is_single(t: &Ty) -> bool {
    matches!(t, Ty::Func(_) | Ty::Class(_) | Ty::Module(_) | Ty::Native(_))
}

pub fn is_number(t: &Ty) -> bool {
    matches!(t, Ty::Bool | Ty::Int | Ty::Float | Ty::Num)
}

pub fn opt(t: Ty) -> Ty {
    match t {
        Ty::Dyn | Ty::None | Ty::Opt(_) => t,
        Ty::Bot => Ty::None,
        _ => Ty::Opt(Rc::new(t)),
    }
}

pub fn tuple_of(items: Vec<Ty>) -> Ty {
    if items.is_empty() || items.len() > 8 { Ty::Dyn } else { Ty::Tuple(Rc::new(items)) }
}
