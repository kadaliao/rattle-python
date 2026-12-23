// Modules: finding and loading them, what `import` does, and the functions that the runtime gives them

use crate::ast::*;
use crate::compiler::*;
use crate::scope::dotted;
use crate::types::*;
use crate::written::keeps_hints;
use std::fs;
use std::rc::Rc;

// What `from _rt import name` gives: the name, the function of the runtime, its parameters and its result.
//
// Parameters: L a list and T an item for it (t as the result), f a float, i an int, s text, b a truth, F floats to go through, g a value to keep, v any value.
// Results: f, i, s, b as above, n nothing and v a value. A capital says that the function can't fail.
// The parameters `C` say that it is a class of the runtime, and the function is then its number.
pub const NATIVES: &[(&str, &str, &str, &str)] = &[
    ("syntax_tree", "script::syntax_tree", "vvv", "v"),
    ("decimal_part", "decimal_part", "s", "v"),
    ("decimal_getcontext", "decimal_getcontext", "", "V"),
    ("decimal_setcontext", "decimal_setcontext", "v", "n"),
    ("fraction_class", "fraction_class", "", "V"),
    ("stat_sums", "stat_sums", "vb", "v"),
    ("stat_root", "stat_root", "v", "f"),
    ("stat_products", "stat_products", "vv", "v"),
    ("normal_inverse", "normal_inverse", "fff", "F"),
    ("sqrt", "sqrt", "f", "f"),
    ("exp", "exp", "f", "f"),
    ("expm1", "expm1", "f", "f"),
    ("log", "log", "f", "f"),
    ("log_base", "log_base", "ff", "f"),
    ("log2", "log2", "f", "f"),
    ("log10", "log10", "f", "f"),
    ("log1p", "log1p", "f", "f"),
    ("sin", "sin", "f", "f"),
    ("cos", "cos", "f", "f"),
    ("tan", "tan", "f", "f"),
    ("asin", "asin", "f", "f"),
    ("acos", "acos", "f", "f"),
    ("atan", "atan", "f", "f"),
    ("atan2", "atan2", "ff", "f"),
    ("sinh", "sinh", "f", "f"),
    ("cosh", "cosh", "f", "f"),
    ("tanh", "tanh", "f", "f"),
    ("asinh", "asinh", "f", "f"),
    ("acosh", "acosh", "f", "f"),
    ("atanh", "atanh", "f", "f"),
    ("hypot2", "hypot", "ff", "F"),
    ("cbrt", "cbrt", "f", "f"),
    ("fabs", "fabs", "f", "f"),
    ("degrees", "degrees", "f", "f"),
    ("radians", "radians", "f", "f"),
    ("fmod", "fmod", "ff", "f"),
    ("copysign", "copysign", "ff", "f"),
    ("fpow", "pow", "ff", "f"),
    ("ldexp", "ldexp", "fi", "f"),
    ("isclose", "isclose", "ffff", "b"),
    ("isqrt", "isqrt", "i", "i"),
    ("isqrt_big", "isqrt_v", "v", "v"),
    ("fsum", "fsum", "F", "f"),
    ("gamma", "gamma", "f", "f"),
    ("lgamma", "lgamma", "f", "f"),
    ("erf", "erf", "f", "f"),
    ("erfc", "erfc", "f", "f"),
    ("floor_float", "floor_float", "f", "i"),
    ("ceil_float", "ceil_float", "f", "i"),
    ("trunc_float", "trunc_float", "f", "i"),
    ("frexp_part", "frexp_part", "f", "F"),
    ("frexp_exp", "frexp_exp", "f", "I"),
    ("gcd2", "gcd", "ii", "i"),
    ("now", "now", "", "F"),
    ("now_ns", "now_ns", "", "I"),
    ("sleep", "sleep", "f", "n"),
    ("is_big", "is_big", "v", "b"),
    ("needs_index", "needs_index", "v", "b"),
    ("index_value", "index_number", "v", "v"),
    ("random_new", "random_new", "", "i"),
    ("random_seed", "random_seed", "iv", "n"),
    ("random_float", "random_float", "i", "f"),
    ("random_bits", "random_bits", "ii", "i"),
    ("random_bytes", "random_bytes", "ii", "v"),
    ("random_state", "random_state_v", "i", "v"),
    ("random_restore", "random_restore_v", "iv", "n"),
    ("standard_file", "standard", "i", "V"),
    ("program_args", "program_args", "", "V"),
    ("deque", "100", "C", ""),
    ("defaultdict", "101", "C", ""),
    ("OrderedDict", "102", "C", ""),
    ("it_chain", "it_chain", "v", "v"),
    ("it_count", "it_count", "vv", "v"),
    ("it_cycle", "it_cycle", "v", "v"),
    ("it_repeat", "it_repeat", "vv", "v"),
    ("it_accumulate", "it_accumulate", "vvv", "v"),
    ("it_takewhile", "it_takewhile", "vv", "v"),
    ("it_dropwhile", "it_dropwhile", "vv", "v"),
    ("it_filterfalse", "it_filterfalse", "vv", "v"),
    ("it_compress", "it_compress", "vv", "v"),
    ("it_starmap", "it_starmap", "vv", "v"),
    ("it_slice", "it_slice", "vvvv", "v"),
    ("it_zip_longest", "it_zip_longest", "vv", "v"),
    ("it_groupby", "it_groupby", "vv", "v"),
    ("it_product", "it_product", "vi", "v"),
    ("it_permutations", "it_permutations", "vv", "v"),
    ("it_combinations", "it_combinations", "vi", "v"),
    ("it_combinations_repeated", "it_combinations_repeated", "vi", "v"),
    ("it_pairwise", "it_pairwise", "v", "v"),
    ("it_batched", "it_batched", "vib", "v"),
    ("it_tee", "it_tee", "vi", "v"),
    ("it_reduce", "it_reduce", "vvv", "v"),
    ("it_count_into", "it_count_into", "vv", "n"),
    ("it_rest", "it_rest", "v", "v"),
    ("memory_file", "memory", "vb", "v"),
    ("regex_new", "regex_new", "vvv", "v"),
    ("regex_run", "regex_run", "iivii", "v"),
    ("regex_findall", "regex_findall", "ivii", "v"),
    ("regex_split", "regex_split", "ivi", "v"),
    ("regex_scan", "regex_scan", "iviii", "v"),
    ("regex_after", "regex_after", "vi", "v"),
    ("regex_pieces", "regex_pieces", "ivi", "v"),
    ("regex_sub", "regex_sub", "ivvi", "v"),
    ("regex_group", "regex_group", "vv", "v"),
    ("regex_groups", "regex_groups", "vv", "v"),
    ("regex_start", "regex_start", "vv", "i"),
    ("regex_end", "regex_end", "vv", "i"),
    ("regex_span", "regex_span", "vv", "v"),
    ("regex_expand", "regex_expand", "vv", "v"),
    ("regex_part", "regex_part", "vi", "v"),
    ("regex_escape", "regex_escape", "v", "v"),
    ("at_exit", "at_exit", "", "V"),
    ("weak_hold", "weak_hold", "v", "v"),
    ("weak_watch", "weak_watch", "vv", "n"),
    ("weak_all", "weak_all", "v", "V"),
    ("current_exception", "current_exception", "", "V"),
    ("os_getenv", "os_getenv", "s", "V"),
    ("os_getcwd", "os_getcwd", "", "v"),
    ("os_chdir", "os_chdir", "v", "n"),
    ("os_listdir", "os_listdir", "v", "v"),
    ("os_stat", "os_stat", "vb", "v"),
    ("os_mkdir", "os_mkdir", "v", "n"),
    ("os_rmdir", "os_rmdir", "v", "n"),
    ("os_remove", "os_remove", "v", "n"),
    ("os_rename", "os_rename", "vv", "n"),
    ("os_symlink", "os_symlink", "vv", "n"),
    ("find_class", "find_class", "vv", "v"),
    ("make_union", "make_union", "v", "v"),
    ("import_by_name", "import_by_name", "v", "v"),
    ("open_files", "open_files", "", "V"),
    ("file_numbered", "file_numbered", "i", "V"),
    ("set_mask", "set_mask", "i", "n"),
    ("sys_modules", "sys_modules", "", "V"),
    ("meta_path", "meta_path", "", "V"),
    ("os_link", "os_link", "vv", "n"),
    ("os_readlink", "os_readlink", "v", "v"),
    ("os_chmod", "os_chmod", "vi", "n"),
    ("os_utime", "os_utime", "vii", "n"),
    ("os_chown", "os_chown", "viib", "n"),
    ("os_getpid", "os_getpid", "", "I"),
    ("os_urandom", "os_urandom", "i", "v"),
    ("copy_table", "copy_table", "v", "N"),
    ("running_module", "running_module", "", "V"),
    ("give_slots", "give_slots", "vv", "n"),
    ("own_attr", "own_attr", "vvv", "v"),
    ("hook_warnings", "hook_warnings", "v", "N"),
    ("copy_shallow", "copy_shallow", "v", "v"),
    ("copy_deep", "copy_deep", "vv", "v"),
    ("lru_make", "lru_make", "vvb", "v"),
    ("call_partial", "call_partial", "vvvvv", "v"),
    ("get_items", "get_items", "v", "v"),
    ("get_attrs", "get_attrs", "v", "v"),
    ("get_method", "get_method", "svv", "v"),
    ("heap_push", "heap_push", "LT", "n"),
    ("heap_pop", "heap_pop", "L", "t"),
    ("heap_make", "heap_make", "L", "n"),
    ("heap_replace", "heap_replace", "LT", "t"),
    ("heap_push_pop", "heap_push_pop", "LT", "t"),
    ("list_bisect", "list_bisect", "LTivb", "i"),
    ("io_class", "io_class", "s", "v"),
    ("codec_handler", "codec_handler", "sv", "N"),
    ("codec_others", "codec_others", "v", "N"),
    ("file_class", "file_class", "vv", "V"),
    ("array_rebuild", "array_rebuild", "v", "N"),
    ("json_error_class", "json_error_class", "v", "N"),
    ("json_loads", "json_loads", "v", "v"),
    ("json_loads_with", "json_loads_with", "vvb", "v"),
    ("json_scan", "json_scan", "sivb", "v"),
    ("json_dumps", "json_dumps", "vbbbbbvvv", "s"),
    ("json_quote", "json_quote", "sb", "S"),
    ("array_class", "array_class", "", "V"),
    ("library_error_class", "library_error_class", "s", "v"),
    ("struct_size", "struct_size", "v", "i"),
    ("struct_pack", "struct_pack", "vv", "v"),
    ("struct_pack_into", "struct_pack_into", "vviv", "n"),
    ("struct_unpack", "struct_unpack", "vv", "v"),
    ("struct_unpack_from", "struct_unpack_from", "vvi", "v"),
    ("struct_unpack_all", "struct_unpack_all", "vv", "v"),
    ("hash_digest_size", "hash_digest_size", "s", "i"),
    ("hash_block_size", "hash_block_size", "s", "i"),
    ("hash_start", "hash_start", "sv", "v"),
    ("hash_update", "hash_update", "svv", "n"),
    ("hash_digest", "hash_digest", "sv", "v"),
    ("zlib_crc32", "zlib_crc32", "vv", "i"),
    ("zlib_adler32", "zlib_adler32", "vv", "i"),
    ("zlib_decompress", "zlib_decompress", "vi", "v"),
    ("hex_encode", "hex_encode", "vvi", "v"),
    ("hex_decode", "hex_decode", "v", "v"),
    ("base64_encode", "base64_encode", "vvb", "v"),
    ("base64_decode", "base64_decode", "vvb", "v"),
    ("base32_encode", "base32_encode", "vb", "v"),
    ("base32_decode", "base32_decode", "vbb", "v"),
    ("net_look_up", "net_look_up", "si", "v"),
    ("net_listen", "net_listen", "si", "i"),
    ("net_connect", "net_connect", "sif", "i"),
    ("net_accept", "net_accept", "if", "v"),
    ("net_address", "net_address", "ib", "v"),
    ("net_ready", "net_ready", "if", "b"),
    ("net_read", "net_read", "ii", "v"),
    ("net_write", "net_write", "iv", "i"),
    ("net_set_timeout", "net_set_timeout", "if", "n"),
    ("net_no_delay", "net_no_delay", "ib", "n"),
    ("net_shut_down", "net_shut_down", "ii", "n"),
    ("net_close", "net_close", "i", "N"),
];

