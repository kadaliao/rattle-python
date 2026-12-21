// Files, and what the program prints.

use crate::*;
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::rc::Rc;
use std::thread;

thread_local! {
    static UNSUPPORTED: Cell<Option<&'static Class>> = const { Cell::new(None) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static LINES: Cell<bool> = const { Cell::new(false) };
    // What the program put in sys.stdout
    static STDOUT: Cell<Option<&'static V>> = const { Cell::new(None) };
    // Files that still have something to write
    static OPEN: RefCell<Vec<File>> = const { RefCell::new(Vec::new()) };
}

// Runs the program on a thread with a large stack, for deep recursion.
pub fn start(names: &'static [&'static str], program: fn() -> R<()>) {
    let run = move || {
        start_names(names);
        limit_stack(512 * 1024 * 1024);
        LINES.with(|l| l.set(io::stdout().is_terminal()));
        let code = match program() {
            Ok(()) => 0,
            Err(e) => e.finish(),
        };
        run_at_exit();
        finish_output();
        code
    };
    let code = match thread::Builder::new().stack_size(4 * 1024 * 1024 * 1024).spawn(run) {
        Ok(worker) => match worker.join() {
            Ok(code) => code,
            Err(_) => 1,
        },
        Err(_) => {
            eprintln!("cannot start the program's thread");
            1
        }
    };
    std::process::exit(code);
}

thread_local! {
    // The functions that atexit was given
    static AT_EXIT: Cell<Option<&'static RefCell<Vec<V>>>> = const { Cell::new(None) };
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
    let open = OPEN.with(|o| o.replace(Vec::new()));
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
    mode: Str,
    // None for UTF-8, which needs no change
    encoding: Option<Str>,
    errors: Str,
    // What ends a line: None for all ends, which become "\n"
    newline: Option<Str>,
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
}

// A file, and whether it takes and gives bytes
pub struct File(Rc<FileData>, bool);

impl Clone for File {
    fn clone(&self) -> File {
        File(self.0.clone(), self.1)
    }
}

pub fn os_error(e: &io::Error, name: &str) -> Exc {
    let (class, code, text) = match e.kind() {
        io::ErrorKind::NotFound => (k::FILE_NOT_FOUND_ERROR, 2, "No such file or directory"),
        io::ErrorKind::PermissionDenied => (k::PERMISSION_ERROR, 13, "Permission denied"),
        io::ErrorKind::AlreadyExists => (k::FILE_EXISTS_ERROR, 17, "File exists"),
        io::ErrorKind::IsADirectory => (k::IS_A_DIRECTORY_ERROR, 21, "Is a directory"),
        io::ErrorKind::NotADirectory => (k::NOT_A_DIRECTORY_ERROR, 20, "Not a directory"),
        _ => (k::OS_ERROR, 5, "Input/output error"),
    };
    raise_value(&new_exception(&builtin_class(class), &[V::Int(code), V::Str(Str::new(text)), V::Str(Str::new(name))]))
}

