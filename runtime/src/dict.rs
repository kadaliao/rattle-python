// Dictionaries and sets.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// `entries` has the pairs in the order they came in, and `slots` finds them by hash: 0 is a free
// slot, 1 one whose pair is gone, and n + 2 the entry n. A dict of a few pairs has no slots.
pub struct Table<K, W> {
    slots: Vec<u32>,
    entries: Vec<Entry<K, W>>,
    len: usize,
    more: Option<Rc<More<W>>>,
}

// What makes a dict an OrderedDict or a defaultdict
pub struct More<W> {
    make: Option<Box<dyn Fn() -> R<W>>>,
    // The default_factory, or NotImplemented for an OrderedDict
    factory: V,
    // The attributes that the program gave to an OrderedDict
    attrs: RefCell<Option<Dict<V, V>>>,
}

const FEW: usize = 8;

struct Entry<K, W> {
    hash: u64,
    pair: Option<(K, W)>,
}

pub struct Dict<K, W>(Rc<RefCell<Table<K, W>>>);

impl<K, W> Clone for Dict<K, W> {
    #[inline]
    fn clone(&self) -> Dict<K, W> {
        Dict(self.0.clone())
    }
}

impl<K: Value, W: Value> Table<K, W> {
    fn new() -> Table<K, W> {
        Table { slots: Vec::new(), entries: Vec::new(), len: 0, more: None }
    }

    // The slot, if there are any, and the entry of a key. If the table is one that the program can see, it gives
    // (ASK, 0) where two keys have to be compared with code of the program, which may change the table.
    #[inline]
    fn find(&self, key: &K, hash: u64, seen: bool) -> R<Option<(usize, usize)>> {
        let n = self.slots.len();
        if n == 0 {
            let mut i = 0;
            for entry in self.entries.iter() {
                if entry.hash == hash {
                    if let Some((k, _)) = &entry.pair {
                        let equal = if seen && !K::is_plain() { k.equal_at_once(key) } else { Some(k.equal(key)?) };
                        match equal {
                            Some(true) => return Ok(Some((0, i))),
                            Some(false) => {}
                            None => return Ok(Some(if k.is(key) { (0, i) } else { (ASK, 0) })),
                        }
                    }
                }
                i += 1;
            }
            return Ok(None);
        }
        let mut at = hash as usize & (n - 1);
        loop {
            let slot = self.slots[at] as usize;
            if slot == 0 {
                return Ok(None);
            }
            if slot > 1 {
                let entry = &self.entries[slot - 2];
                if entry.hash == hash {
                    if let Some((k, _)) = &entry.pair {
                        let equal = if seen && !K::is_plain() { k.equal_at_once(key) } else { Some(k.equal(key)?) };
                        match equal {
                            Some(true) => return Ok(Some((at, slot - 2))),
                            Some(false) => {}
                            None => return Ok(Some(if k.is(key) { (at, slot - 2) } else { (ASK, 0) })),
                        }
                    }
                }
            }
            at = (at + 1) & (n - 1);
        }
    }

    // Whether an entry still has a key
    fn holds(&self, at: usize, i: usize, key: &K) -> bool {
        if i >= self.entries.len() || !self.slots.is_empty() && (at >= self.slots.len() || self.slots[at] as usize != i + 2) {
            return false;
        }
        match &self.entries[i].pair {
            Some((k, _)) => k.is(key),
            None => false,
        }
    }

    // The keys with a hash, and where they are
    fn near(&self, hash: u64) -> Vec<(usize, usize, K)> {
        let mut out = Vec::new();
        let n = self.slots.len();
        if n == 0 {
            for (i, entry) in self.entries.iter().enumerate() {
                if let (true, Some((k, _))) = (entry.hash == hash, &entry.pair) {
                    out.push((0, i, k.clone()));
                }
            }
            return out;
        }
        let mut at = hash as usize & (n - 1);
        loop {
            let slot = self.slots[at] as usize;
            if slot == 0 {
                return out;
            }
            if slot > 1 {
                let entry = &self.entries[slot - 2];
                if let (true, Some((k, _))) = (entry.hash == hash, &entry.pair) {
                    out.push((at, slot - 2, k.clone()));
                }
            }
            at = (at + 1) & (n - 1);
        }
    }

    // Makes room for one more entry, and drops the ones that are gone.
    #[inline]
    fn grow(&mut self) {
        let count = self.entries.len();
        if count >= FEW && (count + 1) * 2 > self.slots.len() {
            self.rebuild();
        }
    }

    #[inline(never)]
    fn rebuild(&mut self) {
        if self.len < self.entries.len() {
            let mut entries = Vec::with_capacity(self.len + 1);
            let old = std::mem::replace(&mut self.entries, Vec::new());
            for entry in old {
                if entry.pair.is_some() {
                    entries.push(entry);
                }
            }
            self.entries = entries;
        }
        let mut slots: Vec<u32> = Vec::new();
        if self.len < FEW {
            self.slots = slots;
            return;
        }
        let mut n = 32;
        while n < (self.len + 1) * 4 {
            n *= 2;
        }
        slots.resize(n, 0);
        let mut i = 0;
        while i < self.entries.len() {
            let mut at = self.entries[i].hash as usize & (n - 1);
            while slots[at] != 0 {
                at = (at + 1) & (n - 1);
            }
            slots[at] = i as u32 + 2;
            i += 1;
        }
        self.slots = slots;
    }

    // Adds a key that isn't there.
    #[inline]
    fn add(&mut self, key: K, hash: u64, v: W) {
        self.grow();
        let n = self.slots.len();
        if n > 0 {
            let mut at = hash as usize & (n - 1);
            while self.slots[at] > 1 {
                at = (at + 1) & (n - 1);
            }
            self.slots[at] = self.entries.len() as u32 + 2;
        }
        self.entries.push(Entry { hash, pair: Some((key, v)) });
        self.len += 1;
    }