// The modules of the standard library in a folder: lib/a.b.py and lib/cpython/a.b.py have the module a.b
pub fn library_names(dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    for folder in [dir.to_string(), format!("{}/cpython", dir)] {
        for file in files_in(&folder) {
            if let Some(name) = file.strip_suffix(".py") {
                out.push(name.to_string());
            }
        }
    }
    out
}

fn files_in(dir: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(files) = fs::read_dir(dir) {
        for file in files {
            if let Ok(file) = file {
                if let Some(name) = file.file_name().to_str() {
                    out.push(name.to_string());
                }
            }
        }
    }
    out
}

// The number of a class of the runtime
pub fn native_name(i: usize) -> &'static str {
    NATIVES[i].0
}

// The number of a class of the runtime that a library module has
pub fn class_number(name: &str) -> usize {
    NATIVES.iter().position(|n| n.0 == name && n.2 == "C").and_then(native_class).unwrap_or(usize::MAX)
}

pub fn native_class(i: usize) -> Option<usize> {
    if NATIVES[i].2 == "C" { NATIVES[i].1.parse::<usize>().ok() } else { None }
}

// The version of Python that programs are told of
const VERSION: [i64; 2] = [3, 13];

fn parent_of(name: &str) -> Option<&str> {
    match name.rfind('.') {
        Some(at) => Some(&name[..at]),
        None => None,
    }
}

pub fn prefixes(path: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in path.split('.') {
        let next = match out.last() {
            Some(before) => format!("{}.{}", before, part),
            None => part.to_string(),
        };
        out.push(next);
    }
    out
}

// The strings of a list or tuple of them
fn texts_of(e: &Expr) -> Option<Vec<Sym>> {
    match &e.k {
        Ex::List(items) | Ex::Tuple(items) => {
            let mut out = Vec::new();
            for x in items.iter() {
                match &x.k {
                    Ex::Str(s) => out.push(sym(s)),
                    _ => return None,
                }
            }
            Some(out)
        }
        Ex::Bin(a, "+", b) => match (texts_of(a), texts_of(b)) {
            (Some(mut a), Some(b)) => {
                a.extend(b);
                Some(a)
            }
            _ => None,
        },
        _ => None,
    }
}

impl Gen {
    // Whether the program reads sys.modules
    pub fn module_named(&self, name: &str) -> Option<usize> {
        self.modules.iter().position(|m| m.name.as_str() == name)
    }

    // The source of a module: its text, its file and whether it is a package
    fn find_source(&self, name: &str) -> Option<(String, String, bool, bool)> {
        let path = name.replace(".", "/");
        for (i, dir) in self.search.iter().enumerate() {
            // The program's own folder comes before the library, and all others after it.
            if i == 1 {
                if let Some(found) = self.find_library(name) {
                    return Some(found);
                }
            }
            for (file, package) in [(format!("{}/{}/__init__.py", dir, path), true), (format!("{}/{}.py", dir, path), false)] {
                if let Ok(src) = fs::read_to_string(file.as_str()) {
                    return Some((src, file, package, false));
                }
            }
            // A folder without `__init__.py` is a package too.
            let folder = format!("{}/{}", dir, path);
            if files_in(&folder).iter().any(|f| f.ends_with(".py")) {
                return Some((String::new(), format!("{}/__init__.py", folder), true, false));
            }
        }
        if self.search.len() < 2 { self.find_library(name) } else { None }
    }

    fn find_library(&self, name: &str) -> Option<(String, String, bool, bool)> {
        if !self.library_names.iter().any(|n| n.as_str() == name) {
            return None;
        }
        let src = match fs::read_to_string(format!("{}/{}.py", self.library, name)) {
            Ok(src) => src,
            Err(_) => fs::read_to_string(format!("{}/cpython/{}.py", self.library, name)).ok()?,
        };
        let src = if name == "importlib.metadata" {
            let known: Vec<String> = self.packages().iter().map(|(package, version)| format!("{}: {}", quote(package), quote(version))).collect();
            src.replace("_versions = {}", &format!("_versions = {{{}}}", known.join(", ")))
        } else {
            src
        };
        let below = format!("{}.", name);
        let package = self.library_names.iter().any(|n| n.starts_with(below.as_str()));
        Some((src, format!("<{}>", name), package, true))
    }

