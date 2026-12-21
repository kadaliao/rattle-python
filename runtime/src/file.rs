// Files, and what the program prints.

use crate::*;
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::rc::Rc;
use std::thread;

thread_local! {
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
        V::File(f) if matches!(&f.0.kind, Kind::Out) => None,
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
            f.write(&V::Str(Str::new(text)))?;
            Ok(())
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
    binary: bool,
    can_read: bool,
    can_write: bool,
    append: bool,
    // The whole contents, which are written back when the file is flushed or closed
    bytes: RefCell<Vec<u8>>,
    at: Cell<usize>,
    dirty: Cell<bool>,
    // How much of a file open for appending is on the disk
    written: Cell<usize>,
    closed: Cell<bool>,
}

pub struct File(Rc<FileData>);

impl Clone for File {
    fn clone(&self) -> File {
        File(self.0.clone())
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

fn make(kind: Kind, name: &str, mode: &str, bytes: Vec<u8>) -> File {
    let has = |c: char| mode.contains(c);
    let plus = has('+');
    File(Rc::new(FileData {
        kind,
        name: Str::new(name),
        mode: Str::new(mode),
        binary: has('b'),
        can_read: has('r') || plus,
        can_write: has('w') || has('a') || has('x') || plus,
        append: has('a'),
        at: Cell::new(if has('a') { bytes.len() } else { 0 }),
        written: Cell::new(bytes.len()),
        bytes: RefCell::new(bytes),
        dirty: Cell::new(false),
        closed: Cell::new(false),
    }))
}

pub fn standard(which: i64) -> V {
    V::File(match which {
        0 => make(Kind::In, "<stdin>", "r", Vec::new()),
        1 => make(Kind::Out, "<stdout>", "w", Vec::new()),
        _ => make(Kind::Error, "<stderr>", "w", Vec::new()),
    })
}

// io.StringIO() and io.BytesIO()
pub fn memory(initial: &V, binary: bool) -> R<V> {
    let bytes = match initial {
        V::None => Vec::new(),
        V::Str(s) if !binary => s.as_bytes().to_vec(),
        _ if binary => bytes_of(initial)?,
        _ => return Err(type_error(&format!("initial_value must be str or None, not {}", type_name(initial)))),
    };
    Ok(V::File(make(Kind::Memory, "", if binary { "r+b" } else { "r+" }, bytes)))
}

pub fn open(name: &V, mode: &str) -> R<V> {
    let path = path_text(name)?;
    let p = path.as_str();
    let has = |c: char| mode.contains(c);
    if !mode.chars().all(|c| "rwaxbt+U".contains(c)) || !(has('r') || has('w') || has('a') || has('x')) {
        return Err(value_error(&format!("invalid mode: '{}'", mode)));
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
    Ok(V::File(make(Kind::Disk, p, mode, bytes)))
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
            Kind::Memory => format!("<_io.{} object at 0x{:x}>", if self.0.binary { "BytesIO" } else { "StringIO" }, self.address()),
            _ => format!("<_io.TextIOWrapper name='{}' mode='{}' encoding='utf-8'>", self.0.name.as_str(), self.0.mode.as_str()),
        }
    }

    fn check(&self, can: bool, what: &str) -> R<()> {
        if self.0.closed.get() {
            return Err(value_error("I/O operation on closed file."));
        }
        if !can { Err(raise(k::OS_ERROR, &format!("not {}", what))) } else { Ok(()) }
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
        Ok(())
    }

    fn give(&self, bytes: Vec<u8>) -> R<V> {
        if self.0.binary {
            return Ok(V::Bytes(Rc::new(bytes)));
        }
        let text = decode(&bytes, "utf-8", "strict")?;
        Ok(V::Str(if text.as_str().contains('\r') && !matches!(self.0.kind, Kind::Memory) {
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
            if self.0.binary {
                if at + (size as usize) < end {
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
        let part = bytes[at..end].to_vec();
        drop(bytes);
        self.0.at.set(end);
        self.give(part)
    }

    pub fn next_line(&self) -> R<Option<V>> {
        self.check(self.0.can_read, "readable")?;
        self.fill()?;
        let bytes = self.0.bytes.borrow();
        let at = self.0.at.get();
        if at >= bytes.len() {
            return Ok(None);
        }
        let mut end = at;
        while end < bytes.len() {
            end += 1;
            if bytes[end - 1] == b'\n' {
                break;
            }
        }
        let part = bytes[at..end].to_vec();
        drop(bytes);
        self.0.at.set(end);
        Ok(Some(self.give(part)?))
    }

    pub fn write(&self, v: &V) -> R<i64> {
        self.check(self.0.can_write, "writable")?;
        let (bytes, count) = match plain(v) {
            V::Str(s) if !self.0.binary => (s.as_bytes().to_vec(), s.len()),
            _ if self.0.binary => {
                let bytes = bytes_of(v)?;
                let len = bytes.len() as i64;
                (bytes, len)
            }
            _ => return Err(type_error(&format!("write() argument must be str, not {}", type_name(v)))),
        };
        match self.0.kind {
            Kind::Out => put(&bytes),
            Kind::Error => {
                flush_output();
                if io::stderr().write_all(&bytes).is_err() {
                    return Err(raise(k::OS_ERROR, "cannot write"));
                }
            }
            _ => {
                let mut all = self.0.bytes.borrow_mut();
                let at = if self.0.append { all.len() } else { self.0.at.get() };
                if at >= all.len() {
                    all.resize(at, 0);
                    all.extend_from_slice(&bytes);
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
        Ok(count)
    }

    pub fn flush(&self) -> R<()> {
        match self.0.kind {
            Kind::Out => flush_output(),
            Kind::Disk => if self.0.dirty.get() {
                self.0.dirty.set(false);
                let bytes = self.0.bytes.borrow();
                let name = self.0.name.as_str();
                let done = if self.0.append {
                    let from = self.0.written.get();
                    self.0.written.set(bytes.len());
                    match fs::OpenOptions::new().append(true).create(true).open(name) {
                        Ok(mut f) => f.write_all(&bytes[from..]),
                        Err(e) => Err(e),
                    }
                } else {
                    fs::write(name, &*bytes)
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
        Ok(Some(match name {
            n::read => self.read(match first {
                Some(V::None) | None => -1,
                Some(v) => to_index(v)?,
            })?,
            n::readline => match self.next_line()? {
                Some(line) => line,
                None => self.give(Vec::new())?,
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
                _ => return Err(raise(k::OS_ERROR, "fileno")),
            }),
            n::isatty => V::Bool(matches!(self.0.kind, Kind::Out) && io::stdout().is_terminal()),
            n::getvalue => self.give(self.0.bytes.borrow().clone())?,
            n::tell => V::Int(self.0.at.get() as i64),
            n::seek => {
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
                self.0.at.set(if base + by < 0 { 0 } else { (base + by) as usize });
                V::Int(self.0.at.get() as i64)
            }
            n::truncate => {
                let size = match first {
                    Some(V::None) | None => self.0.at.get(),
                    Some(v) => to_index(v)? as usize,
                };
                self.0.bytes.borrow_mut().truncate(size);
                self.0.dirty.set(true);
                V::Int(size as i64)
            }
            n::__enter__ | n::__iter__ => me,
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
                "seekable" => V::Bool(true),
                "getbuffer" => V::Bytes(Rc::new(self.0.bytes.borrow().clone())),
                _ => return Ok(None),
            },
        }))
    }

    pub fn data(&self, name: u32) -> Option<V> {
        match name {
            n::name => Some(V::Str(self.0.name.clone())),
            n::mode => Some(V::Str(self.0.mode.clone())),
            n::closed => Some(V::Bool(self.0.closed.get())),
            n::encoding => Some(V::Str(Str::new("utf-8"))),
            // The binary file below a text one
            _ if name_text(name).is("buffer") => Some(V::File(File(self.0.clone()))),
            _ => None,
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
