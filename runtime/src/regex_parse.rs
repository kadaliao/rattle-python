// Regular expressions: from the text of a pattern to a tree

use crate::*;

pub const RE_I: i64 = 2;
pub const RE_L: i64 = 4;
pub const RE_M: i64 = 8;
pub const RE_S: i64 = 16;
pub const RE_U: i64 = 32;
pub const RE_X: i64 = 64;
pub const RE_A: i64 = 256;

const TYPES: i64 = RE_A | RE_L | RE_U;

// The number of repeats that means no limit
pub const RE_MANY: u32 = u32::MAX;

const WIDEST: u64 = u64::MAX;

// How letters compare: as they are, or without case in ASCII or in all of Unicode
#[derive(Clone, Copy, PartialEq)]
pub enum ReCase {
    Exact,
    Ascii,
    Full,
}

#[derive(Clone, PartialEq)]
pub enum ReItem {
    Range(u32, u32),
    // \d, \s or \w: its letter, whether it is negated, and whether it goes beyond ASCII
    Kind(char, bool, bool),
}

#[derive(Clone, PartialEq)]
pub struct ReClass {
    pub items: Vec<ReItem>,
    pub negated: bool,
    pub case: ReCase,
}

#[derive(Clone, Copy, PartialEq)]
pub enum ReAt {
    Start,
    LineStart,
    // $, which also is before the last newline
    End,
    LineEnd,
    // \z
    Stop,
    // \b or \B, and whether \w goes beyond ASCII
    Bound(bool, bool),
}

#[derive(Clone, Copy, PartialEq)]
pub enum ReKind {
    Greedy,
    Lazy,
    Possessive,
}

pub enum ReNode {
    Lit(u32, ReCase),
    Class(ReClass),
    At(ReAt),
    Seq(Vec<ReNode>),
    Alt(Vec<Vec<ReNode>>),
    Repeat(u32, u32, ReKind, Box<ReNode>),
    Group(u32, Box<ReNode>),
    Ref(u32, ReCase),
    // (?(group)yes|no)
    If(u32, Box<ReNode>, Box<ReNode>),
    // Whether it is negated, and how far it looks back
    Look(bool, u32, Box<ReNode>),
    Atomic(Box<ReNode>),
    Never,
}

pub struct RePattern {
    pub root: ReNode,
    pub flags: i64,
    pub groups: u32,
    pub names: Vec<(Str, u32)>,
}

// Groups in groups. CPython's own parser gives up at about as many.
const MOST_DEEP: usize = 500;

// Least and most characters
type Width = (u64, u64);

struct Part {
    nodes: Vec<ReNode>,
    width: Width,
}

// A character, or a backslash with the one after it
#[derive(Clone, Copy, PartialEq)]
struct Token(char, Option<char>);

impl Token {
    fn len(&self) -> usize {
        if self.1.is_some() { 2 } else { 1 }
    }

    fn text(&self) -> String {
        let mut out = self.0.to_string();
        if let Some(c) = self.1 {
            out.push(c);
        }
        out
    }
}

// What a backslash means
enum Escape {
    Lit(u32),
    Class(ReItem),
    At(ReAt),
    Ref(u32),
}

pub struct ReTokens {
    source: V,
    chars: Vec<char>,
    is_text: bool,
    // The place after the next token
    index: usize,
    next: Option<Token>,
}

fn is_octal(c: char) -> bool {
    c >= '0' && c <= '7'
}

fn flag_of(c: char) -> i64 {
    match c {
        'i' => RE_I,
        'L' => RE_L,
        'm' => RE_M,
        's' => RE_S,
        'x' => RE_X,
        'a' => RE_A,
        'u' => RE_U,
        _ => 0,
    }
}

// The characters of a str, or of the bytes
fn chars_of(source: &V) -> (Vec<char>, bool) {
    match source {
        V::Str(s) => (s.as_str().chars().collect(), true),
        V::Bytes(b) => (b.iter().map(|b| *b as char).collect(), false),
        _ => (Vec::new(), false),
    }
}

fn number(digits: &str) -> u64 {
    let mut out = 0u64;
    for c in digits.chars() {
        if let Some(d) = c.to_digit(10) {
            out = out.saturating_mul(10).saturating_add(d as u64);
        }
    }
    out
}

fn simple_escape(c: char) -> Option<u32> {
    Some(match c {
        'a' => 7,
        'b' => 8,
        'f' => 12,
        'n' => 10,
        'r' => 13,
        't' => 9,
        'v' => 11,
        '\\' => 92,
        _ => return None,
    })
}

impl ReTokens {
    pub fn new(source: &V) -> R<ReTokens> {
        let (chars, is_text) = chars_of(source);
        let mut out = ReTokens { source: source.clone(), chars, is_text, index: 0, next: None };
        out.advance()?;
        Ok(out)
    }

