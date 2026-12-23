// The itertools module. Each iterator goes over dynamic values.

use crate::*;
use std::cell::RefCell;
use std::rc::Rc;

fn made<I: Steps<Item = V> + 'static>(steps: I) -> R<V> {
    Ok(V::Iter(Iter::new(steps)))
}

fn each_of(items: &V) -> R<Vec<Each>> {
    let mut out = Vec::new();
    for x in collect(items)? {
        out.push(each(&x)?);
    }
    Ok(out)
}

// Every item that is left
fn rest_of(it: &mut Each) -> R<Vec<V>> {
    let mut out = Vec::new();
    while let Some(x) = it.step()? {
        out.push(x);
    }
    Ok(out)
}

struct Chain {
    outer: Each,
    inner: Option<Each>,
}

impl Steps for Chain {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        loop {
            if let Some(it) = &mut self.inner {
                if let Some(x) = it.step()? {
                    return Ok(Some(x));
                }
                self.inner = None;
            }
            match self.outer.step()? {
                Some(next) => self.inner = Some(each(&next)?),
                None => return Ok(None),
            }
        }
    }
}

// chain.from_iterable(items)
pub fn it_chain(items: &V) -> R<V> {
    made(Chain { outer: each(items)?, inner: None })
}

struct Counting {
    at: V,
    by: V,
}

impl Steps for Counting {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        let next = match (&self.at, &self.by) {
            (V::Int(a), V::Int(b)) => match a.checked_add(*b) {
                Some(c) => V::Int(c),
                None => add_v(&self.at, &self.by)?,
            },
            _ => add_v(&self.at, &self.by)?,
        };
        Ok(Some(std::mem::replace(&mut self.at, next)))
    }
}

pub fn it_count(start: &V, by: &V) -> R<V> {
    made(Counting { at: start.clone(), by: by.clone() })
}

struct Cycle {
    items: Each,
    saved: Vec<V>,
    at: usize,
    again: bool,
}

impl Steps for Cycle {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        if !self.again {
            if let Some(x) = self.items.step()? {
                self.saved.push(x.clone());
                return Ok(Some(x));
            }
            self.again = true;
        }
        if self.at >= self.saved.len() {
            self.at = 0;
        }
        let out = self.saved.get(self.at).cloned();
        self.at += 1;
        Ok(out)
    }
}

pub fn it_cycle(items: &V) -> R<V> {
    made(Cycle { items: each(items)?, saved: Vec::new(), at: 0, again: false })
}

struct Repeat {
    v: V,
    // Below 0: for ever
    left: i64,
}

impl Steps for Repeat {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        if self.left == 0 {
            return Ok(None);
        }
        if self.left > 0 {
            self.left -= 1;
        }
        Ok(Some(self.v.clone()))
    }
    fn left(&self) -> R<Option<i64>> {
        if self.left < 0 {
            return Err(type_error("len() of unsized object"));
        }
        Ok(Some(self.left))
    }
}

pub fn it_repeat(v: &V, times: &V) -> R<V> {
    let left = match times {
        V::None => -1,
        n => std::cmp::max(to_index(n)?, 0),
    };
    made(Repeat { v: v.clone(), left })
}

struct Accumulate {
    items: Each,
    f: V,
    total: Option<V>,
    first: bool,
}

impl Steps for Accumulate {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        if self.first {
            self.first = false;
            if self.total.is_none() {
                self.total = self.items.step()?;
            }
            return Ok(self.total.clone());
        }
        let x = match self.items.step()? {
            Some(x) => x,
            None => return Ok(None),
        };
        let total = match &self.total {
            Some(t) => match &self.f {
                V::None => add_v(t, &x)?,
                f => call(f, &[t.clone(), x], &[])?,
            },
            None => x,
        };
        self.total = Some(total);
        Ok(self.total.clone())
    }
}

pub fn it_accumulate(items: &V, f: &V, initial: &V) -> R<V> {
    let total = match initial {
        V::None => None,
        v => Some(v.clone()),
    };
    made(Accumulate { items: each(items)?, f: f.clone(), total, first: true })
}

struct While {
    items: Each,
    f: V,
    // Whether the items are taken while the test holds, or dropped
    take: bool,
    done: bool,
}

