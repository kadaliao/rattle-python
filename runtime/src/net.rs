// TCP connections, which the module socket makes its sockets of. A program knows them by numbers.

use crate::*;
use std::cell::{Cell, RefCell};
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, ToSocketAddrs};
use std::rc::Rc;
use std::time::{Duration, Instant};

enum Socket {
    // One that listens, with a connection that net_ready() found
    Listener(TcpListener, RefCell<Option<(TcpStream, SocketAddr)>>),
    Stream(TcpStream),
}

thread_local! {
    static SOCKETS: Cell<Option<&'static RefCell<Vec<Option<Rc<Socket>>>>>> = const { Cell::new(None) };
}

fn sockets() -> &'static RefCell<Vec<Option<Rc<Socket>>>> {
    SOCKETS.with(|slot| match slot.get() {
        Some(all) => all,
        None => {
            let all: &'static RefCell<Vec<Option<Rc<Socket>>>> = Box::leak(Box::new(RefCell::new(Vec::new())));
            slot.set(Some(all));
            all
        }
    })
}

// The first three numbers are those of the standard files.
const FIRST: usize = 3;

fn keep(socket: Socket) -> i64 {
    let mut all = sockets().borrow_mut();
    let mut i = 0;
    while i < all.len() && all[i].is_some() {
        i += 1;
    }
    if i == all.len() {
        all.push(None);
    }
    all[i] = Some(Rc::new(socket));
    (i + FIRST) as i64
}

fn find(number: i64) -> R<Rc<Socket>> {
    let i = (number as usize).wrapping_sub(FIRST);
    match sockets().borrow().get(i) {
        Some(Some(socket)) => Ok(socket.clone()),
        _ => Err(failed(k::OS_ERROR, 9, "Bad file descriptor")),
    }
}

fn failed(class: u32, code: i64, text: &str) -> Exc {
    raise_value(&new_exception(&builtin_class(class), &[V::Int(code), V::Str(Str::new(text))]))
}

fn error(e: &io::Error) -> Exc {
    let (class, code, text) = match e.kind() {
        io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => return raise(k::TIMEOUT_ERROR, "timed out"),
        io::ErrorKind::ConnectionRefused => (k::CONNECTION_REFUSED_ERROR, 111, "Connection refused"),
        io::ErrorKind::ConnectionReset => (k::CONNECTION_RESET_ERROR, 104, "Connection reset by peer"),
        io::ErrorKind::ConnectionAborted => (k::CONNECTION_ABORTED_ERROR, 103, "Software caused connection abort"),
        io::ErrorKind::BrokenPipe => (k::BROKEN_PIPE_ERROR, 32, "Broken pipe"),
        io::ErrorKind::NotConnected => (k::OS_ERROR, 107, "Transport endpoint is not connected"),
        io::ErrorKind::AddrInUse => (k::OS_ERROR, 98, "Address already in use"),
        io::ErrorKind::AddrNotAvailable => (k::OS_ERROR, 99, "Cannot assign requested address"),
        io::ErrorKind::PermissionDenied => (k::PERMISSION_ERROR, 13, "Permission denied"),
        _ => match e.raw_os_error() {
            Some(code) => return failed(k::OS_ERROR, code as i64, &e.to_string()),
            None => return raise(k::OS_ERROR, &e.to_string()),
        },
    };
    failed(class, code, text)
}

fn done<T>(result: io::Result<T>) -> R<T> {
    match result {
        Ok(v) => Ok(v),
        Err(e) => Err(error(&e)),
    }
}

// A time in seconds, where a negative one says to wait for ever
fn time_limit(seconds: f64) -> Option<Duration> {
    if seconds < 0.0 { None } else { Some(Duration::from_secs_f64(seconds.clamp(0.000001, 1000000000.0))) }
}

fn port_number(port: i64) -> R<u16> {
    if port < 0 || port > 65535 {
        return Err(raise(k::OVERFLOW_ERROR, "bind(): port must be 0-65535."));
    }
    Ok(port as u16)
}

// The addresses that a name stands for: a list of (is it version 6, address)
pub fn net_look_up(host: &Str, port: i64) -> R<V> {
    let port = port_number(port)?;
    let mut out = Vec::new();
    match (host.as_str(), port).to_socket_addrs() {
        Ok(found) => for address in found {
            out.push(tuple(vec![V::Bool(address.is_ipv6()), V::Str(Str::new(&address.ip().to_string()))]));
        },
        Err(_) => {}
    }
    Ok(V::List(List::of(out)))
}

pub fn net_listen(host: &Str, port: i64) -> R<i64> {
    let port = port_number(port)?;
    let host = if host.as_str().is_empty() { "0.0.0.0" } else { host.as_str() };
    let listener = done(TcpListener::bind((host, port)))?;
    Ok(keep(Socket::Listener(listener, RefCell::new(None))))
}

pub fn net_connect(host: &Str, port: i64, seconds: f64) -> R<i64> {
    let port = port_number(port)?;
    let stream = match time_limit(seconds) {
        None => done(TcpStream::connect((host.as_str(), port)))?,
        Some(limit) => {
            let first = match done((host.as_str(), port).to_socket_addrs())?.next() {
                Some(address) => address,
                None => return Err(raise(k::OS_ERROR, "getaddrinfo returns an empty list")),
            };
            done(TcpStream::connect_timeout(&first, limit))?
        }
    };
    Ok(keep(Socket::Stream(stream)))
}