    fn advance(&mut self) -> R<()> {
        self.next = match self.chars.get(self.index) {
            None => None,
            Some('\\') => match self.chars.get(self.index + 1) {
                Some(c) => Some(Token('\\', Some(*c))),
                None => return Err(regex_error("bad escape (end of pattern)", &self.source, Some(self.index))),
            },
            Some(c) => Some(Token(*c, None)),
        };
        if let Some(t) = self.next {
            self.index += t.len();
        }
        Ok(())
    }

    fn take(&mut self) -> R<Option<Token>> {
        let out = self.next;
        self.advance()?;
        Ok(out)
    }

    fn sees(&self, c: char) -> bool {
        self.next == Some(Token(c, None))
    }

    fn eat(&mut self, c: char) -> R<bool> {
        if !self.sees(c) {
            return Ok(false);
        }
        self.advance()?;
        Ok(true)
    }

    fn take_if(&mut self, test: fn(char) -> bool) -> R<Option<char>> {
        match self.next {
            Some(Token(c, None)) if test(c) => {
                self.advance()?;
                Ok(Some(c))
            }
            _ => Ok(None),
        }
    }

    fn take_while(&mut self, most: usize, test: fn(char) -> bool) -> R<String> {
        let mut out = String::new();
        let mut n = 0;
        while n < most {
            match self.take_if(test)? {
                Some(c) => out.push(c),
                None => break,
            }
            n += 1;
        }
        Ok(out)
    }

    fn take_until(&mut self, end: char, what: &str) -> R<String> {
        let mut out = String::new();
        loop {
            match self.take()? {
                None => {
                    if out.is_empty() {
                        return Err(self.error(&format!("missing {}", what), 0));
                    }
                    let size = out.chars().count();
                    return Err(self.error(&format!("missing {}, unterminated name", end), size));
                }
                Some(t) if t == Token(end, None) => {
                    if out.is_empty() {
                        return Err(self.error(&format!("missing {}", what), 1));
                    }
                    return Ok(out);
                }
                Some(t) => out.push_str(&t.text()),
            }
        }
    }

    // The place of the next token
    fn place(&self) -> usize {
        match self.next {
            Some(t) => self.index - t.len(),
            None => self.index,
        }
    }

    fn error(&self, message: &str, back: usize) -> Exc {
        self.error_at(message, self.place().saturating_sub(back))
    }

    fn error_at(&self, message: &str, at: usize) -> Exc {
        if self.is_text {
            return regex_error(message, &self.source, Some(at));
        }
        regex_error(&escape_text(message), &self.source, Some(at))
    }

    fn check_name(&self, name: &str, back: usize) -> R<()> {
        let s = Str::new(name);
        if (self.is_text || name.is_ascii()) && s.isidentifier() {
            return Ok(());
        }
        let mut shown = String::new();
        write_repr(name, !self.is_text, &mut shown);
        Err(self.error(&format!("bad character in group name {}", shown), name.chars().count() + back))
    }

    // The escapes that are the same in and out of a class. `c` follows the backslash.
    fn code_escape(&mut self, c: char) -> R<Option<u32>> {
        let digits = match c {
            'x' => 2,
            'u' if self.is_text => 4,
            'U' if self.is_text => 8,
            'N' if self.is_text => {
                if !self.eat('{')? {
                    return Err(self.error("missing {", 0));
                }
                let name = self.take_until('}', "character name")?;
                let size = name.chars().count();
                return Err(self.error(&format!("undefined character name {}", repr(&Str::new(&name))?.as_str()), size + 4));
            }
            _ => return Ok(None),
        };
        let text = self.take_while(digits, |c| c.is_ascii_hexdigit())?;
        if text.len() != digits {
            return Err(self.error(&format!("incomplete escape \\{}{}", c, text), text.len() + 2));
        }
        let mut code = 0u32;
        for d in text.chars() {
            code = code << 4 | match d.to_digit(16) {
                Some(d) => d,
                None => 0,
            };
        }
        if code > 0x10ffff {
            return Err(self.error(&format!("bad escape \\{}{}", c, text), text.len() + 2));
        }
        Ok(Some(code))
    }

    fn octal(&self, digits: &str) -> R<u32> {
        let mut code = 0u32;
        for d in digits.chars() {
            code = code * 8 + (d as u32 & 7);
        }
        if code > 255 {
            return Err(self.error(&format!("octal escape value \\{} outside of range 0-0o377", digits), digits.len() + 1));
        }
        Ok(code)
    }

