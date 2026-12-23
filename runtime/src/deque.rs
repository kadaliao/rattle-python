// collections.deque

use crate::*;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

pub struct Deque {
    pub items: RefCell<VecDeque<V>>,
    pub most: Option<usize>,
    // Changes whenever an item comes or goes, for those that go over it
    version: Cell<u64>,
}

fn emptied() -> Exc {
    raise(k::INDEX_ERROR, "pop from an empty deque")
}

fn out_of_range() -> Exc {
    raise(k::INDEX_ERROR, "deque index out of range")
}

impl Deque {
    pub fn new(most: Option<usize>) -> Deque {
        Deque { items: RefCell::new(VecDeque::new()), most, version: Cell::new(0) }
    }

    // deque(items, maxlen)
    pub fn make(args: &[V], kw: &[Kw]) -> R<Rc<Deque>> {
        let most = match (args.get(1), keyword(kw, "maxlen")) {
            (Some(V::None), _) | (None, None) | (None, Some(V::None)) => None,
            (Some(n), _) => Some(to_index(n)?),
            (None, Some(n)) => Some(to_index(&n)?),
        };
        let most = match most {
            Some(n) if n < 0 => return Err(value_error("maxlen must be non-negative")),
            Some(n) => Some(n as usize),
            None => None,
        };
        let out = Deque::new(most);
        let items = match args.get(0) {
            Some(v) => Some(v.clone()),
            None => keyword(kw, "iterable"),
        };
        if let Some(items) = items {
            out.extend(&items)?;
        }
        Ok(Rc::new(out))
    }

    fn changed(&self) {
        self.version.set(self.version.get().wrapping_add(1));
    }

    pub fn len(&self) -> i64 {
        self.items.borrow().len() as i64
    }

    pub fn push(&self, v: V) {
        self.changed();
        let mut gone = None;
        {
            let mut items = self.items.borrow_mut();
            items.push_back(v);
            if let Some(most) = self.most {
                if items.len() > most {
                    gone = items.pop_front();
                }
            }
        }
        drop(gone);
    }

    pub fn push_left(&self, v: V) {
        self.changed();
        let mut gone = None;
        {
            let mut items = self.items.borrow_mut();
            items.push_front(v);
            if let Some(most) = self.most {
                if items.len() > most {
                    gone = items.pop_back();
                }
            }
        }
        drop(gone);
    }

    pub fn pop(&self) -> R<V> {
        self.changed();
        let last = self.items.borrow_mut().pop_back();
        match last {
            Some(v) => Ok(v),
            None => Err(emptied()),
        }
    }

    pub fn pop_left(&self) -> R<V> {
        self.changed();
        let first = self.items.borrow_mut().pop_front();
        match first {
            Some(v) => Ok(v),
            None => Err(emptied()),
        }
    }

    pub fn extend(&self, items: &V) -> R<()> {
        if let V::Deque(other) = items {
            for x in other.list() {
                self.push(x);
            }
            return Ok(());
        }
        let mut it = each(items)?;
        while let Some(x) = it.step()? {
            self.push(x);
        }
        Ok(())
    }

    fn extend_left(&self, items: &V) -> R<()> {
        for x in collect(items)? {
            self.push_left(x);
        }
        Ok(())
    }

    pub fn list(&self) -> Vec<V> {
        self.items.borrow().iter().map(|x| x.clone()).collect()
    }

    fn of(items: Vec<V>, most: Option<usize>) -> V {
        let out = Deque::new(most);
        for x in items {
            out.push(x);
        }
        V::Deque(Rc::new(out))
    }

    fn place(&self, at: i64) -> R<usize> {
        let n = self.len();
        let i = if at < 0 { at + n } else { at };
        if i < 0 || i >= n { Err(out_of_range()) } else { Ok(i as usize) }
    }

    pub fn get(&self, at: i64) -> R<V> {
        let i = self.place(at)?;
        match self.items.borrow().get(i) {
            Some(v) => Ok(v.clone()),
            None => Err(out_of_range()),
        }
    }

    pub fn set(&self, at: i64, v: V) -> R<()> {
        let i = self.place(at)?;
        let old = match self.items.borrow_mut().get_mut(i) {
            Some(slot) => std::mem::replace(slot, v),
            None => return Err(out_of_range()),
        };
        drop(old);
        Ok(())
    }

    pub fn delete(&self, at: i64) -> R<()> {
        let i = self.place(at)?;
        self.changed();
        let old = self.items.borrow_mut().remove(i);
        drop(old);
        Ok(())
    }

    fn rotate(&self, by: i64) {
        self.changed();
        let mut items = self.items.borrow_mut();
        let n = items.len();
        if n > 1 {
            let by = by.rem_euclid(n as i64) as usize;
            items.rotate_right(by);
        }
    }

    fn find(&self, x: &V, from: i64, to: i64) -> R<Option<usize>> {
        let n = self.len();
        let from = std::cmp::max(if from < 0 { from + n } else { from }, 0);
        let to = std::cmp::min(if to < 0 { to + n } else { to }, n);
        let version = self.version.get();
        let mut i = from;
        while i < to {
            let y = match self.items.borrow().get(i as usize) {
                Some(y) => y.clone(),
                None => break,
            };
            if same(&y, x) || eq(&y, x)? {
                return Ok(Some(i as usize));
            }
            if self.version.get() != version {
                return Err(raise(k::RUNTIME_ERROR, "deque mutated during iteration"));
            }
            i += 1;
        }
        Ok(None)
    }