    // Returns the old value.
    #[inline]
    fn set(&mut self, key: K, v: W) -> R<Option<W>> {
        let hash = key.slot_hash()?;
        if let Some((_, i)) = self.find(&key, hash, false)? {
            if let Some(pair) = &mut self.entries[i].pair {
                return Ok(Some(std::mem::replace(&mut pair.1, v)));
            }
        }
        self.add(key, hash, v);
        Ok(None)
    }

    fn take_at(&mut self, at: usize, i: usize) -> Option<(K, W)> {
        if at < self.slots.len() {
            self.slots[at] = 1;
        }
        self.len -= 1;
        self.entries[i].pair.take()
    }
}

#[cold]
#[inline(never)]
pub fn no_key<K: Value>(key: &K) -> Exc {
    raise_with(k::KEY_ERROR, key.to_v())
}

impl<K: Value, W: Value> Dict<K, W> {
    pub fn new() -> Dict<K, W> {
        Dict(Rc::new(RefCell::new(Table::new())))
    }

    pub fn of(items: Vec<(K, W)>) -> R<Dict<K, W>> {
        let mut table = Table::new();
        for (k, v) in items {
            table.set(k, v)?;
        }
        Ok(Dict(Rc::new(RefCell::new(table))))
    }

    // Makes a dict of the last pairs of a list, which loses them.
    pub fn of_last(pairs: &mut Vec<(K, W)>, from: usize) -> R<Dict<K, W>> {
        let mut table = Table::new();
        let count = pairs.len() - from;
        table.entries.reserve_exact(count);
        if count > FEW {
            let mut n = 32;
            while n < (count + 1) * 2 {
                n *= 2;
            }
            table.slots.resize(n, 0);
        }
        for (k, v) in pairs.drain(from..) {
            let hash = k.slot_hash()?;
            if table.slots.is_empty() {
                if table.entries.iter().all(|e| e.hash != hash) {
                    table.entries.push(Entry { hash, pair: Some((k, v)) });
                    table.len += 1;
                    continue;
                }
            } else {
                // Most keys find a free slot at once, or after slots of other hashes.
                let mask = table.slots.len() - 1;
                let mut at = hash as usize & mask;
                while table.slots[at] > 1 && table.entries[table.slots[at] as usize - 2].hash != hash {
                    at = (at + 1) & mask;
                }
                if table.slots[at] == 0 {
                    table.slots[at] = table.entries.len() as u32 + 2;
                    table.entries.push(Entry { hash, pair: Some((k, v)) });
                    table.len += 1;
                    continue;
                }
            }
            table.set(k, v)?;
        }
        Ok(Dict(Rc::new(RefCell::new(table))))
    }

    // Shows all pairs to a function that doesn't change the dict.
    pub fn each<F: FnMut(&K, &W) -> R<()>>(&self, mut f: F) -> R<()> {
        let table = self.0.borrow();
        for entry in table.entries.iter() {
            if let Some((k, v)) = &entry.pair {
                f(k, v)?;
            }
        }
        Ok(())
    }

    pub fn address(&self) -> usize {
        address(&*self.0)
    }

    pub fn same(&self, other: &Dict<K, W>) -> bool {
        self.address() == other.address()
    }

    #[inline]
    pub fn len(&self) -> i64 {
        self.0.borrow().len as i64
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().len == 0
    }

    // The slot and the entry of a key
    #[inline]
    fn look(&self, key: &K, hash: u64) -> R<Option<(usize, usize)>> {
        let found = self.0.borrow().find(key, hash, true)?;
        if let (false, Some((ASK, _))) = (K::is_plain(), found) {
            return self.ask(key, hash);
        }
        Ok(found)
    }

    // As look(), but the program may read and change the dict while it compares the keys. Like CPython, this starts
    // again if it did.
    #[cold]
    #[inline(never)]
    fn ask(&self, key: &K, hash: u64) -> R<Option<(usize, usize)>> {
        loop {
            let near = self.0.borrow().near(hash);
            let mut changed = false;
            for (at, i, k) in near {
                let equal = k.is(key) || k.equal(key)?;
                if !self.0.borrow().holds(at, i, &k) {
                    changed = true;
                    break;
                }
                if equal {
                    return Ok(Some((at, i)));
                }
            }
            if !changed {
                return Ok(None);
            }
        }
    }

    #[inline]
    pub fn find(&self, key: &K) -> R<Option<W>> {
        let hash = key.slot_hash()?;
        let mut table = self.0.borrow();
        let mut found = table.find(key, hash, true)?;
        if let (false, Some((ASK, _))) = (K::is_plain(), found) {
            drop(table);
            found = self.ask(key, hash)?;
            table = self.0.borrow();
        }
        match found {
            Some((_, i)) => match &table.entries[i].pair {
                Some((_, v)) => Ok(Some(v.clone())),
                None => Ok(None),
            },
            None => Ok(None),
        }
    }

    #[inline]
    pub fn get(&self, key: &K) -> R<W> {
        match self.find(key)? {
            Some(v) => Ok(v),
            None => self.miss(key),
        }
    }

    // What `d[key]` gives, or raises, for a key that isn't there
    #[cold]
    #[inline(never)]
    pub fn miss(&self, key: &K) -> R<W> {
        let more = self.0.borrow().more.clone();
        if let Some(more) = more {
            if let Some(make) = &more.make {
                let v = make()?;
                self.set(key.clone(), v.clone())?;
                return Ok(v);
            }
        }
        Err(no_key(key))
    }

    // The class of the dict
    pub fn kind(&self) -> u32 {
        match &self.0.borrow().more {
            None => k::DICT,
            Some(more) => if matches!(more.factory, V::NotImplemented) { k::ORDERED_DICT } else { k::DEFAULTDICT },
        }
    }

    pub fn factory(&self) -> Option<V> {
        match &self.0.borrow().more {
            Some(more) if !matches!(more.factory, V::NotImplemented) => Some(more.factory.clone()),
            _ => None,
        }
    }

    pub fn set_ordered(&self) {
        self.0.borrow_mut().more = Some(Rc::new(More { make: None, factory: V::NotImplemented, attrs: RefCell::new(None) }));
    }

    pub fn set_default_factory(&self, make: Option<Box<dyn Fn() -> R<W>>>, factory: V) {
        let old = self.0.borrow_mut().more.replace(Rc::new(More { make, factory, attrs: RefCell::new(None) }));
        drop(old);
    }