    fn plain_escape(&self, c: char) -> R<u32> {
        if c.is_ascii_alphanumeric() {
            return Err(self.error(&format!("bad escape \\{}", c), 2));
        }
        Ok(c as u32)
    }

    // The digits after a backslash: those of an octal number, or else of a group
    fn digits(&mut self, c: char) -> R<(String, bool)> {
        let mut text = c.to_string();
        if let Some(d) = self.take_if(|c| c.is_ascii_digit())? {
            text.push(d);
            if is_octal(c) && is_octal(d) {
                if let Some(e) = self.take_if(is_octal)? {
                    text.push(e);
                    return Ok((text, true));
                }
            }
        }
        Ok((text, false))
    }
}

struct Parser {
    t: ReTokens,
    flags: i64,
    names: Vec<(Str, u32)>,
    // Of each group. An open one has none yet.
    widths: Vec<Option<Width>>,
    // How many groups there were before the lookbehind
    behind: Option<usize>,
    // Where (?(1)...) names a group that may be missing
    asked: Vec<(u64, usize)>,
    loose_behind: bool,
}

fn beside(a: Width, b: Width) -> Width {
    (a.0.saturating_add(b.0), a.1.saturating_add(b.1))
}

fn either(a: Width, b: Width) -> Width {
    (if a.0 < b.0 { a.0 } else { b.0 }, if a.1 > b.1 { a.1 } else { b.1 })
}

fn is_same(a: &ReNode, b: &ReNode) -> bool {
    match (a, b) {
        (ReNode::Lit(a, x), ReNode::Lit(b, y)) => a == b && x == y,
        (ReNode::Class(a), ReNode::Class(b)) => a == b,
        (ReNode::At(a), ReNode::At(b)) => a == b,
        _ => false,
    }
}

// How many nodes all the branches start with
fn shared_start(items: &Vec<Vec<ReNode>>) -> usize {
    let mut n = 0;
    loop {
        let first = match items.get(0) {
            Some(nodes) => nodes.get(n),
            None => None,
        };
        let first = match first {
            Some(node) => node,
            None => return n,
        };
        for nodes in items.iter() {
            match nodes.get(n) {
                Some(node) if is_same(node, first) => {}
                _ => return n,
            }
        }
        n += 1;
    }
}

// The class that says the same as branches of one character each
fn merged(items: &Vec<Vec<ReNode>>) -> Option<ReClass> {
    let mut out: Option<ReClass> = None;
    for nodes in items.iter() {
        if nodes.len() != 1 {
            return None;
        }
        let (more, case) = match &nodes[0] {
            ReNode::Lit(c, case) => (vec![ReItem::Range(*c, *c)], *case),
            ReNode::Class(class) if !class.negated => (class.items.clone(), class.case),
            _ => return None,
        };
        match &mut out {
            None => out = Some(ReClass { items: more, negated: false, case }),
            Some(class) => {
                if class.case != case {
                    return None;
                }
                class.items.extend(more);
            }
        }
    }
    out
}

fn case_of(flags: i64) -> ReCase {
    if flags & RE_I == 0 || flags & RE_L != 0 {
        ReCase::Exact
    } else if flags & RE_U != 0 {
        ReCase::Full
    } else {
        ReCase::Ascii
    }
}

fn kind_of(c: char, flags: i64) -> Option<ReItem> {
    match c {
        'd' | 's' | 'w' => Some(ReItem::Kind(c, false, flags & RE_U != 0)),
        'D' | 'S' | 'W' => Some(ReItem::Kind(c.to_ascii_lowercase(), true, flags & RE_U != 0)),
        _ => None,
    }
}

fn class_node(items: Vec<ReItem>, negated: bool, flags: i64) -> ReNode {
    if items.len() == 1 && !negated {
        if let ReItem::Range(a, b) = items[0] {
            if a == b {
                return ReNode::Lit(a, case_of(flags));
            }
        }
    }
    ReNode::Class(ReClass { items, negated, case: case_of(flags) })
}

impl Parser {
    // The flags of the whole pattern, with the one that a str has if it isn't ASCII
    fn all_flags(&self) -> i64 {
        if self.t.is_text && self.flags & RE_A == 0 { self.flags | RE_U } else { self.flags }
    }

    fn is_closed(&self, group: u64) -> bool {
        match self.widths.get(group as usize) {
            Some(Some(_)) => true,
            _ => false,
        }
    }

    fn check_behind(&self, group: u64) -> R<()> {
        if let Some(before) = self.behind {
            if !self.is_closed(group) {
                return Err(self.t.error("cannot refer to an open group", 0));
            }
            if group >= before as u64 {
                return Err(self.t.error("cannot refer to group defined in the same lookbehind subpattern", 0));
            }
        }
        Ok(())
    }

