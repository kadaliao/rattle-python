// Iterators and generators.

use crate::*;
use std::cell::{Cell, RefCell};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::task::{Context, Poll, Waker};

// What a `for` loop goes over
pub trait Steps {
    type Item;
    fn step(&mut self) -> R<Option<Self::Item>>;
    // The number of the class that it is an object of
    fn class_id() -> u32 where Self: Sized {
        k::ITERATOR
    }
    // The items that are left, which stay there, if this can tell
    fn rest(&self) -> R<Option<Vec<V>>> {
        Ok(None)
    }
    // How many items are left: what __length_hint__() gives
    fn left(&self) -> R<Option<i64>> {
        Ok(self.rest()?.map(|items| items.len() as i64))
    }
    // Another iterator of the items that are left
    fn again(&self) -> R<Option<V>> {
        Ok(self.rest()?.map(iter_of))
    }
    // Goes to where __setstate__() says
    fn jump(&mut self, state: i64) -> R<()> {
        let mut i = state;
        while i > 0 && self.step()?.is_some() {
            i -= 1;
        }
        Ok(())
    }
    // What __reduce__() gives
    fn remake(&self) -> R<Option<V>> {
        match self.rest()? {
            Some(items) => Ok(Some(tuple(vec![builtin("iter")?, tuple(vec![V::List(List::of(items))])]))),
            None => Ok(None),
        }
    }
}

// The items of a bytearray, which may change on the way
struct LiveBytes {
    items: Option<Rc<RefCell<Vec<u8>>>>,
    at: usize,
}

impl Steps for LiveBytes {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        let found = match &self.items {
            Some(items) => items.borrow().get(self.at).copied(),
            None => return Ok(None),
        };
        match found {
            Some(b) => {
                self.at += 1;
                Ok(Some(V::Int(b as i64)))
            }
            None => {
                self.items = None;
                Ok(None)
            }
        }
    }
    fn left(&self) -> R<Option<i64>> {
        Ok(Some(match &self.items {
            Some(items) => items.borrow().len().saturating_sub(self.at) as i64,
            None => 0,
        }))
    }
    fn remake(&self) -> R<Option<V>> {
        let made = match &self.items {
            Some(items) => vec![builtin("iter")?, tuple(vec![V::ByteArray(items.clone())]), V::Int(self.at as i64)],
            None => vec![builtin("iter")?, tuple(vec![tuple(Vec::new())])],
        };
        Ok(Some(tuple(made)))
    }
}

pub fn iter_of(items: Vec<V>) -> V {
    V::Iter(Iter::new(List::of(items).iter()))
}

pub fn rest_of<I: Steps>(mut steps: I) -> R<Option<Vec<V>>> where I::Item: Value {
    let mut out = Vec::new();
    while let Some(x) = steps.step()? {
        out.push(x.to_v());
    }
    Ok(Some(out))
}

// What __reduce__() gives for enumerate() and the like: the class and its arguments, some of them iterators
fn remade(class: u32, before: Vec<V>, items: Vec<Option<V>>, after: Vec<V>) -> R<Option<V>> {
    let mut args = before;
    for it in items {
        match it {
            Some(it) => args.push(it),
            None => return Ok(None),
        }
    }
    args.extend(after);
    Ok(Some(pair(V::Class(builtin_class(class)), tuple(args))))
}

// An iterator that may be shared
#[derive(Clone, Copy, PartialEq)]
pub enum Stage {
    New,
    Waits,
    Runs,
    Ended,
}

pub trait Source<T> {
    fn next(&self) -> R<Option<T>>;
    fn send(&self, _v: V) -> R<Option<T>> {
        Err(no_attribute("iterator", "send"))
    }
    fn throw(&self, e: Exc) -> R<Option<T>> {
        Err(e)
    }
    fn close(&self) -> R<()> {
        Ok(())
    }
    // What a generator returned
    fn result(&self) -> V {
        V::None
    }
    // The number of its class: an iterator, a generator, a coroutine or an async generator
    fn kind(&self) -> u32 {
        k::ITERATOR
    }
    fn left(&self) -> R<Option<i64>> {
        Ok(None)
    }
    fn remake(&self) -> R<Option<V>> {
        Ok(None)
    }
    fn jump(&self, _state: i64) -> R<()> {
        Ok(())
    }
    // What asend() and the like of an async generator give
    fn run_async(&self, _name: u32, _args: &[V]) -> R<Option<V>> {
        Ok(None)
    }
    // The generator within an async generator
    fn inner(&self) -> Option<Iter<V>> {
        None
    }
    // How far a generator is
    fn stage(&self) -> Stage {
        Stage::Waits
    }
    fn address(&self) -> usize;
}

pub struct Iter<T>(pub Rc<dyn Source<T>>);

impl<T> Clone for Iter<T> {
    fn clone(&self) -> Iter<T> {
        Iter(self.0.clone())
    }
}

struct Shared<I>(RefCell<I>);

impl<T, I: Steps<Item = T>> Source<T> for Shared<I> {
    fn next(&self) -> R<Option<T>> {
        match self.0.try_borrow_mut() {
            Ok(mut steps) => steps.step(),
            Err(_) => Err(value_error("generator already executing")),
        }
    }
    fn kind(&self) -> u32 {
        I::class_id()
    }
    fn left(&self) -> R<Option<i64>> {
        self.0.borrow().left()
    }
    fn remake(&self) -> R<Option<V>> {
        self.0.borrow().remake()
    }
    fn jump(&self, state: i64) -> R<()> {
        self.0.borrow_mut().jump(state)
    }
    fn address(&self) -> usize {
        address(self)
    }
}

impl<T: Value> Iter<T> {
    pub fn new<I: Steps<Item = T> + 'static>(steps: I) -> Iter<T> {
        Iter(Rc::new(Shared(RefCell::new(steps))))
    }

    // next(it), which raises StopIteration at the end
    pub fn take(&self) -> R<T> {
        match self.0.next()? {
            Some(v) => Ok(v),
            None => Err(match self.0.result() {
                V::None => raise(k::STOP_ITERATION, ""),
                v => raise_with(k::STOP_ITERATION, v),
            }),
        }
    }

    pub fn take_or(&self, default: T) -> R<T> {
        match self.0.next()? {
            Some(v) => Ok(v),
            None => Ok(default),
        }
    }
}

impl<T> Steps for Iter<T> {
    type Item = T;
    #[inline]
    fn step(&mut self) -> R<Option<T>> {
        self.0.next()
    }
    fn left(&self) -> R<Option<i64>> {
        self.0.left()
    }
}