    // The __dict__ of an OrderedDict
    pub fn attrs(&self) -> Option<Dict<V, V>> {
        match &self.0.borrow().more {
            Some(more) if matches!(more.factory, V::NotImplemented) => Some(more.attrs.borrow_mut().get_or_insert_with(Dict::new).clone()),
            _ => None,
        }
    }

    pub fn get_or(&self, key: &K, default: W) -> R<W> {
        match self.find(key)? {
            Some(v) => Ok(v),
            None => Ok(default),
        }
    }

    #[inline]
    pub fn set(&self, key: K, v: W) -> R<()> {
        let hash = key.slot_hash()?;
        let found = self.look(&key, hash)?;
        let mut old = None;
        {
            let mut table = self.0.borrow_mut();
            match found {
                Some((_, i)) => if let Some(pair) = &mut table.entries[i].pair {
                    old = Some(std::mem::replace(&mut pair.1, v));
                },
                None => table.add(key, hash, v),
            }
        }
        drop(old);
        Ok(())
    }

    pub fn set_default(&self, key: K, default: W) -> R<W> {
        match self.find(&key)? {
            Some(v) => Ok(v),
            None => {
                self.set(key, default.clone())?;
                Ok(default)
            }
        }
    }

    #[inline]
    // Whether it has a dynamic value as a key
    pub fn has_v(&self, v: &V) -> R<bool> {
        let hash = v.slot_hash()?;
        let found = self.0.borrow().near(hash);
        for (_, _, x) in found {
            if eq(&x.to_v(), v)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn contains(&self, key: &K) -> R<bool> {
        let hash = key.slot_hash()?;
        Ok(self.look(key, hash)?.is_some())
    }

    // A dict of keys that all differ
    pub fn of_unique(pairs: Vec<(K, W)>) -> R<Dict<K, W>> {
        let mut table = Table::new();
        table.entries.reserve(pairs.len() + 1);
        for (k, v) in pairs {
            let hash = k.slot_hash()?;
            table.entries.push(Entry { hash, pair: Some((k, v)) });
            table.len += 1;
        }
        table.rebuild();
        Ok(Dict(Rc::new(RefCell::new(table))))
    }

    fn take_pair(&self, key: &K) -> R<Option<(K, W)>> {
        let hash = key.slot_hash()?;
        let found = self.look(key, hash)?;
        Ok(match found {
            Some((at, i)) => self.0.borrow_mut().take_at(at, i),
            None => None,
        })
    }

    // The value that the dict loses
    pub fn take(&self, key: &K) -> R<Option<W>> {
        match self.take_pair(key)? {
            Some((_, v)) => Ok(Some(v)),
            None => Ok(None),
        }
    }

    pub fn delete(&self, key: &K) -> R<()> {
        match self.take(key)? {
            Some(_) => Ok(()),
            None => Err(no_key(key)),
        }
    }

    pub fn pop(&self, key: &K) -> R<W> {
        match self.take(key)? {
            Some(v) => Ok(v),
            None => Err(no_key(key)),
        }
    }

    pub fn pop_or(&self, key: &K, default: W) -> R<W> {
        match self.take(key)? {
            Some(v) => Ok(v),
            None => Ok(default),
        }
    }

    pub fn popitem(&self, last: bool) -> R<(K, W)> {
        let mut table = self.0.borrow_mut();
        while last && !table.entries.is_empty() && table.entries[table.entries.len() - 1].pair.is_none() {
            table.rebuild();
        }
        let mut i = if last { table.entries.len().wrapping_sub(1) } else { 0 };
        while i < table.entries.len() && table.entries[i].pair.is_none() {
            i += 1;
        }
        if i >= table.entries.len() {
            return Err(raise(k::KEY_ERROR, "popitem(): dictionary is empty"));
        }
        let n = table.slots.len();
        let mut at = 0;
        if n > 0 {
            at = table.entries[i].hash as usize & (n - 1);
            while table.slots[at] as usize != i + 2 {
                at = (at + 1) & (n - 1);
            }
        }
        let taken = table.take_at(at, i);
        if last {
            table.entries.pop();
        }
        match taken {
            Some(pair) => Ok(pair),
            None => Err(raise(k::KEY_ERROR, "popitem(): dictionary is empty")),
        }
    }

    // OrderedDict.move_to_end()
    pub fn move_to_end(&self, key: &K, last: bool) -> R<()> {
        let (k, v) = match self.take_pair(key)? {
            Some(pair) => pair,
            None => return Err(no_key(key)),
        };
        if last {
            return self.set(k, v);
        }
        let mut pairs = vec![(k, v)];
        pairs.extend(self.pairs());
        let table = Dict::of(pairs)?;
        table.0.borrow_mut().more = self.0.borrow().more.clone();
        self.0.swap(&table.0);
        Ok(())
    }

    pub fn clear(&self) {
        let mut table = Table::new();
        table.more = self.0.borrow().more.clone();
        let gone = self.0.replace(table);
        drop(gone);
    }

    pub fn copy(&self) -> Dict<K, W> {
        let out = self.plain_copy();
        if self.kind() != k::DICT {
            out.0.borrow_mut().more = self.like().0.borrow_mut().more.take();
        }
        out
    }

    // An empty dict of the same class
    pub fn like(&self) -> Dict<K, W> {
        let out = Dict::new();
        if self.kind() == k::ORDERED_DICT {
            out.set_ordered();
        } else {
            out.0.borrow_mut().more = self.0.borrow().more.clone();
        }
        out
    }

    // The same items in a dict that is not a defaultdict or OrderedDict
    pub fn plain_copy(&self) -> Dict<K, W> {
        let table = self.0.borrow();
        let mut out = Table::new();
        out.entries.reserve(table.len);
        for entry in table.entries.iter() {
            if let Some((k, v)) = &entry.pair {
                out.entries.push(Entry { hash: entry.hash, pair: Some((k.clone(), v.clone())) });
            }
        }
        out.len = out.entries.len();
        out.rebuild();
        Dict(Rc::new(RefCell::new(out)))
    }

    // A snapshot of the pairs
    pub fn pairs(&self) -> Vec<(K, W)> {
        let table = self.0.borrow();
        let mut out = Vec::with_capacity(table.len);
        for entry in table.entries.iter() {
            if let Some((k, v)) = &entry.pair {
                out.push((k.clone(), v.clone()));
            }
        }
        out
    }

    pub fn key_list(&self) -> Vec<K> {
        let table = self.0.borrow();
        let mut out = Vec::with_capacity(table.len);
        for entry in table.entries.iter() {
            if let Some((k, _)) = &entry.pair {
                out.push(k.clone());
            }
        }
        out
    }

    pub fn update(&self, other: &Dict<K, W>) -> R<()> {
        for (k, v) in other.pairs() {
            self.set(k, v)?;
        }
        Ok(())
    }

    // `a | b`
    pub fn merged(&self, other: &Dict<K, W>) -> R<Dict<K, W>> {
        let out = self.copy();
        out.update(other)?;
        Ok(out)
    }

    #[inline]
    pub fn iter(&self) -> Keys<K, W> {
        Keys(self.pairs_from(false))
    }

    pub fn values(&self) -> Values<K, W> {
        Values(self.pairs_from(false))
    }

    pub fn items(&self) -> Pairs<K, W> {
        self.pairs_from(false)
    }

    pub fn iter_back(&self) -> Keys<K, W> {
        Keys(self.pairs_from(true))
    }

    pub fn pairs_from(&self, back: bool) -> Pairs<K, W> {
        let table = self.0.borrow();
        let at = if back { table.entries.len() } else { 0 };
        Pairs { dict: self.clone(), at, len: table.len, left: table.len, back }
    }
}

impl<K: Value, W: Value> Dict<K, W> {
    pub fn repr_plain(&self, out: &mut String) -> R<()> {
        if enter(self.address()) {
            out.push_str("{...}");
            return Ok(());
        }
        out.push('{');
        let done = write_pairs(&self.pairs(), out);
        out.push('}');
        leave();
        done
    }

    fn repr_more(&self, kind: u32, out: &mut String) -> R<()> {
        if kind == k::ORDERED_DICT {
            if self.is_empty() {
                out.push_str("OrderedDict()");
                return Ok(());
            }
            if enter(self.address()) {
                out.push_str("...");
                return Ok(());
            }
            out.push_str("OrderedDict({");
            let done = write_pairs(&self.pairs(), out);
            leave();
            out.push_str("})");
            return done;
        } else {
            out.push_str("defaultdict(");
            self.factory().unwrap_or(V::None).repr(out)?;
            out.push_str(", ");
        }
        self.repr_plain(out)?;
        out.push(')');
        Ok(())
    }
}

fn changed() -> Exc {
    raise(k::RUNTIME_ERROR, "dictionary changed size during iteration")
}

impl<K: Value, W: Value> Value for Dict<K, W> {
    fn to_v(&self) -> V {
        {
            let out = Dict::new();
            for (k, v) in self.pairs() {
                if out.set(k.to_v(), v.to_v()).is_err() {
                    break;
                }
            }
            let more = self.0.borrow().more.clone();
            if let Some(more) = more {
                let factory = more.factory.clone();
                let make: Option<Box<dyn Fn() -> R<V>>> = if more.make.is_none() { None } else {
                    Some(Box::new(move || match &more.make {
                        Some(make) => Ok(make()?.to_v()),
                        None => Ok(V::None),
                    }))
                };
                out.set_default_factory(make, factory);
            }
            V::Dict(out)
        }
    }
    fn from_v(v: &V) -> R<Dict<K, W>> {
        {
            let out = Dict::new();
            match v {
                V::Dict(d) => for (k, x) in d.pairs() {
                    out.set(K::from_v(&k)?, W::from_v(&x)?)?;
                },
                _ => return Err(bad_type("a dict", v)),
            }
            Ok(out)
        }
    }
    fn repr(&self, out: &mut String) -> R<()> {
        let kind = self.kind();
        if kind != k::DICT {
            return self.repr_more(kind, out);
        }
        self.repr_plain(out)
    }
    fn equal(&self, other: &Dict<K, W>) -> R<bool> {
        if self.same(other) {
            return Ok(true);
        }
        if self.len() != other.len() {
            return Ok(false);
        }
        for (k, v) in self.pairs() {
            match other.find(&k)? {
                Some(w) => if !v.equal(&w)? {
                    return Ok(false);
                },
                None => return Ok(false),
            }
        }
        if self.kind() == k::ORDERED_DICT && other.kind() == k::ORDERED_DICT {
            let (own, others) = (self.key_list(), other.key_list());
            if own.len() != others.len() {
                return Ok(false);
            }
            for (k, x) in own.iter().zip(others.iter()) {
                let same = k.equal(x)?;
                if self.len() as usize != own.len() || other.len() as usize != others.len() {
                    return Err(raise(k::RUNTIME_ERROR, "OrderedDict mutated during iteration"));
                }
                if !same {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }
    fn less(&self, _other: &Dict<K, W>) -> R<bool> {
        Err(no_order("<", "dict", "dict"))
    }
    fn hash(&self) -> R<i64> {
        Err(unhashable("dict"))
    }
    fn truth(&self) -> R<bool> {
        Ok(!self.is_empty())
    }
}

thread_local! {
    static NAMELESS: Cell<Option<&'static V>> = const { Cell::new(None) };
}

// The default_factory of a dict whose own one is a function that the compiler has built in
pub fn nameless() -> V {
    NAMELESS.with(|kept| {
        if let Some(v) = kept.get() {
            return v.clone();
        }
        let v = native("<lambda>", Rc::new(|_args: &[V], _kw: &[Kw]| -> R<V> { Ok(V::None) }));
        kept.set(Some(Box::leak(Box::new(v.clone()))));
        v
    })
}

// Makes a dict of dynamic values a defaultdict.
pub fn set_factory(d: &Dict<V, V>, factory: &V) {
    let f = factory.clone();
    let make: Option<Box<dyn Fn() -> R<V>>> = match factory {
        V::None => None,
        _ => Some(Box::new(move || call(&f, &[], &[]))),
    };
    d.set_default_factory(make, factory.clone());
}

fn write_pairs<K: Value, W: Value>(pairs: &Vec<(K, W)>, out: &mut String) -> R<()> {
    let mut first = true;
    for (k, v) in pairs.iter() {
        if !first {
            out.push_str(", ");
        }
        first = false;
        k.repr(out)?;
        out.push_str(": ");
        v.repr(out)?;
    }
    Ok(())
}

#[derive(Clone)]
pub struct Pairs<K, W> {
    dict: Dict<K, W>,
    at: usize,
    len: usize,
    // How many entries it may still give
    left: usize,
    back: bool,
}

impl<K: Value, W: Value> Pairs<K, W> {
    // The next entry in use, or None at the end
    #[inline]
    fn advance(&mut self, table: &Table<K, W>) -> R<Option<usize>> {
        if table.len != self.len {
            if self.at == usize::MAX {
                return Ok(None);
            }
            return Err(changed());
        }
        if self.back {
            while self.at > 0 {
                self.at -= 1;
                if self.at < table.entries.len() && table.entries[self.at].pair.is_some() {
                    self.one_less()?;
                    return Ok(Some(self.at));
                }
            }
            // From now on it goes the other way, where there is nothing either.
            self.back = false;
            self.at = usize::MAX;
            return Ok(None);
        }
        while self.at < table.entries.len() {
            self.at += 1;
            if table.entries[self.at - 1].pair.is_some() {
                self.one_less()?;
                return Ok(Some(self.at - 1));
            }
        }
        self.at = usize::MAX;
        Ok(None)
    }

    // More entries than there were at the start are ones that came in place of others.
    #[inline]
    fn one_less(&mut self) -> R<()> {
        if self.left == 0 {
            return Err(raise(k::RUNTIME_ERROR, "dictionary keys changed during iteration"));
        }
        self.left -= 1;
        Ok(())
    }

    // How many entries are left, or 0 when the dict has changed
    fn count(&self) -> i64 {
        let table = self.dict.0.borrow();
        if table.len != self.len || self.at == usize::MAX {
            return 0;
        }
        let at = std::cmp::min(self.at, table.entries.len());
        let part = if self.back { &table.entries[..at] } else { &table.entries[at..] };
        part.iter().filter(|e| e.pair.is_some()).count() as i64
    }
}

impl<K: Value, W: Value> Steps for Pairs<K, W> {
    type Item = (K, W);
    #[inline]
    fn step(&mut self) -> R<Option<(K, W)>> {
        let dict = self.dict.clone();
        let table = dict.0.borrow();
        match self.advance(&table)? {
            Some(i) => match &table.entries[i].pair {
                Some((k, v)) => Ok(Some((k.clone(), v.clone()))),
                None => Ok(None),
            },
            None => Ok(None),
        }
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        let mut out = Vec::new();
        let mut own = self.clone();
        while let Some((k, v)) = own.step()? {
            out.push(tuple(vec![k.to_v(), v.to_v()]));
        }
        Ok(Some(out))
    }
    fn left(&self) -> R<Option<i64>> {
        Ok(Some(self.count()))
    }
}

#[derive(Clone)]
pub struct Keys<K, W>(Pairs<K, W>);

impl<K: Value, W: Value> Steps for Keys<K, W> {
    type Item = K;
    #[inline]
    fn step(&mut self) -> R<Option<K>> {
        let dict = self.0.dict.clone();
        let table = dict.0.borrow();
        match self.0.advance(&table)? {
            Some(i) => match &table.entries[i].pair {
                Some((k, _)) => Ok(Some(k.clone())),
                None => Ok(None),
            },
            None => Ok(None),
        }
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
    fn left(&self) -> R<Option<i64>> {
        Ok(Some(self.0.count()))
    }
}

#[derive(Clone)]
pub struct Values<K, W>(Pairs<K, W>);

impl<K: Value, W: Value> Steps for Values<K, W> {
    type Item = W;
    #[inline]
    fn step(&mut self) -> R<Option<W>> {
        let dict = self.0.dict.clone();
        let table = dict.0.borrow();
        match self.0.advance(&table)? {
            Some(i) => match &table.entries[i].pair {
                Some((_, v)) => Ok(Some(v.clone())),
                None => Ok(None),
            },
            None => Ok(None),
        }
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
    fn left(&self) -> R<Option<i64>> {
        Ok(Some(self.0.count()))
    }
}

// Sets. They follow CPython's own algorithm, so that numbers come out in the same order.

// In place of a slot: only the program can tell whether the key is there.
const ASK: usize = usize::MAX;

struct Slot<T> {
    hash: i64,
    // A free slot has the hash 0 and no key, and one whose key is gone has the hash -1.
    key: Option<T>,
}

pub struct Keyset<T> {
    slots: Vec<Slot<T>>,
    // The slots in use, and those that also count the ones whose keys are gone
    used: usize,
    fill: usize,
    finger: usize,
}

pub struct Set<T>(Rc<RefCell<Keyset<T>>>);

impl<T> Clone for Set<T> {
    #[inline]
    fn clone(&self) -> Set<T> {
        Set(self.0.clone())
    }
}

const PROBES: usize = 9;

fn free_slots<T>(n: usize) -> Vec<Slot<T>> {
    let mut out = Vec::with_capacity(n);
    while out.len() < n {
        out.push(Slot { hash: 0, key: None });
    }
    out
}

impl<T: Value> Keyset<T> {
    fn new() -> Keyset<T> {
        Keyset { slots: Vec::new(), used: 0, fill: 0, finger: 0 }
    }

    // The slot of a key, or else the free slot where it would go. As Table::find(), this gives ASK for a set that
    // the program can see, where it has code to compare the keys.
    #[inline]
    fn look(&self, key: &T, hash: i64, seen: bool) -> R<(usize, bool)> {
        let mask = self.slots.len() - 1;
        let mut i = hash as usize & mask;
        let mut perturb = hash as u64;
        loop {
            let end = if i + PROBES <= mask { i + PROBES } else { i };
            let mut at = i;
            while at <= end {
                let slot = &self.slots[at];
                match &slot.key {
                    Some(k) => if slot.hash == hash {
                        let equal = if seen && !T::is_plain() { k.equal_at_once(key) } else { Some(k.equal(key)?) };
                        match equal {
                            Some(true) => return Ok((at, true)),
                            Some(false) => {}
                            None => return Ok(if k.is(key) { (at, true) } else { (ASK, false) }),
                        }
                    },
                    None => if slot.hash == 0 {
                        return Ok((at, false));
                    },
                }
                at += 1;
            }
            perturb >>= 5;
            i = i.wrapping_mul(5).wrapping_add(1).wrapping_add(perturb as usize) & mask;
        }
    }

    // The keys with a hash and their slots, and the free slot where another one would go
    fn near(&self, hash: i64) -> (Vec<(usize, T)>, usize) {
        let mut out = Vec::new();
        if self.slots.is_empty() {
            return (out, 0);
        }
        let mask = self.slots.len() - 1;
        let mut i = hash as usize & mask;
        let mut perturb = hash as u64;
        loop {
            let end = if i + PROBES <= mask { i + PROBES } else { i };
            for (j, slot) in self.slots[i..=end].iter().enumerate() {
                match &slot.key {
                    Some(k) => if slot.hash == hash {
                        out.push((i + j, k.clone()));
                    },
                    None => if slot.hash == 0 {
                        return (out, i + j);
                    },
                }
            }
            perturb >>= 5;
            i = i.wrapping_mul(5).wrapping_add(1).wrapping_add(perturb as usize) & mask;
        }
    }

    // Puts in a key that isn't there, where no key is gone.
    fn insert_clean(slots: &mut Vec<Slot<T>>, key: T, hash: i64) {
        let mask = slots.len() - 1;
        let mut i = hash as usize & mask;
        let mut perturb = hash as u64;
        loop {
            let end = if i + PROBES <= mask { i + PROBES } else { i };
            let mut at = i;
            while at <= end {
                if slots[at].key.is_none() {
                    slots[at] = Slot { hash, key: Some(key) };
                    return;
                }
                at += 1;
            }
            perturb >>= 5;
            i = i.wrapping_mul(5).wrapping_add(1).wrapping_add(perturb as usize) & mask;
        }
    }

    fn resize(&mut self, least: usize) {
        let mut n = 8;
        while n <= least {
            n *= 2;
        }
        let old = std::mem::replace(&mut self.slots, free_slots(n));
        for slot in old {
            if let Some(key) = slot.key {
                Keyset::insert_clean(&mut self.slots, key, slot.hash);
            }
        }
        self.fill = self.used;
    }

    #[inline]
    fn add(&mut self, key: T, hash: i64) -> R<bool> {
        if self.slots.is_empty() {
            self.slots = free_slots(8);
        }
        let (at, there) = self.look(&key, hash, false)?;
        if there {
            return Ok(false);
        }
        self.put(at, key, hash);
        Ok(true)
    }

    // Puts a key that isn't there in its free slot.
    #[inline]
    fn put(&mut self, at: usize, key: T, hash: i64) {
        self.slots[at] = Slot { hash, key: Some(key) };
        self.fill += 1;
        self.used += 1;
        if self.fill * 5 >= (self.slots.len() - 1) * 3 {
            let least = if self.used > 50000 { self.used * 2 } else { self.used * 4 };
            self.resize(least);
        }
    }

    fn take_at(&mut self, at: usize) -> Option<T> {
        self.used -= 1;
        let old = std::mem::replace(&mut self.slots[at], Slot { hash: -1, key: None });
        old.key
    }

    // Makes room for the keys of another set.
    fn make_room(&mut self, count: usize) {
        if self.slots.is_empty() {
            self.slots = free_slots(8);
        }
        if (self.fill + count) * 5 >= (self.slots.len() - 1) * 3 {
            self.resize((self.used + count) * 2);
        }
    }

    // Takes in all keys of another set. No code of the program may run in it.
    fn merge(&mut self, other: &Keyset<T>) -> R<()> {
        if other.used == 0 {
            return Ok(());
        }
        self.make_room(other.used);
        if self.fill == 0 && self.slots.len() == other.slots.len() && other.fill == other.used {
            let mut i = 0;
            while i < other.slots.len() {
                self.slots[i] = Slot { hash: other.slots[i].hash, key: other.slots[i].key.clone() };
                i += 1;
            }
            self.fill = other.fill;
            self.used = other.used;
            return Ok(());
        }
        let clean = self.fill == 0;
        for slot in other.slots.iter() {
            if let Some(key) = &slot.key {
                if clean {
                    Keyset::insert_clean(&mut self.slots, key.clone(), slot.hash);
                    self.fill += 1;
                    self.used += 1;
                } else {
                    self.add(key.clone(), slot.hash)?;
                }
            }
        }
        Ok(())
    }
}

impl<T: Value> Set<T> {
    pub fn new() -> Set<T> {
        Set(Rc::new(RefCell::new(Keyset::new())))
    }

    pub fn of(items: Vec<T>) -> R<Set<T>> {
        let mut out = Keyset::new();
        for x in items {
            let hash = x.hash()?;
            out.add(x, hash)?;
        }
        Ok(Set(Rc::new(RefCell::new(out))))
    }

    pub fn address(&self) -> usize {
        address(&*self.0)
    }

    pub fn same(&self, other: &Set<T>) -> bool {
        self.address() == other.address()
    }

    #[inline]
    pub fn len(&self) -> i64 {
        self.0.borrow().used as i64
    }

    pub fn is_empty(&self) -> bool {
        self.0.borrow().used == 0
    }

    // As Dict::ask()
    #[cold]
    #[inline(never)]
    fn ask(&self, key: &T, hash: i64) -> R<(usize, bool)> {
        loop {
            let (near, free) = self.0.borrow().near(hash);
            let mut changed = false;
            for (at, k) in near {
                let equal = k.is(key) || k.equal(key)?;
                let holds = match self.0.borrow().slots.get(at) {
                    Some(Slot { key: Some(now), .. }) => now.is(&k),
                    _ => false,
                };
                if !holds {
                    changed = true;
                    break;
                }
                if equal {
                    return Ok((at, true));
                }
            }
            // It may have added a key to the free slot as well.
            if !changed && self.0.borrow().near(hash).1 == free {
                return Ok((free, false));
            }
        }
    }

    #[inline]
    fn look(&self, key: &T, hash: i64) -> R<(usize, bool)> {
        let found = self.0.borrow().look(key, hash, true)?;
        if !T::is_plain() && found.0 == ASK {
            return self.ask(key, hash);
        }
        Ok(found)
    }

    #[inline]
    pub fn add(&self, v: T) -> R<()> {
        let hash = v.hash()?;
        self.add_hashed(v, hash)
    }

    // The hash of an item of a set isn't asked for again.
    #[inline]
    fn add_hashed(&self, v: T, hash: i64) -> R<()> {
        if T::is_plain() || self.0.borrow().slots.is_empty() {
            self.0.borrow_mut().add(v, hash)?;
            return Ok(());
        }
        let (at, there) = self.look(&v, hash)?;
        if !there {
            let mut set = self.0.borrow_mut();
            if set.slots.is_empty() {
                set.add(v, hash)?;
            } else {
                set.put(at, v, hash);
            }
        }
        Ok(())
    }

    #[inline]
    pub fn contains(&self, v: &T) -> R<bool> {
        let hash = v.hash()?;
        self.has(v, hash)
    }

    #[inline]
    fn has(&self, v: &T, hash: i64) -> R<bool> {
        if self.0.borrow().slots.is_empty() {
            return Ok(false);
        }
        Ok(self.look(v, hash)?.1)
    }

    // Whether it has a dynamic value
    pub fn has_v(&self, v: &V) -> R<bool> {
        // A set stands for the frozen one with the same items.
        let frozen = match v {
            V::Set(inner) => Some(V::Frozen(inner.clone())),
            V::Inst(_) => match plain(v) {
                V::Set(inner) if !has_special(v, n::__hash__) => Some(V::Frozen(inner)),
                _ => None,
            },
            _ => None,
        };
        let v = frozen.as_ref().unwrap_or(v);
        let hash = v.hash()?;
        let (found, _) = self.0.borrow().near(hash);
        for (_, x) in found {
            if eq(&x.to_v(), v)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn discard(&self, v: &T) -> R<bool> {
        let hash = v.hash()?;
        self.discard_hashed(v, hash)
    }

    fn discard_hashed(&self, v: &T, hash: i64) -> R<bool> {
        if self.0.borrow().slots.is_empty() {
            return Ok(false);
        }
        let (at, there) = self.look(v, hash)?;
        if !there {
            return Ok(false);
        }
        let taken = self.0.borrow_mut().take_at(at);
        Ok(taken.is_some())
    }

    pub fn remove(&self, v: &T) -> R<()> {
        if self.discard(v)? { Ok(()) } else { Err(no_key(v)) }
    }

    pub fn pop(&self) -> R<T> {
        let mut set = self.0.borrow_mut();
        if set.used == 0 {
            return Err(raise(k::KEY_ERROR, "pop from an empty set"));
        }
        let mask = set.slots.len() - 1;
        let mut at = set.finger & mask;
        while set.slots[at].key.is_none() {
            at = (at + 1) & mask;
        }
        let old = std::mem::replace(&mut set.slots[at], Slot { hash: -1, key: None });
        set.used -= 1;
        set.finger = at + 1;
        match old.key {
            Some(key) => Ok(key),
            None => Err(raise(k::KEY_ERROR, "pop from an empty set")),
        }
    }

    pub fn clear(&self) {
        let gone = self.0.replace(Keyset::new());
        drop(gone);
    }

    pub fn copy(&self) -> R<Set<T>> {
        let mut out = Keyset::new();
        out.merge(&self.0.borrow())?;
        Ok(Set(Rc::new(RefCell::new(out))))
    }

    // A snapshot of the items
    pub fn items(&self) -> Vec<T> {
        let set = self.0.borrow();
        let mut out = Vec::with_capacity(set.used);
        for slot in set.slots.iter() {
            if let Some(key) = &slot.key {
                out.push(key.clone());
            }
        }
        out
    }

    fn hashed_items(&self) -> Vec<(T, i64)> {
        let set = self.0.borrow();
        let mut out = Vec::with_capacity(set.used);
        for slot in set.slots.iter() {
            if let Some(key) = &slot.key {
                out.push((key.clone(), slot.hash));
            }
        }
        out
    }

    pub fn update(&self, other: &Set<T>) -> R<()> {
        if self.same(other) || other.is_empty() {
            return Ok(());
        }
        if T::is_plain() || self.0.borrow().fill == 0 {
            return self.0.borrow_mut().merge(&other.0.borrow());
        }
        self.0.borrow_mut().make_room(other.len() as usize);
        for (x, hash) in other.hashed_items() {
            self.add_hashed(x, hash)?;
        }
        Ok(())
    }

    pub fn union(&self, other: &Set<T>) -> R<Set<T>> {
        let out = self.copy()?;
        out.update(other)?;
        Ok(out)
    }

    // The keys that are in the other set, or those that aren't. No code of the program may run in it.
    fn kept(&self, other: &Set<T>, wanted: bool) -> R<Set<T>> {
        let (from, other) = (self.0.borrow(), other.0.borrow());
        let mut out = Keyset::new();
        for slot in from.slots.iter() {
            if let Some(key) = &slot.key {
                let there = !other.slots.is_empty() && other.look(key, slot.hash, false)?.1;
                if there == wanted {
                    out.add(key.clone(), slot.hash)?;
                }
            }
        }
        Ok(Set(Rc::new(RefCell::new(out))))
    }

    // Whether all keys are in the other set, or none of them
    fn all_kept(&self, other: &Set<T>, wanted: bool) -> R<bool> {
        let (from, other) = (self.0.borrow(), other.0.borrow());
        for slot in from.slots.iter() {
            if let Some(key) = &slot.key {
                let there = !other.slots.is_empty() && other.look(key, slot.hash, false)?.1;
                if there != wanted {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    pub fn intersection(&self, other: &Set<T>) -> R<Set<T>> {
        let (small, large) = if other.len() > self.len() { (self, other) } else { (other, self) };
        if T::is_plain() {
            return small.kept(large, true);
        }
        let out = Set::new();
        for (x, hash) in small.hashed_items() {
            if large.has(&x, hash)? {
                out.add_hashed(x, hash)?;
            }
        }
        Ok(out)
    }

    pub fn difference(&self, other: &Set<T>) -> R<Set<T>> {
        if self.len() >> 2 > other.len() {
            let out = self.copy()?;
            for (x, hash) in other.hashed_items() {
                out.discard_hashed(&x, hash)?;
            }
            return Ok(out);
        }
        if T::is_plain() {
            return self.kept(other, false);
        }
        let out = Set::new();
        for (x, hash) in self.hashed_items() {
            if !other.has(&x, hash)? {
                out.add_hashed(x, hash)?;
            }
        }
        Ok(out)
    }

    pub fn symmetric_difference(&self, other: &Set<T>) -> R<Set<T>> {
        let out = self.copy()?;
        out.symmetric_update(other)?;
        Ok(out)
    }

    pub fn symmetric_update(&self, other: &Set<T>) -> R<()> {
        for (x, hash) in other.hashed_items() {
            if !self.discard_hashed(&x, hash)? {
                self.add_hashed(x, hash)?;
            }
        }
        Ok(())
    }

    // `self &= other` and the like
    pub fn take_over(&self, other: &Set<T>) {
        if !self.same(other) {
            self.0.swap(&other.0);
        }
    }

    pub fn is_subset(&self, other: &Set<T>) -> R<bool> {
        if self.len() > other.len() {
            return Ok(false);
        }
        if T::is_plain() {
            return self.all_kept(other, true);
        }
        for (x, hash) in self.hashed_items() {
            if !other.has(&x, hash)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn is_disjoint(&self, other: &Set<T>) -> R<bool> {
        if T::is_plain() {
            return self.all_kept(other, false);
        }
        for (x, hash) in self.hashed_items() {
            if other.has(&x, hash)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub fn iter(&self) -> Members<T> {
        Members { set: self.clone(), at: 0, len: self.0.borrow().used }
    }

    // The same set with the same order, of items of another type that have the same hashes
    pub fn mapped<U: Value>(&self, f: &dyn Fn(&T) -> R<U>) -> R<Set<U>> {
        let from = self.0.borrow();
        let mut slots = Vec::with_capacity(from.slots.len());
        for s in from.slots.iter() {
            let key = match &s.key {
                Some(key) => Some(f(key)?),
                None => None,
            };
            slots.push(Slot { hash: s.hash, key });
        }
        Ok(Set(Rc::new(RefCell::new(Keyset { slots, used: from.used, fill: from.fill, finger: from.finger }))))
    }

    // The hash of a frozenset, which doesn't depend on the order
    pub fn frozen_hash(&self) -> R<i64> {
        let mut h = 0u64;
        let items = self.items();
        for x in items.iter() {
            let y = x.hash()? as u64;
            h ^= ((y ^ 89869747) ^ (y << 16)).wrapping_mul(3644798167);
        }
        h ^= (items.len() as u64 + 1).wrapping_mul(1927868237);
        h ^= (h >> 11) ^ (h >> 25);
        h = h.wrapping_mul(69069).wrapping_add(907133923);
        Ok(if h == u64::MAX { 590923713 } else { h as i64 })
    }
}

impl<T: Value> Value for Set<T> {
    fn to_v(&self) -> V {
        T::set_to_v(self)
    }
    fn from_v(v: &V) -> R<Set<T>> {
        T::set_from_v(v)
    }
    fn repr(&self, out: &mut String) -> R<()> {
        if self.is_empty() {
            out.push_str("set()");
            return Ok(());
        }
        if enter(self.address()) {
            out.push_str("set(...)");
            return Ok(());
        }
        out.push('{');
        let done = write_items(&self.items(), out);
        out.push('}');
        leave();
        done
    }
    fn equal(&self, other: &Set<T>) -> R<bool> {
        if self.len() != other.len() {
            return Ok(false);
        }
        self.is_subset(other)
    }
    fn less(&self, other: &Set<T>) -> R<bool> {
        if self.len() >= other.len() {
            return Ok(false);
        }
        self.is_subset(other)
    }
    fn hash(&self) -> R<i64> {
        Err(unhashable("set"))
    }
    fn truth(&self) -> R<bool> {
        Ok(!self.is_empty())
    }
}

#[derive(Clone)]
pub struct Members<T> {
    set: Set<T>,
    at: usize,
    len: usize,
}

impl<T: Value> Steps for Members<T> {
    type Item = T;
    fn step(&mut self) -> R<Option<T>> {
        let set = self.set.0.borrow();
        if set.used != self.len {
            if self.at == usize::MAX {
                return Ok(None);
            }
            return Err(raise(k::RUNTIME_ERROR, "Set changed size during iteration"));
        }
        while self.at < set.slots.len() {
            self.at += 1;
            if let Some(key) = &set.slots[self.at - 1].key {
                return Ok(Some(key.clone()));
            }
        }
        self.at = usize::MAX;
        Ok(None)
    }
    fn rest(&self) -> R<Option<Vec<V>>> {
        rest_of(self.clone())
    }
    fn left(&self) -> R<Option<i64>> {
        if self.at == usize::MAX || self.set.0.borrow().used != self.len {
            return Ok(Some(0));
        }
        Ok(self.rest()?.map(|items| items.len() as i64))
    }
}

impl Set<V> {
    // `x in s`: a set as `x` stands for the frozen one with the same items.
    #[inline]
    pub fn holds(&self, x: &V) -> R<bool> {
        match x {
            V::Set(_) | V::Inst(_) => contains(&V::Set(self.clone()), x),
            _ => self.contains(x),
        }
    }
}
