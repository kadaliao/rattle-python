// Files, and what the program prints.

use crate::*;
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::rc::{Rc, Weak};
use std::thread;

thread_local! {
    static UNSUPPORTED: Cell<Option<&'static Class>> = const { Cell::new(None) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static LINES: Cell<bool> = const { Cell::new(false) };
    // What the program put in sys.stdout
    static STDOUT: Cell<Option<&'static V>> = const { Cell::new(None) };
    // Files that still have something to write
    static OPEN: Cell<Option<&'static RefCell<Vec<File>>>> = const { Cell::new(None) };
}

thread_local! {
    // The files that have a number, as a file descriptor would be
    static NUMBERED: RefCell<Vec<(i64, Weak<FileData>)>> = const { RefCell::new(Vec::new()) };
    // The permissions that new files don't get, once the program has set them
    static MASK: Cell<Option<u32>> = const { Cell::new(None) };
}

pub fn set_mask(mask: i64) -> R<()> {
    MASK.with(|m| m.set(Some(mask as u32 & 0o777)));
    Ok(())
}

// Gives a new file or folder the permissions that the program's mask leaves.
pub fn apply_mask(path: &str, all: u32) {
    if let Some(mask) = MASK.with(|m| m.get()) {
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(all & !mask));
    }
}

// The file with a number, as one of bytes, and its path
pub fn file_numbered(number: i64) -> V {
    let found = NUMBERED.with(|all| all.borrow().iter().find(|(n, _)| *n == number).and_then(|(_, f)| f.upgrade()));
    match found {
        Some(f) => {
            let path = V::Str(f.name.clone());
            tuple(vec![V::File(File(f, true)), path])
        }
        None => V::None,
    }
}

fn open_files() -> &'static RefCell<Vec<File>> {
    OPEN.with(|slot| match slot.get() {
        Some(all) => all,
        None => {
            let all: &'static RefCell<Vec<File>> = Box::leak(Box::new(RefCell::new(Vec::new())));
            slot.set(Some(all));
            all
        }
    })
}

fn run_program(names: &'static [&'static str], program: fn() -> R<()>, stack: usize) -> i32 {
    start_names(names);
    limit_stack(stack / 8);
    LINES.with(|l| l.set(io::stdout().is_terminal()));
    let code = match program() {
        Ok(()) => 0,
        Err(e) => e.finish(),
    };
    run_at_exit();
    if let Some(last) = AT_END.with(|slot| slot.take()) {
        finalize(last());
    }
    finish_output();
    code
}

// Runs the program on a thread with a large stack, for deep recursion, or as large as the system allows.
pub fn start(names: &'static [&'static str], program: fn() -> R<()>) {
    let mut stack: usize = 4 * 1024 * 1024 * 1024;
    while stack >= 8 * 1024 * 1024 {
        let size = stack;
        if let Ok(worker) = thread::Builder::new().stack_size(size).spawn(move || run_program(names, program, size)) {
            std::process::exit(match worker.join() {
                Ok(code) => code,
                Err(_) => 1,
            });
        }
        stack /= 4;
    }
    eprintln!("cannot start the program's thread");
    std::process::exit(1);
}

thread_local! {
    // Gives the values that the program still has at the end.
    static AT_END: Cell<Option<&'static dyn Fn() -> Vec<V>>> = const { Cell::new(None) };
    // The functions that atexit was given
    static AT_EXIT: Cell<Option<&'static RefCell<Vec<V>>>> = const { Cell::new(None) };
}

pub fn at_end(last: Box<dyn Fn() -> Vec<V>>) {
    AT_END.with(|slot| slot.set(Some(Box::leak(Box::new(last)))));
}

// The list of the functions to call at the end
pub fn at_exit() -> V {
    AT_EXIT.with(|slot| {
        if slot.get().is_none() {
            slot.set(Some(Box::leak(Box::new(RefCell::new(vec![V::List(List::new())])))));
        }
        match slot.get() {
            Some(all) => all.borrow()[0].clone(),
            None => V::None,
        }
    })
}

fn run_at_exit() {
    if AT_EXIT.with(|slot| slot.get().is_none()) {
        return;
    }
    while let V::List(all) = at_exit() {
        let next = all.0.borrow_mut().pop();
        match next {
            Some(f) => if let Err(e) = call(&f, &[], &[]) {
                e.finish();
            },
            None => return,
        }
    }
}

pub fn set_stdout(v: &V) {
    STDOUT.with(|s| s.set(match v {
        V::File(f) if matches!(&f.0.kind, Kind::Out) && !f.1 => None,
        _ => Some(Box::leak(Box::new(v.clone()))),
    }));
}

// What the program put in the place of sys.stdout
pub fn print_target() -> Option<V> {
    STDOUT.with(|s| s.get()).cloned()
}

pub fn print_text(text: &str) -> R<()> {
    if let Some(file) = STDOUT.with(|s| s.get()) {
        return write_to(file, text);
    }
    put(text.as_bytes());
    Ok(())
}

fn put(bytes: &[u8]) {
    let full = OUT.with(|out| {
        let mut out = out.borrow_mut();
        out.extend_from_slice(bytes);
        out.len() > 1 << 16 || (LINES.with(|l| l.get()) && bytes.contains(&b'\n'))
    });
    if full {
        flush_output();
    }
}

pub fn flush_output() {
    let bytes = OUT.with(|out| out.replace(Vec::new()));
    if bytes.is_empty() {
        return;
    }
    let mut stdout = io::stdout();
    if stdout.write_all(&bytes).is_err() || stdout.flush().is_err() {
        std::process::exit(120);
    }
}

fn finish_output() {
    flush_output();
    let open = open_files().replace(Vec::new());
    for f in open.iter() {
        if f.flush().is_err() {
            eprintln!("cannot write {}", f.0.name.as_str());
        }
    }
}

// Writes to a file, or to any object with a write method.
pub fn write_to(file: &V, text: &str) -> R<()> {
    match file {
        V::None => print_text(text),
        V::File(f) => {
            f.check(f.0.can_write, "writable")?;
            if f.1 {
                return Err(type_error("a bytes-like object is required, not 'str'"));
            }
            f.write_text(text)
        }
        _ => {
            call_method(n::write, &[file.clone(), V::Str(Str::new(text))], &[])?;
            Ok(())
        }
    }
}