impl<T: Value> Value for Iter<T> {
    fn to_v(&self) -> V {
        T::iter_to_v(self)
    }
    fn from_v(v: &V) -> R<Iter<T>> {
        T::iter_from_v(v)
    }
    fn repr(&self, out: &mut String) -> R<()> {
        out.push_str(&format!("<{} object at 0x{:x}>", BUILTIN_CLASSES[self.0.kind() as usize].0, self.0.address()));
        Ok(())
    }
    fn equal(&self, other: &Iter<T>) -> R<bool> {
        Ok(self.0.address() == other.0.address())
    }
    fn less(&self, _other: &Iter<T>) -> R<bool> {
        Err(no_order("<", "generator", "generator"))
    }
    fn hash(&self) -> R<i64> {
        Ok(hash_int((self.0.address() >> 4) as i64))
    }
    fn truth(&self) -> R<bool> {
        Ok(true)
    }
}

// Turns the items of an iterator into dynamic values, or back.
pub struct ToV<T>(pub Iter<T>);

fn step_to_v<T: Value>(step: Option<T>) -> R<Option<V>> {
    match step {
        Some(v) => Ok(Some(v.to_v())),
        None => Ok(None),
    }
}

impl<T: Value> Source<V> for ToV<T> {
    fn next(&self) -> R<Option<V>> {
        step_to_v(self.0.0.next()?)
    }
    fn send(&self, v: V) -> R<Option<V>> {
        step_to_v(self.0.0.send(v)?)
    }
    fn throw(&self, e: Exc) -> R<Option<V>> {
        step_to_v(self.0.0.throw(e)?)
    }
    fn close(&self) -> R<()> {
        self.0.0.close()
    }
    fn result(&self) -> V {
        self.0.0.result()
    }
    fn kind(&self) -> u32 {
        self.0.0.kind()
    }
    fn left(&self) -> R<Option<i64>> {
        self.0.0.left()
    }
    fn remake(&self) -> R<Option<V>> {
        self.0.0.remake()
    }
    fn jump(&self, state: i64) -> R<()> {
        self.0.0.jump(state)
    }
    fn stage(&self) -> Stage {
        self.0.0.stage()
    }
    fn address(&self) -> usize {
        self.0.0.address()
    }
}

// The same with code of the compiler that turns an item into a value, for items that hold dicts
struct ToVBy<T, F>(Iter<T>, F);

pub fn iter_by<T: Value, F: Fn(T) -> R<V> + 'static>(it: Iter<T>, change: F) -> V {
    V::Iter(Iter(Rc::new(ToVBy(it, change))))
}

fn step_by<T, F: Fn(T) -> R<V>>(step: Option<T>, change: &F) -> R<Option<V>> {
    match step {
        Some(v) => Ok(Some(change(v)?)),
        None => Ok(None),
    }
}

impl<T: Value, F: Fn(T) -> R<V> + 'static> Source<V> for ToVBy<T, F> {
    fn next(&self) -> R<Option<V>> {
        step_by(self.0.0.next()?, &self.1)
    }
    fn send(&self, v: V) -> R<Option<V>> {
        step_by(self.0.0.send(v)?, &self.1)
    }
    fn throw(&self, e: Exc) -> R<Option<V>> {
        step_by(self.0.0.throw(e)?, &self.1)
    }
    fn close(&self) -> R<()> {
        self.0.0.close()
    }
    fn result(&self) -> V {
        self.0.0.result()
    }
    fn kind(&self) -> u32 {
        self.0.0.kind()
    }
    fn left(&self) -> R<Option<i64>> {
        self.0.0.left()
    }
    fn remake(&self) -> R<Option<V>> {
        self.0.0.remake()
    }
    fn jump(&self, state: i64) -> R<()> {
        self.0.0.jump(state)
    }
    fn stage(&self) -> Stage {
        self.0.0.stage()
    }
    fn address(&self) -> usize {
        self.0.0.address()
    }
}

pub struct FromV<T>(pub Iter<V>, pub std::marker::PhantomData<T>);

impl<T: Value> Steps for FromV<T> {
    type Item = T;
    fn step(&mut self) -> R<Option<T>> {
        match self.0.0.next()? {
            Some(v) => Ok(Some(T::from_v(&v)?)),
            None => Ok(None),
        }
    }
}

// Generators: an async block that leaves a value in the channel each time that it stops.

struct Channel<T> {
    out: RefCell<Option<T>>,
    // What send() or throw() gave
    sent: RefCell<R<V>>,
    stop: Cell<bool>,
}

pub struct Co<T>(Rc<Channel<T>>);

impl<T> Clone for Co<T> {
    fn clone(&self) -> Co<T> {
        Co(self.0.clone())
    }
}

pub struct Pause<T>(Rc<Channel<T>>);

impl<T> Future for Pause<T> {
    type Output = R<V>;
    #[inline]
    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<R<V>> {
        if self.0.stop.get() {
            self.0.stop.set(false);
            return Poll::Pending;
        }
        Poll::Ready(self.0.sent.replace(Ok(V::None)))
    }
}

impl<T: Value> Co<T> {
    pub fn new() -> Co<T> {
        Co(Rc::new(Channel { out: RefCell::new(None), sent: RefCell::new(Ok(V::None)), stop: Cell::new(false) }))
    }

    // `yield v`
    #[inline]
    pub fn give(&self, v: T) -> Pause<T> {
        *self.0.out.borrow_mut() = Some(v);
        self.0.stop.set(true);
        Pause(self.0.clone())
    }

    // `yield from it`: passes on all that comes, and what is sent.
    pub async fn give_all(&self, it: Iter<T>) -> R<V> {
        let mut sent: R<V> = Ok(V::None);
        loop {
            let step = match sent {
                Ok(V::None) => it.0.next(),
                Ok(v) => it.0.send(v),
                Err(e) => if e.is(k::GENERATOR_EXIT) {
                    it.0.close()?;
                    Err(e)
                } else {
                    it.0.throw(e)
                },
            };
            match step? {
                Some(v) => sent = self.give(v).await,
                None => return Ok(it.0.result()),
            }
        }
    }
}

pub type Body = Pin<Box<dyn Future<Output = R<V>>>>;

pub struct Gen<T> {
    channel: Rc<Channel<T>>,
    // Empty once the generator has ended
    body: RefCell<Option<Body>>,
    started: Cell<bool>,
    result: RefCell<V>,
    kind: u32,
    // Whether it has something to do when nobody asks for the rest
    tidy: bool,
    // The exceptions that it handles while it waits
    handled: RefCell<Vec<Exc>>,
}