impl Steps for While {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        if self.take {
            if self.done {
                return Ok(None);
            }
            return match self.items.step()? {
                Some(x) => if truth(&call(&self.f, &[x.clone()], &[])?)? { Ok(Some(x)) } else {
                    self.done = true;
                    Ok(None)
                },
                None => Ok(None),
            };
        }
        loop {
            let x = match self.items.step()? {
                Some(x) => x,
                None => return Ok(None),
            };
            if self.done || !truth(&call(&self.f, &[x.clone()], &[])?)? {
                self.done = true;
                return Ok(Some(x));
            }
        }
    }
}

pub fn it_takewhile(f: &V, items: &V) -> R<V> {
    made(While { items: each(items)?, f: f.clone(), take: true, done: false })
}

pub fn it_dropwhile(f: &V, items: &V) -> R<V> {
    made(While { items: each(items)?, f: f.clone(), take: false, done: false })
}

struct FilterFalse {
    items: Each,
    f: V,
}

impl Steps for FilterFalse {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        while let Some(x) = self.items.step()? {
            let keep = match &self.f {
                V::None => truth(&x)?,
                f => truth(&call(f, &[x.clone()], &[])?)?,
            };
            if !keep {
                return Ok(Some(x));
            }
        }
        Ok(None)
    }
}

pub fn it_filterfalse(f: &V, items: &V) -> R<V> {
    made(FilterFalse { items: each(items)?, f: f.clone() })
}

struct Compress {
    items: Each,
    tests: Each,
}

impl Steps for Compress {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        loop {
            match (self.items.step()?, self.tests.step()?) {
                (Some(x), Some(t)) => if truth(&t)? {
                    return Ok(Some(x));
                },
                _ => return Ok(None),
            }
        }
    }
}

pub fn it_compress(items: &V, tests: &V) -> R<V> {
    made(Compress { items: each(items)?, tests: each(tests)? })
}

struct Starred {
    f: V,
    items: Each,
}

impl Steps for Starred {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        match self.items.step()? {
            Some(V::Tuple(args)) => Ok(Some(call(&self.f, &args, &[])?)),
            Some(x) => Ok(Some(call(&self.f, &collect(&x)?, &[])?)),
            None => Ok(None),
        }
    }
}

pub fn it_starmap(f: &V, items: &V) -> R<V> {
    made(Starred { f: f.clone(), items: each(items)? })
}

struct Slice {
    items: Each,
    // How many items have been seen, the next to give, where to stop (or -1) and how far apart they are
    at: i64,
    next: i64,
    stop: i64,
    step: i64,
}

impl Steps for Slice {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        let end = if self.stop < 0 { self.next } else { std::cmp::min(self.next, self.stop) };
        while self.at < end {
            if self.items.step()?.is_none() {
                self.stop = 0;
                return Ok(None);
            }
            self.at += 1;
        }
        if self.stop >= 0 && self.next >= self.stop {
            return Ok(None);
        }
        let x = self.items.step()?;
        self.at += 1;
        self.next = self.next.saturating_add(self.step);
        if x.is_none() {
            self.stop = 0;
        }
        Ok(x)
    }
}

pub fn it_slice(items: &V, start: &V, stop: &V, step: &V) -> R<V> {
    let part = |v: &V, none: i64, least: i64, message: &str| -> R<i64> {
        match v {
            V::None => Ok(none),
            _ => match to_index(v) {
                Ok(n) if n >= least => Ok(n),
                _ => Err(value_error(message)),
            },
        }
    };
    let places = "Indices for islice() must be None or an integer: 0 <= x <= sys.maxsize.";
    let next = part(start, 0, 0, places)?;
    let stop = part(stop, -1, 0, if matches!(start, V::None) {
        "Stop argument for islice() must be None or an integer: 0 <= x <= sys.maxsize."
    } else {
        places
    })?;
    let step = part(step, 1, 1, "Step for islice() must be a positive integer or None.")?;
    made(Slice { items: each(items)?, at: 0, next, stop, step })
}

struct Longest {
    items: Vec<Option<Each>>,
    fill: V,
}

