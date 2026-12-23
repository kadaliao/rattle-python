// Regular expressions: matching, and what the module `re` calls
//
// A program is run by trying one way through it and going back to the last choice when that fails. The choices
// are on a stack of their own.

use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const UNSET: usize = usize::MAX;
const NONE_BARRED: usize = usize::MAX;

// What texts are made of: bytes, which ASCII text is too, or characters
trait Unit: Copy + PartialEq + 'static {
    fn code(self) -> u32;
    fn of(code: u32) -> Option<Self>;
    fn is_in(self, set: &ReSet) -> bool;
    fn goes_on(self, next: &ReNext) -> bool;
    // Its place in a table
    fn slot(self) -> usize;
    fn mask(self, scan: &ReScan) -> u8;
    fn texts(p: &ReProgram) -> &Vec<Self>;
    fn fits(wide: bool) -> bool;
    fn fold(self, case: ReCase) -> u32;
    fn lower(self, case: ReCase) -> u32;
    fn skip(text: &[Self], from: usize, last: usize, scan: &ReScan) -> usize;
}

impl Unit for u8 {
    #[inline(always)]
    fn code(self) -> u32 {
        self as u32
    }
    #[inline(always)]
    fn of(code: u32) -> Option<u8> {
        if code < 256 { Some(code as u8) } else { None }
    }
    #[inline(always)]
    fn is_in(self, set: &ReSet) -> bool {
        set.bits[self as usize]
    }
    #[inline(always)]
    fn goes_on(self, next: &ReNext) -> bool {
        next.bits[self as usize]
    }
    #[inline(always)]
    fn slot(self) -> usize {
        self as usize
    }
    #[inline(always)]
    fn mask(self, scan: &ReScan) -> u8 {
        scan.mask[self as usize]
    }
    fn texts(p: &ReProgram) -> &Vec<u8> {
        &p.bytes
    }
    fn fits(wide: bool) -> bool {
        !wide
    }
    #[inline(always)]
    fn fold(self, _case: ReCase) -> u32 {
        self.to_ascii_lowercase() as u32
    }
    #[inline(always)]
    fn lower(self, _case: ReCase) -> u32 {
        self.to_ascii_lowercase() as u32
    }
    // Passes over sixteen places at a time while none of them can start a match.
    fn skip(text: &[u8], from: usize, last: usize, scan: &ReScan) -> usize {
        let pair = match &scan.pair {
            Some(pair) => pair,
            None => return from,
        };
        let (a, b) = (pair[0].1, pair[1].1);
        // Three equal ranges of one character
        let single = a[0].1 == 0 && a[0] == a[2] && b[0].1 == 0 && b[0] == b[2] && a[0] == a[1] && b[0] == b[1];
        let mut at = from;
        while at + 16 <= last {
            let (x, y) = match (text.get(at + pair[0].0..at + pair[0].0 + 16), text.get(at + pair[1].0..at + pair[1].0 + 16)) {
                (Some(x), Some(y)) => (x, y),
                _ => break,
            };
            let found = if single { any_pair(x, y, a[0].0, b[0].0) } else { any_in(x, y, &a, &b) };
            if found {
                break;
            }
            at += 16;
        }
        at
    }
}

#[inline(always)]
fn any_pair(x: &[u8], y: &[u8], a: u8, b: u8) -> bool {
    let mut found = false;
    for (x, y) in x.iter().zip(y.iter()) {
        found |= (*x == a) & (*y == b);
    }
    found
}

#[inline(always)]
fn any_in(x: &[u8], y: &[u8], a: &[(u8, u8); 3], b: &[(u8, u8); 3]) -> bool {
    let mut found = false;
    for (x, y) in x.iter().zip(y.iter()) {
        let in_a = (x.wrapping_sub(a[0].0) <= a[0].1) | (x.wrapping_sub(a[1].0) <= a[1].1) | (x.wrapping_sub(a[2].0) <= a[2].1);
        let in_b = (y.wrapping_sub(b[0].0) <= b[0].1) | (y.wrapping_sub(b[1].0) <= b[1].1) | (y.wrapping_sub(b[2].0) <= b[2].1);
        found |= in_a & in_b;
    }
    found
}

impl Unit for char {
    #[inline(always)]
    fn code(self) -> u32 {
        self as u32
    }
    fn of(code: u32) -> Option<char> {
        char::from_u32(code)
    }
    #[inline(always)]
    fn is_in(self, set: &ReSet) -> bool {
        let c = self as u32;
        if c < 256 {
            return set.bits[c as usize];
        }
        match set.beyond {
            Some(all) => all,
            None => set.has_wide(c),
        }
    }
    #[inline(always)]
    fn goes_on(self, next: &ReNext) -> bool {
        let c = self as u32;
        if c < 256 { next.bits[c as usize] } else { next.beyond }
    }
    #[inline(always)]
    fn slot(self) -> usize {
        let c = self as usize;
        if c < 256 { c } else { RE_BEYOND }
    }
    #[inline(always)]
    fn mask(self, scan: &ReScan) -> u8 {
        let c = self as u32;
        if c < 256 { scan.mask[c as usize] } else { scan.beyond }
    }
    fn texts(p: &ReProgram) -> &Vec<char> {
        &p.chars
    }
    fn fits(_wide: bool) -> bool {
        true
    }
    fn fold(self, case: ReCase) -> u32 {
        fold_code(self as u32, case)
    }
    fn lower(self, case: ReCase) -> u32 {
        lower_code(self as u32, case)
    }
    fn skip(text: &[char], from: usize, last: usize, scan: &ReScan) -> usize {
        match scan.rare {
            Some((i, c)) => find_unit(text, from + i, last + i + 1, c) - i,
            None => from,
        }
    }
}

// The first place from `from` to before `to` with a character, or else `to`
fn find_unit<T: Unit>(text: &[T], from: usize, to: usize, c: T) -> usize {
    let part = match text.get(from..to) {
        Some(part) => part,
        None => return to,
    };
    let mut at = 0;
    while let Some(some) = part.get(at..at + 16) {
        let mut found = false;
        for x in some.iter() {
            found |= *x == c;
        }
        if found {
            break;
        }
        at += 16;
    }
    while at < part.len() && part[at] != c {
        at += 1;
    }
    from + at
}

