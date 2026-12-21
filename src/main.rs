// A Python interpreter and compiler, written in Rattle's Rust dialect.
//
// usage: python FILE.py
//        python -c 'print(1 + 2)'
//        python --emit FILE.py    writes the program out as Rattle code

mod ast;
mod emit;
mod interp;
mod lexer;
mod parser;
mod types;

use std::env;
use std::fs;
use std::process;
use std::thread;

// Python code may nest 1000 calls before it gets a RecursionError. In a build that isn't optimized,
// one call can take more than 60 KB of stack, so the usual 8 MiB would overflow long before that.
const STACK_BYTES: usize = 512 * 1024 * 1024;

fn main() {
    let args: Vec<String> = env::args().collect();
    let code = match thread::Builder::new().stack_size(STACK_BYTES).spawn(move || run(args)) {
        Ok(worker) => worker.join().unwrap_or(1),
        Err(_) => {
            eprintln!("python: can't start the interpreter's thread");
            1
        }
    };
    process::exit(code);
}

// Runs the program that the arguments name, and returns the exit code.
fn run(args: Vec<String>) -> i32 {
    if args.len() < 2 {
        eprintln!("usage: python FILE.py | python -c CODE | python --emit FILE.py");
        return 2;
    }
    let emits = args[1].as_str() == "--emit" && args.len() > 2;
    let (name, src) = if args[1].as_str() == "-c" && args.len() > 2 {
        ("<string>".to_string(), args[2].clone())
    } else {
        let file = &args[if emits { 2 } else { 1 }];
        match fs::read_to_string(file.as_str()) {
            Ok(text) => (file.clone(), text),
            Err(_) => {
                eprintln!("python: can't open file '{}'", file);
                return 2;
            }
        }
    };
    let toks = match lexer::tokenize(&src) {
        Ok(t) => t,
        Err(msg) => {
            eprintln!("  File \"{}\"\nSyntaxError: {}", name, msg);
            return 1;
        }
    };
    let mut p = parser::Parser::new(toks);
    let prog = match p.parse_program() {
        Ok(prog) => prog,
        Err(msg) => {
            eprintln!("  File \"{}\"\nSyntaxError: {}", name, msg);
            return 1;
        }
    };
    if emits {
        let base = match name.split('/').last() {
            Some(b) => b.to_string(),
            None => name.clone(),
        };
        return match emit::compile(prog, &base) {
            Ok(code) => {
                print!("{}", code);
                0
            }
            Err(msg) => {
                eprintln!("{}: {}", name, msg);
                1
            }
        };
    }
    let mut it = interp::Interp::new();
    match it.run(&prog) {
        Ok(()) => 0,
        Err(exc) => {
            let text = it.describe(&exc);
            eprintln!("Traceback (most recent call last):\n  File \"{}\"\n{}", name, text);
            1
        }
    }
}
