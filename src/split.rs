// Splits the code of a large program into crates, since the proof of one crate needs memory for all of it.
//
// The crate p0 has the types, the globals and a link for each function that another crate than its own calls. The
// crates p1, p2 and so on have the functions, which call each other within a crate, and through the links of p0
// otherwise. A link is a function of the same name, which the one in a crate hides from the rest of that crate. The
// program's own crate puts the functions behind the links and then runs the program.
//
// A line `//% NAME` begins the code of each crate, but there is only one, without this line, if the program is small.

use std::collections::HashMap;

// How many links a struct of them has
const LINKS: usize = 250;

struct Item {
    // The name of a function, or empty
    name: String,
    text: String,
    lines: usize,
}

// The items at the top level of code that is indented
fn items(code: &str) -> (String, Vec<Item>) {
    let mut head = String::new();
    let mut out: Vec<Item> = Vec::new();
    let mut text = String::new();
    let mut lines = 0;
    let mut name = String::new();
    for line in code.split('\n') {
        if text.is_empty() {
            if line.is_empty() {
                continue;
            }
            if out.is_empty() && (line.starts_with("//") || line.starts_with("#!") || line.starts_with("use ")) {
                head.push_str(line);
                head.push('\n');
                continue;
            }
        }
        if let Some(rest) = line.strip_prefix("fn ") {
            name = word(rest).to_string();
        }
        if line.starts_with("static NAMES:") {
            name = "NAMES".to_string();
        }
        text.push_str(line);
        text.push('\n');
        lines += 1;
        if line == "}" || (!line.starts_with(' ') && line.ends_with(';')) {
            out.push(Item { name: std::mem::replace(&mut name, String::new()), text: std::mem::replace(&mut text, String::new()), lines });
            lines = 0;
        }
    }
    (head, out)
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

// The name that a text begins with
fn word(text: &str) -> &str {
    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() && is_word(bytes[i]) {
        i += 1;
    }
    &text[..i]
}

// Calls `f` with each name in the code. A name in a string counts as well, which does no harm.
fn names(code: &str, f: &mut dyn FnMut(&str)) {
    let bytes = code.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !is_word(bytes[i]) {
            i += 1;
            continue;
        }
        let from = i;
        while i < bytes.len() && is_word(bytes[i]) {
            i += 1;
        }
        // Only a function has a name that begins so and ends in a number.
        if bytes[i - 1].is_ascii_digit() && code.is_char_boundary(from) {
            f(&code[from..i]);
        }
    }
}

// Whether a function may go to another crate than the types
fn moves(name: &str) -> bool {
    ["f_", "d_", "start_", "value_of_", "live_"].iter().any(|p| name.starts_with(p))
}

fn number(name: &str) -> usize {
    match name.rfind('_') {
        Some(at) => name[at + 1..].parse().unwrap_or(0),
        None => 0,
    }
}