// The last place from `from` to before `to` with a character
fn find_last<T: Unit>(text: &[T], from: usize, to: usize, c: T) -> Option<usize> {
    let part = text.get(from..to)?;
    let mut end = part.len();
    while end >= 16 {
        let mut found = false;
        for x in part[end - 16..end].iter() {
            found |= *x == c;
        }
        if found {
            break;
        }
        end -= 16;
    }
    while end > 0 {
        end -= 1;
        if part[end] == c {
            return Some(from + end);
        }
    }
    None
}

// Where a run of characters of a set ends
#[inline(always)]
fn run_end<T: Unit>(text: &[T], from: usize, to: usize, set: &ReSet) -> usize {
    match set.span {
        ReSpan::All => to,
        ReSpan::Except(c) => match T::of(c) {
            Some(c) => find_unit(text, from, to, c),
            None => to,
        },
        ReSpan::Table => match text.get(from..to) {
            Some(part) => match part.iter().position(|c| !c.is_in(set)) {
                Some(n) => from + n,
                None => to,
            },
            None => from,
        },
    }
}

#[inline(always)]
fn goes_on<T: Unit>(text: &[T], at: usize, next: &ReNext) -> bool {
    match text.get(at) {
        Some(c) => c.goes_on(next),
        None => next.end,
    }
}

// The last place from `from` to `to` where the rest of the program may match
fn last_place<T: Unit>(text: &[T], from: usize, to: usize, next: &ReNext) -> Option<usize> {
    if next.open {
        return Some(to);
    }
    if let Some(c) = next.only {
        return find_last(text, from, if to < text.len() { to + 1 } else { to }, T::of(c)?);
    }
    let mut at = to;
    loop {
        if goes_on(text, at, next) {
            return Some(at);
        }
        if at <= from {
            return None;
        }
        at -= 1;
    }
}

// The first such place, with only characters of the set before it
fn first_place<T: Unit>(text: &[T], from: usize, to: usize, next: &ReNext, set: &ReSet) -> Option<usize> {
    let mut at = from;
    loop {
        match text.get(at) {
            Some(c) => {
                if c.goes_on(next) {
                    return Some(at);
                }
                if at >= to || !c.is_in(set) {
                    return None;
                }
            }
            None => return if next.end { Some(at) } else { None },
        }
        at += 1;
    }
}

// What to do when a way through the program fails, from the last to the first
#[derive(Clone, Copy)]
enum Back {
    // Go on at another place of the program and of the text
    Go(u32, usize),
    // Set a register to what it was
    Set(u32, usize),
    // Give up a character of a repeat, which now goes from the least it needs to the second place
    Less(u32, usize, usize),
    // Take one more character, up to the second place
    More(u32, usize, usize),
}

fn span_at(places: &[usize], at: usize) -> Option<(usize, usize)> {
    match (places.get(at), places.get(at + 1)) {
        (Some(from), Some(to)) if *to != UNSET && *from <= *to => Some((*from, *to)),
        _ => None,
    }
}

struct Matcher {
    stack: Vec<Back>,
    // The start and end of each group, the number of the last group, and those of loops
    registers: Vec<usize>,
    start: usize,
    end: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum How {
    Search,
    Match,
    Full,
}

fn is_word<T: Unit>(c: Option<&T>, full: bool) -> bool {
    match c {
        Some(c) => is_word_code(c.code(), full),
        None => false,
    }
}

fn holds<T: Unit>(text: &[T], at: usize, what: ReAt) -> bool {
    let is_newline = |at: usize| match text.get(at) {
        Some(c) => c.code() == 10,
        None => false,
    };
    match what {
        ReAt::Start => at == 0,
        ReAt::LineStart => at == 0 || is_newline(at - 1),
        ReAt::Stop => at == text.len(),
        ReAt::End => at == text.len() || (at + 1 == text.len() && is_newline(at)),
        ReAt::LineEnd => at == text.len() || is_newline(at),
        ReAt::Bound(wanted, full) => {
            let before = at > 0 && is_word(text.get(at - 1), full);
            (before != is_word(text.get(at), full)) == wanted
        }
    }
}

impl Matcher {
    fn new() -> Matcher {
        Matcher { stack: Vec::new(), registers: Vec::new(), start: 0, end: 0 }
    }

    // A register only needs to be restored if there is something to go back to.
    #[inline(always)]
    fn set(&mut self, register: u32, v: usize) {
        if !self.stack.is_empty() {
            self.stack.push(Back::Set(register, self.registers[register as usize]));
        }
        self.registers[register as usize] = v;
    }

    // Drops the choices above a height, but still restores registers when going back beyond it.
    fn cut(&mut self, height: usize) {
        if height == 0 {
            self.stack.clear();
            return;
        }
        let mut to = height;
        for i in height..self.stack.len() {
            if let Back::Set(_, _) = self.stack[i] {
                self.stack[to] = self.stack[i];
                to += 1;
            }
        }
        self.stack.truncate(to);
    }

    fn group(&self, register: u32) -> Option<(usize, usize)> {
        span_at(&self.registers, register as usize)
    }