    // The packages that are installed beside the modules, with their versions: the folders `name-version.dist-info`
    fn packages(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for dir in self.search.iter() {
            for file in files_in(dir) {
                if let Some((name, version)) = file.strip_suffix(".dist-info").and_then(|n| n.split_once('-')) {
                    out.push((name.to_lowercase().replace(['_', '.'], "-"), version.to_string()));
                }
            }
        }
        out.sort();
        out
    }

    // Loads a module, and those around it, unless the program has it already.
    pub fn load(&mut self, name: &str) -> C<Option<usize>> {
        if let Some(m) = self.module_named(name) {
            return Ok(Some(m));
        }
        if self.missing.iter().any(|m| m.as_str() == name) {
            return Ok(None);
        }
        let outer = match parent_of(name) {
            Some(p) => match self.load(p)? {
                Some(m) => Some(m),
                None => return Ok(None),
            },
            None => None,
        };
        // Loading the package may have loaded it.
        if let Some(m) = self.module_named(name) {
            return Ok(Some(m));
        }
        match self.find_source(name) {
            Some((src, file, package, library)) => {
                let m = self.add_module(name, &src, &file, package, library)?;
                if let (Some(p), Some(part)) = (outer, name.split('.').last()) {
                    self.modules[p].parts.push((sym(part), m));
                }
                Ok(Some(m))
            }
            None => {
                self.missing.push(name.to_string());
                Ok(None)
            }
        }
    }

    pub fn add_module(&mut self, name: &str, src: &str, file: &str, package: bool, library: bool) -> C<usize> {
        // A module that may look itself up in sys.modules has to be there, and only values are. It may do so where it
        // gives its name to a function, unless that is one that only uses it as text.
        let (mut body, next) = match crate::private::parse(src, self.next_id) {
            Ok(done) => done,
            Err(e) => return Err(format!("  File \"{}\"\nSyntaxError: {}", file, e)),
        };
        if !library {
            if let Err(e) = crate::check::check(&body, false) {
                return Err(format!("  File \"{}\"\nSyntaxError: {}", file, e));
            }
        }
        self.next_id = next;
        self.copy_defs(name, src, &body)?;
        for word in ["exc_info", "sys.exception", "__context__"] {
            // The library's own modules say nothing: that a program uses them does not mean that it asks.
            if src.contains(word) && (!library || name == "traceback" || name == "logging") {
                self.asks_handled = true;
            }
        }
        // A module that names __doc__ has its docstring there, which it may change.
        if !library && src.contains("__doc__") {
            let value = match body.first().map(|s| &s.k) {
                Some(St::Expr(Expr { k: Ex::Str(text), .. })) => Ex::Str(text.clone()),
                _ => Ex::None,
            };
            let target = Expr { line: 1, id: self.next_id, k: Ex::Name(sym("__doc__")) };
            let value = Expr { line: 1, id: self.next_id + 1, k: value };
            self.next_id += 2;
            let at = if matches!(value.k, Ex::Str(_)) { 1 } else { 0 };
            body.insert(at, Stmt { line: 1, k: St::Assign(vec![target], value) });
        }
        // So has one that names __annotations__ its annotations.
        if !library && src.contains("__annotations__") {
            let target = Expr { line: 1, id: self.next_id, k: Ex::Name(sym("__annotations__")) };
            let value = Expr { line: 1, id: self.next_id + 1, k: Ex::Dict(Vec::new()) };
            self.next_id += 2;
            let at = body.iter().take_while(|s| matches!(&s.k, St::Expr(Expr { k: Ex::Str(_), .. })) || matches!(&s.k, St::From(0, path, _) if path == "__future__")).count();
            body.insert(at, Stmt { line: 1, k: St::Assign(vec![target], value) });
        }
        if src.contains("ExceptionGroup") && name != "_groups" {
            let names = vec![(sym("ExceptionGroup"), None), (sym("BaseExceptionGroup"), None)];
            body.insert(0, Stmt { line: 1, k: St::From(0, "_groups".to_string(), names) });
        }
        if !library && src.contains("__format__") {
            self.has_format = true;
        }
        let m = self.modules.len();
        let unit = self.units.len();
        if library && name == "cmath" {
            self.any_complex = true;
        }
        if library && matches!(name, "decimal" | "fractions") {
            // Their numbers are classes of the runtime.
            for op in ["add", "sub", "mul", "truediv"].iter() {
                self.dyn_defs.push((m, None, sym(&format!("__{}__", op))));
                self.dyn_defs.push((m, None, sym(&format!("__r{}__", op))));
            }
        }
        let looks_at_hints = !library && ["singledispatch", "__annotations__", "get_type_hints", "inspect"].iter().any(|t| src.contains(*t));
        self.modules.push(Module {
            name: name.to_string(),
            file: file.to_string(),
            unit,
            body: Rc::new(empty_def(sym("<module>"), Vec::new())),
            package,
            scanned: false,
            parts: Vec::new(),
            used: false,
            library,
            as_value: !library && (looks_itself_up(src) || src.contains("get_type_hints")),
            open: false,
            replaced: false,
            asks_hints: !library && ["__annotations__", "get_type_hints"].iter().any(|t| src.contains(*t)),
            hints: looks_at_hints && !keeps_hints(&body),
            hint_texts: looks_at_hints && keeps_hints(&body),
        });
        let def = Rc::new(empty_def(sym("<module>"), Vec::new()));
        self.new_unit(UnitKind::Module, def, None, m);
        let place = (self.line, self.scanned_module);
        let classes = std::mem::replace(&mut self.open_classes, Vec::new());
        // What `__name__` is about in it
        let around = std::mem::replace(&mut self.scan.unit, unit);
        self.spread_stars(m, &mut body)?;
        self.scan.unit = around;
        let def = Rc::new(empty_def(sym("<module>"), body));
        self.units[unit].def = def.clone();
        self.modules[m].body = def;
        self.scanned_module = unit;
        self.scan_module(unit)?;
        self.modules[m].scanned = true;
        self.open_classes = classes;
        self.line = place.0;
        self.scanned_module = place.1;
        Ok(m)
    }

