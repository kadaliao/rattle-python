// Runs Python that a program only has as text: `exec`, `eval`, `compile` and `ast`. A program that uses none of these
// goes without this library. It reads the text with the compiler's own parser, turns it into instructions for a small
// machine and runs those on the values of the runtime.

mod ast;
mod check;
mod code;
mod compile;
mod lexer;
mod machine;
mod marks;
mod nodes;
mod parser;
mod scope;
mod trees;
mod written;

use crate::ast::{St, Stmt};
use crate::code::Code;
use crate::machine::{Env, Frame};
use rt::*;
use std::rc::Rc;

fn syntax_error(message: &str, file: &str, source: &str) -> Exc {
    let (line, message) = match message.strip_prefix("line ").and_then(|rest| rest.split_once(": ")) {
        Some((line, rest)) => (line.parse::<i64>().unwrap_or(1), rest),
        None => (1, message),
    };
    let text = source.split('\n').nth((line - 1).max(0) as usize).unwrap_or("");
    let mut offset = text.chars().take_while(|c| *c == ' ' || *c == '\t').count() as i64 + 1;
    let mut shown = V::None;
    if let Some(at) = crate::lexer::place() {
        let before: Vec<char> = source.chars().take(at).collect();
        if before.iter().filter(|c| **c == '\n').count() as i64 == line - 1 {
            offset = before.iter().rev().take_while(|c| **c != '\n').count() as i64 + 1;
        }
        shown = V::Str(Str::from(format!("{}\n", text)));
    }
    let place = tuple(vec![V::Str(Str::new(file)), V::Int(line), V::Int(offset), shown]);
    let kind = if message.starts_with("expected an indented block") || message == "unexpected indent" || message.starts_with("unindent ") {
        k::INDENTATION_ERROR
    } else {
        k::SYNTAX_ERROR
    };
    raise_value(&new_exception(&builtin_class(kind), &[V::Str(Str::new(message)), place]))
}

// The text of a program, which may be bytes
fn source_text(source: &V, what: &str) -> R<Str> {
    match plain(source) {
        V::Str(s) => Ok(s),
        v @ (V::Bytes(_) | V::ByteArray(_)) => decoded(&v),
        v => Err(type_error(&format!("{}() arg 1 must be a string, bytes or code object, not {}", what, type_name(&v)))),
    }
}

// The name in a comment like `# -*- coding: latin-1 -*-`
fn coding(line: &str) -> Option<&str> {
    let comment = line.trim_start_matches([' ', '\t', '\u{c}']).strip_prefix('#')?;
    for (i, _) in comment.match_indices("coding") {
        let Some(rest) = comment[i + 6..].strip_prefix([':', '=']) else { continue };
        let rest = rest.trim_start_matches([' ', '\t']);
        let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))).unwrap_or(rest.len());
        if end > 0 {
            return Some(&rest[..end]);
        }
    }
    None
}

// The text of a program that is given as bytes: UTF-8, unless one of the first two lines names another encoding
fn decoded(source: &V) -> R<Str> {
    let bytes = held_bytes(source)?;
    let bad = |text: String| raise_value(&new_exception(&builtin_class(k::SYNTAX_ERROR), &[V::Str(Str::from(text))]));
    let (marked, bytes) = match bytes.strip_prefix(b"\xef\xbb\xbf") {
        Some(rest) => (true, rest.to_vec()),
        None => (false, bytes.to_vec()),
    };
    let head: String = bytes.iter().take(1000).map(|b| *b as char).collect();
    let mut name = "utf-8".to_string();
    for line in head.split('\n').take(2) {
        if let Some(found) = coding(line) {
            name = found.to_string();
            break;
        }
        let line = line.trim();
        if !line.is_empty() && !line.starts_with('#') {
            break;
        }
    }
    if marked && !matches!(name.to_lowercase().replace('_', "-").as_str(), "utf-8" | "utf8") {
        return Err(bad(format!("encoding problem: {} with BOM", name)));
    }
    match call_method(intern("decode"), &[V::Bytes(Rc::new(bytes)), V::Str(Str::new(&name))], &[]) {
        Ok(text) => str_of(&text),
        Err(e) if e.is(k::LOOKUP_ERROR) => Err(bad(format!("unknown encoding: {}", name))),
        Err(e) if e.is(k::UNICODE_DECODE_ERROR) => Err(bad(format!("(unicode error) {}", str_of(&e.value())?.as_str()))),
        Err(e) => Err(e),
    }
}