    // Matches at one place. An empty match at the barred place doesn't count.
    fn run<T: Unit>(&mut self, p: &ReProgram, text: &[T], start: usize, how: How, barred: usize) -> bool {
        self.stack.clear();
        self.registers.clear();
        self.registers.resize(p.registers, UNSET);
        let mut pc = 0;
        let mut at = start;
        loop {
            let op = &p.code[pc];
            pc += 1;
            let good = match op {
                ReOp::Char(c) => match text.get(at) {
                    Some(x) if x.code() == *c => {
                        at += 1;
                        true
                    }
                    _ => false,
                },
                ReOp::Set(set) => match text.get(at) {
                    Some(x) if x.is_in(&p.sets[*set as usize]) => {
                        at += 1;
                        true
                    }
                    _ => false,
                },
                ReOp::Text(from, size, wide) => {
                    let part = &T::texts(p)[*from as usize..(*from + *size) as usize];
                    match text.get(at..at + part.len()) {
                        Some(found) if T::fits(*wide) && found.iter().zip(part.iter()).all(|(a, b)| *a == *b) => {
                            at += part.len();
                            true
                        }
                        _ => false,
                    }
                }
                ReOp::Fold(from, size, case) => {
                    let part = &p.chars[*from as usize..(*from + *size) as usize];
                    match text.get(at..at + part.len()) {
                        Some(found) if found.iter().zip(part.iter()).all(|(a, b)| a.fold(*case) == *b as u32) => {
                            at += part.len();
                            true
                        }
                        _ => false,
                    }
                }
                ReOp::Rep(rep) => match self.repeat(p, text, pc as u32, at, rep) {
                    Some(to) => {
                        at = to;
                        true
                    }
                    None => false,
                },
                ReOp::Save(register) => {
                    self.set(*register, at);
                    true
                }
                ReOp::Close(group) => {
                    self.set(*group * 2 - 1, at);
                    self.set(p.groups * 2, *group as usize);
                    true
                }
                ReOp::At(what) => holds(text, at, *what),
                ReOp::Switch(table) => {
                    let slot = match text.get(at) {
                        Some(x) => x.slot(),
                        None => RE_END,
                    };
                    pc = p.tables[*table as usize].to[slot] as usize;
                    true
                }
                ReOp::Try(first, second) => {
                    self.stack.push(Back::Go(*second, at));
                    pc = *first as usize;
                    true
                }
                ReOp::Jump(to) => {
                    pc = *to as usize;
                    true
                }
                ReOp::Start(register) => {
                    self.set(*register, 0);
                    self.set(*register + 1, UNSET);
                    self.registers[*register as usize + 2] = self.stack.len();
                    true
                }
                ReOp::Loop(which) => {
                    let l = &p.loops[*which as usize];
                    let slot = match text.get(at) {
                        Some(x) => x.slot(),
                        None => RE_END,
                    };
                    match self.go_round(l, at, l.ways[slot]) {
                        Some(to) => {
                            pc = to as usize;
                            true
                        }
                        None => false,
                    }
                }
                ReOp::Look(register, back) => {
                    self.registers[*register as usize] = self.stack.len();
                    self.registers[*register as usize + 1] = at;
                    if at < *back as usize {
                        false
                    } else {
                        at -= *back as usize;
                        true
                    }
                }
                ReOp::LookEnd(register) => {
                    self.cut(self.registers[*register as usize]);
                    at = self.registers[*register as usize + 1];
                    true
                }
                ReOp::Not(register, back, after) => {
                    self.registers[*register as usize] = self.stack.len();
                    if at < *back as usize {
                        pc = *after as usize;
                    } else {
                        self.stack.push(Back::Go(*after, at));
                        at -= *back as usize;
                    }
                    true
                }
                ReOp::NotEnd(register) => {
                    let height = self.registers[*register as usize];
                    while self.stack.len() > height {
                        if let Some(Back::Set(register, v)) = self.stack.pop() {
                            self.registers[register as usize] = v;
                        }
                    }
                    false
                }
                ReOp::Mark(register) => {
                    self.registers[*register as usize] = self.stack.len();
                    true
                }
                ReOp::Cut(register) => {
                    self.cut(self.registers[*register as usize]);
                    true
                }
                ReOp::Ref(register, case) => match self.group(*register) {
                    Some((from, to)) => match (text.get(from..to), text.get(at..at + (to - from))) {
                        (Some(a), Some(b)) if a.len() == b.len() && same_text(a, b, *case) => {
                            at += a.len();
                            true
                        }
                        _ => false,
                    },
                    None => false,
                },
                ReOp::If(register, other) => {
                    if self.group(*register).is_none() {
                        pc = *other as usize;
                    }
                    true
                }
                ReOp::Accept => {
                    if at != barred && (how != How::Full || at == text.len()) {
                        self.start = start;
                        self.end = at;
                        return true;
                    }
                    false
                }
                ReOp::Alt(_) | ReOp::Fail => false,
            };
            if good {
                continue;
            }
            match self.go_back(p, text) {
                Some((to, place)) => {
                    pc = to;
                    at = place;
                }
                None => return false,
            }
        }
    }

    // Goes back to the last choice, and gives the places of the program and the text to go on at.
    fn go_back<T: Unit>(&mut self, p: &ReProgram, text: &[T]) -> Option<(usize, usize)> {
        loop {
            match self.stack.pop()? {
                Back::Go(pc, at) => return Some((pc as usize, at)),
                Back::Set(register, v) => self.registers[register as usize] = v,
                Back::Less(pc, from, to) => {
                    if let ReOp::Rep(rep) = &p.code[pc as usize - 1] {
                        if let Some(at) = last_place(text, from, to - 1, &p.nexts[rep.next as usize]) {
                            if at > from {
                                self.stack.push(Back::Less(pc, from, at));
                            }
                            return Some((pc as usize, at));
                        }
                    }
                }
                Back::More(pc, at, to) => {
                    if let ReOp::Rep(rep) = &p.code[pc as usize - 1] {
                        let set = &p.sets[rep.set as usize];
                        if !matches!(text.get(at), Some(c) if c.is_in(set)) {
                            continue;
                        }
                        if let Some(at) = first_place(text, at + 1, to, &p.nexts[rep.next as usize], set) {
                            if at < to {
                                self.stack.push(Back::More(pc, at, to));
                            }
                            return Some((pc as usize, at));
                        }
                    }
                }
            }
        }
    }

    // Repeats a set, and gives the place in the text after that. `pc` is the place in the program after it.
    #[inline(always)]
    fn repeat<T: Unit>(&mut self, p: &ReProgram, text: &[T], pc: u32, at: usize, rep: &ReRep) -> Option<usize> {
        let set = &p.sets[rep.set as usize];
        let next = &p.nexts[rep.next as usize];
        let room = text.len() - at;
        if room < rep.min as usize {
            return None;
        }
        let most = if rep.max == RE_MANY || rep.max as usize > room { text.len() } else { at + rep.max as usize };
        let least = at + rep.min as usize;
        if rep.kind == ReKind::Lazy {
            if rep.min > 0 && run_end(text, at, least, set) < least {
                return None;
            }
            let to = first_place(text, least, most, next, set)?;
            if to < most && !rep.sure {
                self.stack.push(Back::More(pc, to, most));
            }
            return Some(to);
        }
        let end = run_end(text, at, most, set);
        if end < least {
            return None;
        }
        if rep.sure || rep.kind == ReKind::Possessive {
            return if goes_on(text, end, next) { Some(end) } else { None };
        }
        let to = last_place(text, least, end, next)?;
        if to > least {
            self.stack.push(Back::Less(pc, least, to));
        }
        Some(to)
    }

