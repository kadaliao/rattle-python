// What the module os asks of the system.

use crate::*;
use std::fs;
use std::io;
use std::rc::Rc;
use std::time::UNIX_EPOCH;

fn done(result: io::Result<()>, name: &Str) -> R<()> {
    match result {
        Ok(()) => Ok(()),
        Err(e) => Err(os_error(&e, name.as_str())),
    }
}

// The value of an environment variable, or None
pub fn os_getenv(name: &Str) -> V {
    match std::env::var(name.as_str()) {
        Ok(text) => V::Str(Str::new(&text)),
        Err(_) => V::None,
    }
}

pub fn os_getcwd() -> R<V> {
    match std::env::current_dir() {
        Ok(path) => Ok(V::Str(Str::new(&path.to_string_lossy()))),
        Err(e) => Err(os_error(&e, ".")),
    }
}

pub fn os_listdir(path: &V) -> R<V> {
    let path = path_text(path)?;
    let entries = match fs::read_dir(path.as_str()) {
        Ok(entries) => entries,
        Err(e) => return Err(os_error(&e, path.as_str())),
    };
    let mut out = Vec::new();
    for entry in entries {
        match entry {
            Ok(entry) => out.push(V::Str(Str::new(&entry.file_name().to_string_lossy()))),
            Err(e) => return Err(os_error(&e, path.as_str())),
        }
    }
    Ok(V::List(List::of(out)))
}

// (kind, size, time of the last change): kind is f for a file, d for a folder, o for other things
pub fn os_stat(path: &V, follow: bool) -> R<V> {
    let path = path_text(path)?;
    let found = if follow { fs::metadata(path.as_str()) } else { fs::symlink_metadata(path.as_str()) };
    let found = match found {
        Ok(found) => found,
        Err(e) => return Err(os_error(&e, path.as_str())),
    };
    let time = match found.modified() {
        Ok(time) => match time.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_secs_f64(),
            Err(_) => 0.0,
        },
        Err(_) => 0.0,
    };
    let kind = if found.is_dir() { "d" } else if found.is_file() { "f" } else if found.is_symlink() { "l" } else { "o" };
    Ok(tuple(vec![V::Str(Str::new(kind)), V::Int(found.len() as i64), V::Float(time)]))
}

pub fn os_mkdir(path: &V) -> R<()> {
    let path = path_text(path)?;
    done(fs::create_dir(path.as_str()), &path)
}

pub fn os_rmdir(path: &V) -> R<()> {
    let path = path_text(path)?;
    done(fs::remove_dir(path.as_str()), &path)
}

pub fn os_remove(path: &V) -> R<()> {
    let path = path_text(path)?;
    done(fs::remove_file(path.as_str()), &path)
}

pub fn os_rename(from: &V, to: &V) -> R<()> {
    let (from, to) = (path_text(from)?, path_text(to)?);
    done(fs::rename(from.as_str(), to.as_str()), &from)
}

pub fn os_getpid() -> i64 {
    std::process::id() as i64
}

// Numbers that others can't guess
pub fn os_urandom(n: i64) -> R<V> {
    if n < 0 {
        return Err(value_error("negative argument not allowed"));
    }
    let mut bytes = Vec::new();
    match fs::File::open("/dev/urandom") {
        Ok(file) => {
            if let Err(e) = io::Read::read_to_end(&mut io::Read::take(file, n as u64), &mut bytes) {
                return Err(os_error(&e, "/dev/urandom"));
            }
        }
        Err(e) => return Err(os_error(&e, "/dev/urandom")),
    }
    Ok(V::Bytes(Rc::new(bytes)))
}