pub fn input(prompt: &str) -> R<Str> {
    put(prompt.as_bytes());
    flush_output();
    let mut line = String::new();
    match io::stdin().read_line(&mut line) {
        Ok(0) => return Err(raise(k::EOF_ERROR, "EOF when reading a line")),
        Ok(_) => {}
        Err(_) => return Err(raise(k::OS_ERROR, "cannot read the input")),
    }
    if line.ends_with('\n') {
        line.pop();
    }
    Ok(Str::from(line))
}

enum Kind {
    In,
    Out,
    Error,
    Disk,
    Memory,
}

pub struct FileData {
    kind: Kind,
    name: Str,
    mode: RefCell<Str>,
    // None for UTF-8, which needs no change
    encoding: Option<Str>,
    errors: Str,
    // What ends a line: None for all ends, which become "\n"
    newline: Cell<Option<&'static str>>,
    // The ends of lines in what became "\n": 1 for "\r", 2 for "\n", 4 for "\r\n"
    seen: Cell<u8>,
    can_read: bool,
    can_write: bool,
    append: bool,
    // The whole contents, which are written back when the file is flushed or closed. Those of a text file
    // are in UTF-8 once `filled` is set.
    filled: Cell<bool>,
    bytes: RefCell<Vec<u8>>,
    at: Cell<usize>,
    dirty: Cell<bool>,
    // How much of a file open for appending is on the disk
    written: Cell<usize>,
    closed: Cell<bool>,
    // Whether it was opened without a buffer
    raw: Cell<bool>,
    // The number that fileno() gave
    number: Cell<i64>,
    // What the program set as its name
    label: RefCell<Option<V>>,
    // The other attributes that the program set, as a file has a __dict__
    attrs: RefCell<Names>,
}

// A file, and whether it takes and gives bytes
pub struct File(Rc<FileData>, bool);

// A file that nothing holds any more goes to the disk at once. The list of open files has it too.
impl Drop for File {
    #[inline]
    fn drop(&mut self) {
        if self.0.dirty.get() && Rc::strong_count(&self.0) == 2 {
            if self.flush().is_err() {
                eprintln!("cannot write {}", self.0.name.as_str());
            }
        }
    }
}

impl Clone for File {
    fn clone(&self) -> File {
        File(self.0.clone(), self.1)
    }
}

impl File {
    // Goes on with the number of a file that this one took the place of.
    pub fn set_number(&self, n: i64) {
        self.0.number.set(n);
        NUMBERED.with(|all| {
            let mut all = all.borrow_mut();
            all.retain(|(x, _)| *x != n);
            all.push((n, Rc::downgrade(&self.0)));
        });
    }

    fn number(&self) -> i64 {
        if self.0.number.get() == 0 {
            let taken = crate::builtins::open_files();
            let mut n = 3;
            NUMBERED.with(|all| {
                let mut all = all.borrow_mut();
                all.retain(|(_, f)| f.strong_count() > 0);
                loop {
                    let used = all.iter().any(|(x, _)| *x == n) || matches!(&taken, V::Dict(d) if matches!(d.find(&V::Int(n)), Ok(Some(_))));
                    if !used {
                        break;
                    }
                    n += 1;
                }
                all.push((n, Rc::downgrade(&self.0)));
            });
            self.0.number.set(n);
        }
        self.0.number.get()
    }

    pub fn set_mode(&self, mode: &V) {
        if let V::Str(mode) = mode {
            *self.0.mode.borrow_mut() = mode.clone();
        }
    }

    pub fn rename(&self, name: V) {
        let old = self.0.label.borrow_mut().replace(name);
        drop(old);
    }

    pub fn attr(&self, name: u32) -> Option<V> {
        self.0.attrs.borrow().get(name).cloned()
    }

    pub fn set_attr(&self, name: u32, v: &V) {
        let old = self.0.attrs.borrow_mut().set(name, v.clone());
        drop(old);
    }
}

pub fn os_error(e: &io::Error, name: &str) -> Exc {
    let (class, code, text) = match e.kind() {
        io::ErrorKind::NotFound => (k::FILE_NOT_FOUND_ERROR, 2, "No such file or directory"),
        io::ErrorKind::PermissionDenied => (k::PERMISSION_ERROR, 13, "Permission denied"),
        io::ErrorKind::AlreadyExists => (k::FILE_EXISTS_ERROR, 17, "File exists"),
        io::ErrorKind::IsADirectory => (k::IS_A_DIRECTORY_ERROR, 21, "Is a directory"),
        io::ErrorKind::NotADirectory => (k::NOT_A_DIRECTORY_ERROR, 20, "Not a directory"),
        _ => match e.raw_os_error() {
            Some(code) => {
                let said = e.to_string();
                let text = said.split(" (os error").next().unwrap_or("").to_string();
                return raise_value(&new_exception(&builtin_class(k::OS_ERROR), &[V::Int(code as i64), V::Str(Str::new(&text)), V::Str(Str::new(name))]));
            }
            None => (k::OS_ERROR, 5, "Input/output error"),
        },
    };
    raise_value(&new_exception(&builtin_class(class), &[V::Int(code), V::Str(Str::new(text)), V::Str(Str::new(name))]))
}

fn line_end(newline: Option<Str>) -> Option<&'static str> {
    newline.map(|n| match n.as_str() {
        "" => "",
        "\r" => "\r",
        "\r\n" => "\r\n",
        _ => "\n",
    })
}

fn check_newline(n: &Str) -> R<()> {
    match n.as_str() {
        "" | "\n" | "\r" | "\r\n" => Ok(()),
        _ => Err(value_error(&format!("illegal newline value: {}", repr(&V::Str(n.clone()))?.as_str()))),
    }
}

fn make(kind: Kind, name: &str, mode: &str, bytes: Vec<u8>, how: (Option<Str>, Option<Str>, Option<Str>)) -> File {
    let has = |c: char| mode.contains(c);
    let plus = has('+');
    let encoding = match how.0 {
        Some(e) if !matches!(e.lower().as_str(), "utf-8" | "utf8" | "utf_8" | "locale") => Some(e),
        // Such text isn't what the file has.
        _ => match &how.1 {
            Some(e) if matches!(e.as_str(), "surrogateescape" | "surrogatepass") => Some(Str::new("utf-8")),
            _ => None,
        },
    };
    File(Rc::new(FileData {
        kind,
        name: Str::new(name),
        mode: RefCell::new(Str::new(mode)),
        filled: Cell::new(encoding.is_none()),
        encoding,
        errors: match how.1 {
            Some(e) => e,
            None => Str::new("strict"),
        },
        newline: Cell::new(line_end(how.2)),
        seen: Cell::new(0),
        number: Cell::new(0),
        can_read: has('r') || plus,
        can_write: has('w') || has('a') || has('x') || plus,
        append: has('a'),
        at: Cell::new(if has('a') { bytes.len() } else { 0 }),
        written: Cell::new(bytes.len()),
        bytes: RefCell::new(bytes),
        dirty: Cell::new(false),
        closed: Cell::new(false), raw: Cell::new(false), label: RefCell::new(None), attrs: RefCell::new(Names::new()),
    }), has('b'))
}