    // The end of a round of a loop, and its start: gives the place in the program to go on at.
    fn go_round(&mut self, l: &ReLoop, at: usize, ways: u8) -> Option<u32> {
        let count = self.registers[l.register as usize];
        if l.kind == ReKind::Possessive {
            self.cut(self.registers[l.register as usize + 2]);
        }
        if count < l.min as usize {
            if ways & 1 == 0 {
                return None;
            }
            self.set(l.register, count + 1);
            return Some(l.body);
        }
        let more = ways & 1 != 0 && (l.max == RE_MANY || count < l.max as usize) && at != self.registers[l.register as usize + 1];
        if !more {
            return if ways & 2 != 0 { Some(l.after) } else { None };
        }
        if l.kind == ReKind::Lazy && ways & 2 != 0 {
            // The body comes later, with the registers set as they will be then.
            self.stack.push(Back::Set(l.register, count));
            self.stack.push(Back::Set(l.register + 1, self.registers[l.register as usize + 1]));
            self.stack.push(Back::Go(l.body, at));
            self.stack.push(Back::Set(l.register, count + 1));
            self.stack.push(Back::Set(l.register + 1, at));
            return Some(l.after);
        }
        if ways & 2 != 0 {
            self.stack.push(Back::Go(l.after, at));
        }
        self.set(l.register, count + 1);
        if l.empty {
            self.set(l.register + 1, at);
        }
        Some(l.body)
    }

    // Looks for a match from a place on.
    fn find<T: Unit>(&mut self, p: &ReProgram, text: &[T], from: usize, how: How, barred: usize) -> bool {
        if how != How::Search {
            return self.run(p, text, from, how, barred);
        }
        let mut at = from;
        loop {
            match p.from {
                ReWhere::Start => return at == 0 && self.run(p, text, at, how, barred),
                ReWhere::Once => return self.run(p, text, at, how, barred),
                ReWhere::Lines | ReWhere::Rest => {
                    if at > from || (p.from == ReWhere::Lines && at > 0) {
                        at = match next_line(text, at) {
                            Some(at) => at,
                            None => return false,
                        };
                    }
                }
                ReWhere::Anywhere => {
                    if let Some(scan) = &p.scan {
                        at = match next_start(text, at, scan) {
                            Some(at) => at,
                            None => return false,
                        };
                    }
                }
            }
            if self.run(p, text, at, how, barred) {
                return true;
            }
            if at >= text.len() {
                return false;
            }
            at += 1;
        }
    }
}

fn same_text<T: Unit>(a: &[T], b: &[T], case: ReCase) -> bool {
    a.iter().zip(b.iter()).all(|(a, b)| *a == *b || (case != ReCase::Exact && a.lower(case) == b.lower(case)))
}

// The first start of a line from a place on
fn next_line<T: Unit>(text: &[T], at: usize) -> Option<usize> {
    let newline = T::of(10)?;
    let end = find_unit(text, at - 1, text.len(), newline);
    if end < text.len() { Some(end + 1) } else { None }
}

// The first place where the characters are like those of a match
#[inline(always)]
fn next_start<T: Unit>(text: &[T], from: usize, scan: &ReScan) -> Option<usize> {
    let last = text.len().checked_sub(scan.size)?;
    let mut at = from;
    let mut quick = 0;
    while at <= last {
        if fits_at(text, at, scan) {
            return Some(at);
        }
        at += 1;
        quick += 1;
        if quick == 8 {
            quick = 0;
            at = T::skip(text, at, last, scan);
        }
    }
    None
}

#[inline(always)]
fn fits_at<T: Unit>(text: &[T], at: usize, scan: &ReScan) -> bool {
    let part = match text.get(at..at + scan.size) {
        Some(part) => part,
        None => return false,
    };
    let mut bit = 1u8;
    for c in part.iter() {
        if c.mask(scan) & bit == 0 {
            return false;
        }
        bit = bit.wrapping_shl(1);
    }
    true
}

// What the module `re` calls

// A str that isn't ASCII, as characters
struct Wide {
    text: Str,
    chars: Vec<char>,
    // Where every sixteenth character starts in the text
    marks: Vec<usize>,
}

impl Wide {
    fn new(text: &Str) -> Wide {
        let mut chars = Vec::with_capacity(text.as_bytes().len());
        let mut marks = Vec::with_capacity(text.as_bytes().len() / 16 + 1);
        for (at, c) in text.as_str().char_indices() {
            if chars.len() % 16 == 0 {
                marks.push(at);
            }
            chars.push(c);
        }
        marks.push(text.as_bytes().len());
        Wide { text: text.clone(), chars, marks }
    }

    fn byte_at(&self, at: usize) -> usize {
        if at >= self.chars.len() {
            return self.text.as_bytes().len();
        }
        let mut out = self.marks[at / 16];
        for c in self.chars[at / 16 * 16..at].iter() {
            out += c.len_utf8();
        }
        out
    }
}

// The text to search
#[derive(Clone)]
enum Subject {
    Ascii(Str),
    Wide(Rc<Wide>),
    Bytes(Rc<Vec<u8>>),
}

macro_rules! with_units {
    ($subject:expr, $units:ident, $body:expr) => {
        match $subject {
            Subject::Ascii(s) => {
                let $units = s.as_bytes();
                $body
            }
            Subject::Wide(w) => {
                let $units = w.chars.as_slice();
                $body
            }
            Subject::Bytes(b) => {
                let $units = b.as_slice();
                $body
            }
        }
    };
}

struct Pattern {
    program: ReProgram,
    // The replacement used last
    template: RefCell<Option<(V, Rc<Template>)>>,
}

// A replacement, with its text as bytes
struct Template {
    texts: Vec<Vec<u8>>,
    groups: Vec<u32>,
}

struct Engine {
    patterns: Vec<Rc<Pattern>>,
    matcher: Matcher,
    // The long texts used last that aren't ASCII, up to four of them
    wide: Vec<Rc<Wide>>,
    // The class PatternError
    error: V,
}

thread_local! {
    static ENGINE: Cell<Option<&'static RefCell<Engine>>> = const { Cell::new(None) };
}

fn engine() -> &'static RefCell<Engine> {
    if let Some(e) = ENGINE.with(|e| e.get()) {
        return e;
    }
    let made = Engine { patterns: Vec::new(), matcher: Matcher::new(), wide: Vec::new(), error: V::None };
    let made: &'static RefCell<Engine> = Box::leak(Box::new(RefCell::new(made)));
    ENGINE.with(|e| e.set(Some(made)));
    made
}

