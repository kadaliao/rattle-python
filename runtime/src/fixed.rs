// Tuples of any length whose items all have the same type, and frozen sets. The compiler uses them where it
// knows that type; dynamic values have V::Tuple and V::Frozen.

use crate::*;
use std::cell::Cell;
use std::ops::Deref;
use std::rc::Rc;

// The items of a tuple. A few lie right beside the counts, so that a small tuple needs only one piece of memory.
pub struct Packed<T>(Rc<Held<T>>);

struct Held<T> {
    items: Few<T>,
    // The hash, or -1 before it is known
    hash: Cell<i64>,
}

enum Few<T> {
    One([T; 1]),
    Two([T; 2]),
    Three([T; 3]),
    More(Vec<T>),
}

impl<T> Clone for Packed<T> {
    #[inline]
    fn clone(&self) -> Packed<T> {
        Packed(self.0.clone())
    }
}

impl<T> Deref for Packed<T> {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        match &self.0.items {
            Few::One(items) => items,
            Few::Two(items) => items,
            Few::Three(items) => items,
            Few::More(items) => items,
        }
    }
}

impl<T> Packed<T> {
    #[inline]
    fn new(items: Few<T>) -> Packed<T> {
        Packed(Rc::new(Held { items, hash: Cell::new(-1) }))
    }

    #[inline]
    pub fn one(items: [T; 1]) -> Packed<T> {
        Packed::new(Few::One(items))
    }

    #[inline]
    pub fn two(items: [T; 2]) -> Packed<T> {
        Packed::new(Few::Two(items))
    }

    #[inline]
    pub fn three(items: [T; 3]) -> Packed<T> {
        Packed::new(Few::Three(items))
    }

    pub fn of(mut items: Vec<T>) -> Packed<T> {
        Packed::new(match items.len() {
            1 => match items.pop() {
                Some(a) => Few::One([a]),
                None => Few::More(items),
            },
            2 => match (items.pop(), items.pop()) {
                (Some(b), Some(a)) => Few::Two([a, b]),
                _ => Few::More(items),
            },
            3 => match (items.pop(), items.pop(), items.pop()) {
                (Some(c), Some(b), Some(a)) => Few::Three([a, b, c]),
                _ => Few::More(items),
            },
            _ => Few::More(items),
        })
    }

    #[inline]
    pub fn same(&self, other: &Packed<T>) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }

    #[inline]
    pub fn hash(&self) -> &Cell<i64> {
        &self.0.hash
    }

    // Whether their hashes tell that they aren't equal
    #[inline]
    pub fn differs(&self, other: &Packed<T>) -> bool {
        let (a, b) = (self.0.hash.get(), other.0.hash.get());
        a != b && a != -1 && b != -1
    }
}

impl<T: Clone> Packed<T> {
    // The items of a tuple of two, which nothing copies if nothing else has the tuple. Another tuple comes back.
    #[inline]
    pub fn into_two(self) -> Result<[T; 2], Packed<T>> {
        if !matches!(&self.0.items, Few::Two(_)) {
            return Err(self);
        }
        match Rc::try_unwrap(self.0) {
            Ok(held) => match held.items {
                Few::Two(items) => Ok(items),
                items => Err(Packed::new(items)),
            },
            Err(shared) => match &shared.items {
                Few::Two(items) => Ok(items.clone()),
                _ => Err(Packed(shared)),
            },
        }
    }

    #[inline]
    pub fn into_three(self) -> Result<[T; 3], Packed<T>> {
        if !matches!(&self.0.items, Few::Three(_)) {
            return Err(self);
        }
        match Rc::try_unwrap(self.0) {
            Ok(held) => match held.items {
                Few::Three(items) => Ok(items),
                items => Err(Packed::new(items)),
            },
            Err(shared) => match &shared.items {
                Few::Three(items) => Ok(items.clone()),
                _ => Err(Packed(shared)),
            },
        }
    }
}

pub struct Row<T>(pub Packed<T>);

impl<T> Clone for Row<T> {
    #[inline]
    fn clone(&self) -> Row<T> {
        Row(self.0.clone())
    }
}

impl<T: Value> Row<T> {
    pub fn same(&self, other: &Row<T>) -> bool {
        self.0.same(&other.0)
    }

    pub fn of(items: Vec<T>) -> Row<T> {
        Row(Packed::of(items))
    }