pub fn standard(which: i64) -> V {
    V::File(match which {
        0 => make(Kind::In, "<stdin>", "r", Vec::new(), (None, None, None)),
        1 => make(Kind::Out, "<stdout>", "w", Vec::new(), (None, None, None)),
        _ => make(Kind::Error, "<stderr>", "w", Vec::new(), (None, None, None)),
    })
}

// io.UnsupportedOperation, which is an OSError and a ValueError
pub fn unsupported_class() -> R<Class> {
    if let Some(class) = UNSUPPORTED.with(|c| c.get()) {
        return Ok(class.clone());
    }
    let bases = vec![builtin_class(k::OS_ERROR), builtin_class(k::VALUE_ERROR)];
    let class = build_class(&Str::new("UnsupportedOperation"), bases, Names::new(), None)?;
    class.set(n::__module__, V::Str(Str::new("io")));
    UNSUPPORTED.with(|c| c.set(Some(Box::leak(Box::new(class.clone())))));
    Ok(class)
}

fn unsupported(text: &str) -> Exc {
    match unsupported_class() {
        Ok(class) => raise_value(&new_exception(&class, &[V::Str(Str::new(text))])),
        Err(e) => e,
    }
}

thread_local! {
    // The classes that read and write any object, by the numbers of the builtin ones: _pyio has them
    static WRITTEN_IN_PYTHON: Cell<Option<&'static RefCell<Vec<(u32, Class)>>>> = const { Cell::new(None) };
}

fn classes_in_python() -> &'static RefCell<Vec<(u32, Class)>> {
    WRITTEN_IN_PYTHON.with(|slot| match slot.get() {
        Some(all) => all,
        None => {
            let all: &'static RefCell<Vec<(u32, Class)>> = Box::leak(Box::new(RefCell::new(Vec::new())));
            slot.set(Some(all));
            all
        }
    })
}

// Makes io.BufferedReader and the like take objects that aren't files of the runtime.
pub fn file_class(own: &V, other: &V) -> V {
    if let (V::Class(own), V::Class(other)) = (own, other) {
        classes_in_python().borrow_mut().push((own.id(), other.clone()));
    }
    own.clone()
}

pub fn written_in_python(id: u32) -> Option<Class> {
    classes_in_python().borrow().iter().find(|(own, _)| *own == id).map(|(_, other)| other.clone())
}

// A class or function of the module io, by its name
pub fn io_class(name: &Str) -> R<V> {
    if name.is("UnsupportedOperation") {
        return Ok(V::Class(unsupported_class()?));
    }
    builtin(name.as_str())
}

// io.StringIO() and io.BytesIO()
pub fn memory(initial: &V, binary: bool) -> R<V> {
    let bytes = match &plain(initial) {
        V::None => Vec::new(),
        V::Str(s) if !binary => s.as_bytes().to_vec(),
        _ if binary => bytes_of(initial)?,
        _ => return Err(type_error(&format!("initial_value must be str or None, not {}", type_name(initial)))),
    };
    Ok(V::File(make(Kind::Memory, "", if binary { "r+b" } else { "r+" }, bytes, (None, None, Some(Str::new("\n"))))))
}

// What io.StringIO(...) or io.BytesIO(...) gives
pub fn new_memory(args: &[V], kw: &[Kw], binary: bool) -> R<V> {
    let made = memory(&V::None, binary)?;
    if let V::File(f) = &made {
        f.restart(args, kw)?;
    }
    Ok(made)
}

// io.TextIOWrapper(): the text of a binary file of the runtime. That of any other object is written in Python.
pub fn text_view(args: &[V], kw: &[Kw]) -> R<V> {
    let class = written_in_python(k::FILE);
    if let Some(V::File(f)) = args.get(0) {
        // Those of the program itself are for text as they are, if that is in UTF-8.
        let own = !matches!(f.0.kind, Kind::Memory | Kind::Disk);
        let given = |i: usize, name: &str| args.get(i).or_else(|| kw.iter().find(|(k, _)| k.is(name)).map(|(_, v)| v));
        let usual = |v: Option<&V>, names: &[&str]| match v {
            None | Some(V::None) => true,
            Some(V::Str(s)) => names.contains(&s.as_str()),
            _ => false,
        };
        let as_it_is = own && usual(given(1, "encoding"), &["utf-8", "UTF-8", "utf8", "UTF8", "utf_8"]) && usual(given(2, "errors"), &["strict"]);
        if as_it_is || class.is_none() && !matches!(f.0.kind, Kind::Memory) {
            return Ok(V::File(File(f.0.clone(), false)));
        }
    }
    match class {
        Some(class) => construct(&class, args, kw),
        None => Err(type_error("cannot create 'TextIOWrapper' instances")),
    }
}

pub fn path_exists(name: &V) -> R<bool> {
    Ok(fs::symlink_metadata(path_text(name)?.as_str()).is_ok())
}

pub fn memory_file(binary: bool) -> R<V> {
    Ok(V::File(make(Kind::Memory, "", if binary { "r+b" } else { "r+" }, Vec::new(), (None, None, Some(Str::new("\n"))))))
}