    fn escape(&mut self, c: char, flags: i64) -> R<Escape> {
        match c {
            'A' => return Ok(Escape::At(ReAt::Start)),
            'b' => return Ok(Escape::At(ReAt::Bound(true, flags & RE_U != 0))),
            'B' => return Ok(Escape::At(ReAt::Bound(false, flags & RE_U != 0))),
            'Z' | 'z' => return Ok(Escape::At(ReAt::Stop)),
            _ => {}
        }
        if let Some(kind) = kind_of(c, flags) {
            return Ok(Escape::Class(kind));
        }
        if let Some(code) = simple_escape(c) {
            return Ok(Escape::Lit(code));
        }
        if let Some(code) = self.t.code_escape(c)? {
            return Ok(Escape::Lit(code));
        }
        if c == '0' {
            let digits = self.t.take_while(2, is_octal)?;
            return Ok(Escape::Lit(self.t.octal(&digits)?));
        }
        if !c.is_ascii_digit() {
            return Ok(Escape::Lit(self.t.plain_escape(c)?));
        }
        let (digits, octal) = self.t.digits(c)?;
        if octal {
            return Ok(Escape::Lit(self.t.octal(&digits)?));
        }
        let group = number(&digits);
        if group >= self.widths.len() as u64 {
            return Err(self.t.error(&format!("invalid group reference {}", group), digits.len()));
        }
        if !self.is_closed(group) {
            return Err(self.t.error("cannot refer to an open group", digits.len() + 1));
        }
        self.check_behind(group)?;
        Ok(Escape::Ref(group as u32))
    }

    fn class_escape(&mut self, c: char, flags: i64) -> R<ReItem> {
        if let Some(kind) = kind_of(c, flags) {
            return Ok(kind);
        }
        let code = if let Some(code) = simple_escape(c) {
            code
        } else if let Some(code) = self.t.code_escape(c)? {
            code
        } else if is_octal(c) {
            let digits = format!("{}{}", c, self.t.take_while(2, is_octal)?);
            self.t.octal(&digits)?
        } else {
            self.t.plain_escape(c)?
        };
        Ok(ReItem::Range(code, code))
    }

    fn class_item(&mut self, t: Token, flags: i64) -> R<ReItem> {
        match t.1 {
            Some(c) => self.class_escape(c, flags),
            None => Ok(ReItem::Range(t.0 as u32, t.0 as u32)),
        }
    }

    // [...], whose bracket is at `start`
    fn class(&mut self, start: usize, flags: i64) -> R<ReNode> {
        let negated = self.t.eat('^')?;
        let mut items: Vec<ReItem> = Vec::new();
        loop {
            let t = match self.t.take()? {
                Some(t) => t,
                None => return Err(self.t.error_at("unterminated character set", start)),
            };
            if t == Token(']', None) && !items.is_empty() {
                break;
            }
            let low = self.class_item(t, flags)?;
            if !self.t.eat('-')? {
                items.push(low);
                continue;
            }
            let end = match self.t.take()? {
                Some(t) => t,
                None => return Err(self.t.error_at("unterminated character set", start)),
            };
            if end == Token(']', None) {
                items.push(low);
                items.push(ReItem::Range(45, 45));
                break;
            }
            let high = self.class_item(end, flags)?;
            match (&low, &high) {
                (ReItem::Range(a, _), ReItem::Range(b, _)) if a <= b => items.push(ReItem::Range(*a, *b)),
                _ => {
                    let message = format!("bad character range {}-{}", t.text(), end.text());
                    return Err(self.t.error(&message, t.len() + 1 + end.len()));
                }
            }
        }
        Ok(class_node(items, negated, flags))
    }

    // {m,n} after its bracket, or nothing if it isn't one
    fn braces(&mut self, start: usize) -> R<Option<(u32, u32)>> {
        let after = self.t.place();
        if self.t.sees('}') {
            return Ok(None);
        }
        let low = self.t.take_while(usize::MAX, |c| c.is_ascii_digit())?;
        let high = if self.t.eat(',')? { self.t.take_while(usize::MAX, |c| c.is_ascii_digit())? } else { low.clone() };
        if !self.t.eat('}')? {
            self.t.index = after;
            self.t.advance()?;
            return Ok(None);
        }
        let (mut min, mut max) = (0, RE_MANY);
        for (digits, to) in [(&low, &mut min), (&high, &mut max)] {
            if !digits.is_empty() {
                let n = number(digits);
                if n >= RE_MANY as u64 {
                    return Err(raise(k::OVERFLOW_ERROR, "the repetition number is too large"));
                }
                *to = n as u32;
            }
        }
        if max < min {
            return Err(self.t.error_at("min repeat greater than max repeat", start + 1));
        }
        Ok(Some((min, max)))
    }