impl<T> Drop for Gen<T> {
    fn drop(&mut self) {
        if !self.tidy || !self.started.get() {
            return;
        }
        let mut body = match self.body.replace(None) {
            Some(body) => body,
            None => return,
        };
        *self.channel.sent.borrow_mut() = Err(raise(k::GENERATOR_EXIT, ""));
        let mut cx = Context::from_waker(Waker::noop());
        match body.as_mut().poll(&mut cx) {
            Poll::Pending => ignored(&raise(k::RUNTIME_ERROR, &format!("{} ignored GeneratorExit", gen_name(self.kind))), "a generator"),
            Poll::Ready(Err(e)) => if !e.is(k::GENERATOR_EXIT) && !e.is(k::STOP_ITERATION) {
                ignored(&e, "a generator");
            },
            Poll::Ready(Ok(_)) => {}
        }
    }
}

// What a generator or coroutine came to: StopIteration has to stay inside.
#[inline]
pub fn ended<T>(r: R<T>, kind: &str) -> R<T> {
    match r {
        Err(e) if e.is(k::STOP_ITERATION) => {
            let out = raise(k::RUNTIME_ERROR, &format!("{} raised StopIteration", kind));
            if let V::Inst(i) = out.value() {
                i.set(n::__cause__, e.value());
                i.set(n::__context__, e.value());
            }
            Err(out)
        }
        r => r,
    }
}

fn gen_name(kind: u32) -> &'static str {
    match kind {
        k::COROUTINE => "coroutine",
        k::ASYNC_GENERATOR => "async generator",
        _ => "generator",
    }
}

fn used_up() -> Exc {
    raise(k::RUNTIME_ERROR, "cannot reuse already awaited coroutine")
}

// gi_running and the like of generators, coroutines and async generators
pub fn gen_part(it: &Iter<V>, name: &str) -> Option<V> {
    let (start, part) = name.split_once('_')?;
    if start != match it.0.kind() {
        k::GENERATOR => "gi",
        k::COROUTINE => "cr",
        k::ASYNC_GENERATOR => "ag",
        _ => return None,
    } {
        return None;
    }
    let stage = it.0.stage();
    Some(match part {
        "running" => V::Bool(stage == Stage::Runs),
        "suspended" => V::Bool(stage == Stage::Waits),
        "yieldfrom" if start == "gi" => V::None,
        "await" if start != "gi" => V::None,
        "origin" if start == "cr" => V::None,
        "frame" if stage == Stage::Ended => V::None,
        "frame" => getattr(&traceback(), intern("tb_frame")).ok()?,
        "code" => getattr(&getattr(&traceback(), intern("tb_frame")).ok()?, intern("f_code")).ok()?,
        _ => return None,
    })
}

pub fn tidy_generator<T: Value>(co: &Co<T>, body: Body) -> Iter<T> {
    new_gen(co, body, k::GENERATOR, true)
}

pub fn tidy_coroutine<T: Value>(co: &Co<T>, body: Body) -> Iter<T> {
    new_gen(co, body, k::COROUTINE, true)
}

fn new_gen<T: Value>(co: &Co<T>, body: Body, kind: u32, tidy: bool) -> Iter<T> {
    Iter(Rc::new(Gen {
        channel: co.0.clone(), body: RefCell::new(Some(body)), started: Cell::new(false), result: RefCell::new(V::None), kind, tidy,
        handled: RefCell::new(Vec::new()),
    }))
}

pub fn generator<T: Value>(co: &Co<T>, body: Body) -> Iter<T> {
    new_gen(co, body, k::GENERATOR, false)
}

pub fn coroutine<T: Value>(co: &Co<T>, body: Body) -> Iter<T> {
    new_gen(co, body, k::COROUTINE, false)
}

pub fn async_generator(co: &Co<V>, body: Body) -> Iter<V> {
    Iter(Rc::new(AsyncGen(new_gen(co, body, k::ASYNC_GENERATOR, false))))
}

impl<T: Value> Source<T> for Gen<T> {
    #[inline]
    fn next(&self) -> R<Option<T>> {
        if is_deep() {
            return Err(too_deep());
        }
        let mut slot = match self.body.try_borrow_mut() {
            Ok(slot) => slot,
            Err(_) => return Err(value_error(&format!("{} already executing", gen_name(self.kind)))),
        };
        let done = match &mut *slot {
            Some(body) => {
                self.started.set(true);
                let mut cx = Context::from_waker(Waker::noop());
                let mut before = 0;
                if let Some(count) = handled_count() {
                    before = count;
                    if !self.handled.borrow().is_empty() {
                        bring_handled_back(self.handled.replace(Vec::new()));
                    }
                }
                match body.as_mut().poll(&mut cx) {
                    Poll::Pending => {
                        if handled_count().is_some_and(|count| count > before) {
                            *self.handled.borrow_mut() = put_handled_away(before);
                        }
                        return Ok(self.channel.out.borrow_mut().take());
                    }
                    Poll::Ready(done) => done,
                }
            }
            None if self.kind == k::COROUTINE => return Err(used_up()),
            None => return Ok(None),
        };
        *slot = None;
        match done {
            Ok(v) => {
                *self.result.borrow_mut() = v;
                Ok(None)
            }
            e => match ended(e, gen_name(self.kind)) {
                Err(e) => Err(e),
                Ok(_) => Ok(None),
            },
        }
    }
    fn send(&self, v: V) -> R<Option<T>> {
        if !self.started.get() && !matches!(v, V::None) {
            return Err(type_error(&format!("can't send non-None value to a just-started {}", gen_name(self.kind))));
        }
        *self.channel.sent.borrow_mut() = Ok(v);
        self.next()
    }
    fn throw(&self, e: Exc) -> R<Option<T>> {
        if !self.started.get() {
            *self.body.borrow_mut() = None;
        }
        match self.body.try_borrow() {
            Ok(body) => if body.is_none() {
                return Err(if self.kind == k::COROUTINE && self.started.get() { used_up() } else { e });
            },
            Err(_) => return Err(value_error(&format!("{} already executing", gen_name(self.kind)))),
        }
        *self.channel.sent.borrow_mut() = Err(e);
        self.next()
    }
    fn close(&self) -> R<()> {
        match self.body.try_borrow() {
            Ok(body) => if body.is_some() && self.started.get() {
                drop(body);
            } else {
                drop(body);
                let old = self.body.replace(None);
                drop(old);
                return Ok(());
            },
            Err(_) => return Err(value_error(&format!("{} already executing", gen_name(self.kind)))),
        }
        match self.throw(raise(k::GENERATOR_EXIT, "")) {
            Ok(None) => Ok(()),
            Ok(Some(_)) => Err(raise(k::RUNTIME_ERROR, &format!("{} ignored GeneratorExit", gen_name(self.kind)))),
            Err(e) => if e.is(k::GENERATOR_EXIT) || e.is(k::STOP_ITERATION) { Ok(()) } else { Err(e) },
        }
    }
    fn result(&self) -> V {
        self.result.replace(V::None)
    }
    fn kind(&self) -> u32 {
        self.kind
    }
    fn stage(&self) -> Stage {
        match self.body.try_borrow() {
            Err(_) => Stage::Runs,
            Ok(body) => if body.is_none() { Stage::Ended } else if self.started.get() { Stage::Waits } else { Stage::New },
        }
    }
    fn address(&self) -> usize {
        address(self)
    }
}