    pub fn contains(&self, x: &V) -> R<bool> {
        Ok(self.find(x, 0, i64::MAX)?.is_some())
    }

    pub fn iter(me: &Rc<Deque>, back: bool) -> DequeSteps {
        DequeSteps { of: me.clone(), at: 0, left: me.items.borrow().len(), version: me.version.get(), back }
    }

    pub fn repr(&self, name: &str, out: &mut String) -> R<()> {
        out.push_str(name);
        out.push('(');
        if enter(address(self)) {
            out.push_str("[...]");
            out.push(')');
            return Ok(());
        }
        let done = List::of(self.list()).repr(out);
        leave();
        done?;
        if let Some(most) = self.most {
            out.push_str(&format!(", maxlen={}", most));
        }
        out.push(')');
        Ok(())
    }

    pub fn add(&self, other: &V) -> R<V> {
        match other {
            V::Deque(d) => {
                let mut items = self.list();
                items.extend(d.list());
                Ok(Deque::of(items, self.most))
            }
            _ => Err(type_error(&format!("can only concatenate deque (not \"{}\") to deque", type_name(other)))),
        }
    }

    pub fn times(&self, n: i64) -> V {
        let once = self.list();
        let mut items = Vec::new();
        for _ in 0..n {
            for x in once.iter() {
                items.push(x.clone());
            }
        }
        Deque::of(items, self.most)
    }

    pub fn call(me: &Rc<Deque>, name: u32, args: &[V], _kw: &[Kw]) -> R<Option<V>> {
        let first = || match args.get(0) {
            Some(v) => Ok(v.clone()),
            None => Err(type_error(&format!("deque.{}() takes exactly one argument (0 given)", name_text(name).as_str()))),
        };
        Ok(Some(match name {
            n::append => {
                me.push(first()?);
                V::None
            }
            n::appendleft => {
                me.push_left(first()?);
                V::None
            }
            n::pop => me.pop()?,
            n::popleft => me.pop_left()?,
            n::extend => {
                me.extend(&first()?)?;
                V::None
            }
            n::extendleft => {
                me.extend_left(&first()?)?;
                V::None
            }
            n::clear => {
                me.changed();
                let old = me.items.replace(VecDeque::new());
                drop(old);
                V::None
            }
            n::copy | n::__copy__ => Deque::of(me.list(), me.most),
            n::count => {
                let x = first()?;
                let mut n = 0;
                for y in me.list() {
                    if same(&y, &x) || eq(&y, &x)? {
                        n += 1;
                    }
                }
                V::Int(n)
            }
            n::index => {
                if args.is_empty() {
                    return Err(type_error("index expected at least 1 argument, got 0"));
                }
                let from = match args.get(1) {
                    Some(v) => to_index(v)?,
                    None => 0,
                };
                let to = match args.get(2) {
                    Some(v) => to_index(v)?,
                    None => i64::MAX,
                };
                let x = first()?;
                match me.find(&x, from, to)? {
                    Some(i) => V::Int(i as i64),
                    None => {
                        let mut text = String::new();
                        x.repr(&mut text)?;
                        return Err(value_error(&format!("{} is not in deque", text)));
                    }
                }
            }
            n::insert => {
                if args.len() < 2 {
                    return Err(type_error(&format!("insert expected 2 arguments, got {}", args.len())));
                }
                let n = me.len();
                if let Some(most) = me.most {
                    if n as usize >= most {
                        return Err(raise(k::INDEX_ERROR, "deque already at its maximum size"));
                    }
                }
                let at = to_index(&first()?)?;
                let at = std::cmp::min(std::cmp::max(if at < 0 { at + n } else { at }, 0), n);
                let x = match args.get(1) {
                    Some(x) => x.clone(),
                    None => return Err(type_error("insert expected 2 arguments, got 1")),
                };
                me.changed();
                me.items.borrow_mut().insert(at as usize, x);
                V::None
            }
            n::remove => match me.find(&first()?, 0, i64::MAX)? {
                Some(i) => {
                    me.delete(i as i64)?;
                    V::None
                }
                None => {
                    let mut text = String::new();
                    first()?.repr(&mut text)?;
                    return Err(value_error(&format!("{} is not in deque", text)));
                }
            },
            n::reverse => {
                let mut items = me.list();
                items.reverse();
                let old = me.items.replace(items.into_iter().collect());
                drop(old);
                V::None
            }
            n::rotate => {
                me.rotate(match args.get(0) {
                    Some(v) => to_index(v)?,
                    None => 1,
                });
                V::None
            }
            _ => return Ok(None),
        }))
    }
}

#[derive(Clone)]
pub struct DequeSteps {
    of: Rc<Deque>,
    at: usize,
    left: usize,
    version: u64,
    back: bool,
}

impl Steps for DequeSteps {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        if self.left == 0 {
            return Ok(None);
        }
        if self.of.version.get() != self.version {
            self.left = 0;
            return Err(raise(k::RUNTIME_ERROR, "deque mutated during iteration"));
        }
        self.left -= 1;
        let i = if self.back { self.left } else { self.at };
        self.at += 1;
        Ok(self.of.items.borrow().get(i).cloned())
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
    fn left(&self) -> R<Option<i64>> {
        Ok(Some(if self.of.version.get() == self.version { self.left as i64 } else { 0 }))
    }
}
