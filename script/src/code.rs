// What the machine runs.

use rt::*;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq)]
pub enum Here {
    Globals,
    Locals,
    Vars,
    Dir,
    Exec,
    Eval,
}

// An instruction. `slot` is the place of a local variable, `label` one of the labels, and `name` a constant.
#[derive(Clone, Copy)]
pub enum I {
    Const(u32),
    Pop,
    Dup,
    LoadSlot(u32),
    StoreSlot(u32),
    DeleteSlot(u32),
    LoadCell(u32),
    StoreCell(u32),
    DeleteCell(u32),
    // A name of a class body that the function around has: the name, and the cell
    LoadClassCell(u32, u32),
    LoadName(u32),
    StoreName(u32),
    DeleteName(u32),
    LoadGlobal(u32),
    StoreGlobal(u32),
    DeleteGlobal(u32),
    Attr(u32),
    StoreAttr(u32),
    DeleteAttr(u32),
    Item,
    StoreItem,
    DeleteItem,
    Slice,
    Bin(Op),
    InPlace(Op),
    Neg,
    Pos,
    Invert,
    Not,
    Rich(&'static str),
    In,
    NotIn,
    Is,
    IsNot,
    Jump(u32),
    IfFalse(u32),
    IfTrue(u32),
    // These leave the value if they jump.
    FalseOr(u32),
    TrueOr(u32),
    List(u32),
    Tuple(u32),
    Set(u32),
    Dict(u32),
    // Add to the display below the value on the stack.
    Append,
    Extend,
    AddItem,
    Merge,
    ListTuple,
    ListSet,
    Iter,
    // Loops have places of their own.
    Each(u32),
    Step(u32, u32),
    EndEach(u32),
    AsyncIter,
    // Waits for the next item of the iterator in a slot, or goes to the label.
    AsyncStep(u32, u32),
    Call(u32),
    // The count of all arguments, and the constant with the names of the last ones
    CallNames(u32, u32),
    // The name, and the count of arguments after the object
    CallMethod(u32, u32),
    NewArgs,
    AddArg,
    AddArgs,
    AddKeyword(u32),
    AddKeywords,
    CallArgs,
    CallHere(Here, u32),
    Super,
    // A function of the code, with how many defaults, and whether annotations are on the stack too
    Func(u32, u32, bool),
    Class(u32),
    Comp(u32),
    Format(char, bool),
    Join(u32),
    Unpack(u32),
    UnpackStar(u32, u32),
    Return,
    Yield,
    YieldFrom,
    Await,
    Block(u32),
    EndBlock,
    // The exception that is handled
    Caught,
    Matches,
    EndCaught,
    RaiseAgain,
    Raise,
    RaiseFrom,
    RaiseLast,
    // Whether an `assert` has a message
    Assert(bool),
    Enter(u32, bool),
    // The manager's slot, whether it is asynchronous, and whether there is an exception
    Exit(u32, bool, bool),
    Import(u32),
    // The first part of the path
    ImportTop(u32),
    // The dots
    ImportFrom(u32, u32),
    ImportName(u32),
    ImportAll,
    // The first slot for the items, how many there are, where the starred one is, and where to go if it doesn't match
    MatchItems(u32, u32, bool, u32),
    MatchMap(u32, u32, u32),
    MatchRest(u32),
    MatchClass(u32, u32, u32),
    MatchAttr(u32, u32),
    Annotations,
    Show,
}

pub struct Code {
    pub sig: &'static Sig,
    pub qualname: Str,
    pub ops: Vec<I>,
    pub labels: Vec<u32>,
    pub consts: Vec<V>,
    // The functions, classes and comprehensions within, and which cells they get
    pub inner: Vec<(Rc<Code>, Vec<u32>)>,
    // The names of the local variables; other slots have none.
    pub names: Vec<Str>,
    pub slots: usize,
    pub loops: usize,
    // The names of the cells that it makes and then those that it is given, and how many it makes
    pub cells: Vec<Str>,
    pub own: usize,
    // Which parameters are cells: slot and cell
    pub moved: Vec<(u32, u32)>,
    pub doc: V,
    pub is_generator: bool,
    pub is_async: bool,
    // Whether it has something to do when nobody asks for the rest
    pub tidy: bool,
}
