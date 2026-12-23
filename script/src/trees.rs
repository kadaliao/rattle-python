// The way back from nodes.rs: what `compile` makes of the nodes of `ast`. Names may be any text there.

use crate::ast::*;
use rt::{collect, getattr, getattr_or, intern, raise, str_of, type_error, type_name, V, R};
use std::cell::Cell;
use std::rc::Rc;

thread_local! {
    // The parser gives each expression a number too.
    static NEXT: Cell<usize> = const { Cell::new(1 << 40) };
}

fn next() -> usize {
    NEXT.with(|n| {
        let id = n.get();
        n.set(id.wrapping_add(1));
        id
    })
}

fn new(line: usize, k: Ex) -> Expr {
    Expr { line, id: next(), k }
}

// A field that must be there
fn field(v: &V, name: &str) -> R<V> {
    match getattr_or(v, intern(name), Some(V::None))? {
        Some(V::None) | None => Err(type_error(&format!("required field \"{}\" missing from {}", name, type_name(v)))),
        Some(x) => Ok(x),
    }
}

fn optional(v: &V, name: &str) -> R<Option<V>> {
    Ok(match getattr_or(v, intern(name), Some(V::None))? {
        Some(V::None) | None => None,
        found => found,
    })
}

fn items(v: &V, name: &str) -> R<Vec<V>> {
    match optional(v, name)? {
        Some(all) => collect(&all),
        None => Ok(Vec::new()),
    }
}

fn line_of(v: &V) -> R<usize> {
    Ok(match optional(v, "lineno")? {
        Some(V::Int(line)) => line.max(0) as usize,
        _ => 1,
    })
}

fn name_of(v: &V) -> R<Sym> {
    Ok(sym(str_of(v)?.as_str()))
}

fn name(v: &V, field_name: &str) -> R<Sym> {
    name_of(&field(v, field_name)?)
}

fn optional_name(v: &V, field_name: &str) -> R<Option<Sym>> {
    match optional(v, field_name)? {
        Some(n) => Ok(Some(name_of(&n)?)),
        None => Ok(None),
    }
}

fn operator(v: &V) -> R<&'static str> {
    Ok(match type_name(v).as_str() {
        "Add" => "+",
        "Sub" => "-",
        "Mult" => "*",
        "MatMult" => "@",
        "Div" => "/",
        "FloorDiv" => "//",
        "Mod" => "%",
        "Pow" => "**",
        "LShift" => "<<",
        "RShift" => ">>",
        "BitAnd" => "&",
        "BitOr" => "|",
        "BitXor" => "^",
        "Eq" => "==",
        "NotEq" => "!=",
        "Lt" => "<",
        "LtE" => "<=",
        "Gt" => ">",
        "GtE" => ">=",
        "Is" => "is",
        "IsNot" => "is not",
        "In" => "in",
        "NotIn" => "not in",
        "USub" => "-",
        "UAdd" => "+",
        "Invert" => "~",
        "Not" => "not",
        other => return Err(type_error(&format!("expected some sort of operator, but got {}", other))),
    })
}

fn constant(line: usize, v: &V) -> R<Expr> {
    Ok(new(line, match v {
        V::None => Ex::None,
        V::Bool(b) => Ex::Bool(*b),
        V::Int(i) => Ex::Int(*i),
        V::Big(_) => Ex::Big(rt::text(v)?.as_str().to_string(), 10),
        V::Float(x) => Ex::Float(*x),
        V::Str(s) => Ex::Str(Rc::new(s.as_str().to_string())),
        V::Bytes(b) => Ex::Bytes(b.clone()),
        V::Ellipsis => Ex::Ellipsis,
        V::Tuple(_) | V::Frozen(_) => {
            let mut parts = Vec::new();
            for x in collect(v)? {
                parts.push(constant(line, &x)?);
            }
            if let V::Tuple(_) = v {
                Ex::Tuple(parts)
            } else {
                let set = new(line, Ex::List(parts));
                Ex::Call(Box::new(new(line, Ex::Name(sym("frozenset")))), vec![Arg { kind: ArgKind::Pos, value: set }])
            }
        }
        _ => {
            let imag = getattr_or(v, intern("imag"), None)?;
            let real = getattr_or(v, intern("real"), None)?;
            match (real, imag) {
                (Some(V::Float(real)), Some(V::Float(imag))) => {
                    let (a, b) = (new(line, Ex::Float(real)), new(line, Ex::Imag(imag)));
                    Ex::Bin(Box::new(a), "+", Box::new(b))
                }
                _ => return Err(type_error(&format!("got an invalid type in Constant: {}", type_name(v)))),
            }
        }
    }))
}