fn pattern_of(which: i64) -> R<Rc<Pattern>> {
    match engine().borrow().patterns.get(which as usize) {
        Some(p) => Ok(p.clone()),
        None => Err(value_error("no such pattern")),
    }
}

#[cold]
pub fn regex_error(message: &str, pattern: &V, at: Option<usize>) -> Exc {
    let class = engine().borrow().error.clone();
    let at = match at {
        Some(at) => V::Int(at as i64),
        None => V::None,
    };
    match call(&class, &[V::Str(Str::new(message)), pattern.clone(), at], &[]) {
        Ok(v) => raise_value(&v),
        Err(e) => e,
    }
}

fn subject(v: &V) -> R<Subject> {
    match v {
        V::Str(s) => {
            if s.is_ascii() {
                return Ok(Subject::Ascii(s.clone()));
            }
            Ok(Subject::Wide(match s {
                Str::Long(text) => long_text(s, text),
                Str::Short(_, _) => Rc::new(Wide::new(s)),
            }))
        }
        V::Bytes(b) => Ok(Subject::Bytes(b.clone())),
        V::ByteArray(b) => Ok(Subject::Bytes(Rc::new(b.borrow().clone()))),
        V::Inst(_) => match plain(v) {
            V::Inst(_) => Err(not_text(v)),
            inner => subject(&inner),
        },
        V::Obj(o) if o.as_view().is_some() || o.as_array().is_some() => Ok(Subject::Bytes(Rc::new(bytes_of(v)?))),
        _ => Err(not_text(v)),
    }
}

fn long_text(s: &Str, text: &Rc<Text>) -> Rc<Wide> {
    let known = &mut engine().borrow_mut().wide;
    let found = known.iter().position(|w| matches!(&w.text, Str::Long(old) if Rc::ptr_eq(old, text)));
    let wide = match found {
        Some(i) => known.remove(i),
        None => Rc::new(Wide::new(s)),
    };
    if known.len() == 4 {
        known.remove(0);
    }
    known.push(wide.clone());
    wide
}

fn not_text(v: &V) -> Exc {
    type_error(&format!("expected string or bytes-like object, got '{}'", type_name(v)))
}

fn subject_for(p: &ReProgram, v: &V) -> R<Subject> {
    let out = subject(v)?;
    match (&out, p.is_text) {
        (Subject::Bytes(_), true) => Err(type_error("cannot use a string pattern on a bytes-like object")),
        (Subject::Ascii(_) | Subject::Wide(_), false) => Err(type_error("cannot use a bytes pattern on a string-like object")),
        _ => Ok(out),
    }
}

fn ascii_part(text: &Str, from: usize, to: usize) -> Str {
    let bytes = match text {
        Str::Short(_, bytes) => bytes,
        Str::Long(_) => return Str::new(match text.as_str().get(from..to) {
            Some(part) => part,
            None => "",
        }),
    };
    let mut out = *bytes;
    out.fill(0);
    match bytes.get(from..to) {
        Some(part) => {
            for (to, b) in out.iter_mut().zip(part.iter()) {
                *to = *b;
            }
            Str::Short(part.len() as u8, out)
        }
        None => Str::Short(0, out),
    }
}

// Cuts pieces out of a text.
struct Cutter<'a> {
    subject: &'a Subject,
    // The last place that was looked up in a text that isn't ASCII: its character and its byte
    near: Cell<(usize, usize)>,
}

impl<'a> Cutter<'a> {
    fn new(subject: &'a Subject) -> Cutter<'a> {
        Cutter { subject, near: Cell::new((0, 0)) }
    }

    fn byte_at(&self, w: &Wide, at: usize) -> usize {
        let (near, byte) = self.near.get();
        let out = match w.chars.get(near..at) {
            Some(part) if part.len() <= 32 => byte + part.iter().map(|c| c.len_utf8()).sum::<usize>(),
            _ => w.byte_at(at),
        };
        self.near.set((at, out));
        out
    }

    fn part(&self, from: usize, to: usize) -> &'a [u8] {
        let found = match self.subject {
            Subject::Ascii(s) => s.as_bytes().get(from..to),
            Subject::Wide(w) => w.text.as_bytes().get(self.byte_at(w, from)..self.byte_at(w, to)),
            Subject::Bytes(b) => b.get(from..to),
        };
        match found {
            Some(part) => part,
            None => &[],
        }
    }

    fn cut(&self, from: usize, to: usize) -> V {
        let found = match self.subject {
            Subject::Ascii(s) => return V::Str(ascii_part(s, from, to)),
            Subject::Wide(w) => w.text.as_str().get(self.byte_at(w, from)..self.byte_at(w, to)),
            Subject::Bytes(_) => return V::Bytes(Rc::new(self.part(from, to).to_vec())),
        };
        V::Str(Str::new(match found {
            Some(part) => part,
            None => "",
        }))
    }

    fn cut_group(&self, span: Option<(usize, usize)>, default: &V) -> V {
        match span {
            Some((from, to)) => self.cut(from, to),
            None => default.clone(),
        }
    }

    fn finish(&self, out: Vec<u8>) -> V {
        if let Subject::Bytes(_) = self.subject {
            return V::Bytes(Rc::new(out));
        }
        V::Str(Str::from(match String::from_utf8(out) {
            Ok(s) => s,
            Err(_) => String::new(),
        }))
    }
}

fn empty_like(subject: &Subject) -> V {
    match subject {
        Subject::Bytes(_) => V::Bytes(Rc::new(Vec::new())),
        _ => V::Str(Str::new("")),
    }
}