// Async generators: a generator that gives what it awaits, and also its items, which `IS_ITEM` tells apart. The one
// that runs it looks there as soon as the generator has stopped.

thread_local! {
    static IS_ITEM: Cell<bool> = const { Cell::new(false) };
}

fn take_item() -> bool {
    IS_ITEM.with(|c| c.replace(false))
}

impl Co<V> {
    // `yield v` in an async generator
    #[inline]
    pub fn give_item(&self, v: V) -> Pause<V> {
        IS_ITEM.with(|c| c.set(true));
        self.give(v)
    }
}

struct AsyncGen(Iter<V>);

impl Source<V> for AsyncGen {
    fn next(&self) -> R<Option<V>> {
        Err(type_error("'async_generator' object is not iterable"))
    }
    fn kind(&self) -> u32 {
        k::ASYNC_GENERATOR
    }
    fn inner(&self) -> Option<Iter<V>> {
        Some(self.0.clone())
    }
    fn stage(&self) -> Stage {
        self.0.0.stage()
    }
    fn run_async(&self, name: u32, args: &[V]) -> R<Option<V>> {
        let first = match name {
            n::__anext__ => Ok(V::None),
            n::asend => Ok(crate::methods::at(args, 0)?.clone()),
            n::athrow => Err(thrown(args)?),
            n::aclose => Err(raise(k::GENERATOR_EXIT, "")),
            _ => return Ok(None),
        };
        let step = AsyncStep {
            of: self.0.clone(), first: RefCell::new(Some(first)), closes: name == n::aclose, done: Cell::new(false),
            result: RefCell::new(V::None),
        };
        Ok(Some(V::Iter(Iter(Rc::new(step)))))
    }
    fn address(&self) -> usize {
        self.0.0.address()
    }
}

// What throw() of a generator raises
pub fn thrown(args: &[V]) -> R<Exc> {
    // throw(type, value) is the old way.
    let v = match (crate::methods::at(args, 0)?, args.get(1)) {
        (V::Class(c), Some(v)) if !matches!(v, V::None) => match v {
            V::Inst(_) => v.clone(),
            _ => construct(c, &[v.clone()], &[])?,
        },
        (v, _) => v.clone(),
    };
    Ok(raise_value(&v))
}

// Runs an async generator until its next item, which is then the result.
struct AsyncStep {
    of: Iter<V>,
    first: RefCell<Option<R<V>>>,
    closes: bool,
    done: Cell<bool>,
    result: RefCell<V>,
}

impl AsyncStep {
    fn go(&self, sent: R<V>) -> R<Option<V>> {
        if self.done.get() {
            return Err(raise(k::RUNTIME_ERROR, "cannot reuse already awaited asend()"));
        }
        let first = self.first.borrow_mut().take();
        let sent = match (first, sent) {
            (Some(first), Ok(_)) => first,
            (_, sent) => sent,
        };
        let step = match sent {
            Ok(V::None) => self.of.0.next(),
            Ok(v) => self.of.0.send(v),
            Err(e) => self.of.0.throw(e),
        };
        if let Ok(Some(v)) = step {
            if !take_item() {
                return Ok(Some(v));
            }
            self.done.set(true);
            if self.closes {
                return Err(raise(k::RUNTIME_ERROR, "async generator ignored GeneratorExit"));
            }
            *self.result.borrow_mut() = v;
            return Ok(None);
        }
        self.done.set(true);
        match step {
            Err(e) => if self.closes && (e.is(k::GENERATOR_EXIT) || e.is(k::STOP_ASYNC_ITERATION)) { Ok(None) } else { Err(e) },
            _ => if self.closes { Ok(None) } else { Err(raise(k::STOP_ASYNC_ITERATION, "")) },
        }
    }
}

impl Source<V> for AsyncStep {
    fn next(&self) -> R<Option<V>> {
        self.go(Ok(V::None))
    }
    fn send(&self, v: V) -> R<Option<V>> {
        self.go(Ok(v))
    }
    fn throw(&self, e: Exc) -> R<Option<V>> {
        self.go(Err(e))
    }
    fn result(&self) -> V {
        self.result.replace(V::None)
    }
    fn kind(&self) -> u32 {
        k::GENERATOR
    }
    fn address(&self) -> usize {
        address(self)
    }
}

// anext(it, other)
pub fn async_next_or(step: V, other: V) -> V {
    let co: Co<V> = Co::new();
    let channel = co.clone();
    V::Iter(coroutine(&channel, Box::pin(async move {
        match wait_for(&co, step).await {
            Err(e) => if e.is(k::STOP_ASYNC_ITERATION) { Ok(other) } else { Err(e) },
            done => done,
        }
    })))
}

// What `async for` runs over
pub fn async_iter(v: &V) -> R<V> {
    if let V::Iter(it) = v {
        if it.0.kind() == k::ASYNC_GENERATOR {
            return Ok(v.clone());
        }
    }
    match call_special(v, n::__aiter__, &[])? {
        Some(it) => {
            let known = matches!(&it, V::Iter(it) if it.0.inner().is_some()) || class_of(&it).special(n::__anext__).is_some();
            if !known {
                return Err(type_error(&format!("'async for' received an object from __aiter__ that does not implement __anext__: {}", type_name(&it))));
            }
            Ok(it)
        }
        None => Err(type_error(&format!(
            "'async for' requires an object with __aiter__ method, got {}", type_name(v)
        ))),
    }
}

// The next item for `async for`
pub async fn next_async(co: &Co<V>, v: &V) -> R<Option<V>> {
    if let V::Iter(it) = v {
        if let Some(of) = it.0.inner() {
            let mut sent: R<V> = Ok(V::None);
            loop {
                let step = match sent {
                    Ok(V::None) => of.0.next(),
                    Ok(v) => of.0.send(v),
                    Err(e) => of.0.throw(e),
                };
                match step? {
                    Some(v) => {
                        if take_item() {
                            return Ok(Some(v));
                        }
                        sent = co.give(v).await;
                    }
                    None => return Ok(None),
                }
            }
        }
    }
    let step = match call_special(v, n::__anext__, &[])? {
        Some(step) => step,
        None => return Err(no_attribute(&type_name(v), "__anext__")),
    };
    if !is_awaitable(&step) {
        return Err(type_error(&format!("'async for' received an invalid object from __anext__: {}", type_name(&step))));
    }
    match wait_for(co, step).await {
        Ok(v) => Ok(Some(v)),
        Err(e) => if e.is(k::STOP_ASYNC_ITERATION) { Ok(None) } else { Err(e) },
    }
}