pub fn open(name: &V, mode: &str, encoding: Option<Str>, errors: Option<Str>, newline: Option<Str>) -> R<V> {
    let path = path_text(name)?;
    let p = path.as_str();
    let has = |c: char| mode.contains(c);
    if !mode.chars().all(|c| "rwaxbt+".contains(c)) || mode.chars().enumerate().any(|(i, c)| mode.chars().skip(i + 1).any(|d| d == c)) {
        return Err(value_error(&format!("invalid mode: '{}'", mode)));
    }
    if has('b') && has('t') {
        return Err(value_error("can't have text and binary mode at once"));
    }
    match mode.chars().filter(|c| "rwax".contains(*c)).count() {
        1 => {}
        0 => return Err(value_error("Must have exactly one of create/read/write/append mode and at most one plus")),
        _ => return Err(value_error("must have exactly one of create/read/write/append mode")),
    }
    if has('b') {
        for (what, v) in [("encoding", &encoding), ("errors", &errors), ("newline", &newline)] {
            if v.is_some() {
                return Err(value_error(&format!("binary mode doesn't take {} argument", if what == "encoding" { "an encoding" } else if what == "errors" { "an errors" } else { "a newline" })));
            }
        }
    }
    if let Some(e) = &encoding {
        // An encoding that isn't there is an error at once.
        if !e.is("locale") {
            decode(&[], e.as_str(), "strict")?;
        }
    }
    if let Some(n) = &newline {
        check_newline(n)?;
    }
    if has('x') && fs::metadata(p).is_ok() {
        return Err(raise_value(&new_exception(&builtin_class(k::FILE_EXISTS_ERROR),
            &[V::Int(17), V::Str(Str::new("File exists")), V::Str(path.clone())])));
    }
    let bytes = if has('r') {
        match fs::read(p) {
            Ok(bytes) => bytes,
            Err(e) => return Err(os_error(&e, p)),
        }
    } else if has('a') {
        match fs::read(p) {
            Ok(bytes) => bytes,
            Err(_) => Vec::new(),
        }
    } else {
        Vec::new()
    };
    if !has('r') && !has('a') {
        let is_new = MASK.with(|m| m.get()).is_some() && fs::symlink_metadata(p).is_err();
        if let Err(e) = fs::write(p, &bytes) {
            return Err(os_error(&e, p));
        }
        if is_new {
            apply_mask(p, 0o666);
        }
    }
    // A binary file shows what it can do rather than how it was opened.
    let shown = if !has('b') {
        mode
    } else if has('x') {
        if has('+') { "xb+" } else { "xb" }
    } else if has('a') {
        if has('+') { "ab+" } else { "ab" }
    } else if has('+') {
        "rb+"
    } else if has('r') {
        "rb"
    } else {
        "wb"
    };
    let file = make(Kind::Disk, p, mode, bytes, (encoding, errors, newline));
    if shown != mode {
        *file.0.mode.borrow_mut() = Str::new(shown);
    }
    Ok(V::File(file))
}

// A path as text: a str, bytes, or an object with __fspath__
pub fn path_text(v: &V) -> R<Str> {
    let path = any_path(v)?;
    if path.as_str().contains('\0') {
        return Err(value_error("embedded null byte"));
    }
    Ok(path)
}

fn any_path(v: &V) -> R<Str> {
    match v {
        V::Str(s) => Ok(s.clone()),
        V::Bytes(_) => decode(&bytes_of(v)?, "utf-8", "strict"),
        _ => match call_special(v, n::__fspath__, &[])? {
            Some(out) => any_path(&out),
            None => match plain(v) {
                V::Str(s) => Ok(s),
                _ => Err(type_error(&format!("expected str, bytes or os.PathLike object, not {}", type_name(v)))),
            },
        },
    }
}

impl File {
    // __init__() of a file in memory
    pub fn restart(&self, args: &[V], kw: &[Kw]) -> R<()> {
        let (class, names) = if self.1 { ("BytesIO", ["initial_bytes", ""]) } else { ("StringIO", ["initial_value", "newline"]) };
        let most = if self.1 { 1 } else { 2 };
        if args.len() + kw.len() > most {
            return Err(type_error(&format!("{}() takes at most {} argument{} ({} given)", class, most, if most == 1 { "" } else { "s" },
                args.len() + kw.len())));
        }
        let mut given = [args.get(0).cloned(), args.get(1).cloned()];
        for (name, v) in kw.iter() {
            match names.iter().position(|own| name.is(own)) {
                Some(at) if at < most => given[at] = Some(v.clone()),
                _ => return Err(type_error(&format!("{}() got an unexpected keyword argument '{}'", class, name.as_str()))),
            }
        }
        let [initial, newline] = given;
        let initial = initial.unwrap_or(V::None);
        let bytes = match &plain(&initial) {
            V::None => Vec::new(),
            V::Str(_) if !self.1 => Vec::new(),
            _ if self.1 => bytes_of(&initial)?,
            _ => return Err(type_error(&format!("initial_value must be str or None, not {}", type_name(&initial)))),
        };
        self.0.newline.set(match newline {
            None => Some("\n"),
            Some(v) => match plain(&v) {
                V::None => None,
                V::Str(s) => {
                    check_newline(&s)?;
                    line_end(Some(s))
                }
                _ => return Err(type_error(&format!("newline must be str or None, not {}", type_name(&v)))),
            },
        });
        self.0.seen.set(0);
        self.0.closed.set(false);
        self.0.at.set(0);
        self.0.bytes.replace(bytes);
        if !self.1 {
            if let V::Str(s) = plain(&initial) {
                self.write_text(s.as_str())?;
                self.0.at.set(0);
            }
        }
        Ok(())
    }

    // The place in a file in memory as its text counts it, which is in characters
    fn place(&self) -> usize {
        let at = self.0.at.get();
        if self.1 || !matches!(self.0.kind, Kind::Memory) {
            return at;
        }
        let bytes = self.0.bytes.borrow();
        let end = if at < bytes.len() { at } else { bytes.len() };
        bytes[..end].iter().filter(|b| **b & 0xc0 != 0x80).count() + (at - end)
    }

    // The byte that a place in characters is at
    fn byte_at(&self, place: usize) -> usize {
        if self.1 || !matches!(self.0.kind, Kind::Memory) {
            return place;
        }
        let bytes = self.0.bytes.borrow();
        let mut left = place;
        let mut i = 0;
        for b in bytes.iter() {
            if *b & 0xc0 != 0x80 {
                if left == 0 {
                    return i;
                }
                left -= 1;
            }
            i += 1;
        }
        bytes.len().saturating_add(left)
    }

    fn note_ends(&self, bytes: &[u8]) {
        let mut seen = self.0.seen.get();
        let mut last = 0;
        for b in bytes.iter() {
            if *b == b'\n' {
                seen |= if last == b'\r' { 4 } else { 2 };
            } else if last == b'\r' {
                seen |= 1;
            }
            last = *b;
        }
        if last == b'\r' {
            seen |= 1;
        }
        self.0.seen.set(seen);
    }

