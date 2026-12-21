// A Python interpreter, written in Rattle's Rust dialect.
//
// usage: python FILE.py
//        python -c 'print(1 + 2)'

mod ast;
mod interp;
mod lexer;
mod parser;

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
        eprintln!("usage: python FILE.py | python -c CODE");
        return 2;
    }
    let (name, src) = if args[1].as_str() == "-c" && args.len() > 2 {
        ("<string>".to_string(), args[2].clone())
    } else {
        match fs::read_to_string(args[1].as_str()) {
            Ok(text) => (args[1].clone(), text),
            Err(_) => {
                eprintln!("python: can't open file '{}'", args[1]);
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