// range()

#[derive(Clone, Copy)]
pub struct Range {
    pub start: i64,
    pub stop: i64,
    pub step: i64,
}

impl Range {
    pub fn new(start: i64, stop: i64, step: i64) -> R<Range> {
        if step == 0 {
            return Err(value_error("range() arg 3 must not be zero"));
        }
        Ok(Range { start, stop, step })
    }

    pub fn len(&self) -> i64 {
        let (from, to, step) = (self.start as i128, self.stop as i128, self.step as i128);
        let n = if step > 0 { (to - from + step - 1) / step } else { (from - to - step - 1) / -step };
        if n > 0 { n as i64 } else { 0 }
    }

    pub fn get(&self, i: i64) -> R<i64> {
        let len = self.len();
        let at = if i < 0 { i + len } else { i };
        if at < 0 || at >= len {
            return Err(index_error("range object index out of range"));
        }
        Ok(self.start + at * self.step)
    }

    pub fn slice(&self, from: Option<i64>, to: Option<i64>, step: i64) -> R<Range> {
        let (first, count) = slice_span(self.len() as usize, from, to, step)?;
        let start = self.start + first * self.step;
        let step = mul(self.step, step)?;
        Ok(Range { start, stop: start + count * step, step })
    }

    pub fn contains(&self, v: i64) -> bool {
        let inside = if self.step > 0 { v >= self.start && v < self.stop } else { v <= self.start && v > self.stop };
        inside && (v as i128 - self.start as i128) % self.step as i128 == 0
    }

    #[inline]
    pub fn iter(&self) -> Count {
        Count { next: self.start, step: self.step, left: self.len() as u64 }
    }

    pub fn iter_back(&self) -> Count {
        let n = self.len();
        let last = if n == 0 { self.start } else { (self.start as i128 + (n - 1) as i128 * self.step as i128) as i64 };
        Count { next: last, step: self.step.wrapping_neg(), left: n as u64 }
    }
}

