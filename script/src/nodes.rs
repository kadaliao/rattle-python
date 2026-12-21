// The syntax tree as values, which the library's `ast` turns into its nodes. A node is a tuple of its class's name,
// its line and the values of its fields; a tuple is always a node.

use crate::ast::*;
use rt::{List, Str, V};

fn text(s: &str) -> V {
    V::Str(Str::new(s))
}

fn name(n: Sym) -> V {
    text(&n.text())
}

fn list(items: Vec<V>) -> V {
    V::List(List::of(items))
}

fn node(class: &str, line: usize, fields: Vec<V>) -> V {
    let mut all = vec![text(class), V::Int(line as i64)];
    all.extend(fields);
    rt::tuple(all)
}

fn optional(e: &Option<Expr>) -> V {
    match e {
        Some(e) => expr(e),
        None => V::None,
    }
}

fn boxed(e: &Option<Box<Expr>>) -> V {
    match e {
        Some(e) => expr(e),
        None => V::None,
    }
}

fn optional_name(n: &Option<Sym>) -> V {
    match n {
        Some(n) => name(*n),
        None => V::None,
    }
}

fn exprs(items: &[Expr]) -> V {
    list(items.iter().map(expr).collect())
}

fn context(class: &str) -> V {
    node(class, 0, Vec::new())
}

fn operator(op: &str) -> V {
    node(match op {
        "+" => "Add",
        "-" => "Sub",
        "*" => "Mult",
        "@" => "MatMult",
        "/" => "Div",
        "//" => "FloorDiv",
        "%" => "Mod",
        "**" => "Pow",
        "<<" => "LShift",
        ">>" => "RShift",
        "&" => "BitAnd",
        "|" => "BitOr",
        "^" => "BitXor",
        "==" => "Eq",
        "!=" => "NotEq",
        "<" => "Lt",
        "<=" => "LtE",
        ">" => "Gt",
        ">=" => "GtE",
        "is" => "Is",
        "is not" => "IsNot",
        "in" => "In",
        _ => "NotIn",
    }, 0, Vec::new())
}

fn constant(line: usize, v: V) -> V {
    node("Constant", line, vec![v, V::None])
}

fn negative(line: usize, v: V) -> V {
    node("UnaryOp", line, vec![node("USub", 0, Vec::new()), constant(line, v)])
}

fn format(line: usize, items: &[FPart]) -> V {
    let mut out = Vec::new();
    for p in items.iter() {
        out.push(match p {
            FPart::Lit(s) => constant(line, text(s)),
            FPart::Value(e, how, spec) => node("FormattedValue", line, vec![
                expr(e), V::Int(if *how == ' ' { -1 } else { *how as i64 }),
                if spec.is_empty() { V::None } else { format(line, spec) },
            ]),
        });
    }
    node("JoinedStr", line, vec![list(out)])
}

fn generators(fors: &[For]) -> V {
    list(fors.iter().map(|f| node("comprehension", 0, vec![
        target(&f.target, "Store"), expr(&f.iter), exprs(&f.ifs), V::Int(f.is_async as i64),
    ])).collect())
}

fn keywords(args: &[Arg]) -> (V, V) {
    let (mut plain, mut named) = (Vec::new(), Vec::new());
    for a in args.iter() {
        let line = a.value.line;
        match a.kind {
            ArgKind::Pos => plain.push(expr(&a.value)),
            ArgKind::Star => plain.push(node("Starred", line, vec![expr(&a.value), context("Load")])),
            ArgKind::Kw(n) => named.push(node("keyword", line, vec![name(n), expr(&a.value)])),
            ArgKind::DStar => named.push(node("keyword", line, vec![V::None, expr(&a.value)])),
        }
    }
    (list(plain), list(named))
}

fn params(def: &Def) -> V {
    let (mut only, mut plain, mut named, mut named_defaults, mut defaults) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut rest, mut more) = (V::None, V::None);
    for p in def.params.iter() {
        let arg = node("arg", def.line, vec![name(p.name), optional(&p.typ), V::None]);
        match p.kind {
            ParamKind::PosOnly => only.push(arg),
            ParamKind::Normal => plain.push(arg),
            ParamKind::VarPos => rest = arg,
            ParamKind::KwOnly => {
                named.push(arg);
                named_defaults.push(optional(&p.default));
            }
            ParamKind::VarKw => more = arg,
        }
        if let (ParamKind::PosOnly | ParamKind::Normal, Some(d)) = (p.kind, &p.default) {
            defaults.push(expr(d));
        }
    }
    node("arguments", 0, vec![list(only), list(plain), rest, list(named), list(named_defaults), more, list(defaults)])
}

fn expr(e: &Expr) -> V {
    target(e, "Load")
}

