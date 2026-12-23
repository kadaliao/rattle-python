// A compiler for Python, written in Rattle's Rust dialect. It turns a program, with the modules that it
// imports, into Rattle code, which Rattle compiles and proves memory safe.
//
// usage: rattle-python FILE.py > main.rs
//        rattle-python --path DIR FILE.py    looks for modules in DIR too
//        rattle-python --big-ints FILE.py    ints have no limit, but are slower
//        rattle-python --trace FILE.py       says in which line an uncaught exception came up
//        rattle-python --why FILE.py         also says what is slow, as its types aren't known, and why
//        rattle-python --include MODULE FILE.py    adds a module that the program imports by a computed name
//        rattle-python --lib DIR FILE.py     has the standard library somewhere else than in lib/ beside the compiler
//        rattle-python --parts LINES FILE.py    splits a program of more than LINES lines into crates that are proved one by one

mod ast;
mod calls;
mod check;
mod classes;
mod expr;
mod compiler;
mod lexer;
mod marks;
mod modules;
mod names;
mod parser;
mod private;
mod scope;
mod split;
mod stmt;
mod typed;
mod types;
mod written;

use std::env;
use std::fs;
use std::process;
use std::thread;

// Expressions may be nested deeply, and the compiler calls itself for each level.
const STACK_BYTES: usize = 512 * 1024 * 1024;

const VERSION: &str = "0.3.0";

const USAGE: &str = "usage: rattle-python [--big-ints] [--trace] [--why] [--path DIR] [--include MODULE] [--lib DIR] [--parts LINES] FILE.py";

fn main() {
    let args: Vec<String> = env::args().collect();
    let code = match thread::Builder::new().stack_size(STACK_BYTES).spawn(move || run(args)) {
        Ok(worker) => worker.join().unwrap_or(1),
        Err(_) => {
            eprintln!("rattle-python: can't start the compiler's thread");
            1
        }
    };
    process::exit(code);
}

fn folder(file: &str) -> String {
    match file.rfind('/') {
        Some(at) => file[..at].to_string(),
        None => ".".to_string(),
    }
}

// The folder lib/ where the compiler is
fn beside_compiler() -> String {
    match env::current_exe() {
        Ok(path) => match path.to_str() {
            Some(text) => format!("{}/lib", folder(text)),
            None => "lib".to_string(),
        },
        Err(_) => "lib".to_string(),
    }
}

// Compiles the program that the arguments name, and returns the exit code.
fn run(args: Vec<String>) -> i32 {
    let mut search = Vec::new();
    let mut big_ints = false;
    let mut trace = false;
    let mut why = false;
    let mut include = Vec::new();
    let mut parts = None;
    let mut library = None;
    let mut file = None;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--big-ints" => big_ints = true,
            "--trace" => trace = true,
            "--why" => why = true,
            "--version" => {
                println!("rattle-python {}", VERSION);
                return 0;
            }
            "--path" if i + 1 < args.len() => {
                i += 1;
                search.push(args[i].clone());
            }
            "--lib" if i + 1 < args.len() => {
                i += 1;
                library = Some(args[i].clone());
            }
            "--parts" if i + 1 < args.len() => {
                i += 1;
                parts = args[i].parse::<usize>().ok().filter(|n| *n > 0);
            }
            "--include" if i + 1 < args.len() => {
                i += 1;
                include.push(args[i].clone());
            }
            _ if file.is_none() && !args[i].starts_with("-") => file = Some(args[i].clone()),
            _ => {
                eprintln!("{}", USAGE);
                return 2;
            }
        }
        i += 1;
    }
    let file = match file {
        Some(f) => f,
        None => {
            eprintln!("{}", USAGE);
            return 2;
        }
    };
    let src = match fs::read_to_string(file.as_str()) {
        Ok(text) => text,
        Err(_) => {
            eprintln!("rattle-python: can't open file '{}'", file);
            return 2;
        }
    };
    search.insert(0, folder(&file));
    let library = match library {
        Some(dir) => dir,
        None => beside_compiler(),
    };
    let modules = modules::library_names(&library);
    if modules.is_empty() {
        eprintln!("rattle-python: there is no standard library in '{}': name its folder with --lib DIR", library);
        return 2;
    }
    lexer::set_characters(format!("{}/characters.txt", library));
    let mut dynamic = Vec::new();
    let mut unions = Vec::new();
    let (mut typed_names, mut typed_rounds) = (Vec::new(), 0);
    let mut guesses = Vec::new();
    let mut whole_keys = Vec::new();
    let mut live_classes = Vec::new();
    let mut reasons: Vec<String> = Vec::new();
    loop {
        let mut g = compiler::Gen::new(search.clone(), library.clone(), modules.clone());
        g.big_ints = big_ints;
        g.trace = trace;
        g.explains = why;
        g.dynamic_names = dynamic.clone();
        g.unions = unions.clone();
        g.typed_names = typed_names.clone();
        g.typed_rounds = typed_rounds;
        g.guesses = guesses.clone();
        g.whole_keys = whole_keys.clone();
        g.live_classes = live_classes.clone();
        let done = match g.add_module("__main__", &src, &file, false, false) {
            Ok(m) => match g.load_late(&include) {
                Ok(()) => {
                    g.find_shared();
                    g.compile(m)
                }
                Err(e) => Err(e),
            },
            Err(e) => Err(e),
        };
        match done {
            Ok(code) => {
                for m in g.not_found.iter() {
                    eprintln!("note: there is no module '{}'", m);
                }
                for text in reasons.iter().chain(g.reasons.iter()) {
                    eprintln!("{}", text);
                }
                match parts {
                    Some(limit) if code.matches('\n').count() > limit => print!("{}", split::split(&code, limit)),
                    _ => print!("{}", code),
                }
                return 0;
            }
            Err(e) => {
                // A class turned out to need more than a struct has, or to belong together with others.
                if g.dynamic_names.len() > dynamic.len() || g.united || g.again {
                    dynamic = g.dynamic_names.clone();
                    unions = g.unions.clone();
                    typed_names = g.typed_names.clone();
                    typed_rounds = g.typed_rounds;
                    guesses = g.guesses.clone();
                    whole_keys = g.whole_keys.clone();
                    live_classes = g.live_classes.clone();
                    reasons.extend(g.reasons.iter().filter(|r| r.ends_with("are made when the program runs")).cloned());
                    continue;
                }
                eprintln!("{}", e);
                return 1;
            }
        }
    }
}