// The part of a text that pos and endpos leave: where to start, and the text up to its end
fn window<T>(units: &[T], from: i64, to: i64) -> Option<(usize, &[T])> {
    let from = if from < 0 { 0 } else { from as usize };
    let to = if to < 0 { 0 } else { to as usize };
    let to = if to > units.len() { units.len() } else { to };
    let from = if from > units.len() { units.len() } else { from };
    if from > to { None } else { Some((from, &units[..to])) }
}

// What a match knows. A Python object of the class Match holds it.
struct Found {
    pattern: Rc<Pattern>,
    subject: Subject,
    // The text if it isn't simply a str or bytes, and otherwise None
    odd: V,
    from: usize,
    to: usize,
    start: usize,
    end: usize,
    // The groups that matched, with their spans, if there are only two
    few: [(usize, usize, usize); 2],
    // The spans of all groups, if there are more
    more: Vec<usize>,
    last: V,
}

// What it can be asked for. No name of an attribute has these numbers.
const ASK_GROUP: u32 = u32::MAX;
const ASK_GROUPS: u32 = u32::MAX - 1;
const ASK_START: u32 = u32::MAX - 2;
const ASK_END: u32 = u32::MAX - 3;
const ASK_SPAN: u32 = u32::MAX - 4;
const ASK_EXPAND: u32 = u32::MAX - 5;
const ASK_PART: u32 = u32::MAX - 6;
const ASK_AFTER: u32 = u32::MAX - 7;

// Makes the values of matches in one text.
struct Finder<'a> {
    pattern: &'a Rc<Pattern>,
    subject: &'a Subject,
    odd: V,
    from: usize,
    to: usize,
}

impl<'a> Finder<'a> {
    fn new(pattern: &'a Rc<Pattern>, subject: &'a Subject, text: &V, from: i64, to: i64) -> Finder<'a> {
        let size = with_units!(subject, units, units.len()) as i64;
        let odd = if let V::Str(_) | V::Bytes(_) = text { V::None } else { text.clone() };
        Finder { pattern, subject, odd, from: from.clamp(0, size) as usize, to: to.clamp(0, size) as usize }
    }

    // The next matches from a place on, up to `most` of them. An empty one at `barred` doesn't count.
    fn scan(&self, at: usize, barred: usize, most: i64) -> V {
        let mut out = Vec::new();
        let m = &mut engine().borrow_mut().matcher;
        with_units!(self.subject, units, if at <= self.to {
            each_match(m, &self.pattern.program, &units[..self.to], at, barred, |m| {
                out.push(self.make(m));
                (out.len() as i64) < most
            });
        });
        V::List(List::of(out))
    }

    fn make(&self, m: &Matcher) -> V {
        let groups = self.pattern.program.groups as usize;
        let spans = match m.registers.get(..groups * 2) {
            Some(spans) => spans,
            None => &[],
        };
        let mut few = [(UNSET, 0, 0); 2];
        let mut more = Vec::new();
        let mut count = 0;
        for group in 0..groups {
            if let Some((from, to)) = span_at(spans, group * 2) {
                if count == 2 {
                    more = spans.to_vec();
                    break;
                }
                few[count] = (group + 1, from, to);
                count += 1;
            }
        }
        let last = match m.registers.get(groups * 2) {
            Some(last) if *last != UNSET => V::Int(*last as i64),
            _ => V::None,
        };
        V::Obj(Rc::new(Found {
            pattern: self.pattern.clone(), subject: self.subject.clone(), odd: self.odd.clone(), from: self.from, to: self.to,
            start: m.start, end: m.end, few, more, last,
        }))
    }
}

// Calls `each` for one match after another, until it says to stop.
fn each_match<T: Unit, F: FnMut(&Matcher) -> bool>(m: &mut Matcher, p: &ReProgram, text: &[T], from: usize, barred: usize, mut each: F) {
    let mut at = from;
    let mut barred = barred;
    while m.find(p, text, at, How::Search, barred) {
        if !each(m) {
            break;
        }
        at = m.end;
        barred = if m.start == m.end { at } else { NONE_BARRED };
    }
}

// Compiles a pattern, and gives its number, flags, number of groups and the numbers of named groups.
pub fn regex_new(error: &V, source: &V, flags: &V) -> R<V> {
    engine().borrow_mut().error = error.clone();
    let source = plain(source);
    let is_text = matches!(source, V::Str(_));
    let flags = match to_int_v(flags)? {
        V::Int(i) => i,
        _ => return Err(value_error("invalid flags")),
    };
    let program = regex_code(regex_parse(&source, flags)?, is_text)?;
    let index = Dict::<V, V>::new();
    for (name, group) in program.names.iter() {
        index.set(V::Str(name.clone()), V::Int(*group as i64))?;
    }
    let (flags, groups) = (program.flags, program.groups);
    let mut e = engine().borrow_mut();
    e.patterns.push(Rc::new(Pattern { program, template: RefCell::new(None) }));
    let which = e.patterns.len() as i64 - 1;
    Ok(tuple(vec![V::Int(which), V::Int(flags), V::Int(groups as i64), V::Dict(index)]))
}

// One match: with `how` 0 anywhere, with 1 at the start and with 2 of the whole text
pub fn regex_run(which: i64, how: i64, text: &V, from: i64, to: i64) -> R<V> {
    let pattern = pattern_of(which)?;
    let p = &pattern.program;
    let subject = subject_for(p, text)?;
    let how = match how {
        0 => How::Search,
        1 => How::Match,
        _ => How::Full,
    };
    let m = &mut engine().borrow_mut().matcher;
    Ok(with_units!(&subject, units, match window(units, from, to) {
        Some((at, part)) if m.find(p, part, at, how, NONE_BARRED) => {
            Finder::new(&pattern, &subject, text, from, to).make(m)
        }
        _ => V::None,
    }))
}

pub fn regex_findall(which: i64, text: &V, from: i64, to: i64) -> R<V> {
    let pattern = pattern_of(which)?;
    let p = &pattern.program;
    let subject = subject_for(p, text)?;
    let cutter = Cutter::new(&subject);
    let empty = empty_like(&subject);
    let mut out = Vec::new();
    let m = &mut engine().borrow_mut().matcher;
    with_units!(&subject, units, if let Some((from, units)) = window(units, from, to) {
        each_match(m, p, units, from, NONE_BARRED, |m| {
            out.push(match p.groups {
                0 => cutter.cut(m.start, m.end),
                1 => cutter.cut_group(m.group(0), &empty),
                n => tuple((0..n).map(|i| cutter.cut_group(m.group(i * 2), &empty)).collect()),
            });
            true
        });
    });
    Ok(V::List(List::of(out)))
}