impl Value for Range {
    fn to_v(&self) -> V {
        V::Range(Rc::new(*self))
    }
    fn from_v(v: &V) -> R<Range> {
        match v {
            V::Range(r) => Ok(**r),
            _ => Err(raise(k::SYSTEM_ERROR, "the compiled program expected a range")),
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        out.push_str(&(if self.step == 1 {
            format!("range({}, {})", self.start, self.stop)
        } else {
            format!("range({}, {}, {})", self.start, self.stop, self.step)
        }));
        Ok(())
    }
    fn equal(&self, other: &Range) -> R<bool> {
        let n = self.len();
        Ok(n == other.len() && (n == 0 || (self.start == other.start && (n == 1 || self.step == other.step))))
    }
    fn less(&self, _other: &Range) -> R<bool> {
        Err(no_order("<", "range", "range"))
    }
    fn hash(&self) -> R<i64> {
        let n = self.len();
        let mut h = TupleHash::new();
        h.add(hash_int(n));
        h.add(if n == 0 { NONE_HASH } else { hash_int(self.start) });
        h.add(if n < 2 { NONE_HASH } else { hash_int(self.step) });
        Ok(h.end())
    }
    fn truth(&self) -> R<bool> {
        Ok(self.len() > 0)
    }
}

#[derive(Clone)]
pub struct Count {
    next: i64,
    step: i64,
    left: u64,
}

impl Steps for Count {
    type Item = i64;
    #[inline]
    fn step(&mut self) -> R<Option<i64>> {
        if self.left == 0 {
            return Ok(None);
        }
        let i = self.next;
        self.left -= 1;
        self.next = i.wrapping_add(self.step);
        Ok(Some(i))
    }
    fn left(&self) -> R<Option<i64>> {
        Ok(Some(self.left as i64))
    }
    fn again(&self) -> R<Option<V>> {
        Ok(Some(V::Iter(Iter::new(Each::Range(self.clone())))))
    }
    fn remake(&self) -> R<Option<V>> {
        let stop = self.next as i128 + self.left as i128 * self.step as i128;
        let range = Range { start: self.next, stop: stop.clamp(i64::MIN as i128, i64::MAX as i128) as i64, step: self.step };
        Ok(Some(tuple(vec![builtin("iter")?, tuple(vec![V::Range(Rc::new(range))])])))
    }
}

pub struct Enumerate<I> {
    items: I,
    at: i64,
}

#[inline]
pub fn enumerate<I: Steps>(items: I, from: i64) -> Enumerate<I> {
    Enumerate { items, at: from }
}

impl<I: Steps> Steps for Enumerate<I> {
    type Item = (i64, I::Item);
    fn class_id() -> u32 {
        k::ENUMERATE
    }
    #[inline]
    fn step(&mut self) -> R<Option<(i64, I::Item)>> {
        match self.items.step()? {
            Some(x) => {
                let i = self.at;
                self.at += 1;
                Ok(Some((i, x)))
            }
            None => Ok(None),
        }
    }
    fn remake(&self) -> R<Option<V>> {
        remade(k::ENUMERATE, Vec::new(), vec![self.items.again()?], vec![V::Int(self.at)])
    }
}

pub struct Zip<A, B> {
    left: A,
    right: B,
}

#[inline]
pub fn zip<A: Steps, B: Steps>(left: A, right: B) -> Zip<A, B> {
    Zip { left, right }
}

impl<A: Steps, B: Steps> Steps for Zip<A, B> {
    type Item = (A::Item, B::Item);
    fn class_id() -> u32 {
        k::ZIP
    }
    #[inline]
    fn step(&mut self) -> R<Option<(A::Item, B::Item)>> {
        let a = match self.left.step()? {
            Some(a) => a,
            None => return Ok(None),
        };
        match self.right.step()? {
            Some(b) => Ok(Some((a, b))),
            None => Ok(None),
        }
    }
    fn remake(&self) -> R<Option<V>> {
        remade(k::ZIP, Vec::new(), vec![self.left.again()?, self.right.again()?], Vec::new())
    }
}

pub struct Zip3<A, B, C> {
    items: Zip<Zip<A, B>, C>,
}

pub fn zip3<A: Steps, B: Steps, C: Steps>(a: A, b: B, c: C) -> Zip3<A, B, C> {
    Zip3 { items: zip(zip(a, b), c) }
}

impl<A: Steps, B: Steps, C: Steps> Steps for Zip3<A, B, C> {
    type Item = (A::Item, B::Item, C::Item);
    fn class_id() -> u32 {
        k::ZIP
    }
    #[inline]
    fn step(&mut self) -> R<Option<(A::Item, B::Item, C::Item)>> {
        match self.items.step()? {
            Some(((a, b), c)) => Ok(Some((a, b, c))),
            None => Ok(None),
        }
    }
    fn remake(&self) -> R<Option<V>> {
        let first = &self.items.left;
        remade(k::ZIP, Vec::new(), vec![first.left.again()?, first.right.again()?, self.items.right.again()?], Vec::new())
    }
}

// The items of a tuple
#[derive(Clone)]
pub struct Tuples {
    items: Packed<V>,
    at: usize,
}

impl Steps for Tuples {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        match self.items.get(self.at) {
            Some(v) => {
                self.at += 1;
                Ok(Some(v.clone()))
            }
            None => Ok(None),
        }
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
}

#[derive(Clone)]
pub struct Bytes {
    items: Rc<Vec<u8>>,
    at: usize,
}

impl Steps for Bytes {
    type Item = i64;
    fn step(&mut self) -> R<Option<i64>> {
        match self.items.get(self.at) {
            Some(b) => {
                self.at += 1;
                Ok(Some(*b as i64))
            }
            None => Ok(None),
        }
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
}

// The items of a dynamic value
pub enum Each {
    List(Items<V>),
    Tuple(Tuples),
    Range(Count),
    Str(Chars),
    Keys(Keys<V, V>),
    Values(Values<V, V>),
    Pairs(Pairs<V, V>),
    Set(Members<V>),
    Bytes(Bytes),
    Iter(Iter<V>),
    // An object with __next__
    Object(V),
    // An object with only __getitem__, and the next place
    Sequence(V, i64),
}

impl Steps for Each {
    type Item = V;
    #[inline]
    fn step(&mut self) -> R<Option<V>> {
        match self {
            Each::List(it) => it.step(),
            Each::Tuple(it) => it.step(),
            Each::Range(it) => match it.step()? {
                Some(i) => Ok(Some(V::Int(i))),
                None => Ok(None),
            },
            Each::Iter(it) => it.0.next(),
            other => other.step_rare(),
        }
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        match self {
            Each::List(it) => it.rest(),
            Each::Tuple(it) => it.rest(),
            Each::Str(it) => it.rest(),
            Each::Keys(it) => it.rest(),
            Each::Values(it) => it.rest(),
            Each::Pairs(it) => it.rest(),
            Each::Set(it) => it.rest(),
            Each::Bytes(it) => it.rest(),
            _ => Ok(None),
        }
    }
    fn left(&self) -> R<Option<i64>> {
        match self {
            Each::Range(it) => it.left(),
            Each::Iter(it) => it.0.left(),
            Each::Sequence(v, at) => Ok(Some(if *at < 0 || !has_special(v, n::__len__) { 0 } else { std::cmp::max(length(v)? - *at, 0) })),
            other => Ok(other.rest()?.map(|items| items.len() as i64)),
        }
    }
    fn again(&self) -> R<Option<V>> {
        match self {
            Each::Range(it) => it.again(),
            Each::Iter(it) => Ok(Some(V::Iter(it.clone()))),
            Each::Object(v) => Ok(Some(v.clone())),
            Each::Sequence(v, at) => Ok(Some(V::Iter(Iter::new(Each::Sequence(v.clone(), *at))))),
            other => Ok(other.rest()?.map(iter_of)),
        }
    }
    fn jump(&mut self, state: i64) -> R<()> {
        match self {
            Each::Iter(it) => it.0.jump(state),
            Each::List(it) => it.jump(state),
            Each::Sequence(_, at) => {
                if *at >= 0 {
                    *at = std::cmp::max(state, 0);
                }
                Ok(())
            }
            other => {
                let mut i = state;
                while i > 0 && other.step()?.is_some() {
                    i -= 1;
                }
                Ok(())
            }
        }
    }
    fn remake(&self) -> R<Option<V>> {
        match self {
            Each::Range(it) => it.remake(),
            Each::Iter(it) => it.0.remake(),
            Each::List(it) => it.remake(),
            Each::Sequence(v, at) => {
                if *at < 0 {
                    return Ok(Some(tuple(vec![builtin("iter")?, tuple(vec![tuple(Vec::new())])])));
                }
                Ok(Some(tuple(vec![builtin("iter")?, tuple(vec![v.clone()]), V::Int(*at)])))
            }
            other => match other.rest()? {
                Some(items) => Ok(Some(tuple(vec![builtin("iter")?, tuple(vec![V::List(List::of(items))])]))),
                None => Ok(None),
            },
        }
    }
}

impl Each {
    fn step_rare(&mut self) -> R<Option<V>> {
        match self {
            Each::Str(it) => match it.step()? {
                Some(s) => Ok(Some(V::Str(s))),
                None => Ok(None),
            },
            Each::Keys(it) => it.step(),
            Each::Values(it) => it.step(),
            Each::Pairs(it) => match it.step()? {
                Some((k, v)) => Ok(Some(pair(k, v))),
                None => Ok(None),
            },
            Each::Set(it) => it.step(),
            Each::Bytes(it) => match it.step()? {
                Some(b) => Ok(Some(V::Int(b))),
                None => Ok(None),
            },
            Each::Object(v) => step_object(v),
            Each::Sequence(v, at) => {
                let i = *at;
                if i < 0 {
                    return Ok(None);
                }
                *at += 1;
                match getitem(v, &V::Int(i)) {
                    Ok(x) => Ok(Some(x)),
                    Err(e) => if e.is(k::INDEX_ERROR) || e.is(k::STOP_ITERATION) {
                        *at = -1;
                        Ok(None)
                    } else {
                        Err(e)
                    },
                }
            }
            _ => Ok(None),
        }
    }
}

fn step_object(v: &V) -> R<Option<V>> {
    if let V::File(f) = v {
        return f.next_line();
    }
    match call_special(v, n::__next__, &[]) {
        Ok(Some(x)) => Ok(Some(x)),
        Ok(None) => if let V::Iter(it) = plain(v) {
            it.0.next()
        } else {
            Err(type_error(&format!("'{}' object is not an iterator", type_name(v))))
        },
        Err(e) => if e.is(k::STOP_ITERATION) { Ok(None) } else { Err(e) },
    }
}

#[cold]
#[inline(never)]
fn not_iterable(v: &V) -> Exc {
    type_error(&format!("'{}' object is not iterable", type_name(v)))
}

pub fn each(v: &V) -> R<Each> {
    Ok(match v {
        V::List(l) => Each::List(l.iter()),
        V::Tuple(t) => Each::Tuple(Tuples { items: t.clone(), at: 0 }),
        V::Range(r) => Each::Range(r.iter()),
        V::Iter(it) => Each::Iter(it.clone()),
        V::Str(s) => Each::Str(s.iter()),
        V::Dict(d) => Each::Keys(d.iter()),
        V::Deque(d) => Each::Iter(Iter::new(Deque::iter(d, false))),
        V::Set(s) | V::Frozen(s) => Each::Set(s.iter()),
        V::View(view) => match view.0 {
            'k' => Each::Keys(view.1.iter()),
            'v' => Each::Values(view.1.values()),
            _ => Each::Pairs(view.1.items()),
        },
        V::Bytes(b) => Each::Bytes(Bytes { items: b.clone(), at: 0 }),
        V::ByteArray(b) => Each::Iter(Iter::new(LiveBytes { items: Some(b.clone()), at: 0 })),
        V::File(_) => Each::Object(v.clone()),
        V::Inst(_) | V::Obj(_) | V::Class(_) => {
            if let Some(it) = call_special(v, n::__iter__, &[])? {
                return match &it {
                    V::Inst(_) | V::Obj(_) if has_special(&it, n::__next__) => Ok(Each::Object(it)),
                    V::Inst(_) if matches!(plain(&it), V::Iter(_)) => Ok(Each::Object(it)),
                    V::Iter(_) | V::File(_) => each(&it),
                    _ => Err(type_error(&format!("iter() returned non-iterator of type '{}'", type_name(&it)))),
                };
            }
            if let (V::Inst(_), Some(V::None)) = (v, class_of(v).lookup(n::__iter__)) {
                return Err(not_iterable(v));
            }
            if let Some(base) = payload(v) {
                if !matches!(base, V::None) {
                    return each(&base);
                }
            }
            if has_special(v, n::__getitem__) {
                return Ok(Each::Sequence(v.clone(), 0));
            }
            return Err(not_iterable(v));
        }
        _ => return Err(not_iterable(v)),
    })
}

// iter(v)
pub fn iter(v: &V) -> R<V> {
    match v {
        V::Iter(_) | V::File(_) => Ok(v.clone()),
        _ => match each(v)? {
            Each::Object(it) => Ok(it),
            Each::Iter(it) => Ok(V::Iter(it)),
            other => Ok(V::Iter(Iter::new(other))),
        },
    }
}

// iter(f, stop)
pub struct Until {
    f: V,
    stop: V,
    done: bool,
}

impl Steps for Until {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        if self.done {
            return Ok(None);
        }
        let v = call(&self.f, &[], &[])?;
        if eq(&v, &self.stop)? {
            self.done = true;
            return Ok(None);
        }
        Ok(Some(v))
    }
}

pub fn iter_until(f: &V, stop: &V) -> V {
    V::Iter(Iter::new(Until { f: f.clone(), stop: stop.clone(), done: false }))
}

// next(v), or None at the end
pub fn next(v: &V) -> R<Option<V>> {
    match v {
        V::Iter(it) => it.0.next(),
        V::File(f) => f.next_line(),
        V::Inst(_) | V::Obj(_) => step_object(v),
        _ => Err(type_error(&format!("'{}' object is not an iterator", type_name(v)))),
    }
}

pub fn next_or_stop(v: &V) -> R<V> {
    if let V::Inst(_) | V::Obj(_) = v {
        return match call_special(v, n::__next__, &[])? {
            Some(x) => Ok(x),
            None => match plain(v) {
                V::Iter(it) => it.take(),
                _ => Err(type_error(&format!("'{}' object is not an iterator", type_name(v)))),
            },
        };
    }
    if let V::Iter(it) = v {
        return it.take();
    }
    match next(v)? {
        Some(x) => Ok(x),
        None => Err(raise(k::STOP_ITERATION, "")),
    }
}

// All items of a dynamic value
pub fn collect(v: &V) -> R<Vec<V>> {
    match v {
        V::List(l) => Ok(l.0.borrow().clone()),
        V::Tuple(t) => Ok(t.to_vec()),
        V::Set(s) | V::Frozen(s) => Ok(s.items()),
        V::Dict(d) => Ok(d.key_list()),
        V::Deque(d) => Ok(d.list()),
        _ => gather(each(v)?),
    }
}

pub fn gather<I: Steps>(items: I) -> R<Vec<I::Item>> {
    let mut items = items;
    let mut out = Vec::new();
    while let Some(x) = items.step()? {
        out.push(x);
    }
    Ok(out)
}

pub fn to_list<T: Value, I: Steps<Item = T>>(items: I) -> R<List<T>> {
    Ok(List::of(gather(items)?))
}

pub fn to_set<T: Value, I: Steps<Item = T>>(items: I) -> R<Set<T>> {
    let mut items = items;
    let out = Set::new();
    while let Some(x) = items.step()? {
        out.add(x)?;
    }
    Ok(out)
}

pub fn to_dict<K: Value, W: Value, I: Steps<Item = (K, W)>>(items: I) -> R<Dict<K, W>> {
    let mut items = items;
    let out = Dict::new();
    while let Some((k, v)) = items.step()? {
        out.set(k, v)?;
    }
    Ok(out)
}

// Unpacks a dynamic value into `n` items.
// The same for a number of items that the compiler knows, with no list of them
#[inline]
pub fn unpacked<const N: usize>(v: &V) -> R<[V; N]> {
    if let V::Tuple(t) = v {
        if t.len() == N {
            if let Some(items) = t.first_chunk::<N>() {
                return Ok(items.clone());
            }
        }
    }
    match unpack(v, N)?.try_into() {
        Ok(items) => Ok(items),
        Err(_) => Err(value_error("the number of values to unpack changed")),
    }
}

// The same for a value that nothing else needs
#[inline]
pub fn into_two(v: V) -> R<[V; 2]> {
    match v {
        V::Tuple(t) => match t.into_two() {
            Ok(items) => Ok(items),
            Err(t) => unpacked::<2>(&V::Tuple(t)),
        },
        v => unpacked::<2>(&v),
    }
}

#[inline]
pub fn into_three(v: V) -> R<[V; 3]> {
    match v {
        V::Tuple(t) => match t.into_three() {
            Ok(items) => Ok(items),
            Err(t) => unpacked::<3>(&V::Tuple(t)),
        },
        v => unpacked::<3>(&v),
    }
}

pub fn unpack(v: &V, n: usize) -> R<Vec<V>> {
    let items = match v {
        V::Tuple(t) => t.to_vec(),
        V::List(l) => l.0.borrow().clone(),
        _ => {
            let mut it = match each(v) {
                Ok(it) => it,
                Err(e) => return Err(if e.is(k::TYPE_ERROR) {
                    type_error(&format!("cannot unpack non-iterable {} object", type_name(v)))
                } else {
                    e
                }),
            };
            let mut out = Vec::new();
            while let Some(x) = it.step()? {
                out.push(x);
                if out.len() > n {
                    return Err(value_error(&format!("too many values to unpack (expected {})", n)));
                }
            }
            out
        }
    };
    if items.len() > n {
        return Err(value_error(&format!("too many values to unpack (expected {}, got {})", n, items.len())));
    }
    if items.len() < n {
        return Err(value_error(&format!("not enough values to unpack (expected {}, got {})", n, items.len())));
    }
    Ok(items)
}

// `a, *b, c = items`: the items before the star, those that it takes as a list, and those after
pub fn unpack_star<T: Value>(items: Vec<T>, before: usize, after: usize) -> R<(Vec<T>, List<T>, Vec<T>)> {
    if items.len() < before + after {
        return Err(value_error(&format!(
            "not enough values to unpack (expected at least {}, got {})", before + after, items.len())));
    }
    let end = items.len() - after;
    Ok((items[..before].to_vec(), List::of(items[before..end].to_vec()), items[end..].to_vec()))
}

// A list with what a function makes of each item
pub fn list_by<T: Value, U: Value>(items: List<T>, f: impl Fn(T) -> R<U>) -> R<List<U>> {
    let mut out = Vec::with_capacity(items.len() as usize);
    for x in items.items() {
        out.push(f(x)?);
    }
    Ok(List::of(out))
}

// map(), filter(), zip() and enumerate() of dynamic values

pub struct Mapped {
    f: V,
    items: Vec<Each>,
}

impl Steps for Mapped {
    type Item = V;
    fn class_id() -> u32 {
        k::MAP
    }
    fn step(&mut self) -> R<Option<V>> {
        if self.items.len() == 1 {
            return match self.items[0].step()? {
                Some(x) => Ok(Some(call(&self.f, &[x], &[])?)),
                None => Ok(None),
            };
        }
        let mut args = Vec::with_capacity(self.items.len());
        for it in self.items.iter_mut() {
            match it.step()? {
                Some(x) => args.push(x),
                None => return Ok(None),
            }
        }
        Ok(Some(call(&self.f, &args, &[])?))
    }
    fn remake(&self) -> R<Option<V>> {
        let items: R<Vec<Option<V>>> = self.items.iter().map(|it| it.again()).collect();
        remade(k::MAP, vec![self.f.clone()], items?, Vec::new())
    }
}

pub fn map(f: &V, items: Vec<Each>) -> Iter<V> {
    Iter::new(Mapped { f: f.clone(), items })
}

pub struct Filtered {
    f: V,
    items: Each,
}

impl Steps for Filtered {
    type Item = V;
    fn class_id() -> u32 {
        k::FILTER
    }
    fn step(&mut self) -> R<Option<V>> {
        while let Some(x) = self.items.step()? {
            let keep = match &self.f {
                V::None => truth(&x)?,
                f => truth(&call(f, &[x.clone()], &[])?)?,
            };
            if keep {
                return Ok(Some(x));
            }
        }
        Ok(None)
    }
    fn remake(&self) -> R<Option<V>> {
        remade(k::FILTER, vec![self.f.clone()], vec![self.items.again()?], Vec::new())
    }
}

pub fn filter(f: &V, items: Each) -> Iter<V> {
    Iter::new(Filtered { f: f.clone(), items })
}

pub struct ZipAll {
    items: Vec<Each>,
    strict: bool,
}

impl Steps for ZipAll {
    type Item = V;
    fn class_id() -> u32 {
        k::ZIP
    }
    fn step(&mut self) -> R<Option<V>> {
        if self.items.is_empty() {
            return Ok(None);
        }
        let mut out = Vec::with_capacity(self.items.len());
        let mut ended = 0;
        let count = self.items.len();
        for it in self.items.iter_mut() {
            match it.step()? {
                Some(x) => out.push(x),
                None => {
                    ended += 1;
                    if !self.strict {
                        return Ok(None);
                    }
                }
            }
        }
        if ended == count {
            return Ok(None);
        }
        if ended > 0 {
            return Err(value_error("zip() arguments have different lengths"));
        }
        Ok(Some(tuple(out)))
    }
    fn remake(&self) -> R<Option<V>> {
        let items: R<Vec<Option<V>>> = self.items.iter().map(|it| it.again()).collect();
        remade(k::ZIP, Vec::new(), items?, Vec::new())
    }
}

pub fn zip_all(items: Vec<Each>, strict: bool) -> Iter<V> {
    Iter::new(ZipAll { items, strict })
}

pub struct Numbered(Enumerate<Each>);

impl Steps for Numbered {
    type Item = V;
    fn class_id() -> u32 {
        k::ENUMERATE
    }
    fn step(&mut self) -> R<Option<V>> {
        match self.0.step()? {
            Some((i, x)) => Ok(Some(pair(V::Int(i), x))),
            None => Ok(None),
        }
    }
    fn remake(&self) -> R<Option<V>> {
        self.0.remake()
    }
}

// enumerate() from a number that may need more than 64 bits
pub struct Counted {
    pub items: Each,
    pub at: V,
}

impl Steps for Counted {
    type Item = V;
    fn class_id() -> u32 {
        k::ENUMERATE
    }
    fn step(&mut self) -> R<Option<V>> {
        let x = match self.items.step()? {
            Some(x) => x,
            None => return Ok(None),
        };
        let next = add_v(&self.at, &V::Int(1))?;
        let i = std::mem::replace(&mut self.at, next);
        Ok(Some(pair(i, x)))
    }
    fn remake(&self) -> R<Option<V>> {
        remade(k::ENUMERATE, Vec::new(), vec![self.items.again()?], vec![self.at.clone()])
    }
}

pub fn enumerate_v(items: Each, from: i64) -> Iter<V> {
    Iter::new(Numbered(enumerate(items, from)))
}

pub fn reversed(v: &V) -> R<V> {
    Ok(V::Iter(match v {
        V::List(l) => Iter::new(l.iter_back()),
        V::Range(r) => Iter::new(Each::Range(r.iter_back())),
        V::Dict(d) => Iter::new(d.iter_back()),
        V::Deque(d) => Iter::new(Deque::iter(d, true)),
        V::Inst(_) | V::Obj(_) if has_special(v, n::__reversed__) => {
            return match call_special(v, n::__reversed__, &[])? {
                Some(out) => Ok(out),
                None => Err(type_error("no __reversed__")),
            };
        }
        V::Set(_) | V::Frozen(_) | V::Iter(_) => {
            return Err(type_error(&format!("'{}' object is not reversible", type_name(v))));
        }
        V::Inst(_) | V::Obj(_) if matches!(payload(v), Some(V::None) | None) => {
            let len = length(v)?;
            let mut out = Vec::new();
            let mut i = len;
            while i > 0 {
                i -= 1;
                out.push(getitem(v, &V::Int(i))?);
            }
            Iter::new(List::of(out).iter())
        }
        _ => {
            let mut items = collect(v)?;
            items.reverse();
            Iter::new(List::of(items).iter())
        }
    }))
}