    // What pickle keeps of a file in memory
    pub fn state(&self) -> R<Option<V>> {
        if !matches!(self.0.kind, Kind::Memory) {
            return Ok(None);
        }
        self.check(true, "")?;
        let attrs = self.0.attrs.borrow().items().clone();
        let attrs = if attrs.is_empty() { V::None } else { V::Dict(attrs_dict(&attrs)) };
        let place = V::Int(self.place() as i64);
        let whole = self.whole()?;
        Ok(Some(tuple(if self.1 {
            vec![whole, place, attrs]
        } else {
            vec![whole, match self.0.newline.get() {
                Some(n) => V::Str(Str::new(n)),
                None => V::None,
            }, place, attrs]
        })))
    }

    fn whole(&self) -> R<V> {
        if self.1 {
            return Ok(V::Bytes(Rc::new(self.0.bytes.borrow().clone())));
        }
        Ok(V::Str(decode(&self.0.bytes.borrow(), "utf-8", "strict")?))
    }

    fn set_state(&self, state: &V) -> R<()> {
        let size = if self.1 { 3 } else { 4 };
        let parts = match plain(state) {
            V::Tuple(parts) if parts.len() >= size => parts,
            V::Tuple(_) | _ => return Err(type_error(&format!("{}.__setstate__ argument should be {}-tuple, got {}",
                if self.1 { "_io.BytesIO" } else { "_io.StringIO" }, size, type_name(state)))),
        };
        self.restart(&parts[..size - 2], &[])?;
        // The text has the ends of lines that it was given already.
        if let (false, V::Str(s)) = (self.1, &parts[0]) {
            self.0.bytes.replace(s.as_bytes().to_vec());
        }
        let place = match &parts[size - 2] {
            v @ (V::Int(_) | V::Bool(_)) => to_index(v)?,
            v => return Err(type_error(&format!("{} {}", if self.1 { "second item of state must be an integer, not" } else { "third item of state must be an integer, got" }, type_name(v)))),
        };
        if place < 0 {
            return Err(value_error("position value cannot be negative"));
        }
        self.0.at.set(self.byte_at(place as usize));
        match &parts[size - 1] {
            V::None => {}
            V::Dict(d) => for (name, v) in d.pairs() {
                if let V::Str(name) = name {
                    let old = self.0.attrs.borrow_mut().set(intern_str(&name), v);
                    drop(old);
                }
            },
            v => return Err(type_error(&format!("{} item of state should be a dict, got a {}", if self.1 { "third" } else { "fourth" }, type_name(v)))),
        }
        Ok(())
    }

    pub fn address(&self) -> usize {
        address(&*self.0)
    }

    pub fn describe(&self) -> String {
        let name = match &*self.0.label.borrow() {
            Some(name) => repr(name).map_or(String::new(), |text| text.as_str().to_string()),
            None => format!("'{}'", self.0.name.as_str()),
        };
        match self.0.kind {
            Kind::Memory => format!("<_io.{} object at 0x{:x}>", if self.1 { "BytesIO" } else { "StringIO" }, self.address()),
            _ if self.1 && self.0.raw.get() && self.0.closed.get() => "<_io.FileIO [closed]>".to_string(),
            _ if self.1 && self.0.raw.get() => format!("<_io.FileIO name={} mode='{}' closefd=True>", name, self.0.mode.borrow().as_str()),
            _ if self.1 => format!("<_io.{} name={}>", builtin_class(self.class_id()).name().as_str(), name),
            _ => format!("<_io.TextIOWrapper name={} mode='{}' encoding='{}'>", name, self.0.mode.borrow().as_str(), match &self.0.encoding {
                Some(e) => e.as_str(),
                None => "utf-8",
            }),
        }
    }

    pub fn is_binary(&self) -> bool {
        self.1
    }

    pub fn unbuffered(self) -> File {
        self.0.raw.set(self.1);
        self
    }

    pub fn class_id(&self) -> u32 {
        match (&self.0.kind, self.1) {
            (Kind::Memory, true) => k::BYTES_IO,
            (Kind::Memory, false) => k::STRING_IO,
            (_, true) => match (self.0.can_read, self.0.can_write) {
                _ if self.0.raw.get() => k::FILE_IO,
                (true, true) => k::BUFFERED_RANDOM,
                (false, _) => k::BUFFERED_WRITER,
                _ => k::BINARY_FILE,
            },
            _ => k::FILE,
        }
    }

    fn check(&self, can: bool, what: &str) -> R<()> {
        let missing = !can && self.1 && matches!(what, "readable" | "writable" | "line") && !self.0.raw.get();
        if self.0.closed.get() && !missing {
            let raw = self.0.raw.get();
            return Err(value_error(match (&self.0.kind, self.1) {
                (Kind::Memory, false) => "I/O operation on closed file",
                (Kind::Disk, true) if what == "readable" && !raw => "read of closed file",
                (Kind::Disk, true) if what == "line" && !raw => "readline of closed file",
                (Kind::Disk, true) if what == "writable" && !raw => "write to closed file",
                (Kind::Disk, true) if what == "seek" && !raw => "seek of closed file",
                (Kind::Disk, true) if what == "flush" && !raw && self.0.can_write => "flush of closed file",
                (Kind::Disk, true) if matches!(what, "readable" | "writable" | "line" | "seek" | "tell" | "state") => "I/O operation on closed file",
                (Kind::Disk, false) if what == "state" => "I/O operation on closed file",
                _ => "I/O operation on closed file.",
            }));
        }
        if can {
            return Ok(());
        }
        Err(match (what, self.1) {
            ("readable" | "writable", true) if self.0.raw.get() => {
                unsupported(&format!("File not open for {}", if what == "readable" { "reading" } else { "writing" }))
            }
            ("readable" | "line", true) => unsupported("read"),
            ("writable", true) => unsupported("write"),
            _ => unsupported(&format!("not {}", what)),
        })
    }