    // Puts the names in place of the star of `from m import *`.
    fn spread_stars(&mut self, m: usize, body: &mut Vec<Stmt>) -> C<()> {
        for s in body.iter_mut() {
            self.line = s.line;
            match &mut s.k {
                St::From(dots, path, names) if names.is_empty() => {
                    let full = self.full_path(m, *dots, path);
                    if let Some(from) = self.load(&full)? {
                        for n in self.public_names(from) {
                            names.push((n, None));
                        }
                    }
                    if names.is_empty() {
                        s.k = St::Import(vec![(full, Some(sym("%star")))]);
                    }
                }
                St::If(test, a, b) => {
                    // What never runs gives the module no names.
                    match self.static_test(test) {
                        Some(true) => b.clear(),
                        Some(false) => a.clear(),
                        None => {}
                    }
                    self.spread_stars(m, a)?;
                    self.spread_stars(m, b)?;
                }
                St::While(_, a, b) => {
                    self.spread_stars(m, a)?;
                    self.spread_stars(m, b)?;
                }
                St::Try(a, handlers, b, c) => {
                    self.spread_stars(m, a)?;
                    for h in handlers.iter_mut() {
                        self.spread_stars(m, &mut h.body)?;
                    }
                    self.spread_stars(m, b)?;
                    self.spread_stars(m, c)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn public_names(&self, m: usize) -> Vec<Sym> {
        let body = self.modules[m].body.clone();
        let mut listed: Option<Vec<Sym>> = None;
        // Whether __all__ gets names that aren't known: then it gives all the public names as well.
        let mut more_unknown = false;
        for s in body.body.iter() {
            match &s.k {
                St::Assign(targets, v) if crate::scope::is_name(&targets[0], "__all__") => listed = texts_of(v),
                St::Aug(t, "+", v) if crate::scope::is_name(t, "__all__") => {
                    match (&mut listed, texts_of(v)) {
                        (Some(all), Some(more)) => all.extend(more),
                        _ => more_unknown = true,
                    }
                }
                // `__all__.extend(...)` and `__all__.append(...)`
                St::Expr(e) => if let Ex::Call(f, args) = &e.k {
                    if let Ex::Attr(on, method) = &f.k {
                        if crate::scope::is_name(on, "__all__") && (method.is("extend") || method.is("append")) {
                            let more = match (method.is("append"), args.first()) {
                                (true, Some(a)) => match &a.value.k {
                                    Ex::Str(t) => Some(vec![sym(t)]),
                                    _ => None,
                                },
                                (false, Some(a)) => texts_of(&a.value),
                                _ => None,
                            };
                            match (&mut listed, more) {
                                (Some(all), Some(more)) => all.extend(more),
                                _ => more_unknown = true,
                            }
                        }
                    }
                },
                _ => {}
            }
        }
        let unit = &self.units[self.modules[m].unit];
        let mut found: Vec<(usize, Sym)> = Vec::new();
        if let Some(all) = listed {
            if !more_unknown {
                return all;
            }
            for n in all.iter() {
                if let Some(v) = unit.names.get(n) {
                    found.push((*v, *n));
                }
            }
        }
        for (n, v) in unit.names.iter() {
            if !n.text().starts_with('_') && !found.iter().any(|x| x.1 == *n) {
                found.push((*v, *n));
            }
        }
        found.sort_by_key(|x| x.0);
        found.iter().map(|x| x.1).collect()
    }

    // The full name of the module that `from ..path import` names in module `m`
    pub fn full_path(&self, m: usize, dots: usize, path: &str) -> String {
        if dots == 0 {
            return path.to_string();
        }
        let mut at = self.modules[m].name.clone();
        let mut up = if self.modules[m].package { dots - 1 } else { dots };
        while up > 0 {
            at = match parent_of(&at) {
                Some(p) => p.to_string(),
                None => String::new(),
            };
            up -= 1;
        }
        if path.is_empty() {
            at
        } else if at.is_empty() {
            path.to_string()
        } else {
            format!("{}.{}", at, path)
        }
    }

    // What importing means for the variables

    fn note_timed(&mut self, path: &str) {
        let here = self.units[self.scan.unit].module;
        if matches!(path, "datetime" | "_pydatetime") || here > 0 && self.modules[here].name.as_str() == "_pydatetime" {
            self.timed.push(here);
        }
    }

    // Loads a module that the scanned one imports.
    pub fn load_imported(&mut self, name: &str) -> C<Option<usize>> {
        let found = self.load(name)?;
        let here = self.units[self.scan.unit].module;
        if found.is_none() && !self.modules[here].library && !self.not_found.iter().any(|m| m.as_str() == name) {
            self.not_found.push(name.to_string());
        }
        Ok(found)
    }

    pub fn scan_import(&mut self, path: &str) -> C<()> {
        self.note_timed(path);
        for p in prefixes(path) {
            if self.load_imported(&p)?.is_none() {
                break;
            }
        }
        Ok(())
    }

    pub fn scan_from(&mut self, dots: usize, path: &str, names: &Vec<(Sym, Option<Sym>)>) -> C<()> {
        self.note_timed(path);
        let here = self.units[self.scan.unit].module;
        let full = self.full_path(here, dots, path);
        if full.as_str() != "_rt" {
            self.scan_import(&full)?;
            if let Some(m) = self.module_named(&full) {
                for (n, _) in names.iter() {
                    let unit = self.modules[m].unit;
                    match self.units[unit].names.get(n).copied() {
                        Some(v) => {
                            self.vars[v].global = true;
                            if m == here {
                                self.load(&format!("{}.{}", full, n.text()))?;
                            }
                        }
                        None if self.builtin_member(m, *n) => {}
                        None => {
                            self.load_imported(&format!("{}.{}", full, n.text()))?;
                        }
                    }
                }
            }
        }
        for (n, other) in names.iter() {
            let target = match other {
                Some(o) => *o,
                None => *n,
            };
            self.bind_name(target);
        }
        Ok(())
    }

    // Statements

    // Runs a module, unless it has run.
    fn start_module(&mut self, m: usize) {
        self.modules[m].used = true;
        let unit = self.modules[m].unit;
        self.reach(unit);
        if m == 0 {
            return;
        }
        self.fun.starts = true;
        let g = self.g();
        let code = self.q(&format!("start_{}({})", m, g));
        self.line(&format!("if !{}.{}.get() {{ {}; }}", g, self.program_code("started", m), code));
    }

    // Runs a module and those around it. Gives None, after code that raises an exception, if there is no such module.
    fn run_module(&mut self, path: &str) -> C<Option<usize>> {
        let mut found = None;
        for p in prefixes(path) {
            match self.module_named(&p) {
                Some(m) => {
                    self.start_module(m);
                    found = Some(m);
                }
                None => {
                    let code = self.fail(&format!("raise(k::MODULE_NOT_FOUND_ERROR, {})", quote(&format!("No module named '{}'", p))));
                    self.line(&format!("{};", code));
                    return Ok(None);
                }
            }
        }
        Ok(found)
    }

    // Whether the program adds finders to sys.meta_path, which may give modules that it doesn't have
    pub fn uses_meta_path(&self) -> bool {
        let Some(m) = self.module_named("sys") else { return false };
        match self.units[self.modules[m].unit].names.get(&sym("meta_path")) {
            Some(v) => self.vars[*v].wanted,
            None => false,
        }
    }

    // A module that only a finder of sys.meta_path may give: the code that imports it while the program runs
    fn hooked_module(&mut self, path: &str) -> Option<String> {
        if !self.uses_meta_path() || self.module_named(path).is_some() {
            return None;
        }
        // The modules around it are imported first.
        let first = crate::scope::first_part(path);
        let m = self.module_named(first)?;
        self.start_module(m);
        // The runtime calls these by name, so the classes of the finders keep them.
        for name in ["find_spec", "find_module", "create_module", "exec_module", "load_module", "loader"] {
            self.note_get(sym(name));
        }
        Some(self.q(&format!("import_by_name(&V::Str(Str::new({})))", quote(path))))
    }

    pub fn import_stmt(&mut self, items: &Vec<(String, Option<Sym>)>) -> C<()> {
        for (path, other) in items.iter() {
            if let Some(code) = self.hooked_module(path) {
                match other {
                    Some(o) if !o.is("%star") => self.set_name(*o, own(code, Ty::Dyn), false)?,
                    _ => {
                        self.line(&format!("{};", code));
                        let first = sym(crate::scope::first_part(path));
                        let m = self.module_named(crate::scope::first_part(path)).unwrap_or(0);
                        self.set_name(first, quiet("()".to_string(), Ty::Module(m)), false)?;
                    }
                }
                continue;
            }
            let last = match self.run_module(path)? {
                Some(m) => m,
                None => return Ok(()),
            };
            let (name, m) = match other {
                Some(o) if o.is("%star") => continue,
                Some(o) => (*o, last),
                None => {
                    let first = crate::scope::first_part(path);
                    match self.module_named(first) {
                        Some(m) => (sym(first), m),
                        None => continue,
                    }
                }
            };
            self.set_name(name, quiet("()".to_string(), Ty::Module(m)), false)?;
        }
        Ok(())
    }

    pub fn from_stmt(&mut self, dots: usize, path: &str, names: &Vec<(Sym, Option<Sym>)>) -> C<()> {
        let here = self.units[self.fun.unit].module;
        let full = self.full_path(here, dots, path);
        if full.as_str() == "_rt" {
            for (n, other) in names.iter() {
                let text = n.text();
                match NATIVES.iter().position(|(name, _, _, _)| *name == text.as_str()) {
                    Some(i) => self.set_name(match other {
                        Some(o) => *o,
                        None => *n,
                    }, quiet("()".to_string(), Ty::Native(i)), false)?,
                    None => return self.err(&format!("the runtime has no function {}", text)),
                }
            }
            return Ok(());
        }
        if let Some(code) = self.hooked_module(&full) {
            self.line("{");
            self.line(&format!("let hooked = {};", code));
            for (n, other) in names.iter() {
                let id = self.name_id(*n);
                let found = self.q(&format!("from_module(&hooked, {})", id));
                self.set_name(other.unwrap_or(*n), own(found, Ty::Dyn), false)?;
            }
            self.line("}");
            return Ok(());
        }
        let m = match self.run_module(&full)? {
            Some(m) => m,
            None => return Ok(()),
        };
        let lazy = self.is_lazy();
        for (n, other) in names.iter() {
            if lazy && !self.is_wanted(match other {
                Some(o) => *o,
                None => *n,
            }) {
                continue;
            }
            let unit = self.modules[m].unit;
            // `from . import part` in the package itself means its part.
            let is_part = m == here && self.modules[m].parts.iter().any(|(p, _)| p == n);
            let val = match self.units[unit].names.get(n).copied() {
                Some(v) if !is_part && !self.has_fallback(unit, v) => {
                    self.vars[v].global = true;
                    if let Ty::Module(sub) = self.vars[v].ty {
                        self.start_module(sub);
                    }
                    self.read_from(m, v, "\u{1}")
                }
                _ => {
                    let part = self.modules[m].parts.iter().find(|(p, _)| p == n).map(|(_, m)| *m);
                    match part {
                        Some(sub) => {
                            self.start_module(sub);
                            quiet("()".to_string(), Ty::Module(sub))
                        }
                        // What every module has
                        None if matches!(n.text().as_str(), "__doc__" | "__name__" | "__file__" | "__package__" | "__dict__") => {
                            let v = self.module_attr(m, *n)?;
                            self.set_name(match other {
                                Some(o) => *o,
                                None => *n,
                            }, v, false)?;
                            continue;
                        }
                        None if self.builtin_member(m, *n) => {
                            let v = self.builtin_name(&n.text())?;
                            self.set_name(match other {
                                Some(o) => *o,
                                None => *n,
                            }, v, false)?;
                            continue;
                        }
                        // setattr() of any name may have given the module this one.
                        None if self.modules[m].replaced || self.modules[m].open || self.any_set || self.units[unit].names.contains_key(&sym("__getattr__")) => {
                            self.note_get(*n);
                            self.note_get(sym("__getattr__"));
                            let object = self.module_value(m)?;
                            let id = self.name_id(*n);
                            own(self.q(&format!("from_module(&{}, {})", object, id)), Ty::Dyn)
                        }
                        None => {
                            let message = format!("cannot import name '{}' from '{}' ({})", n.text(), full, self.modules[m].file);
                            let code = self.fail(&format!("raise(k::IMPORT_ERROR, {})", quote(&message)));
                            self.line(&format!("{};", code));
                            return Ok(());
                        }
                    }
                }
            };
            self.set_name(match other {
                Some(o) => *o,
                None => *n,
            }, val, false)?;
        }
        Ok(())
    }

    // Whether the name is one that the module builtins has
    pub fn builtin_member(&self, m: usize, name: Sym) -> bool {
        self.modules[m].name.as_str() == "builtins" && {
            let text = name.text();
            matches!(text.as_str(), "Ellipsis" | "NotImplemented") || crate::calls::is_builtin(&text) || crate::stmt::builtin_class_id(&text).is_some()
        }
    }

    // Whether only a function of the module sets the variable, and the module has a __getattr__() for when it hasn't yet
    fn has_fallback(&self, unit: usize, v: usize) -> bool {
        !self.vars[v].firm && self.vars[v].ty != Ty::Bot && self.units[unit].names.contains_key(&sym("__getattr__"))
            && !is_single(&self.vars[v].ty)
    }

    // Reads a variable of another module. The mark tells the runtime which error to raise if it has no value.
    fn read_from(&mut self, m: usize, v: usize, mark: &str) -> Val {
        if self.vars[v].firm && !self.vars[v].early {
            return self.read_var(v);
        }
        self.asked_from = Some(format!("{}{}", self.modules[m].name, mark));
        let out = self.read_var(v);
        self.asked_from = None;
        out
    }

    // `module.name`
    pub fn module_attr(&mut self, m: usize, name: Sym) -> C<Val> {
        let unit = self.modules[m].unit;
        if let Some(v) = self.units[unit].names.get(&name).copied().filter(|v| !self.has_fallback(unit, *v)) {
            if !self.vars[v].global {
                self.vars[v].global = true;
                self.change("a variable of another module");
            }
            return Ok(self.read_from(m, v, "\0"));
        }
        // A module that is imported by name may not have run yet.
        if let Some((_, sub)) = self.modules[m].parts.iter().find(|(p, s)| *p == name && !self.late_modules.contains(s)) {
            return Ok(quiet("()".to_string(), Ty::Module(*sub)));
        }
        let text = name.text();
        if self.builtin_member(m, name) {
            return self.builtin_name(&text);
        }
        let shown = match text.as_str() {
            "__name__" => self.modules[m].name.clone(),
            "__file__" => self.modules[m].file.clone(),
            "__package__" => match parent_of(&self.modules[m].name) {
                Some(p) if !self.modules[m].package => p.to_string(),
                _ => self.modules[m].name.clone(),
            },
            "__doc__" => match doc_of(&self.modules[m].body.body) {
                Some(d) => d,
                None => return Ok(none()),
            },
            "__dict__" => {
                let code = self.names_of(m)?;
                return Ok(own(code, Ty::Dyn));
            }
            _ => {
                if self.may_come_later(m, name) {
                    if !self.dyn_gets.contains(&name) {
                        self.dyn_gets.push(name);
                        self.change("a name of a module that may come later");
                    }
                    self.note_get(sym("__getattr__"));
                    let object = self.module_value(m)?;
                    let id = self.name_id(name);
                    return Ok(own(self.q(&format!("getattr(&{}, {})", object, id)), Ty::Dyn));
                }
                let message = format!("module '{}' has no attribute '{}'", self.modules[m].name, text);
                return Ok(self.throw(&format!("raise(k::ATTRIBUTE_ERROR, {})", quote(&message))));
            }
        };
        Ok(self.str_literal(&shown))
    }

    // Whether a module has the name, if nothing that the program does can change that
    pub fn module_has(&self, m: usize, name: Sym) -> Option<bool> {
        let unit = self.modules[m].unit;
        if self.may_come_later(m, name) || self.builtin_member(m, name) || matches!(name.text().as_str(), "__name__" | "__file__" | "__package__" | "__doc__" | "__dict__") {
            return None;
        }
        match self.units[unit].names.get(&name) {
            None => Some(false),
            Some(v) => {
                let var = &self.vars[*v];
                let made = self.modules[m].body.body.iter().any(|s| match &s.k {
                    St::Def(f) => f.name == name,
                    St::Class(c) => c.name == name,
                    _ => false,
                });
                if self.modules[m].library && (var.sure || made) && !var.flagged && var.sets == 1 && !var.looped { Some(true) } else { None }
            }
        }
    }

    // Whether something may give the module the name while the program runs. Modules of the library don't expect new names
    // in each other only because the program sets attributes by computed names, most likely those of its own objects.
    fn may_come_later(&self, m: usize, name: Sym) -> bool {
        let inside = self.modules[m].library && self.modules[self.units[self.fun.unit].module].library;
        self.any_set && !inside || self.module_sets.contains(&name) || self.modules[m].parts.iter().any(|(p, _)| *p == name) || self.dyn_sets.iter().any(|(n, _)| *n == name)
            || self.modules[m].replaced || self.units[self.modules[m].unit].names.contains_key(&sym("__getattr__"))
    }

    // The value of a global as an `Option<V>`
    fn if_set(&mut self, v: usize) -> C<String> {
        let ty = self.vars[v].ty.clone();
        if !self.vars[v].global {
            self.vars[v].global = true;
            self.change("a variable by name");
        }
        self.want(v);
        if is_single(&ty) {
            if let Ty::Module(m) = ty {
                // What `import` gave is in the dict of a module that hands it on, or that the program reads by that name.
                let unit = self.vars[v].unit;
                let asked = self.dyn_gets.contains(&self.vars[v].name) || self.modules[m].as_value
                    || self.runs_text && self.text_reads.contains(&self.vars[v].name) || self.hint_names.contains_key(&self.vars[v].name);
                if !(self.modules[self.units[unit].module].replaced || asked) || !self.modules[m].used {
                    return Ok("None".to_string());
                }
                let code = self.module_value(m)?;
                return Ok(format!("if g.{}.get() {{ Some({}) }} else {{ None }}", self.program_code("started", m), code));
            }
            if let Ty::Native(i) = ty {
                return Ok(format!("Some({})", self.native_value(i)?));
            }
            // A function or a class that isn't made yet has no value.
            self.fun.errs.push(String::new());
            let code = self.dynamic(&quiet("()".to_string(), ty));
            self.fun.errs.pop();
            return Ok(format!("(|| -> R<V> {{ Ok({}) }})().ok()", code?));
        }
        self.escape(&ty);
        let g = self.g();
        let code = format!("{}.{}", g, self.global_code(v));
        if self.is_bare(v) {
            return Ok(format!("Some({})", self.cast(format!("{}.get()", code), &ty, &Ty::Dyn)?));
        }
        if is_copy(&ty) {
            let shown = self.cast("x".to_string(), &ty, &Ty::Dyn)?;
            return Ok(format!("(match {}.get() {{ Some(x) => Some({}), None => None }})", code, shown));
        }
        Ok(if self.is_static(v) {
            format!("(match {}.get() {{ Some(x) => Some(x.to_v()), None => None }})", code)
        } else {
            format!("(match &*{}.borrow() {{ Some(x) => Some(x.to_v()), None => None }})", code)
        })
    }

    // The names of a module with their values, as a dict that doesn't change along with them
    fn names_of(&mut self, m: usize) -> C<String> {
        if self.modules[m].open {
            self.note_any_attr();
            let object = self.module_value(m)?;
            return Ok(self.q(&format!("getattr(&{}, n::__dict__)", object)));
        }
        // It has the runtime's builtins as well.
        if self.modules[m].name == "builtins" {
            let object = self.module_value(m)?;
            return Ok(self.q(&format!("getattr(&{}, n::__dict__)", object)));
        }
        let unit = self.modules[m].unit;
        let mut all: Vec<(Sym, usize)> = self.units[unit].names.iter().map(|(n, v)| (*n, *v)).collect();
        all.sort_by_key(|x| x.1);
        let mut parts = vec![format!("(\"__name__\", Some(V::Str(Str::new({}))))", quote(&self.modules[m].name))];
        for (n, v) in all {
            let code = self.if_set(v)?;
            parts.push(format!("({}, {})", quote(&n.text()), code));
        }
        Ok(self.q(&format!("names_dict(vec![{}])", parts.join(", "))))
    }

    // `importlib.import_module("m")` and `__import__("m")`: the name, and whether it gives the last part of it
    pub fn plain_import(f: &Expr, args: &Vec<Arg>) -> Option<(String, bool)> {
        let last = match dotted(f) {
            Some(p) if p.as_str() == "__import__" => false,
            Some(p) if p.as_str() == "import_module" || p.as_str() == "importlib.import_module" => true,
            _ => return None,
        };
        match args.first() {
            Some(Arg { kind: ArgKind::Pos, value }) => match &value.k {
                Ex::Str(s) if !s.is_empty() && !s.starts_with('.') => Some((s.to_string(), last)),
                _ => None,
            },
            _ => None,
        }
    }

    // `importlib.resources.files("m")`: the name
    pub fn resource_anchor(f: &Expr, args: &Vec<Arg>) -> Option<String> {
        match dotted(f) {
            Some(p) if matches!(p.as_str(), "files" | "resources.files" | "importlib.resources.files") => {}
            _ => return None,
        }
        match args.first() {
            Some(Arg { kind: ArgKind::Pos, value }) => match &value.k {
                Ex::Str(s) if !s.is_empty() && !s.starts_with('.') => Some(s.to_string()),
                _ => None,
            },
            _ => None,
        }
    }

    // `import_module(name)` with a name that only the running program knows. How it begins may be known.
    pub fn note_late(&mut self, f: &Expr, args: &Vec<Arg>) {
        match dotted(f) {
            Some(p) if matches!(p.as_str(), "__import__" | "import_module" | "importlib.import_module") => {}
            _ => return,
        }
        self.late = true;
        let m = self.units[self.scan.unit].module;
        if !self.late_importers.contains(&m) {
            self.late_importers.push(m);
        }
        let name = self.modules[m].name.clone();
        let package = if self.modules[m].package { name.clone() } else {
            match parent_of(&name) {
                Some(p) => p.to_string(),
                None => String::new(),
            }
        };
        let mut start = String::new();
        // Gives whether all of it is known
        let mut add = |e: &Expr| match &e.k {
            Ex::Str(s) => {
                start.push_str(s);
                true
            }
            Ex::Name(n) if n.is("__name__") => {
                start.push_str(&name);
                true
            }
            Ex::Name(n) if n.is("__package__") => {
                start.push_str(&package);
                true
            }
            _ => false,
        };
        let mut e = match args.first() {
            Some(a) => &a.value,
            None => return,
        };
        let mut rest = Vec::new();
        while let Ex::Bin(a, "+", b) = &e.k {
            rest.push(&**b);
            e = a;
        }
        let whole = match &e.k {
            Ex::FStr(parts) => parts.iter().all(|p| match p {
                FPart::Lit(s) => add(&Expr { line: 0, id: 0, k: Ex::Str(Rc::new(s.clone())) }),
                FPart::Value(x, _, _) => add(x),
            }),
            _ => add(e),
        };
        if whole {
            for x in rest.iter().rev() {
                if !add(x) {
                    break;
                }
            }
        }
        if start.starts_with('.') {
            start = format!("{}{}", package, start);
        }
        if start.contains('.') && !self.late_starts.contains(&start) {
            self.late_starts.push(start);
        }
    }

    // Loads the modules that the program may import by name: those that it has as text, and those that the user names.
    pub fn load_late(&mut self, asked: &Vec<String>) -> C<()> {
        let mut found = Vec::new();
        for name in asked.iter() {
            match self.load(name)? {
                Some(m) => found.push(m),
                None => return Err(format!("rattle-python: there is no module '{}'", name)),
            }
        }
        if self.runs_text {
            self.tree_module = self.module_named("ast");
            // The text may import what the program has.
            let mut i = 0;
            while i < self.text_names.len() {
                let name = self.text_names[i].clone();
                i += 1;
                if self.module_named(&name).is_some() || self.find_source(&name).is_some() {
                    if let Some(m) = self.load(&name)? {
                        found.push(m);
                    }
                }
            }
        }
        if self.late {
            let mut i = 0;
            // Loading one may bring more names.
            while i < self.late_names.len() {
                let (mut name, from) = self.late_names[i].clone();
                i += 1;
                if !name.contains('.') {
                    // A module that imports by name may name a top-level one of the program's folders.
                    if !self.late_importers.contains(&from) {
                        continue;
                    }
                    match self.module_named(&name) {
                        Some(m) if self.modules[m].library => continue,
                        Some(_) => {}
                        None => if !self.find_source(&name).is_some_and(|(_, file, _, _)| !file.starts_with(self.library.as_str())) {
                            continue;
                        },
                    }
                } else {
                    match self.module_named(crate::scope::first_part(&name)) {
                        Some(m) if !self.modules[m].library && self.modules[m].package => {}
                        // A part of a library package that the program has. Packages such as six list many that they may never import.
                        Some(_) if (from == 0 || self.modules[from].library) && self.find_source(&name).is_some() => {}
                        _ => continue,
                    }
                }
                // `package.module.name` may be what the program wants of a module.
                if self.module_named(&name).is_none() && self.find_source(&name).is_none() {
                    match name.rfind('.') {
                        Some(at) => name = name[..at].to_string(),
                        None => continue,
                    }
                }
                if self.module_named(&name).is_some() || self.find_source(&name).is_some() {
                    if let Some(m) = self.load(&name)? {
                        found.push(m);
                    }
                }
            }
        }
        for m in 1..self.modules.len() {
            let name = self.modules[m].name.as_str();
            if self.late_starts.iter().any(|s| name.starts_with(s.as_str())) {
                found.push(m);
            }
        }
        found.sort();
        found.dedup();
        // import_module("a.b") may ask for "a" as well, whose name looks like any other word.
        for m in found.clone() {
            for name in prefixes(&self.modules[m].name.clone()) {
                found.extend(self.module_named(&name));
            }
        }
        found.sort();
        found.dedup();
        self.late_modules = found;
        Ok(())
    }

    pub fn import_value(&mut self, path: &str, last: bool) -> C<Val> {
        let m = match self.run_module(path)? {
            Some(m) => m,
            None => return Ok(quiet("V::None".to_string(), Ty::Dyn)),
        };
        let m = if last { m } else {
            match self.module_named(crate::scope::first_part(path)) {
                Some(m) => m,
                None => m,
            }
        };
        Ok(quiet("()".to_string(), Ty::Module(m)))
    }

    // Whether a function belongs to a module that is written in C elsewhere: it never becomes a method.
    pub fn is_loose(&self, u: usize) -> bool {
        let m = &self.modules[self.units[u].module];
        if m.library && m.name == "functools" {
            return self.units[u].class.is_none() && matches!(crate::private::shown(self.units[u].name).as_str(), "reduce" | "cmp_to_key");
        }
        m.library && self.units[u].class.is_none() && matches!(m.name.as_str(), "time" | "math" | "operator" | "heapq" | "bisect"
            | "itertools" | "binascii" | "zlib" | "struct" | "hashlib" | "random" | "_csv" | "cmath")
    }

    // The module that functions and classes say they are from
    pub fn shown_module(&self, m: usize) -> String {
        let name = self.modules[m].name.as_str();
        match name {
            "_pydatetime" | "_pydecimal" | "_ast" if self.modules[m].library => name.trim_start_matches("_py").trim_start_matches('_').to_string(),
            "_collections_abc" if self.modules[m].library => "collections.abc".to_string(),
            _ => name.to_string(),
        }
    }

    // Whether the ints here have no limit: the program asked for it, or it's a library module that needs it.
    pub fn is_wide(&self) -> bool {
        if self.big_ints {
            return true;
        }
        let m = &self.modules[self.units[self.fun.unit].module];
        m.library && matches!(m.name.as_str(), "ipaddress" | "fractions" | "decimal" | "_pydecimal" | "numbers" | "statistics"
            | "secrets" | "uuid" | "pickle" | "colorsys" | "hashlib")
    }

    pub fn globals_dict(&mut self) -> C<String> {
        let m = self.units[self.fun.unit].module;
        self.names_of(m)
    }

    // `locals()`: a dict that doesn't change along with the variables
    pub fn locals_dict(&mut self) -> C<String> {
        let u = self.fun.unit;
        if self.units[u].kind == UnitKind::Module {
            return self.globals_dict();
        }
        let mut all: Vec<(Sym, usize)> = self.units[u].names.iter().map(|(n, v)| (*n, *v)).collect();
        for v in self.units[u].captures.clone() {
            let n = self.vars[v].name;
            if !all.iter().any(|(m, _)| *m == n) {
                all.push((n, v));
            }
        }
        all.sort_by_key(|x| x.1);
        let mut parts = Vec::new();
        for (n, v) in all {
            if n.text().contains(|c: char| !crate::marks::in_name(c)) {
                continue;
            }
            self.fun.errs.push(String::new());
            let val = self.read_var(v);
            let code = self.dynamic(&val);
            self.fun.errs.pop();
            parts.push(format!("({}, (|| -> R<V> {{ Ok({}) }})().ok())", quote(&n.text()), code?));
        }
        Ok(self.q(&format!("names_dict(vec![{}])", parts.join(", "))))
    }

    // A module as a value
    // `sys.modules["name"]` needs the module as a value.
    pub fn note_module_name(&mut self, of: &Expr, name: &Expr) -> C<()> {
        if let (Ex::Attr(sys, all), Ex::Str(name)) = (&of.k, &name.k) {
            if all.is("modules") && matches!(&sys.k, Ex::Name(n) if n.is("sys")) {
                if let Some(m) = self.module_named(name).filter(|m| self.modules[*m].used) {
                    self.module_value(m)?;
                }
            }
        }
        Ok(())
    }

    pub fn module_value(&mut self, m: usize) -> C<String> {
        if !self.modules[m].as_value {
            self.modules[m].as_value = true;
            self.change("a module as a value");
        }
        let g = self.g();
        if self.modules[m].replaced {
            let name = quote(&self.modules[m].name);
            return Ok(self.q(&format!("module_now({}, value_of_{}({})?)", name, m, g)));
        }
        Ok(self.q(&format!("value_of_{}({})", m, g)))
    }

    // The functions that run modules, and those that make values of them
    pub fn write_modules(&mut self, out: &mut String) -> C<()> {
        for m in 0..self.modules.len() {
            let unit = self.modules[m].unit;
            if self.modules[m].used && m != 0 {
                let call = if self.units[unit].uses_g { "g" } else { "" };
                let note = if self.modules[m].as_value { format!("note_module(&value_of_{}(g)?)?;\n", m) } else { String::new() };
                let forget = if self.modules[m].as_value { format!("forget_module({});\n", quote(&self.modules[m].name)) } else { String::new() };
                // The next import of a module that failed runs it again.
                out.push_str(&format!(
                    "fn start_{}(g: G) -> R<()> {{\ng.{}.set(true);\n{}{}let out = f_{}({});\n{}if out.is_err() {{\n{}g.{}.set(false);\n}}\nout.map(|_| ())\n}}\n\n",
                    m, self.program_code("started", m), note,
                    if self.asks_module { format!("let around = enter_module({});\n", quote(&self.modules[m].name)) } else { String::new() },
                    self.unit_name(unit), call, if self.asks_module { "enter_module(around);\n" } else { "" }, forget, self.program_code("started", m)));
            }
            if !self.modules[m].as_value {
                continue;
            }
            self.fun = fresh_fun(unit);
            self.scan = self.fresh_scan(unit);
            let mut all: Vec<(Sym, usize)> = self.units[unit].names.iter().map(|(n, v)| (*n, *v)).collect();
            all.sort_by_key(|x| x.1);
            let mut ids = Vec::new();
            let mut reads = String::new();
            let mut writes = String::new();
            for (n, v) in all {
                let hinted = self.hint_names.get(&n).is_some_and(|is_part| *is_part || !self.modules[m].library);
                if self.any_attr || self.modules[m].open || hinted || self.dyn_gets.contains(&n) || self.dyn_calls.iter().any(|(c, _)| *c == n) {
                    let code = self.if_set(v)?;
                    let id = self.name_id(n);
                    reads.push_str(&format!("{} => {},\n", id, code));
                    ids.push(id);
                }
                if !(self.any_set || self.modules[m].open || self.dyn_sets.iter().any(|(m, _)| *m == n)) || matches!(self.vars[v].ty, Ty::Module(_) | Ty::Native(_)) {
                    continue;
                }
                if self.vars[v].sets < 2 || self.vars[v].sure || self.vars[v].literal.is_some() {
                    self.vars[v].sets = 2;
                    self.vars[v].sure = false;
                    self.vars[v].literal = None;
                    self.change("a global that is set by name");
                }
                let mut code = self.capture(&mut |g: &mut Gen| g.set_var(v, &reference("v".to_string(), Ty::Dyn)))?;
                if n.is("stdout") && self.modules[m].name.as_str() == "sys" {
                    code.push_str("set_stdout(v);\n");
                    self.note_stdout();
                }
                if n.is("unraisablehook") && self.modules[m].name.as_str() == "sys" {
                    code.push_str("set_hook(v);\n");
                }
                let id = self.name_id(n);
                writes.push_str(&format!("{} => {{\n{}}}\n", id, code));
            }
            for (n, sub) in self.modules[m].parts.clone() {
                if self.modules[sub].used && (self.any_attr || self.dyn_gets.contains(&n)) && !self.units[unit].names.contains_key(&n) {
                    let code = self.module_value(sub)?;
                    let id = self.name_id(n);
                    reads.push_str(&format!("{} => if g.{}.get() {{ Some({}) }} else {{ None }},\n", id, self.program_code("started", sub), code));
                    ids.push(id);
                }
            }
            // The module builtins has the builtins, which a program may read by name.
            let rest = if self.modules[m].name.as_str() == "builtins" {
                for name in ["exec", "eval", "compile"] {
                    let code = self.builtin_name(name)?;
                    let code = self.dynamic(&code)?;
                    reads.push_str(&format!("{} => Some({}),\n", self.name_id(sym(name)), code));
                }
                "builtin(name_text(name).as_str()).ok()"
            } else {
                "None"
            };
            out.push_str(&format!(
                "fn live_{}(g: G, name: u32, new: Option<&V>) -> R<Option<V>> {{\n\
                 if let Some(v) = new {{\nmatch name {{\n{}_ => return Ok(None),\n}}\nreturn Ok(Some(V::None));\n}}\n\
                 Ok(match name {{\n{}_ => {},\n}})\n}}\n\n", m, writes, reads, rest));
            // A module of the library has no file of its own.
            let file = if self.modules[m].file.starts_with('<') { String::new() } else {
                format!("module_file(&v, {}, {});\n", quote(&self.modules[m].file.clone()), self.modules[m].package)
            };
            out.push_str(&format!(
                "fn value_of_{}(g: G) -> R<V> {{\nif let Some(v) = &*g.{}.borrow() {{\nreturn Ok(v.clone());\n}}\n\
                 let v = module_of({}, vec![{}], Rc::new(move |name: u32, new: Option<&V>| live_{}(g, name, new)));\n\
                 {}store(&g.{}, v.clone());\nOk(v)\n}}\n\n",
                m, self.program_code("module", m), quote(&self.modules[m].name.clone()), ids.join(", "), m, file, self.program_code("module", m)));
        }
        Ok(())
    }

    // Tests whose result the compiler knows

    pub fn static_test(&self, e: &Expr) -> Option<bool> {
        match &e.k {
            Ex::Bool(b) => Some(*b),
            Ex::Int(i) => Some(*i != 0),
            Ex::Name(n) => {
                if n.is("TYPE_CHECKING") {
                    Some(false)
                } else if n.is("__debug__") {
                    Some(true)
                } else {
                    None
                }
            }
            Ex::Attr(_, n) if n.is("TYPE_CHECKING") => Some(false),
            Ex::Un("not", a) => self.static_test(a).map(|b| !b),
            Ex::And(items) => {
                let mut out = Some(true);
                // What comes before still has to run.
                let mut silent = true;
                for x in items.iter() {
                    match self.static_test(x) {
                        Some(false) => return if silent { Some(false) } else { None },
                        Some(true) => {}
                        None => {
                            out = None;
                            silent = silent && matches!(x.k, Ex::Name(_));
                        }
                    }
                }
                out
            }
            Ex::Or(items) => {
                let mut out = Some(false);
                let mut silent = true;
                for x in items.iter() {
                    match self.static_test(x) {
                        Some(true) => return if silent { Some(true) } else { None },
                        Some(false) => {}
                        None => {
                            out = None;
                            silent = silent && matches!(x.k, Ex::Name(_));
                        }
                    }
                }
                out
            }
            Ex::Cmp(a, rest) if rest.len() == 1 => self.static_compare(a, rest[0].0, &rest[0].1),
            Ex::Call(f, args) if args.len() == 1 => match (&f.k, &args[0].value.k) {
                (Ex::Attr(a, n), Ex::Str(s)) if n.is("startswith") && is_path(a, "sys.platform") => Some("linux".starts_with(s.as_str())),
                _ => None,
            },
            _ => None,
        }
    }

    fn static_compare(&self, a: &Expr, op: &str, b: &Expr) -> Option<bool> {
        if let Ex::Str(s) = &b.k {
            let text = if crate::scope::is_name(a, "__name__") {
                let unit = self.scan.unit;
                if unit >= self.units.len() {
                    return None;
                }
                self.modules[self.units[unit].module].name.clone()
            } else if is_path(a, "sys.platform") {
                "linux".to_string()
            } else if is_path(a, "os.name") {
                "posix".to_string()
            } else {
                return None;
            };
            return match op {
                "==" => Some(text.as_str() == s.as_str()),
                "!=" => Some(text.as_str() != s.as_str()),
                _ => None,
            };
        }
        let ordering = if is_path(a, "sys.version_info") {
            let items = match &b.k {
                Ex::Tuple(items) => items,
                _ => return None,
            };
            let mut found = std::cmp::Ordering::Greater;
            for (i, x) in items.iter().enumerate() {
                let n = match &x.k {
                    Ex::Int(n) => *n,
                    _ => return None,
                };
                let own = if i < 2 { VERSION[i] } else { 0 };
                if own != n {
                    found = own.cmp(&n);
                    break;
                }
            }
            found
        } else {
            let own = match &a.k {
                Ex::Index(x, i) if is_path(x, "sys.version_info") => match &i.k {
                    Ex::Int(i) if *i == 0 || *i == 1 => VERSION[*i as usize],
                    _ => return None,
                },
                Ex::Attr(x, n) if is_path(x, "sys.version_info") && n.is("major") => VERSION[0],
                Ex::Attr(x, n) if is_path(x, "sys.version_info") && n.is("minor") => VERSION[1],
                _ => return None,
            };
            match &b.k {
                Ex::Int(n) => own.cmp(n),
                _ => return None,
            }
        };
        let order = ordering as i64;
        Some(match op {
            "<" => order < 0,
            "<=" => order <= 0,
            ">" => order > 0,
            ">=" => order >= 0,
            "==" => order == 0,
            "!=" => order != 0,
            _ => return None,
        })
    }
}

fn is_path(e: &Expr, path: &str) -> bool {
    matches!(dotted(e), Some(p) if p.as_str() == path)
}

pub fn empty_def(name: Sym, body: Vec<Stmt>) -> Def {
    Def { name, line: 0, id: 0, params: Vec::new(), returns: None, decorators: Vec::new(), body, is_async: false, types: Vec::new() }
}

// Whether a text looks like the name of a module in a package
// The modules that a text imports, if it is Python
pub fn imports_in(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in s.split(['\n', ';']) {
        let line = line.trim();
        let rest = match (line.strip_prefix("from "), line.strip_prefix("import ")) {
            (Some(rest), _) if rest.contains(" import") => rest.split(' ').next().unwrap_or(""),
            (_, Some(rest)) => rest,
            _ => continue,
        };
        for part in rest.split(',') {
            let name = part.trim().split(' ').next().unwrap_or("");
            if is_module_path(name) || is_module_path(&format!("{}.a", name)) {
                out.push(name.to_string());
            }
        }
    }
    out
}

// The names in a text that have an attribute after them, as `math` in "math.pi"
pub fn reads_in(s: &str) -> Vec<&str> {
    let part = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(at) = rest.find('.') {
        let (before, after) = (&rest[..at], &rest[at + 1..]);
        let name = &before[before.trim_end_matches(part).len()..];
        if name.starts_with(|c: char| c.is_alphabetic() || c == '_') && after.starts_with(|c: char| c.is_alphabetic() || c == '_') {
            out.push(name);
        }
        rest = after;
    }
    out
}

// Whether a text may be code with `def f[T]`, `class C[T]` or `type A = ..`
pub fn has_type_params(s: &str) -> bool {
    ["def ", "class ", "type "].iter().any(|word| s.split(word).skip(1).any(|rest| {
        let rest = rest.trim_start_matches(|c: char| c.is_alphanumeric() || c == '_').trim_start();
        rest.starts_with('[') || *word == "type " && rest.starts_with('=')
    }))
}

pub fn is_module_path(s: &str) -> bool {
    s.contains('.') && s.len() < 200 && s.split('.').all(|p| {
        !p.is_empty() && !p.starts_with(|c: char| c.is_ascii_digit()) && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

// Whether a module looks itself up by its name in sys.modules, or may give its name to a function that does
fn looks_itself_up(src: &str) -> bool {
    if src.contains("modules[__name__]") || src.contains("modules.get(__name__") {
        return true;
    }
    let mut rest = src;
    while let Some(at) = rest.find("(__name__") {
        let before = &rest[..at];
        let word: String = before.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        let word: String = word.chars().rev().collect();
        if !matches!(word.as_str(), "getLogger" | "get_logger" | "format" | "print" | "str" | "repr" | "warn" | "") {
            return true;
        }
        rest = &rest[at + 9..];
    }
    false
}