    #[inline]
    pub fn len(&self) -> i64 {
        self.0.len() as i64
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[inline(always)]
    pub fn get(&self, i: i64) -> R<T> {
        match self.0.get(place(i, self.0.len())) {
            Some(v) => Ok(v.clone()),
            None => Err(index_error("tuple index out of range")),
        }
    }

    pub fn iter(&self) -> Cells<T> {
        Cells { row: self.clone(), at: 0 }
    }

    pub fn items(&self) -> Vec<T> {
        self.0.to_vec()
    }

    pub fn contains(&self, v: &T) -> R<bool> {
        for x in self.0.iter() {
            if x.equal(v)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn has_v(&self, v: &V) -> R<bool> {
        for x in self.0.iter() {
            if eq(&x.to_v(), v)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn count(&self, v: &T) -> R<i64> {
        let mut n = 0;
        for x in self.0.iter() {
            if x.equal(v)? {
                n += 1;
            }
        }
        Ok(n)
    }

    pub fn index(&self, v: &T) -> R<i64> {
        let mut i = 0;
        for x in self.0.iter() {
            if x.equal(v)? {
                return Ok(i);
            }
            i += 1;
        }
        Err(value_error("tuple.index(x): x not in tuple"))
    }

    pub fn add(&self, other: &Row<T>) -> Row<T> {
        let mut out = Vec::with_capacity(self.0.len() + other.0.len());
        out.extend_from_slice(&self.0);
        out.extend_from_slice(&other.0);
        Row::of(out)
    }

    pub fn repeat(&self, n: i64) -> Row<T> {
        let mut out = Vec::new();
        for _ in 0..n {
            out.extend_from_slice(&self.0);
        }
        Row::of(out)
    }

    pub fn slice(&self, from: Option<i64>, to: Option<i64>, step: i64) -> R<Row<T>> {
        let (mut i, count) = slice_span(self.0.len(), from, to, step)?;
        let mut out = Vec::with_capacity(count as usize);
        for _ in 0..count {
            out.push(self.0[i as usize].clone());
            i = i.saturating_add(step);
        }
        Ok(Row::of(out))
    }

    // `a, b = row`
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

impl<T: Value> Value for Row<T> {
    fn to_v(&self) -> V {
        V::Tuple(Packed::of(self.0.iter().map(|x| x.to_v()).collect()))
    }
    fn from_v(v: &V) -> R<Row<T>> {
        match v {
            V::Tuple(items) => {
                let mut out = Vec::with_capacity(items.len());
                for x in items.iter() {
                    out.push(T::from_v(x)?);
                }
                Ok(Row::of(out))
            }
            _ => Err(raise(k::SYSTEM_ERROR, "the compiled program expected a tuple")),
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        out.push('(');
        write_items(&self.0, out)?;
        out.push_str(if self.0.len() == 1 { ",)" } else { ")" });
        Ok(())
    }
    fn equal(&self, other: &Row<T>) -> R<bool> {
        if self.0.len() != other.0.len() {
            return Ok(false);
        }
        for (x, y) in self.0.iter().zip(other.0.iter()) {
            if !x.equal(y)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
    fn less(&self, other: &Row<T>) -> R<bool> {
        for (x, y) in self.0.iter().zip(other.0.iter()) {
            if !x.equal(y)? {
                return x.less(y);
            }
        }
        Ok(self.0.len() < other.0.len())
    }
    fn hash(&self) -> R<i64> {
        let mut h = TupleHash::new();
        for x in self.0.iter() {
            h.add(x.hash()?);
        }
        Ok(h.end())
    }
    fn truth(&self) -> R<bool> {
        Ok(!self.0.is_empty())
    }
    fn is_plain() -> bool {
        T::is_plain()
    }
    fn runs(&self) -> bool {
        !T::is_plain() && self.0.iter().any(|x| x.runs())
    }
    fn equal_at_once(&self, other: &Row<T>) -> Option<bool> {
        equal_items_at_once(&self.0, &other.0)
    }
    fn is(&self, other: &Row<T>) -> bool {
        self.0.len() == other.0.len() && self.0.iter().zip(other.0.iter()).all(|(x, y)| x.is(y))
    }
}

#[derive(Clone)]
pub struct Cells<T> {
    row: Row<T>,
    at: usize,
}

impl<T: Value> Steps for Cells<T> {
    type Item = T;
    #[inline]
    fn step(&mut self) -> R<Option<T>> {
        match self.row.0.get(self.at) {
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

pub fn to_row<T: Value, I: Steps<Item = T>>(items: I) -> R<Row<T>> {
    Ok(Row::of(gather(items)?))
}

// Nothing changes the set in it.
pub struct Frozen<T>(pub Set<T>);

impl<T> Clone for Frozen<T> {
    #[inline]
    fn clone(&self) -> Frozen<T> {
        Frozen(self.0.clone())
    }
}

impl<T: Value> Frozen<T> {
    pub fn same(&self, other: &Frozen<T>) -> bool {
        self.0.same(&other.0)
    }

    #[inline]
    pub fn len(&self) -> i64 {
        self.0.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn iter(&self) -> Members<T> {
        self.0.iter()
    }

    #[inline]
    pub fn contains(&self, v: &T) -> R<bool> {
        self.0.contains(v)
    }

    pub fn has_v(&self, v: &V) -> R<bool> {
        self.0.has_v(v)
    }
}

impl<T: Value> Value for Frozen<T> {
    fn to_v(&self) -> V {
        match self.0.mapped(&|x| Ok(x.to_v())) {
            Ok(set) => V::Frozen(set),
            Err(_) => V::Frozen(Set::new()),
        }
    }
    fn from_v(v: &V) -> R<Frozen<T>> {
        match v {
            V::Frozen(set) => {
                Ok(Frozen(set.mapped(&|x| T::from_v(x))?))
            }
            _ => Err(raise(k::SYSTEM_ERROR, "the compiled program expected a frozenset")),
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        if self.0.is_empty() {
            out.push_str("frozenset()");
            return Ok(());
        }
        out.push_str("frozenset({");
        write_items(&self.0.items(), out)?;
        out.push_str("})");
        Ok(())
    }
    fn equal(&self, other: &Frozen<T>) -> R<bool> {
        self.0.equal(&other.0)
    }
    fn less(&self, other: &Frozen<T>) -> R<bool> {
        self.0.less(&other.0)
    }
    fn hash(&self) -> R<i64> {
        self.0.frozen_hash()
    }
    fn truth(&self) -> R<bool> {
        Ok(!self.0.is_empty())
    }
}

// Whether a set has none of the items, or all of them
pub fn has_none<T: Value, I: Steps<Item = T>>(set: &Set<T>, items: I) -> R<bool> {
    let mut items = items;
    while let Some(x) = items.step()? {
        if set.contains(&x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn has_all<T: Value, I: Steps<Item = T>>(set: &Set<T>, items: I) -> R<bool> {
    let mut items = items;
    while let Some(x) = items.step()? {
        if !set.contains(&x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn to_frozen<T: Value, I: Steps<Item = T>>(items: I) -> R<Frozen<T>> {
    Ok(Frozen(to_set(items)?))
}