fn expr_field(v: &V, name: &str) -> R<Expr> {
    expr(&field(v, name)?)
}

fn boxed(v: &V, name: &str) -> R<Box<Expr>> {
    Ok(Box::new(expr_field(v, name)?))
}

fn optional_expr(v: &V, name: &str) -> R<Option<Expr>> {
    match optional(v, name)? {
        Some(x) => Ok(Some(expr(&x)?)),
        None => Ok(None),
    }
}

fn optional_box(v: &V, name: &str) -> R<Option<Box<Expr>>> {
    Ok(optional_expr(v, name)?.map(Box::new))
}

fn exprs(v: &V, name: &str) -> R<Vec<Expr>> {
    let mut out = Vec::new();
    for x in items(v, name)? {
        out.push(expr(&x)?);
    }
    Ok(out)
}

fn formatted(v: &V) -> R<FPart> {
    let how = match optional(v, "conversion")? {
        Some(V::Int(code)) if code > 0 => (code as u8) as char,
        _ => ' ',
    };
    let spec = match optional(v, "format_spec")? {
        Some(spec) => format(&spec)?,
        None => Vec::new(),
    };
    Ok(FPart::Value(expr_field(v, "value")?, how, spec))
}

// The parts of a JoinedStr. Any expression that gives a text may be one.
fn format(v: &V) -> R<Vec<FPart>> {
    let mut out = Vec::new();
    for x in items(v, "values")? {
        out.push(match type_name(&x).as_str() {
            "Constant" => match getattr(&x, intern("value"))? {
                V::Str(s) => FPart::Lit(s.as_str().to_string()),
                _ => FPart::Value(expr(&x)?, ' ', Vec::new()),
            },
            "FormattedValue" => formatted(&x)?,
            _ => FPart::Value(expr(&x)?, ' ', Vec::new()),
        });
    }
    Ok(out)
}

fn arguments(v: &V, plain: &str) -> R<Vec<Arg>> {
    let mut out = Vec::new();
    for x in items(v, plain)? {
        out.push(if type_name(&x).as_str() == "Starred" {
            Arg { kind: ArgKind::Star, value: expr_field(&x, "value")? }
        } else {
            Arg { kind: ArgKind::Pos, value: expr(&x)? }
        });
    }
    for x in items(v, "keywords")? {
        out.push(Arg {
            kind: match optional_name(&x, "arg")? {
                Some(n) => ArgKind::Kw(n),
                None => ArgKind::DStar,
            },
            value: expr_field(&x, "value")?,
        });
    }
    Ok(out)
}

fn param(v: &V, kind: ParamKind) -> R<Param> {
    Ok(Param { name: name(v, "arg")?, kind, default: None, typ: optional_expr(v, "annotation")? })
}

fn params(v: &V) -> R<Vec<Param>> {
    let mut out = Vec::new();
    for x in items(v, "posonlyargs")? {
        out.push(param(&x, ParamKind::PosOnly)?);
    }
    for x in items(v, "args")? {
        out.push(param(&x, ParamKind::Normal)?);
    }
    let defaults = exprs(v, "defaults")?;
    if defaults.len() > out.len() {
        return Err(rt::value_error("more positional defaults than args on arguments"));
    }
    let first = out.len() - defaults.len();
    for (p, d) in out[first..].iter_mut().zip(defaults) {
        p.default = Some(d);
    }
    if let Some(x) = optional(v, "vararg")? {
        out.push(param(&x, ParamKind::VarPos)?);
    }
    let mut named_defaults = items(v, "kw_defaults")?.into_iter();
    for x in items(v, "kwonlyargs")? {
        let mut p = param(&x, ParamKind::KwOnly)?;
        if let Some(d) = named_defaults.next() {
            if !matches!(d, V::None) {
                p.default = Some(expr(&d)?);
            }
        }
        out.push(p);
    }
    if let Some(x) = optional(v, "kwarg")? {
        out.push(param(&x, ParamKind::VarKw)?);
    }
    Ok(out)
}

