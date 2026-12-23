// Lists.

use crate::*;
use std::cell::RefCell;
use std::rc::Rc;

pub struct List<T>(pub Rc<RefCell<Vec<T>>>);

impl<T> Clone for List<T> {
    #[inline]
    fn clone(&self) -> List<T> {
        List(self.0.clone())
    }
}

#[cold]
#[inline(never)]
pub fn index_error(message: &str) -> Exc {
    raise(k::INDEX_ERROR, message)
}

impl<T: Value> List<T> {
    #[inline]
    pub fn of(items: Vec<T>) -> List<T> {
        List(Rc::new(RefCell::new(items)))
    }

    pub fn new() -> List<T> {
        List::of(Vec::new())
    }

    pub fn items(&self) -> Vec<T> {
        self.0.borrow().clone()
    }

    // The items of a list that nothing else needs
    pub fn into_items(self) -> Vec<T> {
        match Rc::try_unwrap(self.0) {
            Ok(items) => items.into_inner(),
            Err(list) => list.borrow().clone(),
        }
    }

    // [item] * n
    pub fn filled(item: T, n: i64) -> List<T> {
        let mut items = Vec::new();
        if n > 0 {
            items.resize(n as usize, item);
        }
        List::of(items)
    }

    pub fn address(&self) -> usize {
        address(&*self.0)
    }

    pub fn same(&self, other: &List<T>) -> bool {
        self.address() == other.address()
    }

    #[inline(always)]
    pub fn len(&self) -> i64 {
        self.0.borrow().len() as i64
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().is_empty()
    }

    // The item at a place, or None beyond the end
    #[inline(always)]
    pub fn at(&self, i: usize) -> Option<T> {
        match self.0.borrow().get(i) {
            Some(v) => Some(v.clone()),
            None => None,
        }
    }

    #[inline(always)]
    pub fn get(&self, i: i64) -> R<T> {
        let items = self.0.borrow();
        match items.get(place(i, items.len())) {
            Some(v) => Ok(v.clone()),
            None => Err(out_of_range()),
        }
    }

    #[inline(always)]
    pub fn set(&self, i: i64, v: T) -> R<()> {
        let mut items = self.0.borrow_mut();
        let i = place(i, items.len());
        match items.get_mut(i) {
            Some(slot) => {
                let old = std::mem::replace(slot, v);
                drop(items);
                drop(old);
                Ok(())
            }
            None => Err(out_of_range_to_set()),
        }
    }

    #[inline(always)]
    pub fn append(&self, v: T) {
        self.0.borrow_mut().push(v);
    }

    #[inline]
    pub fn pop(&self) -> R<T> {
        match self.0.borrow_mut().pop() {
            Some(v) => Ok(v),
            None => Err(index_error("pop from empty list")),
        }
    }

    pub fn pop_at(&self, i: i64) -> R<T> {
        let mut items = self.0.borrow_mut();
        if items.is_empty() {
            return Err(index_error("pop from empty list"));
        }
        let i = place(i, items.len());
        if i >= items.len() {
            return Err(index_error("pop index out of range"));
        }
        Ok(items.remove(i))
    }

    pub fn delete(&self, i: i64) -> R<()> {
        let mut items = self.0.borrow_mut();
        let i = place(i, items.len());
        if i >= items.len() {
            return Err(out_of_range_to_set());
        }
        let gone = items.remove(i);
        drop(items);
        drop(gone);
        Ok(())
    }

    pub fn insert(&self, i: i64, v: T) {
        let mut items = self.0.borrow_mut();
        let i = clamp(Some(i), 0, items.len() as i64);
        items.insert(i as usize, v);
    }

    pub fn extend(&self, other: &List<T>) {
        if self.same(other) {
            let more = other.0.borrow().clone();
            self.0.borrow_mut().extend(more);
            return;
        }
        self.0.borrow_mut().extend_from_slice(&other.0.borrow());
    }

    pub fn copy(&self) -> List<T> {
        List::of(self.0.borrow().clone())
    }