    // Reads all of the standard input, the first time that something is read.
    fn fill(&self) -> R<()> {
        if let Kind::In = self.0.kind {
            if self.0.written.get() == 0 {
                self.0.written.set(1);
                flush_output();
                let mut bytes = Vec::new();
                if io::stdin().read_to_end(&mut bytes).is_err() {
                    return Err(raise(k::OS_ERROR, "cannot read the input"));
                }
                *self.0.bytes.borrow_mut() = bytes;
            }
        }
        if !self.0.filled.get() && !self.1 {
            if let Some(e) = &self.0.encoding {
                let text = decode(&self.0.bytes.borrow(), e.as_str(), self.0.errors.as_str())?;
                let at_end = self.0.at.get() > 0;
                self.0.bytes.replace(text.as_bytes().to_vec());
                if at_end {
                    self.0.at.set(text.as_bytes().len());
                    self.0.written.set(text.as_bytes().len());
                }
            }
            self.0.filled.set(true);
        }
        Ok(())
    }

    fn give(&self, bytes: &[u8]) -> R<V> {
        if self.1 {
            return Ok(V::Bytes(Rc::new(bytes.to_vec())));
        }
        let text = decode(bytes, "utf-8", self.0.errors.as_str())?;
        if matches!(self.0.newline.get(), None | Some("")) && !matches!(self.0.kind, Kind::Memory) {
            self.note_ends(bytes);
        }
        Ok(V::Str(if self.0.newline.get().is_none() && bytes.contains(&b'\r') {
            Str::from(text.as_str().replace("\r\n", "\n").replace('\r', "\n"))
        } else {
            text
        }))
    }

    pub fn read(&self, size: i64) -> R<V> {
        self.check(self.0.can_read, "readable")?;
        self.fill()?;
        let bytes = self.0.bytes.borrow();
        let at = if self.0.at.get() < bytes.len() { self.0.at.get() } else { bytes.len() };
        let mut end = bytes.len();
        if size >= 0 {
            if self.1 {
                if (size as usize) < end - at {
                    end = at + size as usize;
                }
            } else {
                // So many characters, which may take more bytes
                let mut left = size;
                let mut i = at;
                while i < bytes.len() {
                    if bytes[i] & 0xc0 != 0x80 {
                        if left == 0 {
                            break;
                        }
                        left -= 1;
                    }
                    i += 1;
                }
                end = i;
            }
        }
        if end > at {
            self.0.at.set(end);
        }
        self.give(&bytes[at..end])
    }

    pub fn next_line(&self) -> R<Option<V>> {
        self.line(-1)
    }

    // The next line, or so many bytes of it
    fn line(&self, most: i64) -> R<Option<V>> {
        self.check(self.0.can_read, "readable")?;
        self.fill()?;
        let bytes = self.0.bytes.borrow();
        let at = self.0.at.get();
        if at >= bytes.len() {
            return Ok(None);
        }
        let rest = &bytes[at..];
        let mut end = match rest.iter().position(|b| *b == b'\n') {
            Some(i) => i + 1,
            None => rest.len(),
        };
        if !self.1 {
            match self.0.newline.get() {
                Some("\n") => {}
                Some(n) if !n.is_empty() => {
                    end = match find_bytes(rest, n.as_bytes(), 0) {
                        Some(i) => i + n.as_bytes().len(),
                        None => rest.len(),
                    };
                }
                // A "\r" with no "\n" after it ends a line too.
                _ => if let Some(i) = rest[..end].iter().position(|b| *b == b'\r') {
                    if i + 1 < end && rest[i + 1] != b'\n' {
                        end = i + 1;
                    }
                },
            }
        }
        if most >= 0 && (most as usize) < end {
            end = most as usize;
            while end < rest.len() && !self.1 && rest[end] & 0xc0 == 0x80 {
                end += 1;
            }
        }
        self.0.at.set(at + end);
        Ok(Some(self.give(&rest[..end])?))
    }

    pub fn write(&self, v: &V) -> R<i64> {
        self.check(self.0.can_write, "writable")?;
        match (self.1, v) {
            (false, V::Str(s)) => {
                self.write_text(s.as_str())?;
                Ok(s.len())
            }
            (false, _) => match plain(v) {
                V::Str(s) => self.write(&V::Str(s)),
                _ => Err(type_error(&match self.0.kind {
                    Kind::Memory => format!("string argument expected, got '{}'", type_name(v)),
                    _ => format!("write() argument must be str, not {}", type_name(v)),
                })),
            },
            (true, V::Bytes(b)) => {
                self.write_bytes(b)?;
                Ok(b.len() as i64)
            }
            (true, _) => {
                let bytes = bytes_of(v)?;
                self.write_bytes(&bytes)?;
                Ok(bytes.len() as i64)
            }
        }
    }

    fn write_text(&self, text: &str) -> R<()> {
        self.fill_to_write()?;
        if self.0.encoding.is_none() && !matches!(self.0.kind, Kind::Memory) && has_halves(text) {
            let errors = if let Kind::Error = self.0.kind { "backslashreplace" } else { self.0.errors.as_str() };
            return self.write_bytes(&encode(&Str::new(text), "utf-8", errors)?);
        }
        match self.0.newline.get() {
            Some(n) if n.starts_with('\r') && text.contains('\n') => self.write_bytes(text.replace('\n', n).as_bytes()),
            Some("") if matches!(self.0.kind, Kind::Memory) => {
                self.note_ends(text.as_bytes());
                self.write_bytes(text.as_bytes())
            }
            None if matches!(self.0.kind, Kind::Memory) => {
                self.note_ends(text.as_bytes());
                self.write_bytes(text.replace("\r\n", "\n").replace('\r', "\n").as_bytes())
            }
            _ => self.write_bytes(text.as_bytes()),
        }
    }

    // A file may hold text in another encoding.
    fn fill_to_write(&self) -> R<()> {
        if self.0.filled.get() { Ok(()) } else { self.fill() }
    }

    // Something else may have changed the file since it was opened, as os.open() with O_TRUNC does.
    fn look_again(&self) {
        let name = self.0.name.as_str();
        if self.0.can_read && self.0.can_write && !self.0.append && !self.0.dirty.get() && matches!(self.0.kind, Kind::Disk) {
            let size = self.0.bytes.borrow().len();
            if size > 0 && fs::metadata(name).is_ok_and(|found| found.len() == 0) {
                self.0.bytes.borrow_mut().clear();
            }
        }
    }