fn generators(v: &V) -> R<Rc<Vec<For>>> {
    let mut out = Vec::new();
    for x in items(v, "generators")? {
        out.push(For {
            target: expr_field(&x, "target")?,
            iter: expr_field(&x, "iter")?,
            ifs: exprs(&x, "ifs")?,
            is_async: !matches!(optional(&x, "is_async")?, None | Some(V::Int(0) | V::Bool(false))),
        });
    }
    Ok(Rc::new(out))
}

fn comprehension(v: &V, kind: CompKind) -> R<Ex> {
    if kind == CompKind::Dict {
        return Ok(Ex::Comp(kind, Rc::new(expr_field(v, "key")?), Some(boxed(v, "value")?), generators(v)?));
    }
    Ok(Ex::Comp(kind, Rc::new(expr_field(v, "elt")?), None, generators(v)?))
}

fn pairs(v: &V) -> R<Vec<(Option<Expr>, Expr)>> {
    let values = exprs(v, "values")?;
    let mut out = Vec::new();
    for (key, value) in items(v, "keys")?.iter().zip(values) {
        out.push((if let V::None = key { None } else { Some(expr(key)?) }, value));
    }
    Ok(out)
}

fn compared(v: &V) -> R<Ex> {
    let mut more = Vec::new();
    for (op, x) in items(v, "ops")?.iter().zip(exprs(v, "comparators")?) {
        more.push((operator(op)?, x));
    }
    Ok(Ex::Cmp(boxed(v, "left")?, more))
}

fn lambda(v: &V, line: usize) -> R<Ex> {
    let body = vec![Stmt { line, k: St::Return(Some(expr_field(v, "body")?)) }];
    Ok(Ex::Lambda(Rc::new(Def {
        name: sym("<lambda>"), line, id: next(), params: params(&field(v, "args")?)?, returns: None, decorators: Vec::new(), body, is_async: false,
        types: Vec::new(),
    })))
}

pub fn expr(v: &V) -> R<Expr> {
    let line = line_of(v)?;
    let class = type_name(v);
    let k = match class.as_str() {
        "Constant" => return constant(line, &getattr(v, intern("value"))?),
        "Name" => match name(v, "id")? {
            n if n.is("None") || n.is("True") || n.is("False") => {
                return Err(rt::value_error(&format!("identifier field can't represent '{}' constant", n.text())));
            }
            n => Ex::Name(n),
        },
        "List" => Ex::List(exprs(v, "elts")?),
        "Tuple" => Ex::Tuple(exprs(v, "elts")?),
        "Set" => Ex::Set(exprs(v, "elts")?),
        "Dict" => Ex::Dict(pairs(v)?),
        "BinOp" => Ex::Bin(boxed(v, "left")?, operator(&field(v, "op")?)?, boxed(v, "right")?),
        "UnaryOp" => Ex::Un(operator(&field(v, "op")?)?, boxed(v, "operand")?),
        "BoolOp" => {
            let values = exprs(v, "values")?;
            if type_name(&field(v, "op")?).as_str() == "And" { Ex::And(values) } else { Ex::Or(values) }
        }
        "Compare" => compared(v)?,
        "Call" => Ex::Call(boxed(v, "func")?, arguments(v, "args")?),
        "Starred" => Ex::Star(boxed(v, "value")?),
        "Attribute" => Ex::Attr(boxed(v, "value")?, name(v, "attr")?),
        "Subscript" => Ex::Index(boxed(v, "value")?, boxed(v, "slice")?),
        "Slice" => Ex::Slice(optional_box(v, "lower")?, optional_box(v, "upper")?, optional_box(v, "step")?),
        "Lambda" => lambda(v, line)?,
        "IfExp" => Ex::IfExp(boxed(v, "test")?, boxed(v, "body")?, boxed(v, "orelse")?),
        _ => return Ok(new(line, more(v, class.as_str())?)),
    };
    Ok(new(line, k))
}