    // The same where the first list, or both, are values that nothing else may have
    pub fn plus(self, other: &List<T>) -> List<T> {
        if Rc::ptr_eq(&self.0, &other.0) {
            return self.add(other);
        }
        let mut out = self.into_items();
        out.extend_from_slice(&other.0.borrow());
        List::of(out)
    }

    pub fn join(self, other: List<T>) -> List<T> {
        if Rc::ptr_eq(&self.0, &other.0) {
            return self.add(&other);
        }
        let mut out = self.into_items();
        out.append(&mut other.into_items());
        List::of(out)
    }

    pub fn add(&self, other: &List<T>) -> List<T> {
        let (a, b) = (self.0.borrow(), other.0.borrow());
        let mut items = Vec::with_capacity(a.len() + b.len());
        items.extend_from_slice(&a);
        items.extend_from_slice(&b);
        List::of(items)
    }

    pub fn repeat(&self, n: i64) -> List<T> {
        let items = self.0.borrow();
        if items.len() == 1 {
            return List::filled(items[0].clone(), n);
        }
        let mut out = Vec::new();
        let mut i = 0;
        while i < n {
            out.extend_from_slice(&items);
            i += 1;
        }
        List::of(out)
    }

    pub fn slice(&self, from: Option<i64>, to: Option<i64>, step: i64) -> R<List<T>> {
        let items = self.0.borrow();
        if step == 1 {
            let len = items.len() as i64;
            let a = clamp(from, 0, len);
            let b = clamp(to, len, len);
            return Ok(List::of(if a < b { items[a as usize..b as usize].to_vec() } else { Vec::new() }));
        }
        let (mut i, count) = slice_span(items.len(), from, to, step)?;
        let mut out = Vec::with_capacity(count as usize);
        if step == -1 && count > 0 {
            for x in items[(i - count + 1) as usize..=i as usize].iter().rev() {
                out.push(x.clone());
            }
            return Ok(List::of(out));
        }
        for _ in 0..count {
            out.push(items[i as usize].clone());
            i = i.saturating_add(step);
        }
        Ok(List::of(out))
    }

    // `items[from:to:step] = more`
    pub fn set_slice(&self, from: Option<i64>, to: Option<i64>, step: i64, more: Vec<T>) -> R<()> {
        let mut items = self.0.borrow_mut();
        if step == 1 {
            let len = items.len() as i64;
            let a = clamp(from, 0, len);
            let b = clamp(to, len, len);
            let b = if b < a { a } else { b };
            if (b - a) as usize == more.len() {
                // The old items go when the list may be used again.
                let mut more = more;
                for (x, y) in items[a as usize..b as usize].iter_mut().zip(more.iter_mut()) {
                    std::mem::swap(x, y);
                }
                drop(items);
                return Ok(());
            }
            let tail = items.split_off(b as usize);
            let gone = items.split_off(a as usize);
            items.extend(more);
            items.extend(tail);
            drop(items);
            drop(gone);
            return Ok(());
        }
        let places = slice_places(items.len(), from, to, step)?;
        if places.len() != more.len() {
            return Err(value_error(&format!(
                "attempt to assign sequence of size {} to extended slice of size {}", more.len(), places.len())));
        }
        let mut more = more;
        for (i, v) in places.iter().zip(more.iter_mut()) {
            std::mem::swap(&mut items[*i], v);
        }
        drop(items);
        Ok(())
    }

    pub fn delete_slice(&self, from: Option<i64>, to: Option<i64>, step: i64) -> R<()> {
        if step == 1 {
            return self.set_slice(from, to, 1, Vec::new());
        }
        let mut items = self.0.borrow_mut();
        let mut places = slice_places(items.len(), from, to, step)?;
        places.sort_unstable();
        let mut out = Vec::new();
        let mut next = 0;
        let mut i = 0;
        while i < items.len() {
            if next < places.len() && places[next] == i {
                next += 1;
            } else {
                out.push(items[i].clone());
            }
            i += 1;
        }
        let gone = std::mem::replace(&mut *items, out);
        drop(items);
        drop(gone);
        Ok(())
    }