    fn repeat(&mut self, parts: &mut Vec<(ReNode, Width)>, min: u32, max: u32, start: usize) -> R<()> {
        let (node, width) = match parts.pop() {
            None | Some((ReNode::At(_), _)) => return Err(self.t.error_at("nothing to repeat", start)),
            Some((ReNode::Repeat(_, _, _, _), _)) => return Err(self.t.error_at("multiple repeat", start)),
            Some(part) => part,
        };
        let kind = if self.t.eat('?')? {
            ReKind::Lazy
        } else if self.t.eat('+')? {
            ReKind::Possessive
        } else {
            ReKind::Greedy
        };
        let most = if max == RE_MANY && width.1 > 0 { WIDEST } else { width.1.saturating_mul(max as u64) };
        parts.push((ReNode::Repeat(min, max, kind, Box::new(node)), (width.0.saturating_mul(min as u64), most)));
        Ok(())
    }

    fn branches(&mut self, mut flags: i64, depth: usize) -> R<Part> {
        if depth > MOST_DEEP || is_deep() {
            return Err(too_deep());
        }
        let mut items = Vec::new();
        let mut width: Option<Width> = None;
        loop {
            let part = self.sequence(flags, depth, depth == 0 && items.is_empty())?;
            width = match width {
                Some(w) => Some(either(w, part.width)),
                None => Some(part.width),
            };
            items.push(part.nodes);
            if !self.t.eat('|')? {
                break;
            }
            if depth == 0 {
                flags = self.all_flags();
            }
        }
        let width = match width {
            Some(w) => w,
            None => (0, 0),
        };
        if items.len() == 1 {
            return Ok(Part { nodes: items.remove(0), width });
        }
        let shared = shared_start(&items);
        let mut nodes: Vec<ReNode> = items[0].drain(..shared).collect();
        for item in items.iter_mut().skip(1) {
            item.drain(..shared);
        }
        nodes.push(match merged(&items) {
            Some(class) => ReNode::Class(class),
            None => ReNode::Alt(items),
        });
        Ok(Part { nodes, width })
    }