fn more(v: &V, class: &str) -> R<Ex> {
    Ok(match class {
        "JoinedStr" => Ex::FStr(format(v)?),
        "FormattedValue" => Ex::FStr(vec![formatted(v)?]),
        "ListComp" => comprehension(v, CompKind::List)?,
        "SetComp" => comprehension(v, CompKind::Set)?,
        "GeneratorExp" => comprehension(v, CompKind::Gen)?,
        "DictComp" => comprehension(v, CompKind::Dict)?,
        "Yield" => Ex::Yield(optional_box(v, "value")?),
        "YieldFrom" => Ex::YieldFrom(boxed(v, "value")?),
        "Await" => Ex::Await(boxed(v, "value")?),
        "NamedExpr" => Ex::Walrus(name(&field(v, "target")?, "id")?, boxed(v, "value")?),
        other => return Err(type_error(&format!("expected some sort of expr, but got {}", other))),
    })
}

fn patterns(v: &V, name: &str) -> R<Vec<Pattern>> {
    let mut out = Vec::new();
    for x in items(v, name)? {
        out.push(pattern(&x)?);
    }
    Ok(out)
}

fn pattern(v: &V) -> R<Pattern> {
    let line = line_of(v)?;
    Ok(match type_name(v).as_str() {
        "MatchValue" => Pattern::Value(expr_field(v, "value")?),
        "MatchSingleton" => Pattern::Value(constant(line, &getattr(v, intern("value"))?)?),
        "MatchSequence" => Pattern::Seq(patterns(v, "patterns")?),
        "MatchStar" => Pattern::Rest(optional_name(v, "name")?),
        "MatchMapping" => {
            let keys = exprs(v, "keys")?;
            Pattern::Map(keys.into_iter().zip(patterns(v, "patterns")?).collect(), optional_name(v, "rest")?)
        }
        "MatchClass" => {
            let mut named = Vec::new();
            for (n, x) in items(v, "kwd_attrs")?.iter().zip(patterns(v, "kwd_patterns")?) {
                named.push((name_of(n)?, x));
            }
            Pattern::Class(expr_field(v, "cls")?, patterns(v, "patterns")?, named)
        }
        "MatchOr" => Pattern::Or(patterns(v, "patterns")?),
        "MatchAs" => match (optional(v, "pattern")?, optional_name(v, "name")?) {
            (Some(p), Some(n)) => Pattern::As(Box::new(pattern(&p)?), n),
            (_, n) => Pattern::Any(n),
        },
        other => return Err(type_error(&format!("expected some sort of pattern, but got {}", other))),
    })
}

fn cases(v: &V) -> R<Vec<Case>> {
    let mut out = Vec::new();
    for x in items(v, "cases")? {
        out.push(Case { line: 1, pattern: pattern(&field(&x, "pattern")?)?, guard: optional_expr(&x, "guard")?, body: stmts(&x, "body")? });
    }
    Ok(out)
}

fn handlers(v: &V) -> R<Vec<Handler>> {
    let mut out = Vec::new();
    for x in items(v, "handlers")? {
        out.push(Handler { line: line_of(&x)?, typ: optional_expr(&x, "type")?, name: optional_name(&x, "name")?, body: stmts(&x, "body")? });
    }
    Ok(out)
}

fn names(v: &V) -> R<Vec<Sym>> {
    let mut out = Vec::new();
    for x in items(v, "names")? {
        out.push(name_of(&x)?);
    }
    Ok(out)
}

pub fn stmts(v: &V, name: &str) -> R<Vec<Stmt>> {
    let mut out = Vec::new();
    for x in items(v, name)? {
        out.push(stmt(&x)?);
    }
    Ok(out)
}

fn function(v: &V, line: usize, is_async: bool) -> R<St> {
    Ok(St::Def(Rc::new(Def {
        name: name(v, "name")?, line, id: next(), params: params(&field(v, "args")?)?, returns: optional_expr(v, "returns")?,
        decorators: exprs(v, "decorator_list")?, body: stmts(v, "body")?, is_async, types: Vec::new(),
    })))
}