    // The place of an item from `from` on. Comparing may run the program's code, which may change the list.
    fn find(&self, v: &T, from: usize) -> R<Option<usize>> {
        if T::is_plain() {
            let items = self.0.borrow();
            let mut i = from;
            while i < items.len() {
                if items[i].equal(v)? {
                    return Ok(Some(i));
                }
                i += 1;
            }
            return Ok(None);
        }
        let mut i = from;
        while let Some(x) = self.at(i) {
            if x.equal(v)? {
                return Ok(Some(i));
            }
            i += 1;
        }
        Ok(None)
    }

    pub fn contains(&self, v: &T) -> R<bool> {
        Ok(self.find(v, 0)?.is_some())
    }

    pub fn index(&self, v: &T, from: Option<i64>, to: Option<i64>) -> R<i64> {
        let len = self.len();
        let end = clamp(to, len, len);
        match self.find(v, clamp(from, 0, len) as usize)? {
            Some(i) if (i as i64) < end => Ok(i as i64),
            _ => Err(value_error(&format!("{} is not in list", repr(v)?.as_str()))),
        }
    }

    pub fn count(&self, v: &T) -> R<i64> {
        let mut n = 0;
        let mut at = 0;
        while let Some(i) = self.find(v, at)? {
            n += 1;
            at = i + 1;
        }
        Ok(n)
    }

    pub fn remove(&self, v: &T) -> R<()> {
        match self.find(v, 0)? {
            Some(i) => {
                // Comparing may have made the list shorter.
                if i < self.len() as usize {
                    let gone = self.0.borrow_mut().remove(i);
                    drop(gone);
                }
                Ok(())
            }
            None => Err(value_error("list.remove(x): x not in list")),
        }
    }

    pub fn reverse(&self) {
        self.0.borrow_mut().reverse();
    }

    pub fn clear(&self) {
        let gone = self.0.replace(Vec::new());
        drop(gone);
    }

    // The list is empty while its items are sorted. What a comparison put there is lost.
    fn sorted_to(&self, items: Vec<T>) -> R<()> {
        let during = self.0.replace(items);
        if during.capacity() > 0 {
            return Err(value_error("list modified during sort"));
        }
        Ok(())
    }

    pub fn sort(&self, reverse: bool) -> R<()> {
        let items = self.0.replace(Vec::new());
        if T::is_plain() {
            self.0.replace(T::sort(items, reverse)?);
            return Ok(());
        }
        let keep = items.clone();
        match T::sort(items, reverse) {
            Ok(out) => self.sorted_to(out),
            Err(e) => {
                self.0.replace(keep);
                Err(e)
            }
        }
    }

    pub fn sort_by<K: Value, F: Fn(&T) -> R<K>>(&self, key: F, reverse: bool) -> R<()> {
        let items = self.0.replace(Vec::new());
        match sort_keyed(items.clone(), key, reverse) {
            Ok(out) => self.sorted_to(out),
            Err(e) => {
                self.0.replace(items);
                Err(e)
            }
        }
    }

    #[inline]
    pub fn iter(&self) -> Items<T> {
        Items { list: self.clone(), at: 0 }
    }

    pub fn iter_back(&self) -> Back<T> {
        Back { list: self.clone(), left: self.0.borrow().len() }
    }