impl Steps for Longest {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        let mut out = Vec::with_capacity(self.items.len());
        let mut any = false;
        for slot in self.items.iter_mut() {
            let x = match slot {
                Some(it) => it.step()?,
                None => None,
            };
            match x {
                Some(x) => {
                    any = true;
                    out.push(x);
                }
                None => {
                    *slot = None;
                    out.push(self.fill.clone());
                }
            }
        }
        Ok(if any { Some(tuple(out)) } else { None })
    }
}

pub fn it_zip_longest(items: &V, fill: &V) -> R<V> {
    let items = each_of(items)?.into_iter().map(|it| Some(it)).collect::<Vec<Option<Each>>>();
    made(Longest { items, fill: fill.clone() })
}

// groupby(): the groups share the items with the iterator that gave them.
struct Groups {
    items: Each,
    key: V,
    // The item that comes next, with its key
    next: Option<(V, V)>,
    ended: bool,
    // Counts the groups: only the last one may still take items.
    count: usize,
    current: Option<V>,
}

impl Groups {
    fn fill(&mut self) -> R<()> {
        if self.next.is_none() && !self.ended {
            match self.items.step()? {
                Some(x) => {
                    let key = match &self.key {
                        V::None => x.clone(),
                        f => call(f, &[x.clone()], &[])?,
                    };
                    self.next = Some((key, x));
                }
                None => self.ended = true,
            }
        }
        Ok(())
    }
}

struct GroupBy(Rc<RefCell<Groups>>);

struct Group {
    all: Rc<RefCell<Groups>>,
    key: V,
    count: usize,
}

fn busy() -> Exc {
    value_error("groupby() already executing")
}

impl Steps for GroupBy {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        let mut g = match self.0.try_borrow_mut() {
            Ok(g) => g,
            Err(_) => return Err(busy()),
        };
        loop {
            g.fill()?;
            let key = match &g.next {
                Some((key, _)) => key.clone(),
                None => return Ok(None),
            };
            let same = match &g.current {
                Some(old) => eq(old, &key)?,
                None => false,
            };
            if same {
                g.next = None;
                continue;
            }
            g.current = Some(key.clone());
            g.count += 1;
            let group = Group { all: self.0.clone(), key: key.clone(), count: g.count };
            return Ok(Some(tuple(vec![key, V::Iter(Iter::new(group))])));
        }
    }
}

impl Steps for Group {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        let mut g = match self.all.try_borrow_mut() {
            Ok(g) => g,
            Err(_) => return Err(busy()),
        };
        if g.count != self.count {
            return Ok(None);
        }
        g.fill()?;
        let same = match &g.next {
            Some((key, _)) => eq(key, &self.key)?,
            None => false,
        };
        if !same {
            return Ok(None);
        }
        match g.next.take() {
            Some((_, x)) => Ok(Some(x)),
            None => Ok(None),
        }
    }
}

pub fn it_groupby(items: &V, key: &V) -> R<V> {
    let groups = Groups { items: each(items)?, key: key.clone(), next: None, ended: false, count: 0, current: None };
    made(GroupBy(Rc::new(RefCell::new(groups))))
}

// The places of the items to take, and how they move on
enum Kind {
    Product,
    Permutations,
    Combinations,
    // With replacement
    Repeated,
}

struct Choices {
    kind: Kind,
    pools: Vec<Rc<Vec<V>>>,
    at: Vec<usize>,
    // Of permutations: the order of all items, and how often each place still changes
    order: Vec<usize>,
    cycles: Vec<usize>,
    started: bool,
    done: bool,
}

impl Choices {
    // Moves on to the next choice, if there is one.
    fn advance(&mut self) -> bool {
        let r = self.at.len();
        let mut i = r;
        match self.kind {
            Kind::Product => {
                while i > 0 {
                    i -= 1;
                    self.at[i] += 1;
                    if self.at[i] < self.pools[i].len() {
                        return true;
                    }
                    self.at[i] = 0;
                }
                false
            }
            Kind::Permutations => {
                let n = self.order.len();
                while i > 0 {
                    i -= 1;
                    self.cycles[i] -= 1;
                    if self.cycles[i] == 0 {
                        let first = self.order.remove(i);
                        self.order.push(first);
                        self.cycles[i] = n - i;
                    } else {
                        let j = n - self.cycles[i];
                        self.order.swap(i, j);
                        self.at.copy_from_slice(&self.order[..r]);
                        return true;
                    }
                }
                false
            }
            Kind::Combinations => {
                let n = self.pools[0].len();
                while i > 0 {
                    i -= 1;
                    if self.at[i] != i + n - r {
                        self.at[i] += 1;
                        for j in i + 1..r {
                            self.at[j] = self.at[j - 1] + 1;
                        }
                        return true;
                    }
                }
                false
            }
            Kind::Repeated => {
                let n = self.pools[0].len();
                while i > 0 {
                    i -= 1;
                    if self.at[i] + 1 != n {
                        let next = self.at[i] + 1;
                        for j in i..r {
                            self.at[j] = next;
                        }
                        return true;
                    }
                }
                false
            }
        }
    }
}