fn class(v: &V, line: usize) -> R<St> {
    Ok(St::Class(Rc::new(Class {
        name: name(v, "name")?, line, id: next(), bases: arguments(v, "bases")?, decorators: exprs(v, "decorator_list")?, body: stmts(v, "body")?,
    })))
}

fn import_from(v: &V) -> R<St> {
    let mut found = Vec::new();
    for x in items(v, "names")? {
        let n = name(&x, "name")?;
        if !n.is("*") {
            found.push((n, optional_name(&x, "asname")?));
        }
    }
    let path = match optional(v, "module")? {
        Some(path) => str_of(&path)?.as_str().to_string(),
        None => String::new(),
    };
    let dots = match optional(v, "level")? {
        Some(V::Int(dots)) => dots.max(0) as usize,
        _ => 0,
    };
    Ok(St::From(dots, path, found))
}

fn with(v: &V, is_async: bool) -> R<St> {
    let mut all = Vec::new();
    for x in items(v, "items")? {
        all.push((expr_field(&x, "context_expr")?, optional_expr(&x, "optional_vars")?));
    }
    Ok(St::With(all, stmts(v, "body")?, is_async))
}

fn stmt(v: &V) -> R<Stmt> {
    let line = line_of(v)?;
    let kind = type_name(v);
    let k = match kind.as_str() {
        "Expr" => St::Expr(expr_field(v, "value")?),
        "Assign" => St::Assign(exprs(v, "targets")?, expr_field(v, "value")?),
        "AnnAssign" => St::Annotated(expr_field(v, "target")?, expr_field(v, "annotation")?, optional_expr(v, "value")?),
        "AugAssign" => St::Aug(expr_field(v, "target")?, operator(&field(v, "op")?)?, expr_field(v, "value")?),
        "If" => St::If(expr_field(v, "test")?, stmts(v, "body")?, stmts(v, "orelse")?),
        "While" => St::While(expr_field(v, "test")?, stmts(v, "body")?, stmts(v, "orelse")?),
        "For" | "AsyncFor" => St::For(
            expr_field(v, "target")?, expr_field(v, "iter")?, stmts(v, "body")?, stmts(v, "orelse")?, kind.as_str() == "AsyncFor"),
        "FunctionDef" => function(v, line, false)?,
        "AsyncFunctionDef" => function(v, line, true)?,
        "ClassDef" => class(v, line)?,
        "Return" => St::Return(optional_expr(v, "value")?),
        "Break" => St::Break,
        "Continue" => St::Continue,
        "Pass" => St::Pass,
        "Global" => St::Global(names(v)?),
        "Nonlocal" => St::Nonlocal(names(v)?),
        "Try" => St::Try(stmts(v, "body")?, handlers(v)?, stmts(v, "orelse")?, stmts(v, "finalbody")?),
        "Raise" => St::Raise(optional_expr(v, "exc")?, optional_expr(v, "cause")?),
        "Assert" => St::Assert(expr_field(v, "test")?, optional_expr(v, "msg")?),
        "Delete" => St::Del(exprs(v, "targets")?),
        "Import" => {
            let mut all = Vec::new();
            for x in items(v, "names")? {
                all.push((str_of(&field(&x, "name")?)?.as_str().to_string(), optional_name(&x, "asname")?));
            }
            St::Import(all)
        }
        "ImportFrom" => import_from(v)?,
        "With" => with(v, false)?,
        "AsyncWith" => with(v, true)?,
        "Match" => St::Match(expr_field(v, "subject")?, cases(v)?),
        other => return Err(type_error(&format!("expected some sort of stmt, but got {}", other))),
    };
    Ok(Stmt { line, k })
}

// The statements of a whole tree, for a mode of `compile`
pub fn tree(v: &V, mode: &str) -> R<Vec<Stmt>> {
    let class = type_name(v);
    let wanted = match mode {
        "eval" => "Expression",
        "single" => "Interactive",
        _ => "Module",
    };
    if class.as_str() != wanted {
        return Err(raise(rt::k::TYPE_ERROR, &format!("expected {} node, got {}", wanted, class.as_str())));
    }
    if mode == "eval" {
        let body = expr_field(v, "body")?;
        return Ok(vec![Stmt { line: body.line, k: St::Expr(body) }]);
    }
    stmts(v, "body")
}