    fn write_bytes(&self, bytes: &[u8]) -> R<()> {
        if !bytes.is_empty() {
            self.look_again();
        }
        match &self.0.kind {
            Kind::Out => put(bytes),
            Kind::Error => {
                flush_output();
                if io::stderr().write_all(bytes).is_err() {
                    return Err(raise(k::OS_ERROR, "cannot write"));
                }
            }
            _ => {
                let mut all = self.0.bytes.borrow_mut();
                let at = if self.0.append { all.len() } else { self.0.at.get() };
                if bytes.is_empty() {
                    // Nothing to add, not even up to there
                } else if at >= all.len() {
                    let more = at - all.len();
                    if all.try_reserve(more).is_err() {
                        return Err(raise(k::MEMORY_ERROR, ""));
                    }
                    all.resize(at, 0);
                    all.extend_from_slice(bytes);
                } else {
                    let mut i = 0;
                    while i < bytes.len() {
                        if at + i < all.len() {
                            all[at + i] = bytes[i];
                        } else {
                            all.push(bytes[i]);
                        }
                        i += 1;
                    }
                }
                self.0.at.set(at + bytes.len());
                if matches!(self.0.kind, Kind::Disk) && !self.0.dirty.get() {
                    self.0.dirty.set(true);
                    open_files().borrow_mut().push(self.clone());
                }
            }
        }
        Ok(())
    }

    pub fn flush(&self) -> R<()> {
        match &self.0.kind {
            Kind::Out => flush_output(),
            Kind::Disk => if self.0.dirty.get() {
                self.0.dirty.set(false);
                let bytes = self.0.bytes.borrow();
                let name = self.0.name.as_str();
                let from = if self.0.append && self.0.written.get() <= bytes.len() { self.0.written.get() } else { 0 };
                let encoded = match &self.0.encoding {
                    Some(e) if self.0.filled.get() => {
                        let text = decode(&bytes[from..], "utf-8", "strict")?;
                        Some(encode(&text, e.as_str(), self.0.errors.as_str())?)
                    }
                    _ => None,
                };
                let part = match &encoded {
                    Some(encoded) => encoded.as_slice(),
                    None => &bytes[from..],
                };
                let done = if self.0.append {
                    self.0.written.set(bytes.len());
                    match fs::OpenOptions::new().append(true).create(true).open(name) {
                        Ok(mut f) => f.write_all(part),
                        Err(e) => Err(e),
                    }
                } else {
                    fs::write(name, part)
                };
                open_files().borrow_mut().retain(|f| f.address() != self.address());
                if let Err(e) = done {
                    return Err(os_error(&e, name));
                }
            },
            _ => {}
        }
        Ok(())
    }

    pub fn close(&self) -> R<()> {
        if !self.0.closed.get() {
            self.flush()?;
            if !matches!(self.0.kind, Kind::Out | Kind::Error) {
                self.0.closed.set(true);
            }
            let number = self.0.number.replace(0);
            if number != 0 {
                NUMBERED.with(|all| all.borrow_mut().retain(|(n, _)| *n != number));
                if let V::Dict(d) = crate::builtins::open_files() {
                    d.take(&V::Int(number))?;
                }
            }
        }
        Ok(())
    }