fn parse(text: &str, file: &str, mode: &str, types: bool) -> R<Vec<Stmt>> {
    if text.contains('\0') {
        return Err(raise(k::SYNTAX_ERROR, "source code string cannot contain null bytes"));
    }
    let text = if mode == "eval" { text.trim_start_matches([' ', '\t']) } else { text };
    crate::lexer::set_place(None);
    let body = match crate::parser::parse_with(text, 1, types) {
        Ok((body, _)) => body,
        Err(e) => return Err(syntax_error(&e, file, text)),
    };
    crate::lexer::set_place(None);
    if mode == "eval" && !matches!(&body[..], [Stmt { k: St::Expr(_), .. }]) {
        return Err(syntax_error("line 1: invalid syntax", file, text));
    }
    // The syntax tree alone, which is made without these, may have such errors.
    if types {
        if let Err(e) = crate::check::check(&body, false) {
            return Err(syntax_error(&e, file, text));
        }
    }
    Ok(body)
}

fn compiled(text: &str, file: &str, mode: &str) -> R<Rc<Code>> {
    code_of_body(&parse(text, file, mode, true)?, file, mode, text)
}

fn code_of_body(body: &Vec<Stmt>, file: &str, mode: &str, text: &str) -> R<Rc<Code>> {
    match crate::compile::compile_module(body, file, mode) {
        Ok(code) => Ok(Rc::new(code)),
        Err(e) => Err(syntax_error(&e, file, text)),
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
        return Err(type_error(&if mode == "eval" { "globals must be a dict".to_string() } else { format!("{}() globals must be a dict, not {}", mode, type_name(globals)) }));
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
    // Only a call without globals needs the module that runs.
    let around = match (globals, given(1, "globals")) {
        (V::None, None) => Some(main_module()?),
        _ => None,
    };
    let (globals, locals) = match &around {
        Some(m) => (m, m),
        None => (globals, locals),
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
    run_here(args, kw, "exec", &V::None, &V::None)
}

pub fn b_eval(args: &[V], kw: &[Kw]) -> R<V> {
    run_here(args, kw, "eval", &V::None, &V::None)
}

// Whether an error is that the text ends where more has to come
fn ends_early(e: &Exc, text: &str) -> R<bool> {
    Ok(crate::lexer::place().is_some_and(|at| at >= text.chars().count()) || str_of(&e.value())?.as_str().contains(" was never closed"))
}

// Whether the last line is indented and has no end, so that its block may go on
fn is_open(text: &str) -> bool {
    text.rsplit('\n').next().is_some_and(|line| line.starts_with([' ', '\t']) && !line.trim().is_empty())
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
    let flags = match given(3, "flags") {
        Some(V::Int(flags)) => flags,
        _ => 0,
    };
    // ast.PyCF_ONLY_AST
    if flags & 0x400 != 0 {
        let parse = getattr(&import_by_name(&V::Str(Str::new("ast")))?, intern("parse"))?;
        return call(&parse, &[source, V::Str(file), V::Str(mode)], &[]);
    }
    let code = match &source {
        V::Inst(i) if i.get(intern(RUN)).is_some() => return Ok(source.clone()),
        V::Inst(_) | V::Obj(_) if getattr_or(&source, intern("_fields"), None)?.is_some() => {
            code_of_body(&trees::tree(&source, mode.as_str())?, file.as_str(), mode.as_str(), "")?
        }
        _ => {
            let text = source_text(&source, "compile")?;
            match compiled(text.as_str(), file.as_str(), mode.as_str()) {
                Ok(_) if flags & 0x200 != 0 && is_open(text.as_str()) => return Err(syntax_error("line 1: invalid syntax", file.as_str(), text.as_str())),
                Ok(code) => code,
                // The text ends where more has to come.
                Err(e) if flags & 0x4000 != 0 && e.is(k::SYNTAX_ERROR) && ends_early(&e, text.as_str())? => {
                    let place = tuple(vec![V::Str(file), V::Int(text.as_str().matches('\n').count().max(1) as i64), V::Int(0), V::Str(Str::new(""))]);
                    return Err(raise_value(&new_exception(&builtin_class(k::INCOMPLETE_INPUT_ERROR), &[V::Str(Str::new("incomplete input")), place])));
                }
                Err(e) => return Err(e),
            }
        }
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
    let body = parse(source_text(text, "compile")?.as_str(), file.as_str(), mode.as_str(), false)?;
    Ok(nodes::stmts(&body))
}
