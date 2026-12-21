// Runs Python that a program only has as text: `exec`, `eval`, `compile` and `ast`. A program that uses none of these
// goes without this library. It reads the text with the compiler's own parser, turns it into instructions for a small
// machine and runs those on the values of the runtime.

mod ast;
mod code;
mod compile;
mod lexer;
mod machine;
mod nodes;
mod parser;
mod scope;
mod trees;

use crate::ast::{Ex, Expr, St, Stmt};
use crate::code::Code;
use crate::machine::{Env, Frame};
use rt::*;
use std::rc::Rc;

fn syntax_error(message: &str, file: &str) -> Exc {
    let (line, message) = match message.strip_prefix("line ").and_then(|rest| rest.split_once(": ")) {
        Some((line, rest)) => (line.parse::<i64>().unwrap_or(1), rest),
        None => (1, message),
    };
    let place = tuple(vec![V::Str(Str::new(file)), V::Int(line), V::None, V::None]);
    raise_value(&new_exception(&builtin_class(k::SYNTAX_ERROR), &[V::Str(Str::new(message)), place]))
}

// The text of a program, which may be bytes
fn source_text(source: &V, what: &str) -> R<Str> {
    match plain(source) {
        V::Str(s) => Ok(s),
        v @ (V::Bytes(_) | V::ByteArray(_)) => str_of(&call_method(intern("decode"), &[v], &[])?),
        v => Err(type_error(&format!("{}() arg 1 must be a string, bytes or code object, not {}", what, type_name(&v)))),
    }
}

fn parse(text: &str, file: &str, mode: &str) -> R<Vec<Stmt>> {
    let text = if mode == "eval" { text.trim_start_matches([' ', '\t']) } else { text };
    let body = match crate::parser::parse(text, 1) {
        Ok((body, _)) => body,
        Err(e) => return Err(syntax_error(&e, file)),
    };
    if mode == "eval" && !matches!(&body[..], [Stmt { k: St::Expr(_), .. }]) {
        return Err(syntax_error("line 1: invalid syntax", file));
    }
    Ok(body)
}

fn compiled(text: &str, file: &str, mode: &str) -> R<Rc<Code>> {
    code_of_body(&parse(text, file, mode)?, file, mode)
}

fn code_of_body(body: &Vec<Stmt>, file: &str, mode: &str) -> R<Rc<Code>> {
    match crate::compile::compile_module(body, file, mode) {
        Ok(code) => Ok(Rc::new(code)),
        Err(e) => Err(syntax_error(&e, file)),
    }
}

fn run_code(code: &Rc<Code>, globals: &V, locals: &V) -> R<V> {
    if is_deep() {
        return Err(too_deep());
    }
    let names = if same(globals, locals) { None } else { Some(locals.clone()) };
    Frame::new(code.clone(), Env::new(globals.clone())?, &Vec::new(), names, &[]).finish()
}

const RUN: &str = "_run";

// Runs a text, or what `compile` made, with these names.
pub fn run_source(source: &V, globals: &V, locals: &V, mode: &str) -> R<V> {
    if !matches!(globals, V::Dict(_) | V::Module(_)) && match_dict(globals).is_none() {
        return Err(type_error(&format!("{}() globals must be a dict, not {}", mode, type_name(globals))));
    }
    if let V::Inst(i) = source {
        if let Some(run) = i.get(intern(RUN)) {
            let out = call(&run, &[globals.clone(), locals.clone()], &[])?;
            return Ok(if mode == "exec" { V::None } else { out });
        }
    }
    let code = compiled(source_text(source, mode)?.as_str(), "<string>", mode)?;
    run_code(&code, globals, locals)
}

// exec() and eval() where the program calls them by name: these are the names around the call.
pub fn run_here(args: &[V], kw: &[Kw], mode: &str, globals: &V, locals: &V) -> R<V> {
    let source = match args.first() {
        Some(v) => v,
        None => return Err(type_error(&format!("{} expected at least 1 argument, got 0", mode))),
    };
    let given = |i: usize, name: &str| match args.get(i) {
        Some(V::None) | None => kw.iter().find(|(n, v)| n.is(name) && !matches!(v, V::None)).map(|(_, v)| v.clone()),
        Some(v) => Some(v.clone()),
    };
    match (given(1, "globals"), given(2, "locals")) {
        (Some(g), Some(l)) => run_source(source, &g, &l, mode),
        (Some(g), None) => run_source(source, &g, &g, mode),
        (None, Some(l)) => run_source(source, globals, &l, mode),
        (None, None) => run_source(source, globals, locals, mode),
    }
}