    pub fn method(&self, name: u32, args: &[V]) -> R<Option<V>> {
        let me = V::File(self.clone());
        let in_memory = matches!(self.0.kind, Kind::Memory);
        let first = args.get(0);
        let size = match first {
            Some(V::None) | None => -1,
            Some(v @ (V::Int(_) | V::Bool(_))) => to_index(v)?,
            _ => 0,
        };
        Ok(Some(match name {
            n::read => self.read(match first {
                Some(V::None) | None => -1,
                Some(v) => to_index(v)?,
            })?,
            n::readline if self.0.closed.get() => {
                self.check(self.0.can_read, if self.1 { "line" } else { "" })?;
                V::None
            }
            n::readline => match self.line(size)? {
                Some(line) => line,
                None => self.give(&[])?,
            },
            n::readlines => {
                let hint = match first {
                    Some(V::None) | None => 0,
                    Some(v) => to_index(v)?,
                };
                if hint <= 0 {
                    V::List(List::of(collect(&me)?))
                } else {
                    // Reads lines until they have so many characters or bytes.
                    let mut out = Vec::new();
                    let mut size = 0;
                    while size < hint {
                        match self.next_line()? {
                            Some(line) => {
                                size += length(&line)?;
                                out.push(line);
                            }
                            None => break,
                        }
                    }
                    V::List(List::of(out))
                }
            }
            n::write => V::Int(self.write(match first {
                Some(v) => v,
                None => return Err(type_error("write() takes exactly one argument (0 given)")),
            })?),
            n::writelines => {
                self.check(self.0.can_write, "writable")?;
                if let Some(items) = first {
                    for x in collect(items)? {
                        self.write(&x)?;
                    }
                }
                V::None
            }
            n::flush => {
                self.check(true, "flush")?;
                self.flush()?;
                V::None
            }
            n::close => {
                self.close()?;
                V::None
            }
            n::fileno => V::Int(match self.0.kind {
                Kind::In => 0,
                Kind::Out => 1,
                Kind::Error => 2,
                Kind::Disk => {
                    self.check(true, "state")?;
                    self.number()
                }
                _ => return Err(unsupported("fileno")),
            }),
            n::isatty => {
                self.check(true, "state")?;
                V::Bool(matches!(self.0.kind, Kind::Out) && io::stdout().is_terminal())
            }
            n::getvalue if in_memory => {
                self.check(true, "")?;
                self.whole()?
            }
            n::__getstate__ if in_memory => self.state()?.unwrap_or(V::None),
            n::__setstate__ if in_memory => {
                self.check(true, "")?;
                self.set_state(first.unwrap_or(&V::None))?;
                V::None
            }
            n::tell => {
                self.check(true, "tell")?;
                V::Int(self.place() as i64)
            }
            n::seek => {
                self.check(true, "seek")?;
                self.fill()?;
                let by = match first {
                    Some(v) => to_index(v)?,
                    None => 0,
                };
                let from = match args.get(1) {
                    Some(v) => to_index(v)?,
                    None => 0,
                };
                if from < 0 || from > 2 {
                    return Err(value_error(&format!("{}nvalid whence ({}, should be 0, 1 or 2)", if in_memory && !self.1 { "I" } else { "i" }, from)));
                }
                if in_memory && !self.1 && from > 0 && by != 0 {
                    return Err(raise(k::OS_ERROR, "Can't do nonzero cur-relative seeks"));
                }
                if !in_memory && !self.1 && from > 0 && by != 0 {
                    return Err(unsupported(&format!("can't do nonzero {}-relative seeks", if from == 1 { "cur" } else { "end" })));
                }
                let base = match from {
                    0 => 0,
                    1 => self.0.at.get() as i64,
                    _ => self.0.bytes.borrow().len() as i64,
                };
                let to = if from == 0 && by > 0 { self.byte_at(by as usize) as i64 } else { base.saturating_add(by) };
                if from == 0 && by < 0 {
                    return Err(value_error(&format!("{} seek {} {}", if self.1 { "negative" } else { "Negative" }, if self.1 { "value" } else { "position" }, by)));
                }
                self.0.at.set(if to < 0 { 0 } else { to as usize });
                V::Int(self.place() as i64)
            }
            n::truncate => {
                let size = match first {
                    Some(V::None) | None => self.place(),
                    Some(v) => match to_index(v)? {
                        size if size < 0 => return Err(value_error(&format!("negative size value {}", size))),
                        size => size as usize,
                    },
                };
                self.check(self.0.can_write, "writable")?;
                self.fill()?;
                if matches!(self.0.kind, Kind::Disk) {
                    self.0.bytes.borrow_mut().resize(size, 0);
                } else {
                    let end = self.byte_at(size);
                    self.0.bytes.borrow_mut().truncate(end);
                }
                self.write_bytes(&[])?;
                V::Int(size as i64)
            }
            n::__enter__ | n::__iter__ => {
                self.check(true, "")?;
                me
            }
            n::__exit__ => {
                self.close()?;
                V::None
            }
            n::__next__ => match self.next_line()? {
                Some(line) => line,
                None => return Err(raise(k::STOP_ITERATION, "")),
            },
            _ => match name_text(name).as_str() {
                "_checkReadable" => {
                    self.check(self.0.can_read, "readable")?;
                    V::None
                }
                "_checkWritable" => {
                    self.check(self.0.can_write, "writable")?;
                    V::None
                }
                "_checkSeekable" => {
                    self.check(matches!(self.0.kind, Kind::Memory | Kind::Disk), "seekable")?;
                    V::None
                }
                "_checkClosed" => {
                    self.check(true, "")?;
                    V::None
                }
                what @ ("readable" | "writable" | "seekable") => {
                    let no = what == "readable" && !self.0.can_read || what == "writable" && !self.0.can_write;
                    if !no || self.0.raw.get() {
                        self.check(true, "state")?;
                    }
                    V::Bool(match what {
                        "readable" => self.0.can_read,
                        "writable" => self.0.can_write,
                        _ => matches!(self.0.kind, Kind::Memory | Kind::Disk),
                    })
                }
                "getbuffer" if in_memory && self.1 => {
                    self.check(true, "")?;
                    file_view(&me, self.0.bytes.borrow().len() as i64)
                }
                "read1" | "readall" if self.1 => self.read(size)?,
                // What a buffer would hold, which stays to be read
                "peek" if self.1 && !in_memory => {
                    let at = self.0.at.get();
                    let part = self.read(8192)?;
                    self.0.at.set(at);
                    part
                }
                "readinto" | "readinto1" if self.1 => match first {
                    Some(V::ByteArray(b)) => {
                        let part = bytes_of(&self.read(b.borrow().len() as i64)?)?;
                        let mut to = b.borrow_mut();
                        let mut i = 0;
                        while i < part.len() && i < to.len() {
                            to[i] = part[i];
                            i += 1;
                        }
                        V::Int(part.len() as i64)
                    }
                    Some(to @ (V::Obj(_) | V::Inst(_))) => {
                        let len = match buffer_size(to)? {
                            Some(len) => len,
                            None => return Err(type_error("readinto() argument must be read-write bytes-like object, not memoryview")),
                        };
                        let part = bytes_of(&self.read(len)?)?;
                        fill_buffer(to, &part)?;
                        V::Int(part.len() as i64)
                    }
                    _ => return Err(type_error("readinto() argument must be read-write bytes-like object")),
                },
                "detach" if in_memory => return Err(unsupported("detach")),
                "detach" => V::File(File(self.0.clone(), true)),
                "reconfigure" => V::None,
                _ => return Ok(None),
            },
        }))
    }

    // What a memoryview of the bytes reads and writes
    pub fn load(&self, at: usize, out: &mut [u8]) {
        if let Some(part) = self.0.bytes.borrow().get(at..at.wrapping_add(out.len())) {
            out.copy_from_slice(part);
        }
    }

    pub fn store(&self, at: usize, bytes: &[u8]) {
        if let Some(part) = self.0.bytes.borrow_mut().get_mut(at..at.wrapping_add(bytes.len())) {
            part.copy_from_slice(bytes);
        }
    }

    pub fn data(&self, name: u32) -> Option<V> {
        match name {
            n::name if matches!(self.0.kind, Kind::Memory) && self.0.label.borrow().is_none() => None,
            n::name => Some(match &*self.0.label.borrow() {
                Some(v) => v.clone(),
                None => V::Str(self.0.name.clone()),
            }),
            n::mode => match self.0.kind {
                Kind::Memory => None,
                _ => Some(V::Str(self.0.mode.borrow().clone())),
            },
            n::closed => Some(V::Bool(self.0.closed.get())),
            n::encoding if !self.1 && matches!(self.0.kind, Kind::Memory) => Some(V::None),
            n::encoding if !self.1 => Some(V::Str(match &self.0.encoding {
                Some(e) => e.clone(),
                None => Str::new("utf-8"),
            })),
            _ => match name_text(name).as_str() {
                // The binary file below a text one
                "buffer" if !self.1 && !matches!(self.0.kind, Kind::Memory) => Some(V::File(File(self.0.clone(), true))),
                "errors" if !self.1 && matches!(self.0.kind, Kind::Memory) => Some(V::None),
                "errors" if !self.1 => Some(V::Str(self.0.errors.clone())),
                "newlines" if !self.1 => {
                    let seen = self.0.seen.get();
                    let ends: Vec<V> = [(1, "\r"), (2, "\n"), (4, "\r\n")].iter().filter(|(bit, _)| seen & bit != 0).map(|(_, n)| V::Str(Str::new(n))).collect();
                    Some(match ends.len() {
                        0 => V::None,
                        1 => ends[0].clone(),
                        _ => tuple(ends),
                    })
                }
                "line_buffering" | "write_through" if !self.1 => Some(V::Bool(false)),
                "closefd" if self.0.raw.get() => Some(V::Bool(true)),
                _ => None,
            },
        }
    }
}