pub fn regex_split(which: i64, text: &V, most: i64) -> R<V> {
    let pattern = pattern_of(which)?;
    let p = &pattern.program;
    let subject = subject_for(p, text)?;
    let cutter = Cutter::new(&subject);
    let mut out = Vec::new();
    let mut last = 0;
    let mut count = 0;
    let m = &mut engine().borrow_mut().matcher;
    let size = with_units!(&subject, units, {
        if most >= 0 {
            each_match(m, p, units, 0, NONE_BARRED, |m| {
                out.push(cutter.cut(last, m.start));
                for i in 0..p.groups {
                    out.push(cutter.cut_group(m.group(i * 2), &V::None));
                }
                last = m.end;
                count += 1;
                count != most
            });
        }
        units.len()
    });
    out.push(cutter.cut(last, size));
    Ok(V::List(List::of(out)))
}

// The first matches, up to `most` of them
pub fn regex_scan(which: i64, text: &V, from: i64, to: i64, most: i64) -> R<V> {
    let pattern = pattern_of(which)?;
    let subject = subject_for(&pattern.program, text)?;
    let finder = Finder::new(&pattern, &subject, text, from, to);
    Ok(finder.scan(finder.from, NONE_BARRED, most))
}

// The matches to replace, and the text around them
pub fn regex_pieces(which: i64, text: &V, most: i64) -> R<V> {
    let pattern = pattern_of(which)?;
    let p = &pattern.program;
    let subject = subject_for(p, text)?;
    let cutter = Cutter::new(&subject);
    let (mut found, mut around) = (Vec::new(), Vec::new());
    let mut last = 0;
    let m = &mut engine().borrow_mut().matcher;
    let size = with_units!(&subject, units, {
        if most >= 0 {
            let finder = Finder::new(&pattern, &subject, text, 0, i64::MAX);
            each_match(m, p, units, 0, NONE_BARRED, |m| {
                around.push(cutter.cut(last, m.start));
                found.push(finder.make(m));
                last = m.end;
                found.len() as i64 != most
            });
        }
        units.len()
    });
    around.push(cutter.cut(last, size));
    Ok(tuple(vec![V::List(List::of(found)), V::List(List::of(around))]))
}

fn template(pattern: &Pattern, source: &V) -> R<Rc<Template>> {
    if let Some((old, made)) = &*pattern.template.borrow() {
        if match (old, source) {
            (V::Str(a), V::Str(b)) => a.same(b),
            (V::Bytes(a), V::Bytes(b)) => a == b,
            _ => false,
        } {
            return Ok(made.clone());
        }
    }
    let p = &pattern.program;
    let source = match plain(source) {
        V::ByteArray(b) => V::Bytes(Rc::new(b.borrow().clone())),
        V::Obj(o) if o.as_view().is_some() || o.as_array().is_some() => V::Bytes(Rc::new(bytes_of(source)?)),
        v => v,
    };
    match (&source, p.is_text) {
        (V::Str(_), true) | (V::Bytes(_), false) => {}
        (V::Str(_), false) => return Err(type_error("expected a bytes-like object, str found")),
        (V::Bytes(_), true) => return Err(type_error("expected str instance, bytes found")),
        _ => return Err(type_error(&format!("decoding to str: need a bytes-like object, {} found", type_name(&source)))),
    }
    let parsed = regex_template(&source, p.groups, &p.names)?;
    let texts = parsed.texts.into_iter().map(|s| if p.is_text { s.into_bytes() } else { s.chars().map(|c| c as u8).collect() });
    let made = Rc::new(Template { texts: texts.collect(), groups: parsed.groups });
    *pattern.template.borrow_mut() = Some((source, made.clone()));
    Ok(made)
}

// The text with matches replaced, and how many there were
pub fn regex_sub(which: i64, new: &V, text: &V, most: i64) -> R<V> {
    let pattern = pattern_of(which)?;
    let p = &pattern.program;
    let subject = subject_for(p, text)?;
    let template = template(&pattern, new)?;
    let cutter = Cutter::new(&subject);
    let mut out: Vec<u8> = Vec::new();
    let mut last = 0;
    let mut count = 0;
    let m = &mut engine().borrow_mut().matcher;
    let size = with_units!(&subject, units, {
        if most >= 0 {
            each_match(m, p, units, 0, NONE_BARRED, |m| {
                out.extend_from_slice(cutter.part(last, m.start));
                for (i, text) in template.texts.iter().enumerate() {
                    out.extend_from_slice(text);
                    if let Some(group) = template.groups.get(i) {
                        let span = if *group == 0 { Some((m.start, m.end)) } else { m.group(*group * 2 - 2) };
                        if let Some((from, to)) = span {
                            out.extend_from_slice(cutter.part(from, to));
                        }
                    }
                }
                last = m.end;
                count += 1;
                count != most
            });
        }
        units.len()
    });
    if count == 0 && !matches!(text, V::ByteArray(_)) {
        return Ok(tuple(vec![text.clone(), V::Int(0)]));
    }
    out.extend_from_slice(cutter.part(last, size));
    Ok(tuple(vec![cutter.finish(out), V::Int(count)]))
}

impl Found {
    fn span(&self, group: usize) -> Option<(usize, usize)> {
        if group == 0 {
            return Some((self.start, self.end));
        }
        if !self.more.is_empty() {
            return span_at(&self.more, group * 2 - 2);
        }
        match self.few.iter().find(|few| few.0 == group) {
            Some((_, from, to)) => Some((*from, *to)),
            None => None,
        }
    }