    fn sequence(&mut self, mut flags: i64, depth: usize, first: bool) -> R<Part> {
        let mut parts: Vec<(ReNode, Width)> = Vec::new();
        while let Some(t) = self.t.next {
            if t == Token('|', None) || t == Token(')', None) {
                break;
            }
            let start = self.t.place();
            self.t.advance()?;
            let c = t.0;
            if flags & RE_X != 0 && t.1.is_none() {
                if matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}') {
                    continue;
                }
                if c == '#' {
                    loop {
                        match self.t.take()? {
                            None => break,
                            Some(t) if t == Token('\n', None) => break,
                            _ => {}
                        }
                    }
                    continue;
                }
            }
            if let Some(c) = t.1 {
                parts.push(match self.escape(c, flags)? {
                    Escape::Lit(code) => (ReNode::Lit(code, case_of(flags)), (1, 1)),
                    Escape::Class(kind) => (class_node(vec![kind], false, flags), (1, 1)),
                    Escape::At(at) => (ReNode::At(at), (0, 0)),
                    Escape::Ref(group) => (ReNode::Ref(group, case_of(flags)), self.group_width(group)),
                });
                continue;
            }
            match c {
                '[' => parts.push((self.class(start, flags)?, (1, 1))),
                '*' => self.repeat(&mut parts, 0, RE_MANY, start)?,
                '+' => self.repeat(&mut parts, 1, RE_MANY, start)?,
                '?' => self.repeat(&mut parts, 0, 1, start)?,
                '{' => match self.braces(start)? {
                    Some((min, max)) => self.repeat(&mut parts, min, max, start)?,
                    None => parts.push((ReNode::Lit(c as u32, case_of(flags)), (1, 1))),
                },
                '.' => {
                    let items = if flags & RE_S != 0 { Vec::new() } else { vec![ReItem::Range(10, 10)] };
                    parts.push((ReNode::Class(ReClass { items, negated: true, case: ReCase::Exact }), (1, 1)));
                }
                '^' => parts.push((ReNode::At(if flags & RE_M != 0 { ReAt::LineStart } else { ReAt::Start }), (0, 0))),
                '$' => parts.push((ReNode::At(if flags & RE_M != 0 { ReAt::LineEnd } else { ReAt::End }), (0, 0))),
                '(' => match self.group(start, flags, depth, first && parts.is_empty())? {
                    Some(part) => parts.push(part),
                    None => {
                        if first && parts.is_empty() {
                            flags = self.all_flags();
                        }
                    }
                },
                _ => parts.push((ReNode::Lit(c as u32, case_of(flags)), (1, 1))),
            }
        }
        let mut width = (0, 0);
        let mut nodes = Vec::new();
        for (node, w) in parts {
            width = beside(width, w);
            match node {
                ReNode::Seq(more) => nodes.extend(more),
                _ => nodes.push(node),
            }
        }
        Ok(Part { nodes, width })
    }

    fn group_width(&self, group: u32) -> Width {
        match self.widths.get(group as usize) {
            Some(Some(w)) => *w,
            _ => (0, 0),
        }
    }

    // The rest of a group, up to its bracket
    fn inside(&mut self, start: usize, flags: i64, depth: usize) -> R<Part> {
        let part = self.branches(flags, depth + 1)?;
        self.close(start)?;
        Ok(part)
    }

    fn close(&mut self, start: usize) -> R<()> {
        if !self.t.eat(')')? {
            return Err(self.t.error_at("missing ), unterminated subpattern", start));
        }
        Ok(())
    }

    // What follows an opening bracket. Comments and flags for the whole pattern leave nothing.
    fn group(&mut self, start: usize, flags: i64, depth: usize, first: bool) -> R<Option<(ReNode, Width)>> {
        if !self.t.eat('?')? {
            return self.capture(None, start, flags, depth);
        }
        let t = match self.t.take()? {
            Some(t) => t,
            None => return Err(self.t.error("unexpected end of pattern", 0)),
        };
        if t.1.is_some() {
            return Err(self.t.error(&format!("unknown extension ?{}", t.text()), t.len() + 1));
        }
        match t.0 {
            'P' => self.named(start, flags, depth),
            ':' => {
                let part = self.inside(start, flags, depth)?;
                Ok(Some((ReNode::Seq(part.nodes), part.width)))
            }
            '>' => {
                let part = self.inside(start, flags, depth)?;
                Ok(Some((ReNode::Atomic(Box::new(ReNode::Seq(part.nodes))), part.width)))
            }
            '#' => loop {
                match self.t.next {
                    None => return Err(self.t.error_at("missing ), unterminated comment", start)),
                    Some(t) => {
                        self.t.advance()?;
                        if t == Token(')', None) {
                            return Ok(None);
                        }
                    }
                }
            },
            '=' | '!' | '<' => self.look(t.0, start, flags, depth),
            '(' => self.condition(start, flags, depth),
            c if c == '-' || flag_of(c) != 0 => {
                let (add, remove) = match self.inline_flags(c)? {
                    Some(change) => change,
                    None => {
                        if !first {
                            return Err(self.t.error_at("global flags not at the start of the expression", start));
                        }
                        return Ok(None);
                    }
                };
                let kept = if add & TYPES != 0 { flags & !TYPES } else { flags };
                let part = self.inside(start, (kept | add) & !remove, depth)?;
                Ok(Some((ReNode::Seq(part.nodes), part.width)))
            }
            c => Err(self.t.error(&format!("unknown extension ?{}", c), 2)),
        }
    }

    fn capture(&mut self, name: Option<Str>, start: usize, flags: i64, depth: usize) -> R<Option<(ReNode, Width)>> {
        let group = self.widths.len() as u32;
        if let Some(name) = name {
            if let Some((_, old)) = self.names.iter().find(|(n, _)| n.same(&name)) {
                let message = format!("redefinition of group name {} as group {}; was group {}", repr(&name)?.as_str(), group, old);
                return Err(self.t.error(&message, name.len() as usize + 1));
            }
            self.names.push((name, group));
        }
        self.widths.push(None);
        let part = self.inside(start, flags, depth)?;
        self.widths[group as usize] = Some(part.width);
        Ok(Some((ReNode::Group(group, Box::new(ReNode::Seq(part.nodes))), part.width)))
    }

    // (?P...
    fn named(&mut self, start: usize, flags: i64, depth: usize) -> R<Option<(ReNode, Width)>> {
        if self.t.eat('<')? {
            let name = self.t.take_until('>', "group name")?;
            self.t.check_name(&name, 1)?;
            return self.capture(Some(Str::from(name)), start, flags, depth);
        }
        if self.t.eat('=')? {
            let name = self.t.take_until(')', "group name")?;
            self.t.check_name(&name, 1)?;
            let group = self.group_named(&name)?;
            if !self.is_closed(group) {
                return Err(self.t.error("cannot refer to an open group", name.chars().count() + 1));
            }
            self.check_behind(group)?;
            let group = group as u32;
            return Ok(Some((ReNode::Ref(group, case_of(flags)), self.group_width(group))));
        }
        match self.t.take()? {
            Some(t) => Err(self.t.error(&format!("unknown extension ?P{}", t.text()), t.len() + 2)),
            None => Err(self.t.error("unexpected end of pattern", 0)),
        }
    }

    fn group_named(&self, name: &str) -> R<u64> {
        match self.names.iter().find(|(n, _)| n.is(name)) {
            Some((_, group)) => Ok(*group as u64),
            None => {
                let message = format!("unknown group name {}", repr(&Str::new(name))?.as_str());
                Err(self.t.error(&message, name.chars().count() + 1))
            }
        }
    }

    fn look(&mut self, c: char, start: usize, flags: i64, depth: usize) -> R<Option<(ReNode, Width)>> {
        let mut c = c;
        let behind = c == '<';
        let before = self.behind;
        if behind {
            let t = match self.t.take()? {
                Some(t) => t,
                None => return Err(self.t.error("unexpected end of pattern", 0)),
            };
            if t != Token('=', None) && t != Token('!', None) {
                return Err(self.t.error(&format!("unknown extension ?<{}", t.text()), t.len() + 2));
            }
            c = t.0;
            if before.is_none() {
                self.behind = Some(self.widths.len());
            }
        }
        let part = self.branches(flags, depth + 1)?;
        self.behind = before;
        self.close(start)?;
        let mut back = 0;
        if behind {
            if part.width.0 != part.width.1 || part.width.0 >= u32::MAX as u64 {
                self.loose_behind = true;
            }
            back = part.width.0 as u32;
        }
        if c == '!' && part.nodes.is_empty() {
            return Ok(Some((ReNode::Never, (0, 0))));
        }
        Ok(Some((ReNode::Look(c == '!', back, Box::new(ReNode::Seq(part.nodes))), (0, 0))))
    }

    // (?(group)yes|no)
    fn condition(&mut self, start: usize, flags: i64, depth: usize) -> R<Option<(ReNode, Width)>> {
        let name = self.t.take_until(')', "group name")?;
        let group = if name.chars().all(|c| c.is_ascii_digit()) {
            let group = number(&name);
            if group == 0 {
                return Err(self.t.error("bad group number", name.len() + 1));
            }
            if group >= 1 << 30 {
                return Err(self.t.error(&format!("invalid group reference {}", group), name.len() + 1));
            }
            if !self.asked.iter().any(|(g, _)| *g == group) {
                self.asked.push((group, self.t.place() - name.len() - 1));
            }
            group
        } else {
            self.t.check_name(&name, 1)?;
            self.group_named(&name)?
        };
        self.check_behind(group)?;
        let yes = self.sequence(flags, depth + 1, false)?;
        let mut no = Part { nodes: Vec::new(), width: (0, 0) };
        if self.t.eat('|')? {
            no = self.sequence(flags, depth + 1, false)?;
            if self.t.sees('|') {
                return Err(self.t.error("conditional backref with more than two branches", 0));
            }
        }
        self.close(start)?;
        let width = either(yes.width, no.width);
        Ok(Some((ReNode::If(group as u32, Box::new(ReNode::Seq(yes.nodes)), Box::new(ReNode::Seq(no.nodes))), width)))
    }

    fn unknown_flag(&self, t: Token, missing: &str) -> Exc {
        let message = if t.1.is_none() && t.0.is_alphabetic() { "unknown flag" } else { missing };
        self.t.error(message, t.len())
    }

    // The flags to add and to remove, or nothing if they were for the whole pattern
    fn inline_flags(&mut self, first: char) -> R<Option<(i64, i64)>> {
        let mut add = 0;
        let mut remove = 0;
        let mut c = first;
        while c != '-' {
            let flag = flag_of(c);
            if c == 'L' && self.t.is_text {
                return Err(self.t.error("bad inline flags: cannot use 'L' flag with a str pattern", 0));
            }
            if c == 'u' && !self.t.is_text {
                return Err(self.t.error("bad inline flags: cannot use 'u' flag with a bytes pattern", 0));
            }
            add |= flag;
            if flag & TYPES != 0 && add & TYPES != flag {
                return Err(self.t.error("bad inline flags: flags 'a', 'u' and 'L' are incompatible", 0));
            }
            let t = match self.t.take()? {
                Some(t) => t,
                None => return Err(self.t.error("missing -, : or )", 0)),
            };
            c = t.0;
            if t.1.is_some() || !(matches!(c, ')' | '-' | ':') || flag_of(c) != 0) {
                return Err(self.unknown_flag(t, "missing -, : or )"));
            }
            if c == ')' {
                self.flags |= add;
                return Ok(None);
            }
            if c == ':' {
                return Ok(Some((add, 0)));
            }
        }
        loop {
            let t = match self.t.take()? {
                Some(t) => t,
                None => return Err(self.t.error(if remove == 0 { "missing flag" } else { "missing :" }, 0)),
            };
            if t == Token(':', None) && remove != 0 {
                break;
            }
            let flag = if t.1.is_some() { 0 } else { flag_of(t.0) };
            if flag == 0 {
                return Err(self.unknown_flag(t, if remove == 0 { "missing flag" } else { "missing :" }));
            }
            if flag & TYPES != 0 {
                return Err(self.t.error("bad inline flags: cannot turn off flags 'a', 'u' and 'L'", 0));
            }
            remove |= flag;
        }
        if add & remove != 0 {
            return Err(self.t.error("bad inline flags: flag turned on and off", 1));
        }
        Ok(Some((add, remove)))
    }

    fn check_flags(&self) -> R<()> {
        if self.t.is_text {
            if self.flags & RE_L != 0 {
                return Err(value_error("cannot use LOCALE flag with a str pattern"));
            }
            if self.flags & RE_A != 0 && self.flags & RE_U != 0 {
                return Err(value_error("ASCII and UNICODE flags are incompatible"));
            }
        } else {
            if self.flags & RE_U != 0 {
                return Err(value_error("cannot use UNICODE flag with a bytes pattern"));
            }
            if self.flags & RE_L != 0 && self.flags & RE_A != 0 {
                return Err(value_error("ASCII and LOCALE flags are incompatible"));
            }
        }
        Ok(())
    }
}