fn make(kind: Kind, name: &str, mode: &str, bytes: Vec<u8>, how: (Option<Str>, Option<Str>, Option<Str>)) -> File {
    let has = |c: char| mode.contains(c);
    let plus = has('+');
    let encoding = match how.0 {
        Some(e) if !matches!(e.lower().as_str(), "utf-8" | "utf8" | "utf_8" | "locale") => Some(e),
        _ => None,
    };
    File(Rc::new(FileData {
        kind,
        name: Str::new(name),
        mode: Str::new(mode),
        filled: Cell::new(encoding.is_none()),
        encoding,
        errors: match how.1 {
            Some(e) => e,
            None => Str::new("strict"),
        },
        newline: how.2,
        can_read: has('r') || plus,
        can_write: has('w') || has('a') || has('x') || plus,
        append: has('a'),
        at: Cell::new(if has('a') { bytes.len() } else { 0 }),
        written: Cell::new(bytes.len()),
        bytes: RefCell::new(bytes),
        dirty: Cell::new(false),
        closed: Cell::new(false),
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

// io.TextIOWrapper(): the text of a binary file
pub fn text_view(file: &V, encoding: Option<&V>, kw: &[Kw]) -> R<V> {
    let named = keyword(kw, "encoding");
    match file {
        V::File(f) => {
            let encoding = match (encoding, &named) {
                (Some(V::None), _) | (None, None | Some(V::None)) => None,
                (Some(e), _) | (None, Some(e)) => Some(str_of(e)?),
            };
            if let (Kind::Memory, Some(_)) = (&f.0.kind, &encoding) {
                let bytes = f.0.bytes.borrow().clone();
                return Ok(V::File(make(Kind::Memory, "", "r+", bytes, (encoding, None, None))));
            }
            Ok(V::File(File(f.0.clone(), false)))
        }
        _ => Err(type_error(&format!("TextIOWrapper() needs a file, not {}", type_name(file)))),
    }
}

pub fn open(name: &V, mode: &str, encoding: Option<Str>, errors: Option<Str>, newline: Option<Str>) -> R<V> {
    let path = path_text(name)?;
    let p = path.as_str();
    let has = |c: char| mode.contains(c);
    if !mode.chars().all(|c| "rwaxbt+U".contains(c)) {
        return Err(value_error(&format!("invalid mode: '{}'", mode)));
    }
    if mode.chars().filter(|c| "rwax".contains(*c)).count() != 1 {
        return Err(value_error("must have exactly one of create/read/write/append mode"));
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
        if !matches!(n.as_str(), "" | "\n" | "\r" | "\r\n") {
            return Err(value_error(&format!("illegal newline value: {}", repr(n)?.as_str())));
        }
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
        if let Err(e) = fs::write(p, &bytes) {
            return Err(os_error(&e, p));
        }
    }
    Ok(V::File(make(Kind::Disk, p, mode, bytes, (encoding, errors, newline))))
}

// A path as text: a str, bytes, or an object with __fspath__
pub fn path_text(v: &V) -> R<Str> {
    match v {
        V::Str(s) => Ok(s.clone()),
        V::Bytes(_) => decode(&bytes_of(v)?, "utf-8", "strict"),
        _ => match call_special(v, n::__fspath__, &[])? {
            Some(out) => path_text(&out),
            None => match plain(v) {
                V::Str(s) => Ok(s),
                _ => Err(type_error(&format!("expected str, bytes or os.PathLike object, not {}", type_name(v)))),
            },
        },
    }
}

impl File {
    pub fn address(&self) -> usize {
        address(&*self.0)
    }

    pub fn describe(&self) -> String {
        match self.0.kind {
            Kind::Memory => format!("<_io.{} object at 0x{:x}>", if self.1 { "BytesIO" } else { "StringIO" }, self.address()),
            _ if self.1 => format!("<_io.Buffered{} name='{}'>", if self.0.can_read { "Reader" } else { "Writer" }, self.0.name.as_str()),
            _ => format!("<_io.TextIOWrapper name='{}' mode='{}' encoding='utf-8'>", self.0.name.as_str(), self.0.mode.as_str()),
        }
    }

    pub fn class_id(&self) -> u32 {
        match (&self.0.kind, self.1) {
            (Kind::Memory, true) => k::BYTES_IO,
            (Kind::Memory, false) => k::STRING_IO,
            (_, true) => k::BINARY_FILE,
            _ => k::FILE,
        }
    }

    fn check(&self, can: bool, what: &str) -> R<()> {
        if self.0.closed.get() {
            return Err(value_error(match (&self.0.kind, self.1) {
                (Kind::Memory, false) => "I/O operation on closed file",
                (Kind::Disk, true) if what == "readable" => "read of closed file",
                (Kind::Disk, true) if what == "writable" => "write to closed file",
                _ => "I/O operation on closed file.",
            }));
        }
        if !can { Err(unsupported(&format!("not {}", what))) } else { Ok(()) }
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
        Ok(V::Str(if self.0.newline.is_none() && bytes.contains(&b'\r') {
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
        self.0.at.set(end);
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
            match &self.0.newline {
                Some(n) if n.is("\n") => {}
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
        match &self.0.newline {
            Some(n) if n.as_bytes().starts_with(b"\r") && text.contains('\n') => self.write_bytes(text.replace('\n', n.as_str()).as_bytes()),
            _ => self.write_bytes(text.as_bytes()),
        }
    }

    // A file may hold text in another encoding.
    fn fill_to_write(&self) -> R<()> {
        if self.0.filled.get() { Ok(()) } else { self.fill() }
    }

    fn write_bytes(&self, bytes: &[u8]) -> R<()> {
        match self.0.kind {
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
                if at >= all.len() {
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
                    OPEN.with(|o| o.borrow_mut().push(self.clone()));
                }
            }
        }
        Ok(())
    }

    pub fn flush(&self) -> R<()> {
        match self.0.kind {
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
                OPEN.with(|o| o.borrow_mut().retain(|f| f.address() != self.address()));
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
        }
        Ok(())
    }

    pub fn method(&self, name: u32, args: &[V]) -> R<Option<V>> {
        let me = V::File(self.clone());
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
            n::readline => match self.line(size)? {
                Some(line) => line,
                None => self.give(&[])?,
            },
            n::readlines => V::List(List::of(collect(&me)?)),
            n::write => V::Int(self.write(match first {
                Some(v) => v,
                None => return Err(type_error("write() takes exactly one argument (0 given)")),
            })?),
            n::writelines => {
                if let Some(items) = first {
                    for x in collect(items)? {
                        self.write(&x)?;
                    }
                }
                V::None
            }
            n::flush => {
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
                _ => return Err(unsupported("fileno")),
            }),
            n::isatty => V::Bool(matches!(self.0.kind, Kind::Out) && io::stdout().is_terminal()),
            n::getvalue if matches!(self.0.kind, Kind::Memory) => {
                self.check(true, "")?;
                self.fill()?;
                self.give(&self.0.bytes.borrow())?
            }
            n::tell => {
                self.check(true, "")?;
                V::Int(self.0.at.get() as i64)
            }
            n::seek => {
                self.check(true, "")?;
                self.fill()?;
                let by = match first {
                    Some(v) => to_index(v)?,
                    None => 0,
                };
                let from = match args.get(1) {
                    Some(v) => to_index(v)?,
                    None => 0,
                };
                let base = match from {
                    0 => 0,
                    1 => self.0.at.get() as i64,
                    _ => self.0.bytes.borrow().len() as i64,
                };
                let to = base.saturating_add(by);
                if from == 0 && by < 0 {
                    return Err(value_error(&format!("{} seek {} {}", if self.1 { "negative" } else { "Negative" }, if self.1 { "value" } else { "position" }, by)));
                }
                self.0.at.set(if to < 0 { 0 } else { to as usize });
                V::Int(self.0.at.get() as i64)
            }
            n::truncate => {
                let size = match first {
                    Some(V::None) | None => self.0.at.get(),
                    Some(v) => match to_index(v)? {
                        size if size < 0 => return Err(value_error(&format!("negative size value {}", size))),
                        size => size as usize,
                    },
                };
                self.check(self.0.can_write, "writable")?;
                self.fill()?;
                self.0.bytes.borrow_mut().truncate(size);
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
                "readable" => V::Bool(self.0.can_read),
                "writable" => V::Bool(self.0.can_write),
                "seekable" => V::Bool(matches!(self.0.kind, Kind::Memory | Kind::Disk)),
                "getbuffer" => V::Bytes(Rc::new(self.0.bytes.borrow().clone())),
                "read1" | "readall" => self.read(size)?,
                "readinto" => match first {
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
                    _ => return Err(type_error("readinto() argument must be read-write bytes-like object")),
                },
                "detach" => V::File(File(self.0.clone(), true)),
                "reconfigure" => V::None,
                _ => return Ok(None),
            },
        }))
    }

    pub fn data(&self, name: u32) -> Option<V> {
        match name {
            n::name => Some(V::Str(self.0.name.clone())),
            n::mode => Some(V::Str(self.0.mode.clone())),
            n::closed => Some(V::Bool(self.0.closed.get())),
            n::encoding if !self.1 => Some(V::Str(match &self.0.encoding {
                Some(e) => e.clone(),
                None => Str::new("utf-8"),
            })),
            _ => match name_text(name).as_str() {
                // The binary file below a text one
                "buffer" if !self.1 => Some(V::File(File(self.0.clone(), true))),
                "errors" if !self.1 => Some(V::Str(self.0.errors.clone())),
                "newlines" if !self.1 => Some(V::None),
                "line_buffering" => Some(V::Bool(false)),
                _ => None,
            },
        }
    }
}

// Text from bytes, and back

pub fn decode(bytes: &[u8], encoding: &str, errors: &str) -> R<Str> {
    let kind = encoding.to_lowercase().replace('_', "-");
    match kind.as_str() {
        "utf-8" | "utf8" | "u8" | "utf-8-sig" => {
            let bytes = if kind == "utf-8-sig" && bytes.starts_with(&[0xef, 0xbb, 0xbf]) { &bytes[3..] } else { bytes };
            if let Ok(s) = std::str::from_utf8(bytes) {
                return Ok(Str::new(s));
            }
            decode_broken(bytes, errors)
        }
        "ascii" | "us-ascii" => {
            let mut out = String::new();
            let mut i = 0;
            for b in bytes.iter() {
                if *b < 128 {
                    out.push(*b as char);
                } else if errors == "strict" {
                    return Err(bad_byte("ascii", *b, i, "ordinal not in range(128)"));
                } else if errors == "replace" {
                    out.push('\u{fffd}');
                }
                i += 1;
            }
            Ok(Str::from(out))
        }
        "latin-1" | "latin1" | "iso-8859-1" | "iso8859-1" | "l1" | "cp1252" => Ok(Str::from(bytes.iter().map(|b| *b as char).collect())),
        "utf-16-le" | "utf-16le" | "utf-16" | "utf-16-be" | "utf-16be" => {
            let big = kind.ends_with("be") || (kind == "utf-16" && bytes.starts_with(&[0xfe, 0xff]));
            let mut units = Vec::new();
            for part in bytes.chunks(2) {
                if part.len() == 2 {
                    units.push(if big { (part[0] as u32) << 8 | part[1] as u32 } else { (part[1] as u32) << 8 | part[0] as u32 });
                }
            }
            let mut out = String::new();
            let mut i = if kind == "utf-16" && !units.is_empty() && units[0] == 0xfeff { 1 } else { 0 };
            while i < units.len() {
                let mut code = units[i];
                if code >= 0xd800 && code < 0xdc00 && i + 1 < units.len() {
                    code = 0x10000 + ((code - 0xd800) << 10) + (units[i + 1].wrapping_sub(0xdc00) & 0x3ff);
                    i += 1;
                }
                out.push(match char::from_u32(code) {
                    Some(c) => c,
                    None => '\u{fffd}',
                });
                i += 1;
            }
            Ok(Str::from(out))
        }
        _ => Err(raise(k::LOOKUP_ERROR, &format!("unknown encoding: {}", encoding))),
    }
}

fn bad_byte(encoding: &str, b: u8, at: usize, why: &str) -> Exc {
    raise(k::UNICODE_DECODE_ERROR, &format!("'{}' codec can't decode byte 0x{:02x} in position {}: {}", encoding, b, at, why))
}

fn decode_broken(bytes: &[u8], errors: &str) -> R<Str> {
    let mut out = String::new();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let len = if b < 0x80 { 1 } else if b >= 0xc2 && b < 0xe0 { 2 } else if b >= 0xe0 && b < 0xf0 { 3 } else if b >= 0xf0 && b < 0xf5 { 4 } else { 0 };
        let end = if i + len < bytes.len() { i + len } else { bytes.len() };
        if len > 0 && end - i == len {
            if let Ok(s) = std::str::from_utf8(&bytes[i..end]) {
                out.push_str(s);
                i = end;
                continue;
            }
        }
        match errors {
            "strict" => return Err(bad_byte("utf-8", b, i, if len == 0 {
                "invalid start byte"
            } else if end - i < len {
                "unexpected end of data"
            } else {
                "invalid continuation byte"
            })),
            "replace" => out.push('\u{fffd}'),
            "backslashreplace" => out.push_str(&format!("\\x{:02x}", b)),
            _ => {}
        }
        i += 1;
    }
    Ok(Str::from(out))
}

pub fn encode(text: &Str, encoding: &str, errors: &str) -> R<Vec<u8>> {
    let kind = encoding.to_lowercase().replace('_', "-");
    let most = match kind.as_str() {
        "utf-8" | "utf8" | "u8" => return Ok(text.as_bytes().to_vec()),
        "utf-8-sig" => {
            let mut out = vec![0xef, 0xbb, 0xbf];
            out.extend_from_slice(text.as_bytes());
            return Ok(out);
        }
        "utf-16-le" | "utf-16le" | "utf-16" | "utf-16-be" | "utf-16be" => {
            let mut units = Vec::new();
            if kind == "utf-16" {
                units.push(0xfeff);
            }
            for c in text.as_str().chars() {
                let code = c as u32;
                if code >= 0x10000 {
                    units.push(0xd800 + ((code - 0x10000) >> 10));
                    units.push(0xdc00 + ((code - 0x10000) & 0x3ff));
                } else {
                    units.push(code);
                }
            }
            let mut out = Vec::new();
            for u in units {
                if kind.ends_with("be") {
                    out.push((u >> 8) as u8);
                    out.push(u as u8);
                } else {
                    out.push(u as u8);
                    out.push((u >> 8) as u8);
                }
            }
            return Ok(out);
        }
        "ascii" | "us-ascii" => 128,
        "latin-1" | "latin1" | "iso-8859-1" | "iso8859-1" | "l1" | "cp1252" => 256,
        _ => return Err(raise(k::LOOKUP_ERROR, &format!("unknown encoding: {}", encoding))),
    };
    let mut out = Vec::new();
    let mut i = 0;
    for c in text.as_str().chars() {
        let code = c as u32;
        if code < most {
            out.push(code as u8);
        } else {
            match errors {
                "replace" => out.push(b'?'),
                "ignore" => {}
                "xmlcharrefreplace" => out.extend_from_slice(format!("&#{};", code).as_bytes()),
                "backslashreplace" => out.extend_from_slice(escape_text(Str::of_char(c).as_str()).as_bytes()),
                _ => {
                    return Err(raise(k::UNICODE_ENCODE_ERROR, &format!(
                        "'{}' codec can't encode character '{}' in position {}: ordinal not in range({})", encoding,
                        escape_text(Str::of_char(c).as_str()), i, most)));
                }
            }
        }
        i += 1;
    }
    Ok(out)
}