impl Steps for Choices {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        if self.done {
            return Ok(None);
        }
        if self.started && !self.advance() {
            self.done = true;
            return Ok(None);
        }
        self.started = true;
        let mut out = Vec::with_capacity(self.at.len());
        if let Kind::Product = self.kind {
            for (i, at) in self.at.iter().enumerate() {
                out.push(self.pools[i][*at].clone());
            }
        } else {
            let pool = &self.pools[0];
            for at in self.at.iter() {
                out.push(pool[*at].clone());
            }
        }
        Ok(Some(tuple(out)))
    }
}

fn choices(kind: Kind, pools: Vec<Rc<Vec<V>>>, at: Vec<usize>, order: Vec<usize>, cycles: Vec<usize>, done: bool) -> R<V> {
    made(Choices { kind, pools, at, order, cycles, started: false, done })
}

pub fn it_product(items: &V, repeat: i64) -> R<V> {
    if repeat < 0 {
        return Err(value_error("repeat argument cannot be negative"));
    }
    let mut once = Vec::new();
    for x in collect(items)? {
        once.push(Rc::new(collect(&x)?));
    }
    let mut pools: Vec<Rc<Vec<V>>> = Vec::new();
    for _ in 0..repeat {
        for p in once.iter() {
            pools.push(p.clone());
        }
    }
    let done = pools.iter().any(|p| p.is_empty());
    let at = vec![0; pools.len()];
    choices(Kind::Product, pools, at, Vec::new(), Vec::new(), done)
}

fn size_of(r: i64) -> R<usize> {
    if r < 0 { Err(value_error("r must be non-negative")) } else { Ok(r as usize) }
}

pub fn it_permutations(items: &V, r: &V) -> R<V> {
    let pool = collect(items)?;
    let n = pool.len();
    let r = match r {
        V::None => n,
        r => size_of(to_index(r)?)?,
    };
    if r > n {
        return choices(Kind::Permutations, vec![Rc::new(pool)], Vec::new(), Vec::new(), Vec::new(), true);
    }
    let order: Vec<usize> = (0..n).collect();
    let cycles: Vec<usize> = (0..r).map(|i| n - i).collect();
    let at = order[..r].to_vec();
    choices(Kind::Permutations, vec![Rc::new(pool)], at, order, cycles, false)
}

pub fn it_combinations(items: &V, r: i64) -> R<V> {
    let pool = collect(items)?;
    let r = size_of(r)?;
    let done = r > pool.len();
    let at: Vec<usize> = if done { Vec::new() } else { (0..r).collect() };
    choices(Kind::Combinations, vec![Rc::new(pool)], at, Vec::new(), Vec::new(), done)
}

pub fn it_combinations_repeated(items: &V, r: i64) -> R<V> {
    let pool = collect(items)?;
    let r = size_of(r)?;
    let done = pool.is_empty() && r > 0;
    let at = if done { Vec::new() } else { vec![0; r] };
    choices(Kind::Repeated, vec![Rc::new(pool)], at, Vec::new(), Vec::new(), done)
}

struct Pairwise {
    items: Each,
    last: Option<V>,
}

impl Steps for Pairwise {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        if self.last.is_none() {
            self.last = self.items.step()?;
            if self.last.is_none() {
                return Ok(None);
            }
        }
        match self.items.step()? {
            Some(x) => match self.last.replace(x.clone()) {
                Some(last) => Ok(Some(tuple(vec![last, x]))),
                None => Ok(None),
            },
            None => Ok(None),
        }
    }
}

pub fn it_pairwise(items: &V) -> R<V> {
    made(Pairwise { items: each(items)?, last: None })
}

