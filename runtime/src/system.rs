// What the module os asks of the system.

use crate::*;
use std::fs;
use std::io;
use std::os::unix::fs::{chown, lchown, symlink, MetadataExt, PermissionsExt};
use std::rc::Rc;
use std::time::{Duration, UNIX_EPOCH};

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

pub fn os_chdir(path: &V) -> R<()> {
    let path = path_text(path)?;
    done(std::env::set_current_dir(path.as_str()), &path)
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

// (kind, size, time of the last change, mode, inode, device, links, user, group, and three times in nanoseconds):
// kind is f for a file, d for a folder, l for a link, o for other things. Then come the blocks, their size and the device.
pub fn os_stat(path: &V, follow: bool) -> R<V> {
    let path = path_text(path)?;
    let found = if follow { fs::metadata(path.as_str()) } else { fs::symlink_metadata(path.as_str()) };
    let found = match found {
        Ok(found) => found,
        Err(e) => return Err(os_error(&e, path.as_str())),
    };
    let kind = if found.is_dir() { "d" } else if found.is_file() { "f" } else if found.is_symlink() { "l" } else { "o" };
    let nanos = |seconds: i64, rest: i64| V::Int(seconds.wrapping_mul(1000000000).wrapping_add(rest));
    Ok(tuple(vec![
        V::Str(Str::new(kind)), V::Int(found.len() as i64),
        V::Float(found.mtime() as f64 + found.mtime_nsec() as f64 / 1e9),
        V::Int(found.mode() as i64), V::Int(found.ino() as i64), V::Int(found.dev() as i64), V::Int(found.nlink() as i64),
        V::Int(found.uid() as i64), V::Int(found.gid() as i64),
        nanos(found.atime(), found.atime_nsec()), nanos(found.mtime(), found.mtime_nsec()),
        nanos(found.ctime(), found.ctime_nsec()), V::Int(found.blocks() as i64), V::Int(found.blksize() as i64), V::Int(found.rdev() as i64),
    ]))
}

pub fn os_symlink(from: &V, to: &V) -> R<()> {
    let (from, to) = (path_text(from)?, path_text(to)?);
    done(symlink(from.as_str(), to.as_str()), &from)
}

pub fn os_link(from: &V, to: &V) -> R<()> {
    let (from, to) = (path_text(from)?, path_text(to)?);
    done(fs::hard_link(from.as_str(), to.as_str()), &from)
}

pub fn os_readlink(path: &V) -> R<V> {
    let path = path_text(path)?;
    match fs::read_link(path.as_str()) {
        Ok(found) => Ok(V::Str(Str::new(&found.to_string_lossy()))),
        Err(e) => Err(os_error(&e, path.as_str())),
    }
}

pub fn os_chmod(path: &V, mode: i64) -> R<()> {
    let path = path_text(path)?;
    done(fs::set_permissions(path.as_str(), fs::Permissions::from_mode(mode as u32)), &path)
}

// Sets the times of the last access and of the last change, given in nanoseconds
pub fn os_utime(path: &V, read: i64, changed: i64) -> R<()> {
    let path = path_text(path)?;
    let at = |time: i64| UNIX_EPOCH + Duration::from_nanos(time.max(0) as u64);
    match fs::File::open(path.as_str()) {
        Ok(f) => done(f.set_times(fs::FileTimes::new().set_accessed(at(read)).set_modified(at(changed))), &path),
        Err(e) => Err(os_error(&e, path.as_str())),
    }
}

// Gives a file to another user and group: -1 changes nothing.
pub fn os_chown(path: &V, user: i64, group: i64, follow: bool) -> R<()> {
    let path = path_text(path)?;
    let mut ids = [None, None];
    for (id, name, x) in [(0, "uid", user), (1, "gid", group)] {
        if x < -1 {
            return Err(raise(k::OVERFLOW_ERROR, &format!("{} is less than minimum", name)));
        } else if x >= u32::MAX as i64 {
            return Err(raise(k::OVERFLOW_ERROR, &format!("{} is greater than maximum", name)));
        } else if x >= 0 {
            ids[id] = Some(x as u32);
        }
    }
    done(if follow { chown(path.as_str(), ids[0], ids[1]) } else { lchown(path.as_str(), ids[0], ids[1]) }, &path)
}

pub fn os_mkdir(path: &V) -> R<()> {
    let path = path_text(path)?;
    done(fs::create_dir(path.as_str()), &path)?;
    apply_mask(path.as_str(), 0o777);
    Ok(())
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
    match fs::rename(from.as_str(), to.as_str()) {
        Ok(()) => Ok(()),
        Err(e) => {
            let e = os_error(&e, from.as_str());
            if let V::Inst(i) = e.value() {
                i.set(intern("filename2"), V::Str(to.clone()));
            }
            Err(e)
        }
    }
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