pub fn regex_parse(source: &V, flags: i64) -> R<RePattern> {
    let t = ReTokens::new(source)?;
    let mut p = Parser { t, flags, names: Vec::new(), widths: vec![None], behind: None, asked: Vec::new(), loose_behind: false };
    let part = p.branches(p.all_flags(), 0)?;
    p.check_flags()?;
    if p.t.next.is_some() {
        return Err(p.t.error("unbalanced parenthesis", 0));
    }
    let groups = p.widths.len() as u32;
    for (group, at) in p.asked.iter() {
        if *group >= groups as u64 {
            return Err(regex_error(&format!("invalid group reference {}", group), source, Some(*at)));
        }
    }
    if p.loose_behind {
        return Err(regex_error("look-behind requires fixed-width pattern", &V::None, None));
    }
    let flags = p.all_flags();
    Ok(RePattern { root: ReNode::Seq(part.nodes), flags, groups: groups - 1, names: p.names })
}

// The parts of a replacement: text, and the groups after each but the last
pub struct ReTemplate {
    pub texts: Vec<String>,
    pub groups: Vec<u32>,
}

pub fn regex_template(source: &V, groups: u32, names: &Vec<(Str, u32)>) -> R<ReTemplate> {
    let mut t = ReTokens::new(source)?;
    let mut out = ReTemplate { texts: Vec::new(), groups: Vec::new() };
    let mut text = String::new();
    while let Some(token) = t.take()? {
        let c = match token.1 {
            Some(c) => c,
            None => {
                text.push(token.0);
                continue;
            }
        };
        let mut code = None;
        let mut group = None;
        if c == 'g' {
            group = Some(template_group(&mut t, names)?);
        } else if c == '0' {
            let digits = t.take_while(2, is_octal)?;
            code = Some(t.octal(&digits)?);
        } else if c.is_ascii_digit() {
            let (digits, octal) = t.digits(c)?;
            if octal {
                code = Some(t.octal(&digits)?);
            } else {
                group = Some((number(&digits), digits.len()));
            }
        } else if let Some(simple) = simple_escape(c) {
            code = Some(simple);
        } else if c.is_ascii_alphabetic() {
            return Err(t.error(&format!("bad escape \\{}", c), 2));
        } else {
            text.push('\\');
            text.push(c);
        }
        if let Some(code) = code {
            text.push(code as u8 as char);
        }
        if let Some((group, back)) = group {
            if group > groups as u64 {
                return Err(t.error(&format!("invalid group reference {}", group), back));
            }
            out.texts.push(std::mem::replace(&mut text, String::new()));
            out.groups.push(group as u32);
        }
    }
    out.texts.push(text);
    Ok(out)
}

// \g<...>: the group, and how many characters an error about it goes back
fn template_group(t: &mut ReTokens, names: &Vec<(Str, u32)>) -> R<(u64, usize)> {
    if !t.eat('<')? {
        return Err(t.error("missing <", 0));
    }
    let name = t.take_until('>', "group name")?;
    let back = name.chars().count() + 1;
    if name.chars().all(|c| c.is_ascii_digit()) {
        return Ok((number(&name), back));
    }
    t.check_name(&name, 1)?;
    match names.iter().find(|(n, _)| n.is(&name)) {
        Some((_, group)) => Ok((*group as u64, back)),
        None => Err(raise(k::INDEX_ERROR, &format!("unknown group name {}", repr(&Str::new(&name))?.as_str()))),
    }
}