    // For `a, b = items`
    // Whether it has a dynamic value
    pub fn has_v(&self, v: &V) -> R<bool> {
        for x in self.items() {
            if eq(&x.to_v(), v)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn unpack(&self, n: i64) -> R<()> {
        let len = self.len();
        if len > n {
            return Err(value_error(&format!("too many values to unpack (expected {}, got {})", n, len)));
        }
        if len < n {
            return Err(value_error(&format!("not enough values to unpack (expected {}, got {})", n, len)));
        }
        Ok(())
    }
}

// An item with its key, which alone counts when sorting
#[derive(Clone)]
struct Keyed<K>(K, usize);

fn sort_keyed<T: Value, K: Value, F: Fn(&T) -> R<K>>(items: Vec<T>, key: F, reverse: bool) -> R<Vec<T>> {
    let mut pairs = Vec::with_capacity(items.len());
    let mut i = 0;
    for x in items.iter() {
        pairs.push(Keyed(key(x)?, i));
        i += 1;
    }
    let pairs = merge_keyed(pairs, reverse)?;
    let mut out = Vec::with_capacity(items.len());
    for p in pairs.iter() {
        out.push(items[p.1].clone());
    }
    Ok(out)
}

fn merge_keyed<K: Value>(pairs: Vec<Keyed<K>>, reverse: bool) -> R<Vec<Keyed<K>>> {
    let mut v = pairs;
    let len = v.len();
    let mut at = 0;
    while at < len {
        let end = if at + 8 < len { at + 8 } else { len };
        let mut i = at + 1;
        while i < end {
            let mut j = i;
            while j > at && (if reverse { v[j - 1].0.less(&v[j].0)? } else { v[j].0.less(&v[j - 1].0)? }) {
                v.swap(j - 1, j);
                j -= 1;
            }
            i += 1;
        }
        at = end;
    }
    let mut width = 8;
    while width < len {
        let mut out = Vec::with_capacity(len);
        let mut at = 0;
        while at < len {
            let mid = if at + width < len { at + width } else { len };
            let end = if mid + width < len { mid + width } else { len };
            let (mut i, mut j) = (at, mid);
            while i < mid && j < end {
                if if reverse { v[i].0.less(&v[j].0)? } else { v[j].0.less(&v[i].0)? } {
                    out.push(v[j].clone());
                    j += 1;
                } else {
                    out.push(v[i].clone());
                    i += 1;
                }
            }
            out.extend_from_slice(&v[i..mid]);
            out.extend_from_slice(&v[j..end]);
            at = end;
        }
        v = out;
        width *= 2;
    }
    Ok(v)
}

#[cold]
#[inline(never)]
fn out_of_range() -> Exc {
    index_error("list index out of range")
}

#[cold]
#[inline(never)]
fn out_of_range_to_set() -> Exc {
    index_error("list assignment index out of range")
}

// `rows[i][j]` without a new reference to the row
impl<T: Value> List<List<T>> {
    #[inline(always)]
    pub fn get2(&self, i: i64, j: i64) -> R<T> {
        let rows = self.0.borrow();
        match rows.get(place(i, rows.len())) {
            Some(row) => row.get(j),
            None => Err(out_of_range()),
        }
    }

    #[inline(always)]
    pub fn set2(&self, i: i64, j: i64, v: T) -> R<()> {
        let rows = self.0.borrow();
        match rows.get(place(i, rows.len())) {
            Some(row) => row.set(j, v),
            None => Err(out_of_range()),
        }
    }
}

thread_local! {
    // The containers that repr() is writing, of which one may hold itself
    static OPEN: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

// Whether repr() is already writing this container
pub fn enter(at: usize) -> bool {
    OPEN.with(|open| {
        let mut open = open.borrow_mut();
        if open.contains(&at) {
            return true;
        }
        open.push(at);
        false
    })
}

pub fn leave() {
    OPEN.with(|open| {
        open.borrow_mut().pop();
    });
}

pub fn write_items<T: Value>(items: &[T], out: &mut String) -> R<()> {
    let mut first = true;
    for x in items.iter() {
        if !first {
            out.push_str(", ");
        }
        first = false;
        x.repr(out)?;
    }
    Ok(())
}

impl<T: Value> Value for List<T> {
    fn to_v(&self) -> V {
        T::list_to_v(self)
    }
    fn from_v(v: &V) -> R<List<T>> {
        T::list_from_v(v)
    }
    fn repr(&self, out: &mut String) -> R<()> {
        if T::is_plain() {
            out.push('[');
            write_items(&self.0.borrow(), out)?;
            out.push(']');
            return Ok(());
        }
        if enter(self.address()) {
            out.push_str("[...]");
            return Ok(());
        }
        out.push('[');
        let items = self.0.borrow().clone();
        let done = write_items(&items, out);
        out.push(']');
        leave();
        done
    }
    fn equal(&self, other: &List<T>) -> R<bool> {
        if self.same(other) {
            return Ok(true);
        }
        if self.len() != other.len() {
            return Ok(false);
        }
        if T::is_plain() {
            return equal_items(&self.0.borrow(), &other.0.borrow());
        }
        let (a, b) = (self.0.borrow().clone(), other.0.borrow().clone());
        equal_items(&a, &b)
    }
    fn less(&self, other: &List<T>) -> R<bool> {
        if T::is_plain() {
            return less_items(&self.0.borrow(), &other.0.borrow());
        }
        let (a, b) = (self.0.borrow().clone(), other.0.borrow().clone());
        less_items(&a, &b)
    }
    fn hash(&self) -> R<i64> {
        Err(unhashable("list"))
    }
    fn truth(&self) -> R<bool> {
        Ok(!self.is_empty())
    }
}

pub fn equal_items<T: Value>(a: &[T], b: &[T]) -> R<bool> {
    if a.len() != b.len() {
        return Ok(false);
    }
    let mut i = 0;
    while i < a.len() {
        if !a[i].equal(&b[i])? {
            return Ok(false);
        }
        i += 1;
    }
    Ok(true)
}

// The same without running code of the program: None if that needs some
pub fn equal_items_at_once<T: Value>(a: &[T], b: &[T]) -> Option<bool> {
    if a.len() != b.len() {
        return Some(false);
    }
    let mut i = 0;
    while i < a.len() {
        let found = a[i].equal_at_once(&b[i]);
        if found != Some(true) {
            return found;
        }
        i += 1;
    }
    Some(true)
}

pub fn less_items<T: Value>(a: &[T], b: &[T]) -> R<bool> {
    let mut i = 0;
    while i < a.len() && i < b.len() {
        if !a[i].equal(&b[i])? {
            return a[i].less(&b[i]);
        }
        i += 1;
    }
    Ok(a.len() < b.len())
}

// A list may change while a loop goes over it, as in Python.
#[derive(Clone)]
pub struct Items<T> {
    list: List<T>,
    at: usize,
}

impl<T: Value> Steps for Items<T> {
    type Item = T;
    #[inline]
    fn step(&mut self) -> R<Option<T>> {
        let items = self.list.0.borrow();
        match items.get(self.at) {
            Some(v) => {
                self.at += 1;
                Ok(Some(v.clone()))
            }
            None => {
                // Items that come later don't start it again.
                self.at = usize::MAX;
                Ok(None)
            }
        }
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
    fn jump(&mut self, state: i64) -> R<()> {
        if self.at != usize::MAX {
            self.at = std::cmp::max(state, 0) as usize;
        }
        Ok(())
    }
    fn remake(&self) -> R<Option<V>> {
        if self.at == usize::MAX {
            return Ok(Some(tuple(vec![builtin("iter")?, tuple(vec![V::List(List::new())])])));
        }
        Ok(Some(tuple(vec![builtin("iter")?, tuple(vec![self.list.to_v()]), V::Int(self.at as i64)])))
    }
}

#[derive(Clone)]
pub struct Back<T> {
    list: List<T>,
    left: usize,
}

impl<T: Value> Steps for Back<T> {
    type Item = T;
    fn step(&mut self) -> R<Option<T>> {
        if self.left == 0 {
            return Ok(None);
        }
        self.left -= 1;
        match self.list.at(self.left) {
            Some(v) => Ok(Some(v)),
            None => {
                self.left = 0;
                Ok(None)
            }
        }
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
    fn jump(&mut self, state: i64) -> R<()> {
        let len = self.list.len();
        self.left = if state < -1 { 0 } else if state >= len { len as usize } else { (state + 1) as usize };
        Ok(())
    }
    fn remake(&self) -> R<Option<V>> {
        if self.left == 0 {
            return Ok(Some(tuple(vec![builtin("iter")?, tuple(vec![V::List(List::new())])])));
        }
        let class = V::Class(builtin_class(k::REVERSED));
        Ok(Some(tuple(vec![class, tuple(vec![self.list.to_v()]), V::Int(self.left as i64 - 1)])))
    }
}