struct Batched {
    items: Each,
    size: usize,
    strict: bool,
}

impl Steps for Batched {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        let mut out = Vec::new();
        while out.len() < self.size {
            match self.items.step()? {
                Some(x) => out.push(x),
                None => break,
            }
        }
        if out.is_empty() {
            return Ok(None);
        }
        if self.strict && out.len() < self.size {
            return Err(value_error("batched(): incomplete batch"));
        }
        Ok(Some(tuple(out)))
    }
}

pub fn it_batched(items: &V, n: i64, strict: bool) -> R<V> {
    if n < 1 {
        return Err(value_error("n must be at least one"));
    }
    made(Batched { items: each(items)?, size: n as usize, strict })
}

// tee(): the iterators share a list of the items that some of them haven't seen yet.
struct Shared {
    items: Each,
    // The items from `from` on
    kept: Vec<V>,
    from: usize,
    places: Vec<Option<usize>>,
}

struct Tee {
    all: Rc<RefCell<Shared>>,
    me: usize,
}

impl Steps for Tee {
    type Item = V;
    fn step(&mut self) -> R<Option<V>> {
        let mut all = match self.all.try_borrow_mut() {
            Ok(all) => all,
            Err(_) => return Err(raise(k::RUNTIME_ERROR, "tee() already executing")),
        };
        let at = match all.places[self.me] {
            Some(at) => at,
            None => return Ok(None),
        };
        let i = at - all.from;
        let x = match all.kept.get(i) {
            Some(x) => x.clone(),
            None => match all.items.step()? {
                Some(x) => {
                    all.kept.push(x.clone());
                    x
                }
                None => return Ok(None),
            },
        };
        all.places[self.me] = Some(at + 1);
        all.forget();
        Ok(Some(x))
    }
}

impl Shared {
    // Drops what all iterators have seen, once that is worth the move.
    fn forget(&mut self) {
        let mut least = usize::MAX;
        for p in self.places.iter() {
            if let Some(p) = p {
                least = std::cmp::min(least, *p);
            }
        }
        if least == usize::MAX {
            return;
        }
        let seen = least - self.from;
        if seen == self.kept.len() || seen > 64 && seen * 2 > self.kept.len() {
            self.kept.drain(..seen);
            self.from = least;
        }
    }
}

impl Drop for Tee {
    fn drop(&mut self) {
        if let Ok(mut all) = self.all.try_borrow_mut() {
            all.places[self.me] = None;
        }
    }
}

pub fn it_tee(items: &V, n: i64) -> R<V> {
    if n < 0 {
        return Err(value_error("n must be >= 0"));
    }
    let shared = Shared { items: each(items)?, kept: Vec::new(), from: 0, places: vec![Some(0); n as usize] };
    let all = Rc::new(RefCell::new(shared));
    let mut out = Vec::new();
    for me in 0..n as usize {
        out.push(V::Iter(Iter::new(Tee { all: all.clone(), me })));
    }
    Ok(tuple(out))
}

// functools.reduce(f, items, initial), with NotImplemented for no initial value
pub fn it_reduce(f: &V, items: &V, initial: &V) -> R<V> {
    let mut it = each(items)?;
    let mut total = match initial {
        V::NotImplemented => match it.step()? {
            Some(x) => x,
            None => return Err(type_error("reduce() of empty iterable with no initial value")),
        },
        v => v.clone(),
    };
    while let Some(x) = it.step()? {
        total = call(f, &[total, x], &[])?;
    }
    Ok(total)
}

// Counts how often each item is there, for collections.Counter.
pub fn it_count_into(to: &V, items: &V) -> R<()> {
    let d = match plain(to) {
        V::Dict(d) => d,
        _ => return Err(type_error("expected a dict")),
    };
    let mut it = each(items)?;
    while let Some(x) = it.step()? {
        let n = match d.find(&x)? {
            Some(V::Int(n)) if n < i64::MAX => V::Int(n + 1),
            Some(n) => add_v(&n, &V::Int(1))?,
            None => V::Int(1),
        };
        d.set(x, n)?;
    }
    Ok(())
}

// All items that are left, for heapq.merge and the like
pub fn it_rest(items: &V) -> R<V> {
    Ok(V::List(List::of(rest_of(&mut each(items)?)?)))
}