// As values, they don't know the names around.
fn main_module() -> R<V> {
    match import_by_name(&V::Str(Str::new("__main__"))) {
        Ok(m) => Ok(m),
        Err(_) => Ok(V::Dict(Dict::new())),
    }
}

pub fn b_exec(args: &[V], kw: &[Kw]) -> R<V> {
    let around = main_module()?;
    run_here(args, kw, "exec", &around, &around)
}

pub fn b_eval(args: &[V], kw: &[Kw]) -> R<V> {
    let around = main_module()?;
    run_here(args, kw, "eval", &around, &around)
}

// compile(source, filename, mode, flags=0, dont_inherit=False, optimize=-1)
pub fn b_compile(args: &[V], kw: &[Kw]) -> R<V> {
    let given = |i: usize, name: &str| match args.get(i) {
        Some(v) => Some(v.clone()),
        None => kw.iter().find(|(n, _)| n.is(name)).map(|(_, v)| v.clone()),
    };
    let (source, file, mode) = match (given(0, "source"), given(1, "filename"), given(2, "mode")) {
        (Some(source), Some(file), Some(mode)) => (source, str_of(&file)?, str_of(&mode)?),
        _ => return Err(type_error("compile() missing required argument 'source', 'filename' or 'mode'")),
    };
    if !["exec", "eval", "single"].contains(&mode.as_str()) {
        return Err(value_error("compile() mode must be 'exec', 'eval' or 'single'"));
    }
    if let Some(V::Int(flags)) = given(3, "flags") {
        // ast.PyCF_ONLY_AST
        if flags & 0x400 != 0 {
            let parse = getattr(&import_by_name(&V::Str(Str::new("ast")))?, intern("parse"))?;
            return call(&parse, &[source, V::Str(file), V::Str(mode)], &[]);
        }
    }
    let code = match &source {
        V::Inst(i) if i.get(intern(RUN)).is_some() => return Ok(source.clone()),
        V::Inst(_) | V::Obj(_) if getattr_or(&source, intern("_fields"), None)?.is_some() => {
            code_of_body(&trees::tree(&source, mode.as_str())?, file.as_str(), mode.as_str())?
        }
        _ => compiled(source_text(&source, "compile")?.as_str(), file.as_str(), mode.as_str())?,
    };
    let out = Instance::new(&builtin_class(k::CODE), V::None);
    for (name, v) in [
        (n::co_name, V::Str(Str::new("<module>"))), (n::co_qualname, V::Str(Str::new("<module>"))), (n::co_filename, V::Str(file)),
        (n::co_firstlineno, V::Int(1)), (n::co_flags, V::Int(0)), (n::co_argcount, V::Int(0)), (n::co_posonlyargcount, V::Int(0)),
        (n::co_kwonlyargcount, V::Int(0)), (n::co_nlocals, V::Int(0)), (n::co_varnames, tuple(Vec::new())), (n::co_names, tuple(Vec::new())),
        (n::co_consts, tuple(Vec::new())), (n::co_freevars, tuple(Vec::new())),
    ] {
        out.set(name, v);
    }
    out.set(intern(RUN), native(RUN, Rc::new(move |args: &[V], _kw: &[Kw]| match args {
        [globals, locals] => run_code(&code, globals, locals),
        _ => Err(type_error("a code object runs with two dicts")),
    })));
    Ok(V::Inst(out))
}

// The syntax tree of a text, for the library's `ast`
pub fn syntax_tree(text: &V, file: &V, mode: &V) -> R<V> {
    let (file, mode) = (str_of(file)?, str_of(mode)?);
    let body = parse(source_text(text, "compile")?.as_str(), file.as_str(), mode.as_str())?;
    Ok(nodes::stmts(&body))
}