// An expression that is read, set or deleted
fn target(e: &Expr, how: &str) -> V {
    let line = e.line;
    match &e.k {
        Ex::Int(i) if *i < 0 => match rt::neg_v(&V::Int(*i)) {
            Ok(v) => negative(line, v),
            Err(_) => constant(line, V::Int(*i)),
        },
        Ex::Int(i) => constant(line, V::Int(*i)),
        Ex::Big(digits, base) => constant(line, rt::parse_int(&Str::new(digits), *base as i64).unwrap_or(V::None)),
        Ex::Float(x) if *x < 0.0 => negative(line, V::Float(-*x)),
        Ex::Float(x) => constant(line, V::Float(*x)),
        Ex::Imag(x) => constant(line, rt::complex(0.0, *x)),
        Ex::Str(s) => constant(line, text(s)),
        Ex::Bytes(b) => constant(line, V::Bytes(b.clone())),
        Ex::FStr(items) => format(line, items),
        Ex::Bool(b) => constant(line, V::Bool(*b)),
        Ex::None => constant(line, V::None),
        Ex::Ellipsis => constant(line, V::Ellipsis),
        Ex::Name(n) => node("Name", line, vec![name(*n), context(how)]),
        Ex::List(items) => node("List", line, vec![list(items.iter().map(|x| target(x, how)).collect()), context(how)]),
        Ex::Tuple(items) => node("Tuple", line, vec![list(items.iter().map(|x| target(x, how)).collect()), context(how)]),
        Ex::Set(items) => node("Set", line, vec![exprs(items)]),
        Ex::Dict(items) => node("Dict", line, vec![
            list(items.iter().map(|(k, _)| optional(k)).collect()), list(items.iter().map(|(_, v)| expr(v)).collect()),
        ]),
        Ex::Bin(a, op, b) => node("BinOp", line, vec![expr(a), operator(op), expr(b)]),
        Ex::Un(op, a) => node("UnaryOp", line, vec![
            node(match *op {
                "-" => "USub",
                "+" => "UAdd",
                "~" => "Invert",
                _ => "Not",
            }, 0, Vec::new()),
            expr(a),
        ]),
        Ex::And(items) => node("BoolOp", line, vec![context("And"), exprs(items)]),
        Ex::Or(items) => node("BoolOp", line, vec![context("Or"), exprs(items)]),
        Ex::Cmp(a, more) => node("Compare", line, vec![
            expr(a), list(more.iter().map(|(op, _)| operator(op)).collect()), list(more.iter().map(|(_, x)| expr(x)).collect()),
        ]),
        Ex::Call(f, args) => {
            let (plain, named) = keywords(args);
            node("Call", line, vec![expr(f), plain, named])
        }
        Ex::Star(x) => node("Starred", line, vec![target(x, how), context(how)]),
        Ex::Attr(x, n) => node("Attribute", line, vec![expr(x), name(*n), context(how)]),
        Ex::Index(x, key) => node("Subscript", line, vec![expr(x), expr(key), context(how)]),
        Ex::Slice(a, b, c) => node("Slice", line, vec![boxed(a), boxed(b), boxed(c)]),
        Ex::Lambda(def) => {
            let body = match def.body.first() {
                Some(Stmt { k: St::Return(Some(e)), .. }) => expr(e),
                _ => V::None,
            };
            node("Lambda", line, vec![params(def), body])
        }
        Ex::IfExp(c, a, b) => node("IfExp", line, vec![expr(c), expr(a), expr(b)]),
        Ex::Comp(CompKind::Dict, item, value, fors) => node("DictComp", line, vec![expr(item), boxed(value), generators(fors)]),
        Ex::Comp(kind, item, _, fors) => node(match kind {
            CompKind::List => "ListComp",
            CompKind::Set => "SetComp",
            _ => "GeneratorExp",
        }, line, vec![expr(item), generators(fors)]),
        Ex::Yield(v) => node("Yield", line, vec![boxed(v)]),
        Ex::YieldFrom(v) => node("YieldFrom", line, vec![expr(v)]),
        Ex::Await(v) => node("Await", line, vec![expr(v)]),
        Ex::Walrus(n, v) => node("NamedExpr", line, vec![node("Name", line, vec![name(*n), context("Store")]), expr(v)]),
    }
}