    // The number of a group that is given by number or name
    fn index(&self, key: &V) -> R<usize> {
        let index = match key {
            V::Int(0) => return Ok(0),
            V::Int(i) => *i,
            V::Bool(b) => *b as i64,
            V::Str(name) => match self.pattern.program.names.iter().find(|(own, _)| own.same(name)) {
                Some((_, group)) => *group as i64,
                None => -1,
            },
            V::Inst(_) | V::Obj(_) => match plain(key) {
                V::Str(name) => return self.index(&V::Str(name)),
                _ => match to_int_v(key) {
                    Ok(V::Int(i)) => i,
                    _ => -1,
                },
            },
            _ => -1,
        };
        if index >= 0 && index <= self.pattern.program.groups as i64 {
            return Ok(index as usize);
        }
        Err(raise(k::INDEX_ERROR, "no such group"))
    }

    fn group(&self, key: &V) -> R<V> {
        let span = self.span(self.index(key)?);
        Ok(Cutter::new(&self.subject).cut_group(span, &V::None))
    }

    fn groups(&self, default: &V) -> V {
        let cutter = Cutter::new(&self.subject);
        let count = self.pattern.program.groups as usize;
        tuple((1..=count).map(|i| cutter.cut_group(self.span(i), default)).collect())
    }

    fn places(&self, key: &V) -> R<(V, V)> {
        Ok(match self.span(self.index(key)?) {
            Some((from, to)) => (V::Int(from as i64), V::Int(to as i64)),
            None => (V::Int(-1), V::Int(-1)),
        })
    }

    // Fills in a replacement.
    fn expand(&self, new: &V) -> R<V> {
        let template = template(&self.pattern, new)?;
        let cutter = Cutter::new(&self.subject);
        let mut out: Vec<u8> = Vec::new();
        for (i, text) in template.texts.iter().enumerate() {
            out.extend_from_slice(text);
            if let Some(group) = template.groups.get(i) {
                if let Some((from, to)) = self.span(*group as usize) {
                    out.extend_from_slice(cutter.part(from, to));
                }
            }
        }
        Ok(cutter.finish(out))
    }

    // The matches after it, up to a number of them
    fn after(&self, most: &V) -> V {
        let (odd, from, to) = (self.odd.clone(), self.from, self.to);
        let finder = Finder { pattern: &self.pattern, subject: &self.subject, odd, from, to };
        let most = if let V::Int(most) = most { *most } else { 1 };
        finder.scan(self.end, if self.start == self.end { self.end } else { NONE_BARRED }, most)
    }

    fn part(&self, which: &V) -> R<V> {
        Ok(match which {
            V::Int(0) => V::Int(self.from as i64),
            V::Int(1) => V::Int(self.to as i64),
            V::Int(2) => match (&self.odd, &self.subject) {
                (V::None, Subject::Ascii(s)) => V::Str(s.clone()),
                (V::None, Subject::Wide(w)) => V::Str(w.text.clone()),
                (V::None, Subject::Bytes(b)) => V::Bytes(b.clone()),
                (odd, _) => odd.clone(),
            },
            V::Int(3) => self.last.clone(),
            _ => match &self.last {
                V::Int(last) => match self.pattern.program.names.iter().find(|(_, group)| *group as i64 == *last) {
                    Some((name, _)) => V::Str(name.clone()),
                    None => V::None,
                },
                _ => V::None,
            },
        })
    }
}

impl Object for Found {
    fn class(&self) -> Class {
        builtin_class(k::OBJECT)
    }
    fn address(&self) -> usize {
        address(self)
    }
    fn get(&self, _name: u32) -> R<Option<V>> {
        Ok(None)
    }
    fn set(&self, _name: u32, _v: &V) -> R<bool> {
        Ok(false)
    }
    fn call(&self, name: u32, all: &[V], _kw: &[Kw]) -> R<Option<V>> {
        let arg = match all.first() {
            Some(arg) => arg,
            None => return Ok(None),
        };
        Ok(Some(match name {
            ASK_GROUP => self.group(arg)?,
            ASK_GROUPS => self.groups(arg),
            ASK_START => self.places(arg)?.0,
            ASK_END => self.places(arg)?.1,
            ASK_SPAN => {
                let (from, to) = self.places(arg)?;
                tuple(vec![from, to])
            }
            ASK_EXPAND => self.expand(arg)?,
            ASK_PART => self.part(arg)?,
            ASK_AFTER => self.after(arg),
            _ => return Ok(None),
        }))
    }
    fn give(&self) {}
    fn fields(&self) -> Vec<u32> {
        Vec::new()
    }
}

#[inline]
fn ask(found: &V, what: u32, arg: &V) -> R<V> {
    if let V::Obj(o) = found {
        if let Some(out) = o.call(what, &[arg.clone()], &[])? {
            return Ok(out);
        }
    }
    Err(type_error("expected a match"))
}

pub fn regex_group(found: &V, key: &V) -> R<V> {
    ask(found, ASK_GROUP, key)
}

// The text of all groups but the whole match
pub fn regex_groups(found: &V, default: &V) -> R<V> {
    ask(found, ASK_GROUPS, default)
}

pub fn regex_start(found: &V, key: &V) -> R<i64> {
    to_index(&ask(found, ASK_START, key)?)
}

pub fn regex_end(found: &V, key: &V) -> R<i64> {
    to_index(&ask(found, ASK_END, key)?)
}

pub fn regex_span(found: &V, key: &V) -> R<V> {
    ask(found, ASK_SPAN, key)
}

pub fn regex_expand(found: &V, new: &V) -> R<V> {
    ask(found, ASK_EXPAND, new)
}

pub fn regex_after(found: &V, most: i64) -> R<V> {
    ask(found, ASK_AFTER, &V::Int(most))
}

// With 0 pos, with 1 endpos, with 2 the text, with 3 the number of the last group and with 4 its name
pub fn regex_part(found: &V, which: i64) -> R<V> {
    ask(found, ASK_PART, &V::Int(which))
}

pub fn regex_escape(text: &V) -> R<V> {
    let subject = subject(text)?;
    let bytes = match &subject {
        Subject::Ascii(s) => s.as_bytes(),
        Subject::Wide(w) => w.text.as_bytes(),
        Subject::Bytes(b) => b.as_slice(),
    };
    let mut out = Vec::with_capacity(bytes.len() * 2);
    for b in bytes.iter() {
        if b"()[]{}?*+-|^$\\.&~# \t\n\r\x0b\x0c".contains(b) {
            out.push(b'\\');
        }
        out.push(*b);
    }
    Ok(Cutter::new(&subject).finish(out))
}