// Makes the item one that other crates can use.
fn public(item: &Item, out: &mut String) {
    let mut kind = "";
    for line in item.text.split('\n') {
        if line.is_empty() {
            continue;
        }
        if !line.starts_with(' ') {
            for word in ["struct ", "fn ", "static ", "const ", "type ", "enum ", "trait "] {
                if line.starts_with(word) {
                    out.push_str("pub ");
                    kind = word;
                }
            }
            if line.starts_with("impl ") {
                kind = if line.contains(" for ") { "" } else { "impl " };
            }
        } else if (kind == "struct " && line.ends_with(',')) || (kind == "impl " && line.starts_with("    fn ")) {
            out.push_str("    pub ");
            out.push_str(line.trim_start());
            out.push('\n');
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out.push('\n');
}

// The first line of a function, after its attributes, without the brace: `fn name(a: A, b: B) -> R`
fn signature(item: &Item) -> &str {
    for line in item.text.split('\n') {
        if line.starts_with("fn ") {
            return line.trim_end_matches('{').trim_end();
        }
    }
    ""
}

// The parameters of a signature, as names and types, and what follows them
fn parameters(signature: &str) -> (Vec<(String, String)>, String) {
    let mut out = Vec::new();
    let Some(open) = signature.find('(') else { return (out, String::new()) };
    let bytes = signature.as_bytes();
    let (mut depth, mut from, mut i) = (0i64, open + 1, open + 1);
    while i < bytes.len() {
        let c = bytes[i];
        let ends = depth == 0 && (c == b')' || c == b',');
        if ends {
            let part = signature[from..i].trim();
            if let Some(colon) = part.find(": ") {
                out.push((part[..colon].trim_start_matches("mut ").to_string(), part[colon + 2..].to_string()));
            }
            from = i + 1;
            if c == b')' {
                return (out, signature[from..].to_string());
            }
        } else if c == b'(' || c == b'<' || c == b'[' {
            depth += 1;
        } else if c == b')' || c == b']' || (c == b'>' && bytes[i - 1] != b'-') {
            depth -= 1;
        }
        i += 1;
    }
    (out, String::new())
}

pub fn split(code: &str, limit: usize) -> String {
    let (head, items) = items(code);
    let mut functions: Vec<usize> = (0..items.len()).filter(|i| moves(&items[*i].name)).collect();
    // The functions of a module have numbers that follow each other, and those that start it and make its object go
    // with the function that runs it.
    let mut runs: HashMap<usize, usize> = HashMap::new();
    for i in functions.iter() {
        if items[*i].name.starts_with("start_") {
            names(&items[*i].text, &mut |name: &str| {
                if name.starts_with("f_") {
                    runs.insert(number(&items[*i].name), number(name));
                }
            });
        }
    }
    functions.sort_by_key(|i| {
        let name = &items[*i].name;
        let own = number(name);
        if name.starts_with("f_") || name.starts_with("d_") { own } else { runs.get(&own).copied().unwrap_or(0) }
    });
    // The crate of each function
    let mut crates: Vec<Vec<usize>> = Vec::new();
    let mut home: HashMap<&str, usize> = HashMap::new();
    let mut lines = limit;
    for i in functions.iter() {
        if lines + items[*i].lines > limit {
            crates.push(Vec::new());
            lines = 0;
        }
        lines += items[*i].lines;
        if let Some(last) = crates.last_mut() {
            last.push(*i);
        }
        home.insert(items[*i].name.as_str(), crates.len());
    }
    // The functions that another crate calls, in the order of their crates
    let mut linked: HashMap<String, bool> = HashMap::new();
    for item in items.iter() {
        let own = home.get(item.name.as_str()).copied().unwrap_or(0);
        names(&item.text, &mut |name: &str| {
            if home.get(name).is_some_and(|at| *at != own) && !linked.contains_key(name) {
                linked.insert(name.to_string(), true);
            }
        });
    }
    let mut links: Vec<usize> = functions.iter().copied().filter(|i| linked.contains_key(&items[*i].name)).collect();
    links.sort_by_key(|i| home.get(items[*i].name.as_str()).copied().unwrap_or(0));

    let mut out = String::new();
    // The names of attributes are a static that the crate of main() shows the prover.
    let is_last = |name: &str| name == "main" || name == "program" || name == "import_late" || name == "NAMES" || name.starts_with("last_");
    let macros = items.iter().filter(|i| i.text.starts_with("macro_rules!")).map(|i| i.text.clone()).collect::<Vec<String>>().concat();
    let start = |out: &mut String, name: &str| {
        out.push_str("//% ");
        out.push_str(name);
        out.push('\n');
        out.push_str(&head);
        if name != "p0" {
            out.push_str("use p0::*;\n");
        }
        out.push('\n');
        out.push_str(&macros);
        out.push('\n');
    };

    // The types, the globals and the links
    start(&mut out, "p0");
    let count = links.len().div_ceil(LINKS);
    for item in items.iter() {
        if moves(&item.name) || is_last(&item.name) || item.text.starts_with("macro_rules!") {
            continue;
        }
        if item.text.starts_with("thread_local!") {
            out.push_str(&item.text);
            out.push('\n');
        } else if item.text.starts_with("struct Globals {") || item.name == "make_globals" {
            let is_struct = item.name.is_empty();
            let mut fields = String::new();
            for k in 0..count {
                fields.push_str(&if is_struct { format!("    k{}: Links{},\n", k, k) } else { format!("        k{}: links_{}(),\n", k, k) });
            }
            let at = item.text.find("Globals {\n").map(|at| at + 10).unwrap_or(0);
            let text = format!("{}{}{}", &item.text[..at], fields, &item.text[at..]);
            public(&Item { name: item.name.clone(), text, lines: item.lines }, &mut out);
        } else {
            public(item, &mut out);
        }
    }
    for (k, part) in links.chunks(LINKS).enumerate() {
        let (mut fields, mut values, mut calls) = (String::new(), String::new(), String::new());
        for i in part.iter() {
            let item = &items[*i];
            let shown = signature(item);
            let (params, result) = parameters(shown);
            let types: Vec<&str> = params.iter().map(|(_, t)| t.as_str()).collect();
            let args: Vec<&str> = params.iter().map(|(n, _)| n.as_str()).collect();
            let g = if params.iter().any(|(n, t)| n == "g" && t == "G") { "g" } else { "globals()" };
            fields.push_str(&format!("    pub {}: Cell<Option<fn({}){}>>,\n", item.name, types.join(", "), result));
            values.push_str(&format!("        {}: Cell::new(None),\n", item.name));
            calls.push_str(&format!(
                "pub {} {{\n    match {}.k{}.{}.get() {{\n        Some(f) => f({}),\n        None => panic!(\"a function isn't linked\"),\n    }}\n}}\n\n",
                shown, g, k, item.name, args.join(", ")));
        }
        out.push_str(&format!("pub struct Links{} {{\n{}}}\n\nfn links_{}() -> Links{} {{\n    Links{} {{\n{}    }}\n}}\n\n{}", k, fields, k, k, k, values, calls));
    }

    // The functions
    for (k, own) in crates.iter().enumerate() {
        start(&mut out, &format!("p{}", k + 1));
        for i in own.iter() {
            let item = &items[*i];
            if linked.contains_key(&item.name) {
                public(item, &mut out);
            } else {
                out.push_str(&item.text);
                out.push('\n');
            }
        }
    }

    // The program
    start(&mut out, "main");
    let mut calls = String::new();
    for (k, part) in links.chunks(LINKS).enumerate() {
        let mut lines = String::new();
        for i in part.iter() {
            let name = &items[*i].name;
            lines.push_str(&format!("    g.k{}.{}.set(Some(p{}::{}));\n", k, name, home.get(name.as_str()).copied().unwrap_or(0), name));
        }
        out.push_str(&format!("fn link_{}(g: G) {{\n{}}}\n\n", k, lines));
        calls.push_str(&format!("    link_{}(g);\n", k));
    }
    for item in items.iter().filter(|i| is_last(&i.name)) {
        if item.name == "program" {
            let first = "    let g = make_globals();\n";
            out.push_str(&item.text.replacen(first, &format!("{}{}", first, calls), 1));
        } else {
            out.push_str(&item.text);
        }
        out.push('\n');
    }
    out
}