fn pattern(p: &Pattern) -> V {
    match p {
        Pattern::Any(n) => node("MatchAs", 0, vec![V::None, optional_name(n)]),
        Pattern::Value(e) => match e.k {
            Ex::None => node("MatchSingleton", e.line, vec![V::None]),
            Ex::Bool(b) => node("MatchSingleton", e.line, vec![V::Bool(b)]),
            _ => node("MatchValue", e.line, vec![expr(e)]),
        },
        Pattern::Seq(items) => node("MatchSequence", 0, vec![list(items.iter().map(pattern).collect())]),
        Pattern::Rest(n) => node("MatchStar", 0, vec![optional_name(n)]),
        Pattern::Map(items, rest) => node("MatchMapping", 0, vec![
            list(items.iter().map(|(k, _)| expr(k)).collect()), list(items.iter().map(|(_, x)| pattern(x)).collect()), optional_name(rest),
        ]),
        Pattern::Class(class, items, named) => node("MatchClass", 0, vec![
            expr(class), list(items.iter().map(pattern).collect()), list(named.iter().map(|(n, _)| name(*n)).collect()),
            list(named.iter().map(|(_, x)| pattern(x)).collect()),
        ]),
        Pattern::Or(items) => node("MatchOr", 0, vec![list(items.iter().map(pattern).collect())]),
        Pattern::As(x, n) => node("MatchAs", 0, vec![pattern(x), name(*n)]),
    }
}

pub fn stmts(body: &[Stmt]) -> V {
    list(body.iter().map(stmt).collect())
}

fn stmt(s: &Stmt) -> V {
    let line = s.line;
    match &s.k {
        St::Expr(e) => node("Expr", line, vec![expr(e)]),
        St::Assign(targets, v) => node("Assign", line, vec![list(targets.iter().map(|t| target(t, "Store")).collect()), expr(v), V::None]),
        St::Annotated(t, typ, v) => node("AnnAssign", line, vec![
            target(t, "Store"), expr(typ), optional(v), V::Int(matches!(t.k, Ex::Name(_)) as i64),
        ]),
        St::Aug(t, op, v) => node("AugAssign", line, vec![target(t, "Store"), operator(op), expr(v)]),
        St::If(c, a, b) => node("If", line, vec![expr(c), stmts(a), stmts(b)]),
        St::While(c, a, b) => node("While", line, vec![expr(c), stmts(a), stmts(b)]),
        St::For(t, it, a, b, is_async) => node(if *is_async { "AsyncFor" } else { "For" }, line, vec![
            target(t, "Store"), expr(it), stmts(a), stmts(b), V::None,
        ]),
        St::Def(def) => node(if def.is_async { "AsyncFunctionDef" } else { "FunctionDef" }, def.line, vec![
            name(def.name), params(def), stmts(&def.body), exprs(&def.decorators), optional(&def.returns), V::None, list(Vec::new()),
        ]),
        St::Class(class) => {
            let (bases, named) = keywords(&class.bases);
            node("ClassDef", class.line, vec![name(class.name), bases, named, stmts(&class.body), exprs(&class.decorators), list(Vec::new())])
        }
        St::Return(v) => node("Return", line, vec![optional(v)]),
        St::Break => node("Break", line, Vec::new()),
        St::Continue => node("Continue", line, Vec::new()),
        St::Pass => node("Pass", line, Vec::new()),
        St::Global(names) => node("Global", line, vec![list(names.iter().map(|n| name(*n)).collect())]),
        St::Nonlocal(names) => node("Nonlocal", line, vec![list(names.iter().map(|n| name(*n)).collect())]),
        St::Try(a, handlers, b, c) => {
            let handlers = handlers.iter().map(|h| {
                node("ExceptHandler", h.line, vec![optional(&h.typ), optional_name(&h.name), stmts(&h.body)])
            }).collect();
            node("Try", line, vec![stmts(a), list(handlers), stmts(b), stmts(c)])
        }
        St::Raise(v, cause) => node("Raise", line, vec![optional(v), optional(cause)]),
        St::Assert(c, message) => node("Assert", line, vec![expr(c), optional(message)]),
        St::Del(items) => node("Delete", line, vec![list(items.iter().map(|t| target(t, "Del")).collect())]),
        St::Import(items) => node("Import", line, vec![
            list(items.iter().map(|(path, other)| node("alias", line, vec![text(path), optional_name(other)])).collect()),
        ]),
        St::From(dots, path, names) => {
            let all = if names.is_empty() {
                vec![node("alias", line, vec![text("*"), V::None])]
            } else {
                names.iter().map(|(n, other)| node("alias", line, vec![name(*n), optional_name(other)])).collect()
            };
            node("ImportFrom", line, vec![if path.is_empty() { V::None } else { text(path) }, list(all), V::Int(*dots as i64)])
        }
        St::With(items, body, is_async) => {
            let items = items.iter().map(|(e, t)| node("withitem", 0, vec![expr(e), match t {
                Some(t) => target(t, "Store"),
                None => V::None,
            }])).collect();
            node(if *is_async { "AsyncWith" } else { "With" }, line, vec![list(items), stmts(body), V::None])
        }
        St::Match(e, cases) => {
            let cases = cases.iter().map(|c| node("match_case", 0, vec![pattern(&c.pattern), optional(&c.guard), stmts(&c.body)])).collect();
            node("Match", line, vec![expr(e), list(cases)])
        }
    }
}