// Waits for a connection for so many seconds, or for ever if they are negative.
fn await_connection(listener: &TcpListener, seconds: f64) -> R<Option<(TcpStream, SocketAddr)>> {
    let Some(limit) = time_limit(seconds) else {
        loop {
            match listener.accept() {
                Ok(found) => return Ok(Some(found)),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(error(&e)),
            }
        }
    };
    let start = Instant::now();
    done(listener.set_nonblocking(true))?;
    let found = loop {
        match listener.accept() {
            Ok((stream, address)) => break match stream.set_nonblocking(false) {
                Ok(()) => Ok(Some((stream, address))),
                Err(e) => Err(error(&e)),
            },
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
            Err(e) => break Err(error(&e)),
        }
        if start.elapsed() >= limit {
            break Ok(None);
        }
        std::thread::sleep(Duration::from_micros(500));
    };
    done(listener.set_nonblocking(false))?;
    found
}

// (number, address)
pub fn net_accept(number: i64, seconds: f64) -> R<V> {
    let socket = find(number)?;
    let Socket::Listener(listener, waiting) = &*socket else {
        return Err(failed(k::OS_ERROR, 22, "Invalid argument"));
    };
    let before = waiting.borrow_mut().take();
    let found = match before {
        Some(found) => Some(found),
        None => await_connection(listener, seconds)?,
    };
    match found {
        Some((stream, address)) => Ok(tuple(vec![V::Int(keep(Socket::Stream(stream))), address_value(&address)])),
        None => Err(raise(k::TIMEOUT_ERROR, "timed out")),
    }
}

fn address_value(address: &SocketAddr) -> V {
    let mut parts = vec![V::Str(Str::new(&address.ip().to_string())), V::Int(address.port() as i64)];
    if address.is_ipv6() {
        parts.push(V::Int(0));
        parts.push(V::Int(0));
    }
    tuple(parts)
}

pub fn net_address(number: i64, other: bool) -> R<V> {
    let address = match (&*find(number)?, other) {
        (Socket::Listener(listener, _), false) => done(listener.local_addr())?,
        (Socket::Stream(stream), false) => done(stream.local_addr())?,
        (Socket::Stream(stream), true) => done(stream.peer_addr())?,
        _ => return Err(failed(k::OS_ERROR, 107, "Transport endpoint is not connected")),
    };
    Ok(address_value(&address))
}

fn with_stream<T>(number: i64, f: impl FnOnce(&TcpStream) -> R<T>) -> R<T> {
    match &*find(number)? {
        Socket::Stream(stream) => f(stream),
        _ => Err(failed(k::OS_ERROR, 107, "Transport endpoint is not connected")),
    }
}

// Whether there is something to read, after so many seconds at most
pub fn net_ready(number: i64, seconds: f64) -> R<bool> {
    let socket = find(number)?;
    match &*socket {
        Socket::Listener(listener, waiting) => {
            if waiting.borrow().is_some() {
                return Ok(true);
            }
            let found = await_connection(listener, seconds)?;
            let ready = found.is_some();
            *waiting.borrow_mut() = found;
            Ok(ready)
        }
        Socket::Stream(stream) => {
            let before = done(stream.read_timeout())?;
            done(stream.set_read_timeout(time_limit(seconds)))?;
            let mut byte = [0u8; 1];
            let found = stream.peek(&mut byte);
            done(stream.set_read_timeout(before))?;
            match found {
                Ok(_) => Ok(true),
                Err(e) if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) => Ok(false),
                Err(e) => Err(error(&e)),
            }
        }
    }
}

pub fn net_read(number: i64, size: i64) -> R<V> {
    with_stream(number, |stream| {
        let mut out = vec![0u8; size.clamp(0, 1 << 20) as usize];
        let mut stream = stream;
        loop {
            match stream.read(&mut out) {
                Ok(n) => {
                    out.truncate(n);
                    return Ok(V::Bytes(Rc::new(out)));
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(error(&e)),
            }
        }
    })
}

pub fn net_write(number: i64, data: &V) -> R<i64> {
    with_stream(number, |stream| with_bytes(data, |data| {
        let mut stream = stream;
        done(stream.write_all(data))?;
        Ok(data.len() as i64)
    }))
}

pub fn net_set_timeout(number: i64, seconds: f64) -> R<()> {
    match &*find(number)? {
        Socket::Stream(stream) => {
            done(stream.set_read_timeout(time_limit(seconds)))?;
            done(stream.set_write_timeout(time_limit(seconds)))
        }
        Socket::Listener(..) => Ok(()),
    }
}

pub fn net_no_delay(number: i64, is_on: bool) -> R<()> {
    with_stream(number, |stream| done(stream.set_nodelay(is_on)))
}

// 0 ends reading, 1 writing, and 2 both.
pub fn net_shut_down(number: i64, how: i64) -> R<()> {
    let how = match how {
        0 => Shutdown::Read,
        1 => Shutdown::Write,
        _ => Shutdown::Both,
    };
    with_stream(number, |stream| done(stream.shutdown(how)))
}

pub fn net_close(number: i64) {
    let i = (number as usize).wrapping_sub(FIRST);
    let gone = match sockets().borrow_mut().get_mut(i) {
        Some(slot) => slot.take(),
        None => None,
    };
    drop(gone);
}
